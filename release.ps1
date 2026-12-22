# Publishes a release: checks and builds it here, commits, tags v<version> and pushes. GitHub Actions then builds the
# installer again from the tag and publishes it with the signed update manifest (.github\workflows\release.yml).
#
#   .\release.ps1                                   next build number (x.y.z.W+1)
#   .\release.ps1 -Version 0.2.0.0                  that version
#   .\release.ps1 -AllowNew shaders\scenes\x.glsl   files git does not know yet that go in on purpose (a new scene);
#                                                   any other new file stops the release
param(
    [ValidatePattern('^\d+\.\d+\.\d+\.\d+$')]
    [string]$Version,
    [string]$Message,
    [string[]]$AllowNew = @()
)

$ErrorActionPreference = "Stop"

function RunGit {
    & git @args
    if ($LASTEXITCODE -ne 0) { throw "git $($args -join ' ') failed" }
}

Push-Location $PSScriptRoot
try {
    $branch = (git branch --show-current).Trim()
    if (!$branch) { throw "Not on a branch." }
    if (!(git remote get-url origin 2>$null)) { throw "No git remote named origin." }
    # The repository is public, and a commit carries its author's name and email: only GitHub's private address and
    # the GitHub login go out. The login is in the noreply address: <id>+<login>@users.noreply.github.com.
    $email = git config user.email
    if ($email -notmatch '^\d+\+(?<login>[^@]+)@users\.noreply\.github\.com$') {
        throw "git user.email is not a users.noreply.github.com address. Set it for this repository: git config user.email <id>+<login>@users.noreply.github.com"
    }
    $login = $matches.login
    if ((git config user.name) -ne $login) { throw "git user.name is not the GitHub login. Set it for this repository: git config user.name $login" }

    # A file nobody meant to publish (a test picture, a clip, a copy of a settings file) must not go out unseen.
    $allowed = @($AllowNew | ForEach-Object { ($_ -replace '\\', '/') -replace '^\./', '' })
    $new = @(git ls-files --others --exclude-standard)
    if ($new) { Write-Host "New files:`n  $($new -join "`n  ")" -ForegroundColor Yellow }
    $unasked = @($new | Where-Object { $_ -notin $allowed })
    if ($unasked) { throw "New files would be published: $($unasked -join ', '). Add them to .gitignore, delete them, or name them with -AllowNew." }

    # build.ps1 copies shaders and assets into the installer whole: a file git ignores there (a picture, a clip,
    # a copy of a settings file) would go out past the check above, unseen.
    $hidden = @(git status --ignored --porcelain -- shaders assets | Where-Object { $_.StartsWith('!! ') -and $_ -notmatch '__pycache__' } | ForEach-Object { $_.Substring(3) })
    if ($hidden) { throw "Files git ignores would go into the installer: $($hidden -join ', '). Move them out of shaders and assets." }

    # The version and its tag first: a wrong -Version stops here, before a build rewrites ui\VERSION.
    if (!$Version) {
        $current = (Get-Content ui\VERSION -Raw).Trim()
        if ($current -notmatch '^(\d+)\.(\d+)\.(\d+)\.(\d+)$') { throw "ui\VERSION must be x.y.z.w" }
        $Version = "$($matches[1]).$($matches[2]).$($matches[3]).$([int]$matches[4] + 1)"
    }
    $tag = "v$Version"
    if (git tag --list $tag) { throw "Tag $tag exists already." }
    if (git ls-remote --tags origin "refs/tags/$tag") { throw "Remote tag $tag exists already." }

    # What CI cannot check: every scene and post shader compiles and draws on this machine's GPU.
    $python = Join-Path $PSScriptRoot ".venv\Scripts\python.exe"
    if (Test-Path $python) {
        $env:PYTHONPATH = $PSScriptRoot
        & $python tests\acceptance.py
        if ($LASTEXITCODE -ne 0) { throw "tests\acceptance.py failed: nothing was released." }
    }
    else {
        Write-Warning "No .venv: the shaders were not compiled here (tests\acceptance.py)."
    }

    & .\build.ps1 -Version $Version
    RunGit add -A
    git diff --cached --quiet
    if ($LASTEXITCODE -eq 1) {
        # From a file: a message of several lines (a body, trailers) does not survive being passed as an argument.
        $messageFile = Join-Path ([IO.Path]::GetTempPath()) "waveform-release-message.txt"
        Set-Content -Path $messageFile -Value ($Message ? $Message : "Release $tag") -Encoding utf8NoBOM
        # Tried three times: right after the build another program (an editor's git view) can hold the index a moment,
        # and the commit failed then (2026-12-10, twice), leaving a release built and not pushed.
        try {
            for ($try = 1; ; $try++) {
                & git commit -F $messageFile
                if ($LASTEXITCODE -eq 0) { break }
                if ($try -ge 3) { throw "git commit failed three times (its words are above)." }
                Write-Warning "git commit failed; trying again in 3 s."
                Start-Sleep -Seconds 3
            }
        }
        finally { Remove-Item $messageFile -ErrorAction SilentlyContinue }
    }
    # Every commit about to go out, not only this one: one made with another git setup may carry a private address.
    $people = @(git log "origin/$branch..HEAD" --format="%ae%n%ce%n%an%n%cn")
    if ($LASTEXITCODE -ne 0) { throw "Could not list the commits to push (is origin/$branch there? git fetch)." }
    $private = @($people | Sort-Object -Unique | Where-Object { $_ -and $_ -ne $email -and $_ -ne $login })
    if ($private) { throw "$($private.Count) name(s) or address(es) other than $login and its noreply address are in the commits to push. Fix their author first (git commit --amend --reset-author for the last)." }
    RunGit push -u origin $branch
    RunGit tag $tag
    RunGit push origin $tag
    Write-Host "Pushed $branch and $tag. GitHub Actions builds and publishes the release." -ForegroundColor Green
}
finally {
    Pop-Location
}
