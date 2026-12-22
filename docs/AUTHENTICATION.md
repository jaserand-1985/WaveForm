# Authentication in WaveForm

WaveForm runs under your Windows account. You can open the app, edit settings and make videos
without signing in to WaveForm, GitHub or a cloud AI service. There is no WaveForm password,
OAuth flow, session cookie or access token to store, refresh or revoke.

The app **authenticates updates** by checking a signature. GitHub **authorizes publication**
through the release workflow. Those are separate steps with different credentials.

| Operation | Component | What it trusts |
| --- | --- | --- |
| Open a song or save settings | [UI](../ui/src/engine.rs) and [engine](../engine/src/api.rs) | Local processes and the Windows user's file permissions |
| Check for and install updates | [Updater](../ui/src/update/mod.rs) and [Windows crypto](../ui/src/update/crypto.rs) | A built-in public key, the signed manifest and the installer bytes |
| Download optional lyric timing files | [Speech downloader](../engine/src/speech.rs) | Public HTTPS downloads and SHA-256 values pinned in the code |
| Sign and publish a release | [Build script](../build.ps1) and [release workflow](../.github/workflows/release.yml) | A private signing key and a separate GitHub Actions token |

## A local request from start to finish

For example, to find out whether the speech model is available, the UI calls
`Engine::speech(false)`. The [engine contract](UI_PLAN.md#3-the-engine-contract-stvizapipy-tested-by-testsapi_testpy)
describes the local interface. The running code follows these steps.

1. [`Location::command` and `Location::run`](../ui/src/engine.rs) start
   `WaveForm.exe --engine speech` in the application folder. The UI writes
   `{"fetch":false}` to the child's standard input and closes the pipe.
2. [`cli::run`](../engine/src/cli.rs) parses a JSON object, and
   [`dispatch`](../engine/src/api.rs) selects the command. The `speech` handler checks local files and returns `ready` and `to_fetch`
   (bytes still needed). Only a request with `fetch` enabled starts the download.
3. The UI reads newline-delimited JSON from standard output. A download can produce
   progress events before the final reply. Invalid requests produce an error event
   and exit code 2. The UI also captures the end of standard error for diagnostics.

Try the read-only request in PowerShell from a checkout, after `.\build.ps1 -ExeOnly`.

```powershell
'{"fetch":false}' | .\WaveForm.exe --engine speech | Out-String
```

There is no HTTP listener or login handshake on this path. A process with access to the
engine can invoke it directly. The [installer](../installer/WaveForm.iss) installs per user.
The `settings` handler calls `clean` to check allowed keys, types and ranges before writing
local overrides to `user.json`. These checks validate input. They do not identify the caller.
Keep credentials out of settings and requests. [Diagnostic reports](../ui/src/report.rs)
can include settings, `engine.log` and crash dumps. The app creates the archive locally.

## How the updater decides what to run

1. [The UI](../ui/src/main.rs) schedules an automatic check about three seconds after
   finding a bundled installation, then every six hours. Setting `WAVEFORM_DEV` suppresses
   that schedule. [WinHTTP](../ui/src/update/http.rs) sends HTTPS GET requests with a
   product/version user agent and an optional `Accept` header. The app adds no GitHub
   authorization token.
2. [`check_release`](../ui/src/update/mod.rs) queries GitHub's
   `/repos/rockenrooster/WaveForm/git/matching-refs/tags/v`, sorts version tags newest
   first and checks up to three via `/releases/tags/{tag}` under the same repository.
   It skips unpublished tags, drafts, prereleases and mismatched tags.
3. The release must include `WaveForm-Setup.exe`, its `.manifest.json` and its
   `.manifest.sig`. [`trusted_manifest`](../ui/src/update/mod.rs) verifies the signature
   over the exact JSON bytes **before parsing them**. [Windows CNG](../ui/src/update/crypto.rs)
   verifies RSA PKCS#1 v1.5 with SHA-256 using the public key compiled into the app.
4. `validate_manifest` checks the schema, tag, version, asset name, positive matching size,
   SHA-256 format, timestamp format and exact project release URL against the release data
   and expected values. Missing or invalid signed metadata prevents installation. Only a
   newer trusted release is offered as an update. A trusted current version can be reinstalled.
   The changelog is display text and has no role in authorizing installation.
5. `download_verified` streams the installer to a temporary file under
   `%LOCALAPPDATA%\WaveForm\Updates`. It checks the byte count and SHA-256 against the signed
   manifest before renaming the file. `install_downloaded_update` checks both again before
   launch. The separate `.sha256` release asset is unnecessary for this flow.

**Forks** inherit the upstream repository name, expected download URL and public key in
[the updater](../ui/src/update/mod.rs) and [build script](../build.ps1). Pushing this
source to a fork leaves existing clients pointed at `rockenrooster/WaveForm`.

## Optional lyric timing

[`speech::fetch`](../engine/src/speech.rs) downloads whisper.cpp and its part for graphics cards
from pinned GitHub releases, and the model from a pinned Hugging Face revision. These requests
need no API key. `download` hashes each new file as it arrives, removes a mismatched partial file
and renames a verified one. The files normally live in `%LOCALAPPDATA%\WaveForm\speech`.
A model already there is recognized by its size, so a readiness check does not rehash it.
FFmpeg decodes the song locally, and whisper.cpp runs on the graphics card or the processor of
the PC. This flow does not upload audio or lyrics.

## Who holds the release credentials

| Credential | Where it is used | Purpose |
| --- | --- | --- |
| `WAVEFORM_UPDATE_SIGNING_PRIVATE_KEY_PEM` | The signing step in the GitHub `release` environment, or the local build process | Signs the manifest. [`Write-SignedUpdateManifest`](../build.ps1) falls back to the ignored `keys/update-signing-private.pem` when the environment variable is empty. |
| `github.token` exposed as `GH_TOKEN` | The publish step runs the GitHub CLI with `contents: write` | Creates a release or updates its assets. The CLI token cannot produce the manifest signature. |
| `PUBLIC_KEY_PEM` | Compiled into the updater and read by the build script | Verifies the signature. It is public and can be committed. |

[CI](../.github/workflows/ci.yml) and the [release build job](../.github/workflows/release.yml)
use read-only repository contents permissions. The release workflow disables credential
persistence on both checkouts. Its separate publish job downloads the installer, runs
`build.ps1 -SignOnly` and verifies the result with the app's public key before publishing.
Missing or mismatched signing keys stop that step. Neither private credential is required
by an installed copy.

The [project handoff](../HANDOFF.md) describes the upstream `release` environment as
restricted to `v*` tags. GitHub enforces that setting outside the source tree. A fork
needs its own configuration to publish independently. [`.gitignore`](../.gitignore)
excludes local key files and personal settings. Keep secret values out of commits,
logs and reports.

## Verification

The [updater tests](../ui/src/update/mod.rs) cover signed releases, untrusted metadata,
incorrect download URLs and file mismatches. On Windows with the Rust toolchain, MSVC
and the Windows SDK installed, run the following from the repository root.

```powershell
Push-Location ui
cargo test --locked update::
Pop-Location
```
