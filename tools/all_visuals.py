r"""One song, rendered in full in every visual: the channel look ("default") and every world, each a complete
video at the quality in config.toml, into output\all visuals\<song>\<nn visual>.mp4. For comparing the visuals on
one song. The song's own video (output\<song>.mp4) and its saved look are not touched.

A visual keeps its number and its seed from run to run (ORDER below), so a video made again after a change can be
compared with the one before and lands on the same file name. New visuals are numbered after the old ones.

    python tools\all_visuals.py "Velvet Eclipse"
    python tools\all_visuals.py "Velvet Eclipse" ocean,eclipse      # only these
"""
import random
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from stviz import config, looks                                   # noqa: E402
from stviz.cover import load as load_cover                        # noqa: E402
from stviz.mood import measure, place                             # noqa: E402
from stviz.pipeline import prepare, render_song                   # noqa: E402

# The numbers the first sets were made with (2026-12-08). Never reorder: append.
ORDER = ["emblem", "aurora", "blob", "bokeh", "clouds", "cubes", "eclipse", "gridrun", "mandala", "nebula", "ocean",
         "orbit", "ridgeline", "saturn", "skyline", "default_v2", "default_v3", "default_v4"]

cfg = config.load()
song = next(p for p in Path(cfg["songs_dir"]).iterdir() if p.stem.lower() == sys.argv[1].lower())
default = cfg["look"].get("default", "emblem")
have = looks.visuals()
every = [v for v in ORDER if v in have] + sorted(v for v in have if v not in ORDER)
number = {v: (ORDER.index(v) + 1 if v in ORDER else len(ORDER) + 1 + sorted(set(have) - set(ORDER)).index(v)) for v in every}
ids = [v for v in every if v not in looks.legacy()]              # a legacy visual only when it is asked for by name
if len(sys.argv) > 2:                                             # a few of them: each keeps its number and seed
    ids = [looks.resolve(x, cfg) or x for x in sys.argv[2].split(",")]
dst = ROOT / cfg["output_dir"] / "all visuals" / song.stem
dst.mkdir(parents=True, exist_ok=True)

f = prepare(song, cfg)
mood = place(measure(f, load_cover(str(song))))
for sid in ids:
    k, name = number[sid], "default" if sid == default else sid
    out = dst / f"{k:02d} {name}.mp4"
    look = looks.choose(song.stem, bool(f.drops), cfg, {}, random.Random(k), mood=mood, want=sid)
    t0 = time.time()
    print(f"[{ids.index(sid) + 1}/{len(ids)}] {name}: {look.main} + {look.circle} | {look.palette} | seed {look.seed}", flush=True)
    stats = render_song(song, out, cfg, f, look)
    print(f"      done in {time.time() - t0:.0f} s -> {out}  flash {stats['flash']:.1f}/s", flush=True)
print(dst)
