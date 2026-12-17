"""Lyrics timed to the singing, automatically.

A song's words come from its own tags (LYRICS in a FLAC, the lyrics atom of an MP4, USLT in an MP3) or from
lyrics/<title>.txt. A speech model (Whisper, run by faster-whisper on the CPU) listens to the song and gives the
words it hears with their times; those are matched to the written words in order (a global alignment that allows for
words it misheard or missed and for words it heard that are not written), so every written word gets the time it is
sung. Words it missed take their time from their neighbours. The result is lyrics/<title>.lrc with word times,
which lyrics.py shows; a song whose tag already holds timed lyrics (LRC) needs no listening.

The model and the Python packages that run it are downloaded once, on request (fetch), to
%LOCALAPPDATA%\\WaveForm\\speech: pinned files, each checked against its SHA-256 before it is used. They are not in
the installer: 1.7 GB that only songs with lyrics need, and every update would carry the packages again.

    python -m stviz.timing                 self-check of the matching (no model needed)
    python -m stviz.timing SONG [TEXT]     time a song's lyrics and print the LRC
"""
from __future__ import annotations

import difflib
import hashlib
import json
import os
import re
import subprocess
import sys
import urllib.request
import zipfile
from pathlib import Path

# The model: Whisper large-v3 turbo, converted for CTranslate2. Pinned to one commit; each file's SHA-256 is checked.
MODEL = {
    "name": "large-v3-turbo",
    "repo": "mobiuslabsgmbh/faster-whisper-large-v3-turbo",
    "revision": "0a363e9161cbc7ed1431c9597a8ceaf0c4f78fcf",
    "files": {          # file name -> (size in bytes, sha256)
        "config.json": (2263, "b0253ea6c0d3bea6b1e19e91a02acfd3b53f4467362efcb5a3e6b16c9b3a9b7e"),
        "preprocessor_config.json": (340, "7ccc62c6f2765af1f3b46c00c9b5894426835a05021c8b9c01eecb6dfb542711"),
        "tokenizer.json": (2710337, "297b13372ac43916285644fb9687add3cc62ee2a1adb60da3dc25cc94c1871fd"),
        "vocabulary.json": (1068114, "c69260f2ab26d659b7c398f9a2b2b48ed0df16c3b47d7326782fd9cba71690c1"),
        "model.bin": (1617884929, "e76620f83d5f5b69efd3d87e3dc180c1bd21df9fbebacfd4335e5e1efcc018da"),
    },
}
# The packages that run it (faster-whisper and what it loads; numpy comes with the engine), for this Python.
PACKAGES = [        # (wheel, url, size in bytes, sha256)
    ("faster_whisper-1.2.1-py3-none-any.whl", "https://files.pythonhosted.org/packages/05/99/49ee85903dee060d9f08297b4a342e5e0bcfca2f027a07b4ee0a38ab13f9/faster_whisper-1.2.1-py3-none-any.whl",
     1118909, "79a66ad50688c0b794dd501dc340a736992a6342f7f95e5811be60b5224a26a7"),
    ("ctranslate2-4.9.2-cp314-cp314-win_amd64.whl", "https://files.pythonhosted.org/packages/f7/92/0c91d86357376c556e7be18bc06cee59d5587cabd47690f03c127b16c198/ctranslate2-4.9.2-cp314-cp314-win_amd64.whl",
     23391005, "93248dea53395f3d4abd3dcf4164fd94529c8dcaf176f2bd594a1a3956377db0"),
    ("tokenizers-0.23.3-cp310-abi3-win_amd64.whl", "https://files.pythonhosted.org/packages/d1/6c/24f074c9a0efb98e61b20aafe6b2641922d5db24e447d5d6daffd9e17555/tokenizers-0.23.3-cp310-abi3-win_amd64.whl",
     2872101, "1f0823bb00c5fdc98e487354d54dd55a03848d61a1a0bf29a68c77f24f3b26c3"),
    ("av-19.0.2-cp312-abi3-win_amd64.whl", "https://files.pythonhosted.org/packages/32/5a/743a83666ded197df8b9957e2800bef9a39d52b23be2ca211bbd14b5fb22/av-19.0.2-cp312-abi3-win_amd64.whl",
     28150949, "3ce5a1d7b916d13c16ac58f1756f0fee4af2d53f02bc1403e18550b50d375a22"),
    ("huggingface_hub-2.6.0-py3-none-any.whl", "https://files.pythonhosted.org/packages/c1/ef/3987f7d9ac4af5b5c2b357af7b3a8c3fb5e54a06f41969faf2270737c992/huggingface_hub-2.6.0-py3-none-any.whl",
     867114, "d3b9bd106a477dc45cff89c2dff8877ea5bb6938c0b8427dba02a8a7f6fcbe79"),
    ("tqdm-4.70.1-py3-none-any.whl", "https://files.pythonhosted.org/packages/a7/03/921a3d3c75785aca9ebfbfcabfbc3a1be12e2ab5265deb026d55a5a3f83e/tqdm-4.70.1-py3-none-any.whl",
     80199, "c293e525e6fef9c20e8728fd4612df02a0aa31bb5fe91ecd93e123b1b7bffa73"),
    ("colorama-0.4.6-py2.py3-none-any.whl", "https://files.pythonhosted.org/packages/d1/d6/3965ed04c63042e047cb6a3e6ed1a63a35087b6a609aa3a15ed8ac56c221/colorama-0.4.6-py2.py3-none-any.whl",
     25335, "4f1d9991f5acc0ca119f9d443620b77f9d6b33703e51011c16baf57afb285fc6"),
]
# A section label, not a sung line: any line in [ ] that starts with one of these words ("[Verse 1: name]"), or the word
# with no more than a number, a repeat or another such word after it, bare, in ( ) or quotes, and a colon ("Chorus x2",
# "(Verse 2)", "Instrumental break", "Intro:"), or one ending in a colon ("Verse 1 (live):"). Until 0.1.0.67 a line that
# only started with one was taken for a label: "Break the silence" never reached the timing.
_KIND = (r"(?:intro|verse|pre-?chorus|chorus|hook|bridge|drop|break|breakdown|build|outro|instrumental|interlude|"
         r"refrain|post-?chorus|solo|end)")
_SECTION = re.compile(
    rf"^\s*(?:\[\s*{_KIND}\b[^\]]*\]"
    rf"|[(\"']?\s*{_KIND}(?:\s*[-–—.#:]?\s*(?:\d+(?:st|nd|rd|th)?\s*x?|x\s*\d+|[ivx]+|one|two|three|four|repeat|reprise"
    rf"|again|part|final|{_KIND})\b)*\s*[)\"']?"
    rf"|{_KIND}\b[^:]*:)\s*:?\s*$", re.I)


# ------------------------------------------------------------------------------------------------ the written words
def tag_text(path: Path) -> str | None:
    """The lyrics in a song file's tags (any container ffprobe reads), or None."""
    r = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format_tags:stream_tags", "-of", "json", str(path)],
                       capture_output=True)
    try:
        d = json.loads(r.stdout.decode("utf-8", "replace"))
    except ValueError:
        return None
    tags = dict(d.get("format", {}).get("tags", {}))
    for s in d.get("streams", []):
        tags.update(s.get("tags", {}))
    for k, v in tags.items():
        key = k.lower().replace(" ", "").replace("_", "")
        if (key in ("lyrics", "unsyncedlyrics", "uslt", "©lyr") or key.startswith("lyrics-")) and v.strip():
            return v.replace("\r\n", "\n").replace("\r", "\n")
    return None


def written_lines(text: str, skip_parens: bool = False) -> list[str]:
    """The sung lines of a lyrics text: section labels ("[Chorus]", "Intro:") and empty lines left out, and with
    skip_parens words in ( ) too: backing vocals and echoes sung over or under the line, which the model can place
    badly. That is a song's own choice, off unless asked for (the owner: "make the () rule opt in"; user.json
    "lyrics_no_parens"). ( ) may run over a line's end."""
    if skip_parens:
        text = re.sub(r"\([^()]*\)", " ", text)              # ( ... ), also across lines; then a stray ( or ) goes
        text = text.replace("(", " ").replace(")", " ")
    out = []
    for raw in text.splitlines():
        line = " ".join(raw.strip().split())
        line = re.sub(r"\s+([,.!?;:])", r"\1", line)           # "be (oh) ," -> "be,"
        if line and re.search(r"\w", line) and not _SECTION.match(line) and not (
                line[0] == "[" and line[-1] == "]" and len(line.split()) <= 3 and not re.search(r"\d:\d", line)):
            out.append(line)
    return out


def _norm(w: str) -> str:
    return re.sub(r"[\W_]", "", w.lower().replace("’", "'").replace("'", ""))


# ------------------------------------------------------------------------------------------------ matching
def match(written: list[str], heard: list[tuple[str, float, float]]) -> tuple[list[tuple[float, float] | None], int]:
    """Each written word's (start, end) from the heard words (word, start, end), in order; None where nothing heard
    matches it. A global alignment: a pair scores by how alike the two words are, a written word not heard and a
    heard word not written cost a little, and heard words before the first and after the last written one are free
    (an intro the model mistook for words, a repeat at the end). Returns the times and how many were matched."""
    a = [_norm(w) for w in written]
    b = [_norm(w) for w, _, _ in heard]
    n, m = len(a), len(b)
    MISS, EXTRA = -1.0, -0.45
    sim = [[0.0] * m for _ in range(n)]
    for i in range(n):
        for j in range(m):
            if a[i] == b[j]:
                sim[i][j] = 2.0 if a[i] else 0.0
            elif a[i] and b[j] and a[i][0] == b[j][0] or len(a[i]) > 3 and len(b[j]) > 3:
                r = difflib.SequenceMatcher(None, a[i], b[j]).ratio()
                sim[i][j] = 2.0 * r if r >= 0.6 else 0.0        # sea/see, for/far: sung vowels
    NEG = float("-inf")
    score = [[NEG] * (m + 1) for _ in range(n + 1)]
    move = [[0] * (m + 1) for _ in range(n + 1)]          # 1 pair, 2 written word missed, 3 heard word extra
    for j in range(m + 1):
        score[0][j] = 0.0
        move[0][j] = 3
    for i in range(1, n + 1):
        score[i][0] = score[i - 1][0] + MISS
        move[i][0] = 2
        for j in range(1, m + 1):
            best, how = score[i - 1][j] + MISS, 2
            extra = score[i][j - 1] + (0.0 if i == n else EXTRA)
            if extra > best:
                best, how = extra, 3
            if sim[i - 1][j - 1] > 0 and score[i - 1][j - 1] + sim[i - 1][j - 1] > best:
                best, how = score[i - 1][j - 1] + sim[i - 1][j - 1], 1
            score[i][j], move[i][j] = best, how
    out: list[tuple[float, float] | None] = [None] * n
    i, j, hits = n, m, 0
    while i > 0:
        how = move[i][j]
        if how == 1:
            out[i - 1] = (heard[j - 1][1], heard[j - 1][2])
            hits += 1
            i, j = i - 1, j - 1
        elif how == 2:
            i -= 1
        else:
            j -= 1
    return out, hits


def fill(words: list[str], times: list[tuple[float, float] | None], duration: float) -> list[tuple[float, float]]:
    """Times for the words nothing was heard for: the gap between the heard words either side, shared by length
    (a long word takes longer to sing); before the first or after the last heard word, a sung pace of about 0.4 s a
    word. Starts never go backwards."""
    n = len(words)
    w = [len(_norm(x)) + 1.5 for x in words]
    out = list(times)
    k = 0
    while k < n:
        if out[k] is not None:
            k += 1
            continue
        e = k
        while e < n and out[e] is None:
            e += 1
        left = out[k - 1][1] if k > 0 else None
        right = out[e][0] if e < n else None
        span = sum(w[k:e]) * 0.4 / 4.0                         # about 0.4 s for an average word
        if left is None and right is None:
            left, right = 0.0, min(duration, span)
        elif left is None:
            left = max(0.0, right - span)
        elif right is None:
            right = min(duration, left + span)
        if right < left:
            right = left
        t = left
        for q in range(k, e):
            d = (right - left) * w[q] / sum(w[k:e])
            out[q] = (t, t + d)
            t += d
        k = e
    for q in range(1, n):                                      # monotonic starts
        if out[q][0] < out[q - 1][0]:
            out[q] = (out[q - 1][0], max(out[q - 1][0], out[q][1]))
    return out


def _check_header(checks: dict[int, str]) -> str:
    return "[check:" + ",".join(f"{k} {why}" for k, why in sorted(checks.items())) + "]"


def _stamp(t: float) -> str:
    t = max(0.0, t)
    return f"{int(t // 60):02d}:{t % 60:05.2f}"


def to_lrc(lines: list[str], times: list[tuple[float, float]], title: str = "", note: str = "",
           checks: dict[int, str] | None = None) -> str:
    """Enhanced LRC: each line's start, each word's start, and the line's end after its last word. checks: the lines
    whose time is doubted (line number from 1 -> reason, lyrics.CHECKS), as a [check:] header the app's editor shows."""
    out = [f"[ti:{title}]"] if title else []
    if note:
        out.append(f"[re:{note}]")
    if checks:
        out.append(_check_header(checks))
    k = 0
    for line in lines:
        ws = line.split()
        ts = times[k:k + len(ws)]
        k += len(ws)
        body = " ".join(f"<{_stamp(s)}>{w}" for w, (s, _) in zip(ws, ts))
        out.append(f"[{_stamp(ts[0][0])}]{body} <{_stamp(ts[-1][1])}>")
    return "\n".join(out) + "\n"


# ------------------------------------------------------------------------------------------------ the model
def _root() -> Path:
    return Path(os.environ.get("LOCALAPPDATA") or str(Path.home())) / "WaveForm" / "speech"


def model_dir() -> Path:
    return _root() / MODEL["name"]


def packages_dir() -> Path:
    return _root() / f"packages-cp{sys.version_info.major}{sys.version_info.minor}"


def _have_packages() -> bool:
    """faster-whisper can be imported: from this Python's own packages (a developer's), or from the downloaded ones,
    which this puts on the path."""
    import importlib.util
    d = packages_dir()
    if (d / "complete").is_file() and str(d) not in sys.path:
        _cpp_runtime(d)
        sys.path.insert(0, str(d))
    return importlib.util.find_spec("faster_whisper") is not None


def _cpp_runtime(d: Path) -> None:
    """CTranslate2 needs Microsoft's C++ runtime (msvcp140.dll). Most PCs have it (programs install it), but not
    every one, and the engine's Python does not bring it: then the copy numpy brings (numpy.libs) goes beside
    CTranslate2, where Windows looks first when it loads it."""
    import ctypes.util
    import shutil
    here = d / "ctranslate2" / "msvcp140.dll"
    if here.is_file() or not (d / "ctranslate2").is_dir() or ctypes.util.find_library("msvcp140"):
        return
    import numpy
    src = next((Path(numpy.__file__).parent.parent / "numpy.libs").glob("msvcp140-*.dll"), None)
    if src is not None:
        shutil.copy2(src, here)


def _model_ok() -> bool:
    d = model_dir()
    return all((d / f).is_file() and (d / f).stat().st_size == size for f, (size, _) in MODEL["files"].items())


def ready() -> bool:
    """The model and its packages are here: lyrics can be timed."""
    return _model_ok() and _have_packages()


def to_fetch() -> int:
    """Bytes fetch() still has to download (0: ready)."""
    d = model_dir()
    n = sum(size for f, (size, _) in MODEL["files"].items() if not ((d / f).is_file() and (d / f).stat().st_size == size))
    return n + (0 if _have_packages() else sum(p[2] for p in PACKAGES))


def _download(url: str, dst: Path, sha: str, done: list, total: int, say) -> None:
    """url to dst, checked against its SHA-256 before it takes dst's name; done[0] counts the bytes for say."""
    part = dst.with_name(dst.name + ".part")
    h = hashlib.sha256()
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "WaveForm"}), timeout=60) as r, \
            open(part, "wb") as f:
        while chunk := r.read(1 << 20):
            f.write(chunk)
            h.update(chunk)
            done[0] += len(chunk)
            say(done[0], total)
    if h.hexdigest() != sha:
        part.unlink(missing_ok=True)
        raise RuntimeError(f"{dst.name} did not download correctly (its checksum is wrong); try again")
    part.replace(dst)


def fetch(say=lambda done, total: None) -> None:
    """Downloads what is missing: the packages (unpacked into packages_dir) and the model's files, each checked
    against its SHA-256; say(bytes done, bytes in all) as it goes. A file that does not check out is deleted and
    the download fails: nothing unchecked is ever used. What was finished stays: a second try goes on from there."""
    total, done = to_fetch(), [0]
    if not _have_packages():
        d = packages_dir()
        d.mkdir(parents=True, exist_ok=True)
        wheels = _root() / "wheels"
        wheels.mkdir(parents=True, exist_ok=True)
        for name, url, size, sha in PACKAGES:
            whl = wheels / name
            if not (whl.is_file() and whl.stat().st_size == size):
                _download(url, whl, sha, done, total, say)
            else:
                done[0] += size
            with zipfile.ZipFile(whl) as z:
                z.extractall(d)
        (d / "complete").write_text("\n".join(p[0] for p in PACKAGES), encoding="utf-8")
        for whl in wheels.iterdir():
            whl.unlink(missing_ok=True)
        if not _have_packages():
            raise RuntimeError("the speech packages were downloaded but cannot be loaded")
    m = model_dir()
    m.mkdir(parents=True, exist_ok=True)
    for name, (size, sha) in MODEL["files"].items():
        dst = m / name
        if dst.is_file() and dst.stat().st_size == size:
            continue
        _download(f"https://huggingface.co/{MODEL['repo']}/resolve/{MODEL['revision']}/{name}", dst, sha, done, total, say)


def _decode16k(path: Path):
    import numpy as np
    try:
        pcm = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-vn", "-ac", "1", "-ar", "16000", "-f", "f32le",
                              "-"], capture_output=True, check=True, timeout=300).stdout
    except subprocess.TimeoutExpired:
        raise OSError("the song could not be read in five minutes: is the drive it is on still there?") from None
    return np.frombuffer(pcm, np.float32).copy()


def _key(line) -> str:
    return " ".join(w for w in (_norm(w) for w in str(line).split()) if w)


def times_lines(old: list[dict], new: list[str]) -> bool:
    """The timing (old, as lyrics.editor_lines gives it) has the lines new has, whatever their punctuation and case."""
    return [_key(l.get("text")) for l in old] == [_key(t) for t in new]


def carry_times(old: list[dict], new: list[str]) -> list[dict]:
    """A timing by hand carried over to corrected words (the app's Lyrics editor): old, its lines as
    lyrics.editor_lines gives them; new, the new lines' texts. A new line that is an old line keeps its time, its word
    times, its end, its doubt and whether it is left out; one changed a little (a word corrected) keeps its start and
    end (and stays out), not its word times;
    any other new line has no time yet, to be set by hand. Lines keep their order, so times never go back."""
    a, b = [_key(l.get("text")) for l in old], [_key(t) for t in new]
    out = [{"t0": None, "text": t, "words": [], "end": None, "check": None, "out": False} for t in new]
    for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes():
        if tag == "equal":
            for k in range(i2 - i1):
                o = old[i1 + k]
                out[j1 + k].update(t0=o.get("t0"), words=list(o.get("words") or []), end=o.get("end"), check=o.get("check"),
                                   out=bool(o.get("out")))
        elif tag == "replace":
            for k in range(min(i2 - i1, j2 - j1)):
                o = old[i1 + k]
                if o.get("t0") is not None and difflib.SequenceMatcher(None, a[i1 + k], b[j1 + k]).ratio() >= 0.6:
                    out[j1 + k].update(t0=o.get("t0"), end=o.get("end"), out=bool(o.get("out")))
    return out


def _english(text: str) -> bool:
    common = {"the", "and", "i", "you", "to", "a", "me", "my", "in", "is", "it", "of", "on", "be", "we", "your", "im",
              "so", "no", "all", "this", "that", "what", "are", "for", "with", "can", "dont", "now", "its"}
    ws = [_norm(w) for w in text.split()]
    return bool(ws) and sum(w in common for w in ws) >= 0.08 * len(ws)


class _Ear:
    """The model and one song's sound, kept for both passes: hearing the words, then placing written lines."""

    def __init__(self, path: Path, text: str):
        if not ready():                                       # also puts the downloaded packages on the path
            raise RuntimeError("the speech model is not downloaded")
        from faster_whisper import WhisperModel
        from faster_whisper.tokenizer import Tokenizer
        self.audio = _decode16k(path)
        threads = max(4, (os.cpu_count() or 8) // 2)        # about the physical cores (CTranslate2's own default is 4)
        self.model = WhisperModel(str(model_dir()), device="cpu", compute_type="int8", cpu_threads=threads)
        self.lang = "en" if _english(text) else self.model.detect_language(self.audio, language_detection_segments=4)[0]
        self.tok = Tokenizer(self.model.hf_tokenizer, self.model.model.is_multilingual, task="transcribe",
                             language=self.lang)
        self.feats = None

    def hear(self, say) -> list[tuple[str, float, float]]:
        """The words it hears, (word, start, end), in order. Not told the lyrics: told, it can write them into an
        instrumental stretch, and a wrong word does no harm here (place() fixes the line)."""
        segments, info = self.model.transcribe(self.audio, language=self.lang, beam_size=5, word_timestamps=True,
                                               vad_filter=False, condition_on_previous_text=False)
        out = []
        for s in segments:
            say(min(1.0, s.end / max(info.duration, 1e-3)))
            out += [(w.word.strip(), float(w.start), float(w.end)) for w in s.words or [] if w.word.strip()]
        return out

    def place(self, text: str, t0: float, t1: float) -> list[tuple[float, float]] | None:
        """The words of a written line aligned to the sound between t0 and t1 (at most 30 s): each word's (start,
        end), or None when it cannot say."""
        from faster_whisper.audio import pad_or_trim
        if self.feats is None:
            self.feats = self.model.feature_extractor(self.audio)
        fps = self.model.frames_per_second
        a, b = max(0, int(t0 * fps)), min(int(t1 * fps), self.feats.shape[-1], int(t0 * fps) + 3000)
        if b - a < 20:
            return None
        enc = self.model.encode(pad_or_trim(self.feats[:, a:b]))
        got = self.model.find_alignment(self.tok, [self.tok.encode(" " + text)], enc, b - a)[0]
        if len(got) != len(text.split()):
            return None
        return [(a / fps + float(w["start"]), a / fps + float(w["end"])) for w in got]


def _window(times, k: int, n: int, duration: float) -> tuple[float, float]:
    """Where line words k..k+n can be: between the last timed word before them and the first one after, at most
    30 s, around its own heard words when it has some."""
    left = next((times[q][1] for q in range(k - 1, -1, -1) if times[q]), None)
    right = next((times[q][0] for q in range(k + n, len(times)) if times[q]), None)
    lo, hi = (left if left is not None else 0.0), (right if right is not None else duration)
    if hi - lo > 30.0:
        own = [t for t in times[k:k + n] if t]
        if own:
            lo = max(lo, own[0][0] - 8.0)
            hi = min(hi, lo + 30.0)
        elif left is not None:
            hi = lo + 30.0
        else:
            lo = hi - 30.0
    return lo, hi


def time_lyrics(path: Path, text: str, duration: float = 0.0, title: str = "",
                say=lambda frac: None, skip_parens: bool = False) -> tuple[str, float]:
    """The LRC for a song and its written lyrics, and the share of written words the model heard (0..1). The lines it
    is not sure of are marked in the LRC (doubts())."""
    lines = written_lines(text, skip_parens)
    words = [w for l in lines for w in l.split()]
    if not words:
        return "", 0.0
    ear = _Ear(path, text)
    duration = duration or len(ear.audio) / 16000.0
    times, hits = match(words, ear.hear(lambda f: say(0.92 * f)))
    heard = list(times)                      # what was heard, before any placing: the doubts are read from it
    placed = [False] * len(lines)
    k = 0
    for i, line in enumerate(lines):         # a line with words it did not hear, or heard far apart: placed again
        n = len(line.split())
        own = [t for t in times[k:k + n] if t]
        if len(own) < n or own[-1][1] - own[0][0] > 2.0 * n + 4.0:
            if len(own) == n:
                times[k:k + n] = [None] * n
            lo, hi = _window(times, k, n, duration)
            # the timed words either side go with it: they take up the sound before and after the line, so its
            # first word starts where it is sung, not where the stretch of sound starts
            before = [q for q in (k - 2, k - 1) if q >= 0 and times[q] and all(times[r] for r in range(q, k))]
            after = [q for q in (k + n, k + n + 1) if q < len(words) and all(times[r] for r in range(k + n, q + 1))]
            if before:
                lo = min(lo, times[before[0]][0])
            if after and times[after[-1]][1] - lo <= 30.0:
                hi = max(hi, times[after[-1]][1])
            else:
                after, hi = [], min(hi, lo + 30.0)
            text = " ".join([words[q] for q in before] + [line] + [words[q] for q in after])
            got = ear.place(text, lo, hi) if hi - lo >= 0.25 * n else None
            if got:
                times[k:k + n] = got[len(before):len(before) + n]
                placed[i] = True
        k += n
    say(1.0)
    full = fill(words, times, duration)
    return (to_lrc(lines, full, title, f"{AUTO} ({RULES})", doubts(lines, heard, placed, full)),
            hits / len(words))


# The lines whose time may be wrong, for the app's timing editor to point at (the art director's starting rule,
# docs/LYRIC_TIMING_PLAN.md 10.4). Not tuned against lines known right or wrong: no song has exact timed lyrics yet.
DOUBT_HEARD = 0.5            # unheard: fewer than this share of a line's words heard
DOUBT_FAST, DOUBT_SLOW = 0.15, (2.0, 4.0)   # odd: under 0.15 s a word (3 words or more), over 2 s a word + 4 s
DOUBT_CLOSE = 0.3            # odd: starts this soon after the line before


def doubts(lines: list[str], heard: list, placed: list[bool], full: list[tuple[float, float]]) -> dict[int, str]:
    """Line number (from 1) -> "unheard" or "odd" for the lines whose timing is in doubt. heard: each word's times as
    the model heard them (None: not heard); placed: the line was aligned to the sound again; full: the final times."""
    out: dict[int, str] = {}
    k, prev = 0, None
    for i, line in enumerate(lines):
        n = len(line.split())
        h = sum(1 for t in heard[k:k + n] if t)
        s, e = full[k][0], full[k + n - 1][1]
        if h < DOUBT_HEARD * n or not (heard[k] or placed[i]):
            out[i + 1] = "unheard"
        elif (n >= 3 and e - s < DOUBT_FAST * n) or e - s > DOUBT_SLOW[0] * n + DOUBT_SLOW[1] or (
                prev is not None and s - prev < DOUBT_CLOSE):
            out[i + 1] = "odd"
        prev = s
        k += n
    return out


# ------------------------------------------------------------------------------------------------ a song's lyrics
AUTO = "WaveForm, timed automatically"          # the [re:] line of an LRC this module wrote (else it is the owner's)
RULES = 3                                        # how lyrics are timed; an LRC timed under older rules is timed again
                                                 # (2: words in ( ) left out; 3: doubted lines marked)
HAND = "WaveForm, timed by hand"                 # the [re:] line of a timing set in the app's editor: never timed again


def is_auto(lrc_text: str) -> bool:
    """An LRC this module wrote (else the owner's own, never touched)."""
    return f"[re:{AUTO}" in lrc_text


def is_hand(lrc_text: str) -> bool:
    """A timing set by hand in the app's editor."""
    return f"[re:{HAND}" in lrc_text


def rules_of(lrc_text: str) -> int | None:
    """The rules an automatic timing was made under (None: not automatic)."""
    m = re.search(r"\[re:" + re.escape(AUTO) + r"(?: \((\d+)\))?\]", lrc_text)
    return int(m.group(1) or 1) if m else None


def hand_lrc(title: str, lines: list) -> str:
    """The LRC of a timing set by hand (the app's editor): every line in song order, each {"t0": seconds | None,
    "text", "words": [word starts], "end": seconds | None, "check": reason | None, "out": left out}. A line without a
    time is kept as [--:--.--] (not in the video); word times and the end only when every word has one. A line left out
    keeps its time and is listed in an [out:] header (lyrics.outs_of): the video skips it. Times never go back (two
    lines may start together: a timing by listening can place them so)."""
    from .lyrics import CHECKS
    if not isinstance(lines, list) or not lines:
        raise ValueError('"timing" needs "lines": a list of {"t0", "text", ...}')
    body, checks, outs, prev = [], {}, [], None
    for k, l in enumerate(lines, 1):
        if not isinstance(l, dict):
            raise ValueError(f"timing line {k} is not an object")
        text = " ".join(str(l.get("text") or "").split())
        if not text:
            raise ValueError(f"timing line {k} has no words")
        if l.get("check") in CHECKS:
            checks[k] = l["check"]
        if l.get("out") is True:
            outs.append(k)
        t0 = l.get("t0")
        if t0 is None:
            body.append(f"[--:--.--]{text}")
            continue
        t0 = max(0.0, float(t0))
        if prev is not None and round(t0, 2) < round(prev, 2):
            raise ValueError(f"timing line {k} ({text[:40]}) starts before the line before it")
        prev = t0
        ws, wt = text.split(), [float(w) for w in (l.get("words") or [])]
        if len(wt) == len(ws):
            end = l.get("end")
            body.append(f"[{_stamp(t0)}]" + " ".join(f"<{_stamp(t)}>{w}" for w, t in zip(ws, wt))
                        + (f" <{_stamp(float(end))}>" if end is not None else ""))
        else:
            body.append(f"[{_stamp(t0)}]{text}")
    head = [f"[ti:{title}]", f"[re:{HAND}]"] + ([_check_header(checks)] if checks else []) + \
        ([f"[out:{','.join(map(str, outs))}]"] if outs else [])
    return "\n".join(head + body) + "\n"


def stale(lrc_text: str) -> bool:
    """Timed automatically under rules older than RULES: timed again when its song is made."""
    m = re.search(r"\[re:" + re.escape(AUTO) + r"(?: \((\d+)\))?\]", lrc_text)
    return bool(m) and int(m.group(1) or 1) < RULES


def text_path(root: Path, title: str) -> Path:
    """Lyrics given in the app, not timed: lyrics/<title>.txt. They win over the song's own tags."""
    return Path(root) / "lyrics" / f"{title}.txt"


def written(root: Path, song: Path) -> tuple[str | None, str | None]:
    """A song's written lyrics and where they are from: (text, "app") from lyrics/<title>.txt, (text, "song") from
    its tags, (None, None)."""
    from .lyrics import read_text_any
    try:
        t = read_text_any(text_path(root, song.stem))
        if t.strip():
            return t, "app"
    except OSError:
        pass
    t = tag_text(song)
    return (t, "song") if t and t.strip() else (None, None)


def is_lrc(text: str) -> bool:
    """Timed lyrics (LRC): two lines or more that start with a time."""
    return sum(bool(re.match(r"\s*\[\d+:\d{1,2}(?:[.:]\d{1,3})?\]", l)) for l in text.splitlines()) >= 2


def style_for(cfg: dict, title: str) -> str:
    """A song's lyrics style: its own (the Lyrics sheet, user.json "lyrics_styles"), else Settings' for every song."""
    from .lyrics import STYLES
    own = (cfg.get("lyrics_styles") or {}).get(title)
    return own if own in STYLES else cfg["look"].get("lyrics_style", "highlight")


def skip_parens(cfg: dict, title: str) -> bool:
    """The song's words in ( ) are left out (its Lyrics editor)."""
    return title in (cfg.get("lyrics_no_parens") or [])


def wanted(cfg: dict, title: str) -> bool:
    """Lyrics show in this song's video, when it has them: on in Settings and not turned off for the song."""
    return bool(cfg["look"].get("lyrics", True)) and title not in (cfg.get("lyrics_off") or [])


def write_if_unchanged(path: Path, text: str, seen: str | None) -> bool:
    """Writes `text` to `path` unless the file changed since it was read as `seen` (None: it was not there). Timing by
    listening takes minutes, and the app's editor may save a timing by hand meanwhile: that is never written over.
    True when written."""
    from .config import write_atomic
    from .lyrics import read_text_any
    try:
        now = read_text_any(path) if Path(path).is_file() else None
    except OSError:
        return False                                          # cannot be read: not written over blind
    if now != seen:
        return False
    write_atomic(path, text)
    return True


def _times_written(lrc_text: str, root: Path, song: Path, cfg: dict) -> bool:
    """The LRC times the lines of the song's written words. An automatic timing that does not (made before 0.1.0.67,
    when a line such as "Break the silence" was taken for a section label) is timed again."""
    from .lyrics import editor_lines
    text, _ = written(root, song)
    return not text or is_lrc(text) or times_lines(editor_lines(lrc_text), written_lines(text, skip_parens(cfg, song.stem)))


def prepare(root: Path, song: Path, cfg: dict, duration: float, say=lambda frac: None) -> str:
    """Before a render: the song's lyrics timed, when they show and are not timed yet. The written ones are timed by
    listening (time_lyrics), or taken as they are when the song's tag already holds timed lyrics. What it did, in a
    few words ("" when nothing was needed); a failure is said, not raised: the video is made without lyrics."""
    from .lyrics import path_for, read_text_any
    out = path_for(root, song.stem)
    if not wanted(cfg, song.stem):
        return ""
    seen = None
    if out.is_file():
        try:
            seen = read_text_any(out)
        except OSError:
            return ""
        if not (ready() and (stale(seen) or (is_auto(seen) and not _times_written(seen, root, song, cfg)))):
            return ""                                         # timed already, or the owner's own: as it is
    text, src = written(root, song)
    if not text:
        return ""
    try:
        if is_lrc(text):
            lrc, note = text, "timed lyrics from the song's tags"
        elif not ready():
            return "lyrics not timed: the speech model is not downloaded (Settings, Lyrics)"
        else:
            lrc, share = time_lyrics(song, text, duration, song.stem, say, skip_parens(cfg, song.stem))
            note = f"lyrics timed by listening ({share:.0%} of the words heard)"
        if not write_if_unchanged(out, lrc, seen):
            return ("lyrics changed while they were being timed by listening (a timing by hand?): kept as they are. "
                    "If they are still being timed, make the video again afterwards")
        return note
    except Exception as e:                                    # out of memory, a damaged model: the video goes on
        return f"lyrics not timed: {e}"


# ------------------------------------------------------------------------------------------------ self-check
def _selfcheck() -> None:
    text = '"Intro"\n[Chorus]\nAbove the clouds, a sea of white (white)\n(Oh-oh, oh-oh)\n\nUp here (up here), I’m safe as I can be\nUnstoppable (Unstop-\npable)\n'
    assert written_lines(text)[0] == "Above the clouds, a sea of white (white)", written_lines(text)   # kept unless asked
    lines = written_lines(text, skip_parens=True)
    assert lines == ["Above the clouds, a sea of white", "Up here, I’m safe as I can be", "Unstoppable"], lines
    # Labels go; a sung line that only starts with a label's word stays (before 0.1.0.67 it went too)
    labels = "[Verse 1: Name]\nChorus x2\n(Verse 2)\nInstrumental break\nIntro - Instrumental\nPre-Chorus 2:\nVerse 1 (live):\n[Drop]\nBridge\n"
    sung = ["Break the silence", "Drop it low", "End of the road", "(Break it down)", "Hook, line and sinker", "Drop!"]
    assert written_lines(labels + "\n".join(sung)) == sung, written_lines(labels + "\n".join(sung))
    assert times_lines([{"text": "Hit my chest!"}], ["hit my chest"]) and not times_lines([{"text": "a"}], ["a", "b"])
    assert stale(f"[re:{AUTO}]\n") and not stale(f"[re:{AUTO} ({RULES})]\n") and not stale("[00:01.00]own\n")
    assert is_auto(f"[re:{AUTO} ({RULES})]") and not is_auto("[re:my editor]")
    words = [w for l in lines for w in l.split()]
    # heard: a made-up word in the intro, "sea" misheard as "see", "of white" missed, an extra "oh", "I’m" as "Im"
    heard = [("Thanks", 1.0, 1.4), ("above", 10.0, 10.4), ("the", 10.4, 10.5), ("clouds", 10.5, 11.0),
             ("a", 11.0, 11.1), ("see", 11.1, 11.5), ("oh", 13.0, 13.2), ("up", 15.0, 15.3), ("here", 15.3, 15.8),
             ("Im", 16.0, 16.2), ("safe", 16.2, 16.6), ("as", 16.6, 16.7), ("I", 16.7, 16.8), ("can", 16.8, 17.0),
             ("be", 17.0, 17.5), ("unstoppable", 20.0, 21.0), ("unstoppable", 22.0, 23.0)]
    times, hits = match(words, heard)
    assert hits == 14, hits
    assert times[0] == (10.0, 10.4) and times[4] == (11.1, 11.5) and times[5] is None, times[:6]
    assert times[9] == (16.0, 16.2) and times[-1] == (20.0, 21.0), times
    full = fill(words, times, 30.0)
    assert 11.5 <= full[5][0] < full[6][0] < full[6][1] <= 15.0, full[5:7]        # "of white" between "sea" and "Up"
    assert all(full[q][0] <= full[q + 1][0] for q in range(len(full) - 1))
    lrc = to_lrc(lines, full, "Song", "test")
    from .lyrics import parse_lrc
    parsed = parse_lrc(lrc, 30.0)
    assert [p.text for p in parsed] == lines and all(p.timed_words for p in parsed), parsed
    assert abs(parsed[0].t0 - 10.0) < 0.01 and abs(parsed[1].words[3] - 16.2) < 0.01, parsed
    assert parsed[0].t1 <= parsed[1].t0
    # doubts: line 1 heard well; line 2 ("Up here, I’m safe as I can be") heard in full; line 3 heard, then a line
    # nothing was heard of and that was not placed again
    marks = doubts(lines + ["never heard here"], times + [None, None, None], [False] * 4,
                   full + [(25.0, 25.3), (25.3, 25.6), (25.6, 26.0)])
    assert marks == {4: "unheard"}, marks
    assert doubts(["a b c d"], [(1.0, 1.1)] * 4, [False], [(1.0, 1.05), (1.05, 1.1), (1.1, 1.15), (1.15, 1.2)]) == {1: "odd"}
    lrc = to_lrc(lines, full, "Song", f"{AUTO} ({RULES})", {2: "odd"})
    from .lyrics import editor_lines
    assert [l["check"] for l in editor_lines(lrc)] == [None, "odd", None] and rules_of(lrc) == RULES and not stale(lrc)
    assert rules_of(f"[re:{AUTO} (2)]") == 2 and rules_of(f"[re:{AUTO}]") == 1 and rules_of("[re:x]") is None
    # a timing set by hand: kept lines without a time, its doubts, word times only when every word has one
    hand = hand_lrc("Song", [{"t0": 10.0, "text": "One two", "words": [10.0, 10.4], "end": 11.0},
                             {"t0": None, "text": "Not yet"},
                             {"t0": 12.5, "text": "Three four", "words": [12.5], "check": "moved"}])
    assert is_hand(hand) and not is_auto(hand) and not stale(hand), hand
    assert "[00:10.00]<00:10.00>One <00:10.40>two <00:11.00>" in hand and "[--:--.--]Not yet" in hand, hand
    assert "[00:12.50]Three four" in hand and "[check:3 moved]" in hand, hand
    ed = editor_lines(hand)
    assert [l["t0"] for l in ed] == [10.0, None, 12.5] and ed[2]["check"] == "moved" and ed[0]["end"] == 11.0, ed
    assert [p.text for p in parse_lrc(hand)] == ["One two", "Three four"]
    for bad in ([{"t0": 5.0, "text": "a"}, {"t0": 4.9, "text": "b"}], [{"t0": 1.0, "text": " "}], []):
        try:
            hand_lrc("Song", bad)
        except ValueError:
            continue
        raise AssertionError(f"accepted {bad}")
    print("timing OK")


if __name__ == "__main__":
    import sys
    if len(sys.argv) == 1:
        _selfcheck()
    else:
        song = Path(sys.argv[1])
        txt = Path(sys.argv[2]).read_text(encoding="utf-8") if len(sys.argv) > 2 else tag_text(song)
        lrc, share = time_lyrics(song, txt or "", 0.0, song.stem, lambda f: print(f"{f:4.0%}", end="\r", flush=True))
        print(lrc)
        print(f"heard {share:.0%} of the written words")
