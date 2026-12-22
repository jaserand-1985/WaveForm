"""Compare how the two engines time lyrics: matching heard words to written ones, timings by hand, the `lyrics` and
`speech` commands, and what each hears in the same recording.

Parts: words, commands, renders, windows, listening. --only NAME runs one. The last two need both engines' speech models: give
the folder that holds WaveForm\\speech with --models (an installed copy's is %LOCALAPPDATA%); without it they are left
out. Listening speaks its own test recording with the voices that come with Windows, has Rust listen on the graphics card
and on the processor (--no-card: this PC has no card of its own), and takes about four minutes.
"""
import argparse
import json
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
import time
import wave
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO))
from stviz import config, lyrics, timing  # noqa: E402

BIN = REPO / "engine/target/debug"
ENGINE = [os.environ.get("WAVEFORM_ENGINE") or BIN / "waveform-engine.exe", "--engine"]     # WAVEFORM_ENGINE: WaveForm.exe, which answers the same
TITLE = "Night Drive"
WORDS = ("above the clouds a sea of white up here I'm safe as I can be unstoppable don't let go hold me closer never fall apart tonight "
         "see for far fire higher and I’d you're (oh) oh-oh, rock'n'roll naïve Straße 夢の中で ДОМ 24/7 — … é! light, lights lightning").split()
models: Path | None = None
no_card = False
HIDDEN = {"GGML_VK_VISIBLE_DEVICES": "99"}                    # no such card: Rust listens on the processor
FULL = {"GGML_VK_FORCE_MAX_ALLOCATION_SIZE": "1000000", "GGML_VK_FORCE_MAX_BUFFER_SIZE": "1000000"}     # the library ends its process


def ask(todo: list[dict]) -> list:
    env = dict(os.environ, LOCALAPPDATA=str(models)) if models else None
    run = subprocess.run([BIN / "examples/timing.exe"], input="".join(json.dumps(t) + "\n" for t in todo), capture_output=True, text=True,
                         encoding="utf-8", env=env)
    assert run.returncode == 0, run.stderr[-3000:]
    out = [json.loads(line) for line in run.stdout.splitlines()]
    for t, got in zip(todo, out, strict=True):
        assert t["do"] == "hand" or not (isinstance(got, dict) and "error" in got), (t["do"], got)
    return out


def plain(x):
    """What JSON makes of it: tuples are lists."""
    return json.loads(json.dumps(x))


# ------------------------------------------------------------------------------------------------------------ words

def misheard(r: random.Random, words: list[str], start: float = 0.0) -> list[list]:
    """What a model might hear of these words: some missing, some wrong, some that are not written."""
    out, t = [], start + r.uniform(0, 20)
    for w in words:
        if r.random() < 0.15:
            t += r.choice([0.3, 0.6, 12.0])
            continue
        if r.random() < 0.12:
            w = r.choice([w[:-1], w[1:], w + "s", "y" + w, w[::-1], w.upper() + ".", r.choice(WORDS)])
        for w in ([w, r.choice(WORDS)] if r.random() < 0.08 else [w]):
            out.append([w, round(t, 2), round(t + r.uniform(0.05, 0.7), 2)])
            t = out[-1][2] + r.choice([0, 0, 0.1, 0.4, r.uniform(0, 40) if r.random() < 0.1 else 0])
    return out


class Pretend:
    """timing._Ear without a model: the same rule as the example's."""
    def __init__(self, heard):
        self.audio, self.heard, self.asked = np.zeros(90 * 16000), [tuple(h) for h in heard], []

    def hear(self, say):
        say(0.5)
        return self.heard

    def place(self, text, t0, t1):
        self.asked.append([text, t0, t1])
        n = len(text.split())
        step = (t1 - t0) / (n + 1)
        return [(t0 + step * k, t0 + step * (k + 0.8)) for k in range(n)] if len(text) % 4 else None


def words(_tmp: Path) -> str:
    """The matching and everything around it, on lyrics put together at random."""
    r = random.Random(4)
    todo, want = [], []

    def case(answer, **request):
        todo.append(request)
        want.append(plain(answer))

    def whole(lines, heard, length):
        """A whole timing, by an ear that hears `heard`."""
        ear, said = Pretend(heard), []
        keep, timing._Ear = timing._Ear, lambda *_: ear
        lrc, share = timing.time_lyrics(None, "\n".join(lines), length, "Song", said.append)
        timing._Ear = keep
        case([lrc, share, said, ear.asked], do="time", lines=timing.written_lines("\n".join(lines)), heard=heard, duration=length)
        return lrc
    for k in range(1500):
        said = [r.choice(WORDS) for _ in range(r.randint(1, 40))]
        heard = misheard(r, said) if k % 25 else []
        times, hits = timing.match(said, heard)
        case([times, hits], do="match", written=said, heard=heard)
        length = r.choice([5.0, 60.0, 240.0])
        full = timing.fill(said, times, length)
        case(full, do="fill", words=said, times=times, duration=length)
        lines, rest = [], list(said)
        while rest:
            n = r.randint(1, 9)
            lines.append(" ".join(rest[:n]))
            rest = rest[n:]
        placed = [r.random() < 0.4 for _ in lines]
        case(sorted(timing.doubts(lines, times, placed, full).items()), do="doubts", lines=lines, heard=times, placed=placed, full=full)
        lrc = whole(lines, heard, r.choice([0.0, 95.5]))
        case(timing._english(" ".join(said)), do="english", text=" ".join(said))
        # A timing by hand, sometimes with something wrong in it.
        t, hand = 0.0, []
        for line in lines:
            t += r.choice([0, 0.004, 0.005, 3.333, r.uniform(0, 30)]) - (0.02 if r.random() < 0.02 else 0)
            n = len(line.split())
            hand.append({"t0": r.choice([t, t, t, t, None]), "text": r.choice([line, line.replace(" ", "  "), line, " " if r.random() < 0.03 else line]),
                         "words": r.choice([[], [t + 0.31 * i for i in range(n)], [t]]), "end": r.choice([None, t + 65.4321]),
                         "check": r.choice([None, "odd", "moved", "what"]), "out": r.choice([True, False, None])})
        try:
            made = timing.hand_lrc("Song", hand)
        except ValueError as e:
            made = {"error": str(e)}
        case(made, do="hand", lines=hand)
        # The same words corrected: some lines changed, moved, taken out or new.
        new = [r.choice([x, x, x.upper() + "!", x.replace("e", "a"), " ".join(x.split()[1:]) or "new", " ".join(r.sample(WORDS, 4))])
               for x in lines if r.random() > 0.1] + ["the end"][:r.randint(0, 1)]
        old = made if isinstance(made, str) else lrc
        case([timing.carry_times(lyrics.editor_lines(old), new), timing.times_lines(lyrics.editor_lines(old), new)], do="carry", old=old, new=new)
    # Lines heard whole, for about as long as a line may take before it is placed again.
    for n in range(1, 7):
        for spare in (3.9, 4.0, 4.1, 4.3):
            line, end = WORDS[:n], 20 + 2 * n + spare
            heard = [[w, 20 + 0.5 * i, 20.4 + 0.5 * i] for i, w in enumerate(line)]
            whole([" ".join(line), "tonight"], [*heard[:-1], [line[-1], heard[-1][1], end], ["tonight", end + 1, end + 2]], 95.5)
    # Long lines, where Python's comparison leaves common letters out.
    for _ in range(60):
        a = " ".join(r.choice(WORDS[:20]) for _ in range(r.randint(40, 70)))
        b = " ".join(w for w in a.split() if r.random() > r.choice([0.05, 0.4]))
        old = f"[00:01.00]{a}\n[00:05.00]end\n"
        case([timing.carry_times(lyrics.editor_lines(old), [b, "end"]), False], do="carry", old=old, new=[b, "end"])
    case({"error": '"timing" needs "lines": a list of {"t0", "text", ...}'}, do="hand", lines=[])
    counts: dict[str, int] = {}
    for t, a, b in zip(todo, want, ask(todo), strict=True):
        assert a == b, f"{t}\nPython {a}\nRust   {b}"
        counts[t["do"]] = counts.get(t["do"], 0) + 1
    refused = sum(isinstance(a, dict) for a in want)
    return f"{len(todo)} answers the same ({', '.join(f'{n} {k}' for k, n in counts.items())}; {refused} timings refused)"


# --------------------------------------------------------------------------------------------------------- commands

def make_root(root: Path, songs: Path) -> Path:
    for d in ("stviz", "shaders", "assets"):
        shutil.copytree(REPO / d, root / d, ignore=shutil.ignore_patterns("__pycache__"))
    shutil.copy2(REPO / "palettes.json", root)
    text = (REPO / "config.toml").read_text(encoding="utf-8")
    (root / "config.toml").write_text(re.sub(r"^songs_dir\s*=.*$", lambda _: f"songs_dir = '{songs}'", text, count=1, flags=re.M), encoding="utf-8")
    return root


def call(engine: str, root: Path, cmd: str, req: dict, appdata: Path, **more: str) -> tuple[int, list[dict], str]:
    exe = [sys.executable, "-m", "stviz.api"] if engine == "py" else [*ENGINE, "--root", root]
    env = dict(os.environ, PYTHONPATH=str(root), LOCALAPPDATA=str(appdata), **more)
    r = subprocess.run([*exe, cmd], input=json.dumps(req).encode(), capture_output=True, cwd=root, env=env)
    return r.returncode, [json.loads(line) for line in r.stdout.decode().splitlines()], r.stderr.decode("utf-8", "replace")


def kept(root: Path) -> dict:
    """Every file the lyrics command may write, byte for byte."""
    files = [*(root / "lyrics").glob("*"), root / "user.json"]
    return {f.name: f.read_bytes().replace(b"\r\n", b"\n") for f in files if f.is_file()}


def commands(tmp: Path) -> str:
    """What the app's Lyrics sheet asks, one after the other: the answers and the files they leave."""
    songs = tmp / "songs"
    songs.mkdir()
    tone = 0.2 * np.sin(np.arange(16000 * 4) / 16000 * 2 * np.pi * 220)
    with wave.open(str(tmp / "tone.wav"), "wb") as w:
        w.setnchannels(1), w.setsampwidth(2), w.setframerate(16000)
        w.writeframes((tone * 32767).astype("<i2").tobytes())
    shutil.copy2(tmp / "tone.wav", songs / f"{TITLE}.wav")
    tagged = {"Tagged": "[Verse 1]\nFrom the tags (oh)\nBreak the silence\n", "Timed Tags": "[00:01.00]In the tags\n[00:02.50]Two lines\n"}
    for name, text in tagged.items():
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", tmp / "tone.wav", "-c:a", "aac", "-metadata", f"lyrics={text}", songs / f"{name}.m4a"], check=True)
    roots = {e: make_root(tmp / e, songs) for e in ("py", "rs")}
    nothing = tmp / "appdata"
    two = lambda a, b=14.5: {"lines": [{"t0": a, "text": "First line here"}, {"t0": b, "text": "Second line"}]}
    whole = {"lines": [{"t0": 10.0, "text": "First  line here", "words": [10.0, 10.4, 10.9], "end": 11.6, "check": None},
                       {"t0": None, "text": "Second line", "words": [], "end": None, "check": "moved", "out": True}]}
    first, second = "First line here\nSecond line", "First line here\nSecond lines\nA new line"
    ansi = "[00:10.00]Café line here\n[00:14.50]Second line\n".encode("cp1252")
    auto = f"[re:{timing.AUTO} (2)]\n[00:10.00]First line here\n[00:14.50]Second line\n"
    lacking = f"[re:{timing.HAND}]\n[00:10.00]First line here\n"
    asks = [
        {}, {"text": "[Chorus]\r\nFirst line here\r\n\r\nSecond line"}, {"on": False}, {"on": False}, {"style": "rise"}, {"style": "halo"}, {"style": "cinema"},
        {"style": None}, {"skip_parens": True}, {"text": "Up (up) here\nWe go (oh)"}, {"skip_parens": False}, {"on": True}, {"on": 1}, {"skip_parens": None},
        {"text": first}, {"timing": whole}, {"timing": two(5, 4)}, {"timing": {}}, {"timing": 3}, {"text": first + "\n\n"}, {"text": second},
        {"forget_timing": True}, {"text": "[00:10.00]First line here\n[00:14.50]Second line\n"}, {"timing": two(10.2)}, {"timing": two(10.3)},
        {"forget_timing": True}, {"forget_timing": True}, {"timing": two(10.4)}, {"text": ""}, {"text": None}, ("lrc", ansi), {}, {"timing": two(10.2)},
        {"forget_timing": True}, {"text": first}, {"timing": two(10.0)}, {"skip_parens": True}, {"skip_parens": False}, ("lrc", auto.encode()), {},
        {"skip_parens": True}, ("lrc", auto.encode()), {"timing": two(10.2)}, {"skip_parens": False}, {"forget_timing": True},
        ("lrc", auto.encode()), {"text": second}, {"timing": two(1.0, 2.0)}, ("lrc", lacking.encode()), {}, {"time": True},
        {"time": True, "text": "[00:01.00]a b\n[00:02.00]c"}, {"song": "Tagged"}, {"song": "Tagged", "skip_parens": True}, {"song": "Tagged", "time": True},
        {"song": "Tagged", "timing": two(1.0)}, {"song": "tagged"}, {"song": "Timed Tags"}, {"song": "Timed Tags", "time": True}, {"song": "Timed Tags"},
        {"text": "", "forget_timing": True}, {"time": True}, {"song": "Nobody"}, {"song": None},
    ]
    codes = {0: 0, 2: 0}
    for k, req in enumerate(asks):
        if isinstance(req, tuple):
            for root in roots.values():
                (root / "lyrics" / f"{TITLE}.lrc").write_bytes(req[1])
            continue
        req = {"song": TITLE, **req}
        with ThreadPoolExecutor(2) as pool:
            py, rs = pool.map(lambda e: call(e, roots[e], "lyrics", req, nothing), roots)
        for _, out, _ in (py, rs):                            # each engine has its own downloads
            out[-1].pop("to_fetch", None)
        files = [kept(root) for root in roots.values()]
        # Python words its own refusals ('list' object ..., missing: 'song' of a null); what matters is that both refuse.
        same = py[:2] == rs[:2] or py[0] == rs[0] == 2 and req in ({"song": None}, {"song": TITLE, "timing": 3})
        assert same, f"{k} {req}\nPython {py}\nRust   {rs}"
        assert files[0] == files[1], f"{k} {req}\nPython {files[0]}\nRust   {files[1]}"
        codes[rs[0]] += 1
    wants = [(call(e, roots[e], "speech", {}, nothing)) for e in roots]
    for code, out, _ in wants:
        assert code == 0 and out[0]["ready"] is False and out[0]["to_fetch"] > 0 and list(out[0]) == ["ready", "to_fetch"], out
    return f"{codes[0]} requests answered the same, {codes[2]} refused by both, and the same files after each"


# ---------------------------------------------------------------------------------------------------------- renders

def renders(tmp: Path) -> str:
    """What is done about a song's lyrics just before its video is made, with the speech model here and without it. The
    model is a stand-in that cannot be loaded: this is about which songs get listened to, and what is said and kept."""
    songs, root = tmp / "songs", make_root(tmp / "root", tmp / "songs")
    songs.mkdir()
    with wave.open(str(tmp / "tone.wav"), "wb") as w:
        w.setnchannels(1), w.setsampwidth(2), w.setframerate(16000), w.writeframes(bytes(32000))
    plain, timed = "One line (oh)\nAnother line\n", "[00:00.10]One line\n[00:00.50]Another line\n"
    for name, text in {"Bare": None, "Plain": plain, "Timed": timed}.items():
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", tmp / "tone.wav", "-c:a", "aac", *(["-metadata", f"lyrics={text}"] if text else []),
                        songs / f"{name}.m4a"], check=True)
    full = "[00:00.10]One line (oh)\n[00:00.50]Another line\n"
    kinds = {"none": None, "own": timed, "hand": f"[re:{timing.HAND}]\n[00:00.10]One line\n", "auto": f"[re:{timing.AUTO} ({timing.RULES})]\n{full}",
             "auto, old rules": f"[re:{timing.AUTO} (2)]\n{full}", "auto, first rules": f"[re:{timing.AUTO}]\n{full}",
             "auto, a line lacks": f"[re:{timing.AUTO} ({timing.RULES})]\n[00:00.10]One line (oh)\n",
             "auto, without parens": f"[re:{timing.AUTO} ({timing.RULES})]\n{timed}"}
    users = {"on": {}, "off": {"look": {"lyrics": False}}, "off for all three": {"lyrics_off": ["Bare", "Plain", "Timed"]}, "no parens": {"lyrics_no_parens": ["Plain"]}}
    here, nowhere = tmp / "here", tmp / "nowhere"
    speech = here / "WaveForm/speech"
    source = (REPO / "engine/src/speech.rs").read_text(encoding="utf-8")
    *archives, model = re.findall(r'name: "([^"]+)"', source)
    sizes = [int(n.replace("_", "")) for n in re.findall(r"bytes: (\d[\d_]+)", source)]
    for archive in archives:
        (speech / archive).mkdir(parents=True)
        (speech / archive / "complete").touch()
    (speech / model).touch()
    subprocess.run(["fsutil", "sparse", "setflag", speech / model], check=True, capture_output=True)
    os.truncate(speech / model, sizes[-1])
    for file, size in zip([*(speech / a / "complete" for a in archives), speech / model], sizes, strict=True):     # each one is needed
        file.rename(tmp / "away")
        assert call("rs", root, "speech", {}, here)[1] == [{"ready": False, "to_fetch": size}], file
        (tmp / "away").rename(file)
    assert call("rs", root, "speech", {}, here)[1] == [{"ready": True, "to_fetch": 0}]

    def refuse(*_):
        raise RuntimeError("cannot be loaded")
    seen: dict[str, int] = {}
    was_ready, was_timed = timing.ready, timing.time_lyrics
    (root / "lyrics").mkdir()
    for user, settings in users.items():
        (root / "user.json").write_text(json.dumps(settings), encoding="utf-8")
        cases = [(have, song, kind) for have in (True, False) for song in ("Bare", "Plain", "Timed") for kind in kinds]
        answers = {}
        for engine in ("py", "rs"):
            for have in (True, False):
                part = [c for c in cases if c[0] == have]
                for song in ("Bare", "Plain", "Timed"):       # one file a song: a kind at a time
                    file = root / f"lyrics/{song}.lrc"
                    for _, _, kind in (c for c in part if c[1] == song):
                        file.unlink(missing_ok=True)
                        if kinds[kind] is not None:
                            file.write_text(kinds[kind], encoding="utf-8", newline="\n")
                        path = songs / f"{song}.m4a"
                        if engine == "py":
                            timing.ready, timing.time_lyrics = lambda have=have: have, refuse
                            note = timing.prepare(root, path, config.load(root=root), 1.0)
                        else:
                            run = subprocess.run([BIN / "examples/timing.exe"], input=json.dumps(dict(do="prepare", root=str(root), song=str(path), duration=1.0)),
                                                 capture_output=True, text=True, encoding="utf-8", env=dict(os.environ, LOCALAPPDATA=str(here if have else nowhere)))
                            note, said = json.loads(run.stdout)
                            assert said == [], said
                        if note.startswith("lyrics not timed") and "cannot be loaded" in note:
                            note = "tried to listen"
                        answers[engine, have, song, kind] = note, file.read_text(encoding="utf-8") if file.is_file() else None
        timing.ready, timing.time_lyrics = was_ready, was_timed
        for case in cases:
            a, b = answers["py", *case], answers["rs", *case]
            assert a == b, f"{user} {case}\nPython {a}\nRust   {b}"
            seen[a[0]] = seen.get(a[0], 0) + 1
    assert len(seen) == 4, seen                               # nothing, from the tags, no model, listened
    return "; ".join(f"{n} times {note or 'nothing to do'!r}" for note, n in seen.items())


# ---------------------------------------------------------------------------------------------------------- windows

def windows(tmp: Path) -> str:
    """faster-whisper's own steps around the model: the spectrogram, tokens, and words cut from a window's tokens."""
    assert timing._have_packages(), "Python's speech packages are not in --models"
    from faster_whisper import WhisperModel
    from faster_whisper.feature_extractor import FeatureExtractor
    from faster_whisper.tokenizer import Tokenizer
    from faster_whisper.utils import get_end
    from tokenizers import Tokenizer as Plain
    r, rng = random.Random(7), np.random.default_rng(7)
    # Sound: noise and tones that come and go, shorter and longer than a window, and silence.
    worst = 0.0
    todo, want = [], []
    for k, n in enumerate((16000 * 12 + 77, 16000 * 31, 16000 * 3 + 159, 16000)):
        t = np.arange(n) / 16000
        sound = (0.3 * np.sin(2 * np.pi * (200 + 40 * t) * t) * (np.sin(t) > 0) + 0.05 * rng.standard_normal(n) * (t % 3 < 2)) * (k < 3)
        (tmp / f"{k}.pcm").write_bytes(sound.astype("<f4").tobytes())
        want.append(FeatureExtractor(feature_size=128)(sound.astype(np.float32)))
        todo.append(dict(do="mel", sound=str(tmp / f"{k}.pcm"), out=str(tmp / f"{k}.mel")))
    for k, (a, n) in enumerate(zip(want, ask(todo), strict=True)):
        b = np.fromfile(tmp / f"{k}.mel", "<f4").reshape(128, n)
        assert a.shape == b.shape, (a.shape, b.shape)
        worst = max(worst, float(np.abs(a - b).max()))
    assert worst < 2e-3, worst

    hf = Plain.from_file(str(timing.model_dir() / "tokenizer.json"))
    tok = {lang: Tokenizer(hf, True, task="transcribe", language=lang) for lang in ("en", "ja")}
    texts = [" " + " ".join(r.choice([*WORDS, "supercalifragilistic", "a-ha", "I'll", "y'all", "x²", "¿qué?", "사랑해", "❤", "hmm...", "(back)"])
                            for _ in range(r.randint(1, 25))) for _ in range(400)]
    count = 0
    for text, (ids, spaced, unspaced) in zip(texts, ask([dict(do="tokens", texts=texts)])[0], strict=True):
        assert tok["en"].encode(text) == ids, (text, tok["en"].encode(text), ids)
        for lang, got in (("en", spaced), ("ja", unspaced)):
            a = tok[lang].split_to_word_tokens(ids)
            assert [[w, len(t)] for w, t in zip(*a)] == got, (text, a, got)
        count += len(ids)

    # Windows as a model might write them: words and marks between its own times, each word's end somewhere after.
    whisper = object.__new__(WhisperModel)
    whisper.frames_per_second, whisper.tokens_per_second, whisper.time_precision, whisper.input_stride = 100, 50, 0.02, 2
    en, todo, want = tok["en"], [], []
    first = en.timestamp_begin
    marks = [",", ".", "!", "?", ' "', '"', " (", ")", " -", "...", ""]
    for _ in range(3000):
        seek, frames = r.choice([0, 1234, 9000]), r.choice([3000, 3000, 700, 41])
        tokens, at = [first + (r.randint(0, 40) if r.random() < 0.5 else 0)], 0
        for _ in range(r.randint(1, 4)):
            text = "".join(" " + r.choice(WORDS) + (r.choice(marks) if r.random() < 0.4 else "") for _ in range(r.randint(0, 6)))
            at = min(1500, max(at, tokens[-1] - first if tokens[-1] >= first else 0) + r.randint(1, 300))
            tokens += en.encode(text) + [first + at] * r.choice([1, 2, 2, 2])
        if r.random() < 0.4:
            tokens += en.encode(" and " + r.choice(WORDS))
        if r.random() < 0.05:
            tokens = en.encode(" just words")
        spoken = r.choice([0.0, seek / 100, seek / 100 + 3])
        parts, following, ends_in_time = whisper._split_segments_by_timestamps(
            tokenizer=en, tokens=tokens, time_offset=seek * 0.01, segment_size=frames, segment_duration=frames * 0.01, seek=seek)
        text = [t for p in parts for t in p["tokens"] if t < en.eot]
        if not text:
            continue
        ends = np.cumsum([r.choice([0, 0, 5, 9, 14, 30, 200 if r.random() < 0.1 else 12]) for _ in text])
        jumps = [0, *ends.tolist()]
        whisper.model = type("Aligned", (), {"align": staticmethod(lambda *_, **__: [type("Result", (), {
            "text_token_probs": [0.5] * len(text), "alignments": list(enumerate(jumps))})()])})
        found, sizes = en.split_to_word_tokens(text)
        whisper.add_word_timestamps([parts], en, None, frames, "\"'“¿([{-", "\"'.。,，!！?？:：”)]}、", last_speech_timestamp=spoken)
        want.append([[[p["start"], p["end"], [[w["word"], w["start"], w["end"]] for w in p["words"]]] for p in parts], following, ends_in_time, get_end(parts)])
        todo.append(dict(do="assign", tokens=tokens, first_time=first, seek=seek, frames=frames, spoken=spoken, ends=[e / 50 for e in jumps[1:]],
                         words=[[w, len(t)] for w, t in zip(found, sizes)]))
    words_cut = 0
    for q, a, b in zip(todo, want, ask(todo), strict=True):
        a = plain(a)
        assert a[1:3] == b[1:] and len(a[0]) == len(b[0]), (q, a, b)
        for x, y in zip(a[0], b[0]):
            assert [w for w, _, _ in x[2]] == [w for w, _, _ in y[2]], (q, x, y)
            np.testing.assert_allclose([*x[:2], *(t for w in x[2] for t in w[1:])], [*y[:2], *(t for w in y[2] for t in w[1:])], rtol=0, atol=1e-9)
            words_cut += len(x[2])
    return f"spectrograms within {worst:.1e}, {len(texts)} texts to the same {count} tokens and words, {words_cut} words cut alike from {len(todo)} windows"


# -------------------------------------------------------------------------------------------------------- listening

SUNG = [(4.0, "Zira", -1, "Every signal in the water is calling me home"), (9.0, "Zira", 0, "Break the silence, break the silence (break it down)"),
        (16.5, "David", 0, "We were running under satellites and neon rain"), (22.0, "David", 0, "You don't know what the night can do"),
        (34.0, "Zira", -2, "Above the clouds, a sea of white"), (40.0, "Zira", -2, "Up here I'm safe as I can be"),
        (46.0, "David", 1, "Electric hearts are beating faster than the drum machine")]
# As written: one line with a word that is not sung, one that is not sung at all, one that the voice says otherwise.
WRITTEN = """[Verse 1]
Every signal in the deep water is calling me home
Break the silence, break the silence (break it down)
We were running under satellites and neon rain
You don't know what the night can do

[Chorus]
Nobody ever sang this line at all
Above the clouds, a sea of white
Up here I'm safe as I can be
Eccentric arts are beating faster than the drum machine
"""
SPEAK = r"""
param([string]$Json, [string]$Out)
Add-Type -AssemblyName System.Speech
$format = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, 'Sixteen', 'Mono')
$k = 0
foreach ($line in (Get-Content -Raw -Encoding UTF8 $Json | ConvertFrom-Json)) {
  $voice = New-Object System.Speech.Synthesis.SpeechSynthesizer
  $voice.SelectVoice("Microsoft $($line[1]) Desktop"); $voice.Rate = $line[2]
  $voice.SetOutputToWaveFile((Join-Path $Out "$k.wav"), $format)
  Register-ObjectEvent $voice SpeakProgress -SourceIdentifier words
  $voice.Speak($line[3]); $voice.SetOutputToNull()
  Start-Sleep -Milliseconds 100                                # the last events
  $said = @(Get-Event -SourceIdentifier words | ForEach-Object { ,@($_.SourceEventArgs.CharacterPosition, $_.SourceEventArgs.AudioPosition.TotalSeconds) })
  Unregister-Event -SourceIdentifier words; Get-Event -SourceIdentifier words | Remove-Event
  ConvertTo-Json -Compress $said | Set-Content -Encoding Ascii (Join-Path $Out "$k.json"); $voice.Dispose(); $k++
}
"""


def recording(tmp: Path, to: Path, seconds: float = 53) -> dict[str, list[float]]:
    """The lines spoken at their times over a quiet beat and chord. When each word of a line really starts."""
    (tmp / "lines.json").write_text(json.dumps(SUNG), encoding="utf-8")
    (tmp / "speak.ps1").write_text(SPEAK, encoding="utf-8")
    subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", tmp / "speak.ps1", "-Json", tmp / "lines.json", "-Out", tmp], check=True)
    n = int(seconds * 16000)
    t = np.arange(n) / 16000
    beat = (t * 2) % 1
    x = sum(0.03 * np.sin(2 * np.pi * f * t) for f in (110, 164.8, 220)) + 0.25 * np.exp(-beat * 18) * np.sin(2 * np.pi * 55 * beat)
    for k, (start, *_) in enumerate(SUNG):
        with wave.open(str(tmp / f"{k}.wav")) as w:
            said = np.frombuffer(w.readframes(w.getnframes()), "<i2") / 32768
        x[int(start * 16000):][:len(said)] += 0.8 * said[:max(0, n - int(start * 16000))]
    with wave.open(str(to), "wb") as w:
        w.setnchannels(1), w.setsampwidth(2), w.setframerate(16000)
        w.writeframes((np.clip(x, -1, 1) * 32767).astype("<i2").tobytes())
    truth = {}
    for k, (start, _, _, text) in enumerate(SUNG):
        said = {int(at): t for at, t in json.loads((tmp / f"{k}.json").read_text())}
        truth[text] = [start + min(said[at] for at in said if m.start() <= at < m.end()) for m in re.finditer(r"\S+", text)]
    return truth


def listening(tmp: Path) -> str:
    """Both engines time the same recording by listening, asked as the app asks. The times are not all the same: a small
    change moves the start of a word after a pause, as the model's attention is on nothing there. (Python's own model
    moves as many times by as much when <|transcribe|> is left out of its prompt, as whisper.cpp does.) So both are also
    held against the moments the voices start each word."""
    songs = tmp / "songs"
    songs.mkdir()
    truth = recording(tmp, songs / f"{TITLE}.wav")
    lrc, spent, heard = {}, {}, {}

    def timed(who: str, song: str, text: str, **env: str) -> str:
        root = tmp / who if (tmp / who).is_dir() else make_root(tmp / who, songs)
        clock = time.time()
        code, out, err = call(who, root, "lyrics", {"song": song, "text": text, "time": True}, models, **env)
        spent[who] = time.time() - clock
        assert code == 0, (out, err[-3000:])
        *steps, last = out
        fracs = [s["frac"] for s in steps]
        assert all(list(s) == ["event", "frac"] for s in steps) and fracs == sorted(fracs) and fracs[-1] == 1.0 and len(fracs) > (3 if song == TITLE else 2), steps
        assert last["timed"] == "auto" and last["model"] and last["marked"] and last["to_fetch"] == 0, last
        lrc[who], heard[who] = (root / f"lyrics/{song}.lrc").read_text(encoding="utf-8"), last["heard"]
        return err

    bare = lambda text: re.sub(r"\d\d:\d\d\.\d\d", "", text)
    ms = lambda x: f"{x * 1000:.0f} ms"
    ways = {"processor": HIDDEN} if no_card else {"card": {}, "processor": HIDDEN}
    for who, env in {"py": {}, **ways}.items():               # one after the other: each takes every core
        timed(who, TITLE, WRITTEN, **env)
    lines = {who: lyrics.editor_lines(text) for who, text in lrc.items()}
    off = {}                                                  # each word's start against the voice's, first words apart
    for who, own in lines.items():
        known = [(x, y, i) for line in own if len(truth.get(line["text"], ())) == len(line["words"]) for i, (x, y) in enumerate(zip(line["words"], truth[line["text"]]))]
        off[who] = np.array([abs(x - y) for x, y, i in known if i > 0]), np.array([abs(x - y) for x, y, i in known if i == 0])
        assert len(off[who][1]) >= 5 and len(off[who][0]) >= 30, off
    report = [f"{heard['py']:.0%} of the words heard by all; from the voices' own times words are {ms(off['py'][0].mean())} off in Python "
              f"({spent['py']:.0f} s), first words {ms(off['py'][1].mean())}"]
    for who in ways:
        # Everything but the times is the same: the lines, their words, which of them are in doubt.
        assert bare(lrc["py"]) == bare(lrc[who]) and heard["py"] == heard[who], f"Python ({heard['py']})\n{lrc['py']}\nRust, {who} ({heard[who]})\n{lrc[who]}"
        far = np.array([y - x for a, b in zip(lines["py"], lines[who]) if "Nobody" not in a["text"]
                        for x, y in zip([*a["words"], a["end"]], [*b["words"], b["end"]], strict=True)])
        near = [(np.abs(far) < limit).mean() for limit in (0.025, 0.065)]
        report.append(f"on the {who}: {len(far)} times, {near[0]:.0%} within 20 ms of Python's, {near[1]:.0%} within 60 ms, at most "
                      f"{ms(np.abs(far).max())} apart; {ms(off[who][0].mean())} and {ms(off[who][1].mean())} off ({spent[who]:.0f} s)")
        good = (near[0] > 0.75 and near[1] > 0.9 and np.abs(far).max() < 0.5 and abs(np.median(far)) < 0.005
                and off[who][0].mean() < off["py"][0].mean() + 0.02 and off[who][1].mean() < off["py"][1].mean() + 0.06)
        assert good, f"{report}\n{lrc['py']}\n{lrc[who]}"

    # Before a render: an automatic timing under older rules is made again, and what it says is what Python says.
    short, first = songs / "Short.wav", next(iter(ways))
    root, written = tmp / first, f"{SUNG[0][3]}\n{SUNG[1][3]}\n"
    recording(tmp, short, 14)
    (root / "lyrics/Short.txt").write_text(written, encoding="utf-8")
    notes = []
    for engine in ("py", "rs"):
        (root / "lyrics/Short.lrc").write_text(f"[re:{timing.AUTO} (2)]\n[00:01.00]Old\n", encoding="utf-8")
        if engine == "py":
            said = []
            notes.append(timing.prepare(root, short, config.load(root=root), 14.0, said.append))
        else:
            note, said = ask([dict(do="prepare", root=str(root), song=str(short), duration=14.0)])[0]
            notes.append(note)
        text = (root / "lyrics/Short.lrc").read_text(encoding="utf-8")
        assert timing.rules_of(text) == timing.RULES and [line["text"] for line in lyrics.editor_lines(text)] == [SUNG[0][3], SUNG[1][3]], text
        assert said and said[-1] == 1.0, said
    assert notes[0] == notes[1] and "timed by listening" in notes[1], notes
    report.append(f"before a render both say {notes[1]!r}")

    # The card was really used, and when it gives up the song is timed all the same.
    if not no_card:
        assert ask([dict(do="listen", song=str(short), text=written)])[0]["card"], "no graphics card was used (--no-card if this PC has none)"
        again = "again, on the processor only"
        assert again not in timed("card", "Short", written)
        assert again in timed("full", "Short", written, **FULL)
        a, b = (np.array([t for line in lyrics.editor_lines(lrc[who]) for t in line["words"]]) for who in ("card", "full"))
        assert bare(lrc["card"]) == bare(lrc["full"]) and np.abs(a - b).max() < 0.5, f"{lrc['card']}\n{lrc['full']}"
        report.append("a card that gives up costs only time")
    return "; ".join(report)


def main() -> None:
    global models, no_card
    parts = {p.__name__: p for p in (words, commands, renders, windows, listening)}
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--only", choices=parts)
    args.add_argument("--models", type=Path, help="the folder that holds WaveForm\\speech with both engines' models")
    args.add_argument("--no-card", action="store_true", help="this PC has no graphics card of its own: listen on the processor only")
    given = args.parse_args()
    no_card = given.no_card
    models = given.models and given.models.resolve()
    if models:
        os.environ["LOCALAPPDATA"] = str(models)
    for name, part in parts.items():
        if given.only not in (None, name):
            continue
        if name in ("windows", "listening") and not models:
            print(f"{name}: left out (needs the speech models: --models)", flush=True)
            continue
        clock = time.time()
        with tempfile.TemporaryDirectory(prefix="wf_timing_", ignore_cleanup_errors=True) as tmp:
            print(f"{name}: {part(Path(tmp))} ({time.time() - clock:.0f} s)", flush=True)
    print("TIMING PARITY PASSED")


if __name__ == "__main__":
    main()
