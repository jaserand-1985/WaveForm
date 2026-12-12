"""Does this PC's graphics card encoder give the same picture as the CPU (x264 CRF 16) or better at each quality's
gpu_qp (config.toml)? WaveForm's levels were measured this way on an AMD card (RX 9070 XT, 2026-12-12); NVIDIA and
Intel cards use the same levels unmeasured. Run this on a PC with one to measure it.

For each quality preset and look: a few seconds of a song rendered by the engine at the preset's size, frame rate and
anti-aliasing, converted to YUV as the pipeline does and kept lossless. Then x264 as the pipeline runs it, and this
card's encoder (encode.gpu_encoder, the pipeline's own settings) at a range of quantizers. Each is scored against the
lossless one: VMAF (mean and worst 1 %, frames paired by number), dark-area PSNR, and the share of the film grain in
dark areas that survives. A quantizer passes when it is as good as x264 on all four, on every look (grain within 0.01).
Prints the coarsest passing quantizer per preset beside config.toml's. Needs an ffmpeg with libvmaf. Takes 20 to 40
minutes, with the graphics card busy.

    python tools\\encoder_check.py "D:\\Music\\a song.flac" [--at 61] [--presets draft,high] [--looks emblem,nebula,ocean]
"""
import argparse
import json
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from types import SimpleNamespace

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from stviz import config, encode, preview as P  # noqa: E402

VF = "scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,format=yuv420p"   # as encode.py
QPS = [12, 14, 16, 17, 18, 20]
SECONDS = 8.0
EVERY = 15                                               # every 15th frame is scored for grain


def render_ref(song_path: str, q: dict, look: str, at: float, out: Path) -> None:
    W, H, fps, S = q["width"], q["height"], q["fps"], q["samples"]
    song = P.load_song(song_path, fps)
    a = SimpleNamespace(res=f"{W}x{H}", samples=S, palette="cover", ring="auto", no_disc=False, seed=0.37, fps=fps)
    eng = P._engine(a, f"{W}x{H}")
    try:
        w = P._load(eng, look)
        P.dress(eng, song, a, w)
        pal, ring = P._pal(song, w, a), P._ring(eng, w, a)
        i0, i1 = round(at * fps), round((at + SECONDS) * fps)
        ff = subprocess.Popen(["ffmpeg", "-y", "-hide_banner", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24",
                               "-s", f"{W}x{H}", "-r", str(fps), "-i", "-", "-vf", VF, "-c:v", "libx264", "-qp", "0",
                               "-preset", "ultrafast", str(out)], stdin=subprocess.PIPE)
        for j in range(max(0, i0 - 2 * fps), i1):           # 2 s before, for looks that build on earlier frames
            frame = eng.frame(song.f, j, w, pal=pal, seed=0.37, circle=ring)
            if j >= i0:
                ff.stdin.write(frame)
        ff.stdin.close()
        if ff.wait() != 0:
            raise RuntimeError(f"the lossless reference {out} was not written")
    finally:
        eng.close()


def vmaf(folder: Path, dist: str, fps: int) -> tuple[float, float]:
    log = dist.replace(".mp4", ".vmaf.json")
    fl = (f"[0:v]setpts=N/({fps}*TB)[d];[1:v]setpts=N/({fps}*TB)[r];"
          f"[d][r]libvmaf=n_threads=8:n_subsample=2:log_fmt=json:log_path={log}")
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-i", dist, "-i", "ref.mkv", "-lavfi", fl, "-f", "null", "-"],
                   cwd=folder, check=True)
    j = json.loads((folder / log).read_text())
    v = np.sort([f["metrics"]["vmaf"] for f in j["frames"]])
    return float(j["pooled_metrics"]["vmaf"]["mean"]), float(v[int((len(v) - 1) * 0.01)])


def gray(path: Path, W: int, H: int) -> np.ndarray:
    p = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-vf", f"select=not(mod(n\\,{EVERY})),format=gray",
                        "-fps_mode", "passthrough", "-f", "rawvideo", "-"], capture_output=True, check=True)
    return np.frombuffer(p.stdout, np.uint8).reshape(-1, H, W)


def box(y: np.ndarray, r: int = 3) -> np.ndarray:
    k = 2 * r + 1
    c = np.cumsum(np.cumsum(np.pad(y, ((r + 1, r), (r + 1, r)), mode="edge"), 0), 1)
    return (c[k:, k:] - c[:-k, k:] - c[k:, :-k] + c[:-k, :-k]) / (k * k)


def dark_scores(ref: np.ndarray, enc: np.ndarray) -> tuple[float, float]:
    """(share of the reference's dark-area grain kept, dark-area PSNR); dark: a 7 x 7 mean under Y 48 (16 is black)."""
    g_ref = g_enc = sq = n = 0.0
    for yr, ye in zip(ref.astype(np.float64), enc.astype(np.float64)):
        br = box(yr)
        dark = br < 48.0
        if dark.sum() < 1000:
            continue
        g_ref += np.abs(yr - br)[dark].sum()
        g_enc += np.abs(ye - box(ye))[dark].sum()
        sq += ((ye - yr) ** 2)[dark].sum()
        n += dark.sum()
    if n == 0:
        return float("nan"), float("nan")
    return g_enc / g_ref, 10 * np.log10(255.0 ** 2 / max(sq / n, 1e-9))


def encode_clip(folder: Path, name: str, args: list[str], pix: str) -> float:
    """Encodes ref.mkv; returns its seconds. A graphics card's encoder that crashes is tried again, twice."""
    for _ in range(3):
        t = time.time()
        r = subprocess.run(["ffmpeg", "-y", "-hide_banner", "-loglevel", "error", "-i", "ref.mkv", "-an", "-vf", f"format={pix}",
                            *args, name], cwd=folder, capture_output=True, text=True)
        if r.returncode == 0:
            return time.time() - t
        print(f"   {name}: the encoder stopped ({r.stderr.strip()[-200:]}); again", flush=True)
    raise RuntimeError(f"{name}: the encoder stopped three times")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("song", help="a song file (a few seconds of it are rendered; one with a drop at --at is best)")
    ap.add_argument("--at", type=float, default=61.0, help="where the seconds start (default 61)")
    ap.add_argument("--presets", default="", help="quality presets to check, comma separated (default: all)")
    ap.add_argument("--looks", default="emblem,nebula,ocean", help="looks to check (default: emblem,nebula,ocean)")
    a = ap.parse_args()
    if "libvmaf" not in subprocess.run(["ffmpeg", "-hide_banner", "-filters"], capture_output=True, text=True).stdout:
        sys.exit("This ffmpeg has no libvmaf: use a build with it (gyan.dev's full build has it).")
    gpu = encode.gpu_encoder()
    if gpu is None:
        sys.exit("No graphics card encoder works on this PC: nothing to check.")
    cfg = config.load(user=False)
    presets = [p for p in (a.presets.split(",") if a.presets else cfg["quality"]) if p]
    looks = [x for x in a.looks.split(",") if x]
    print(f"{gpu[0]} ({gpu[1]}), settings {' '.join(gpu[2])}; quantizers {QPS}; {', '.join(presets)}; {', '.join(looks)}", flush=True)
    verdict = {}
    with tempfile.TemporaryDirectory() as work:
        for preset in presets:
            q = cfg["quality"][preset]
            W, H, fps = q["width"], q["height"], q["fps"]
            frames = round(SECONDS * fps)
            scores: dict[str, dict] = {}
            for look in looks:
                folder = Path(work) / f"{preset}_{look}"
                folder.mkdir()
                render_ref(a.song, q, look, a.at, folder / "ref.mkv")
                yref = gray(folder / "ref.mkv", W, H)
                for name, (args, pix) in [("x264", encode.video_args(fps, cfg["video"]["crf"], cfg["video"]["preset"]))] + \
                        [(f"qp{qp}", encode.video_args(fps, gpu=gpu, qp=qp)) for qp in QPS]:
                    secs = encode_clip(folder, name + ".mp4", args, pix)
                    mean, low = vmaf(folder, name + ".mp4", fps)
                    kept, dpsnr = dark_scores(yref, gray(folder / (name + ".mp4"), W, H))
                    mbit = (folder / (name + ".mp4")).stat().st_size * 8 / 1e6 / SECONDS
                    scores.setdefault(name, {})[look] = (mean, low, kept, dpsnr, mbit)
                    print(f"{preset:9} {look:8} {name:5} {mbit:7.1f} Mbit/s {frames / secs:5.0f} fps  VMAF {mean:6.2f} "
                          f"worst 1 % {low:6.2f}  dark grain kept {kept:5.3f}  dark PSNR {dpsnr:5.2f}", flush=True)
            def passes(qp: int) -> bool:
                for look in looks:
                    x, g = scores["x264"][look], scores[f"qp{qp}"][look]
                    dark_ok = np.isnan(x[2]) or (g[3] >= x[3] and g[2] >= x[2] - 0.01)
                    if not (g[0] >= x[0] and g[1] >= x[1] and dark_ok):
                        return False
                return True
            ok = None
            for qp in QPS:                                   # the coarsest with every finer one passing too
                if not passes(qp):
                    break
                ok = qp
            size = np.mean([scores[f"qp{ok}"][lk][4] / scores["x264"][lk][4] for lk in looks]) if ok else float("nan")
            verdict[preset] = (ok, q.get("gpu_qp"), size)
    print()
    for preset, (ok, set_qp, size) in verdict.items():
        state = "no quantizer tried is as good as x264" if ok is None else \
            f"QP {ok} or finer is as good as x264 or better (size {size:.1f}x)"
        judge = "" if set_qp is None or ok is None else ("  config.toml's QP " + str(set_qp) + (" passes" if set_qp <= ok else " is too coarse here"))
        print(f"{preset:9} {state}{judge}")


if __name__ == "__main__":
    main()
