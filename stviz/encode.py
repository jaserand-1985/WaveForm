"""ffmpeg sink: raw RGB frames in, YouTube-ready MP4 out. Encoded on the CPU (x264), or, when Settings ask for it
([video] encoder = "gpu"), by the graphics card's own H.264 encoder: NVIDIA NVENC, AMD AMF or Intel Quick Sync, the
first one gpu_encoder() finds working."""
from __future__ import annotations

import functools
import re
import subprocess
import tempfile
from pathlib import Path


def audio_codec(path: str) -> str:
    r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries", "stream=codec_name",
                        "-of", "csv=p=0", path], capture_output=True, text=True)
    return r.stdout.strip()


def duration(song) -> float:
    """A song file's length in seconds (ffprobe); 180 when it cannot say."""
    r = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(song)],
                       capture_output=True, text=True)
    try:
        return float(r.stdout.strip())
    except ValueError:
        return 180.0


# The graphics cards' H.264 encoders, in the order they are tried: on a computer with two (a laptop's Intel graphics
# beside an NVIDIA or AMD card), the separate card's is the better one and comes first. Each lists its settings from
# the best mode a recent driver has to plainer ones; the first that encodes a test clip that decodes as it went in is
# used. Every frame has the same quantizer, "{qp}": the quality preset's gpu_qp (config.toml), measured against x264
# CRF 16 per preset (2026-12-12, AMD RX 9070 XT: the same or better VMAF and dark-area grain on every look). NVENC and
# Quick Sync would weight I and B frames differently by default (finer I, much coarser B): the factors make them equal,
# as AMF's three QPs do.
GPU_ENCODERS = (
    ("NVIDIA", "h264_nvenc", (
        ("-preset", "p7", "-tune", "hq", "-rc", "constqp", "-qp", "{qp}", "-i_qfactor", "1", "-i_qoffset", "0",
         "-b_qfactor", "1", "-b_qoffset", "0", "-bf", "2"),
        ("-preset", "slow", "-rc", "constqp", "-qp", "{qp}", "-i_qfactor", "1", "-i_qoffset", "0",
         "-b_qfactor", "1", "-b_qoffset", "0"),
    )),
    ("AMD", "h264_amf", (
        ("-usage", "high_quality", "-quality", "quality", "-rc", "cqp", "-qp_i", "{qp}", "-qp_p", "{qp}", "-qp_b", "{qp}",
         "-bf", "2"),
        ("-usage", "transcoding", "-quality", "quality", "-rc", "cqp", "-qp_i", "{qp}", "-qp_p", "{qp}", "-qp_b", "{qp}"),
    )),
    ("Intel", "h264_qsv", (
        ("-preset", "veryslow", "-q:v", "{qp}", "-i_qfactor", "1", "-i_qoffset", "0", "-b_qfactor", "1", "-b_qoffset", "0",
         "-bf", "2"),
        ("-q:v", "{qp}", "-i_qfactor", "1", "-i_qoffset", "0", "-b_qfactor", "1", "-b_qoffset", "0"),
    )),
)


def _with_qp(args: tuple[str, ...], qp: int) -> list[str]:
    return [a.replace("{qp}", str(qp)) for a in args]


def _works(codec: str, args: tuple[str, ...]) -> bool:
    """These settings encode a second of a test picture, and it decodes as it went in (PSNR over 30 dB). A mode a driver
    lacks fails to start; one it gets wrong writes a broken stream, which only decoding shows (AMD's HEVC "high_quality"
    on a 2026 driver wrote a green picture and said nothing)."""
    src = ["-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30:duration=1"]
    with tempfile.TemporaryDirectory() as d:
        out = Path(d) / "probe.mp4"
        try:
            r = subprocess.run(["ffmpeg", "-y", "-hide_banner", "-loglevel", "error", *src, "-vf", "format=nv12", "-c:v", codec,
                                *_with_qp(args, 20), "-g", "15", str(out)], capture_output=True, timeout=60)
            if r.returncode != 0 or not out.is_file() or out.stat().st_size < 2000:
                return False
            r = subprocess.run(["ffmpeg", "-hide_banner", "-i", str(out), *src, "-lavfi",
                                "[0:v]setpts=N/(30*TB)[a];[1:v]setpts=N/(30*TB)[b];[a][b]psnr", "-f", "null", "-"],
                               capture_output=True, text=True, timeout=60)
        except (OSError, subprocess.TimeoutExpired):
            return False
    m = re.search(r"PSNR .*average:(inf|[\d.]+)", r.stderr)
    return bool(m) and (m.group(1) == "inf" or float(m.group(1)) > 30.0)


@functools.lru_cache(maxsize=1)
def gpu_encoder() -> tuple[str, str, tuple[str, ...]] | None:
    """(the card's maker, the ffmpeg encoder, its settings) of the first graphics card encoder that works here, or None.
    Found once per process: a second or two (a test encode per mode tried)."""
    try:
        listed = subprocess.run(["ffmpeg", "-hide_banner", "-encoders"], capture_output=True, text=True, timeout=30).stdout
    except (OSError, subprocess.TimeoutExpired):
        return None
    for maker, codec, modes in GPU_ENCODERS:
        if f" {codec} " not in listed:
            continue
        for args in modes:
            if _works(codec, args):
                return maker, codec, args
    return None


def video_args(fps: int, crf: int = 16, preset: str = "medium", gpu: tuple[str, str, tuple[str, ...]] | None = None,
               qp: int = 16) -> tuple[list[str], str]:
    """The video encoder's ffmpeg arguments, and the pixel format it is given: x264 at crf, or the graphics card's (gpu:
    gpu_encoder()'s answer) with every frame at quantizer qp. tools/encoder_check.py measures with these too."""
    if gpu:
        return (["-c:v", gpu[1], *_with_qp(gpu[2], qp), "-profile:v", "high", "-g", str(fps // 2),
                 "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv"],
                "nv12")                                    # what every card's encoder takes; the same samples as yuv420p
    return ["-c:v", "libx264", "-preset", preset, "-crf", str(crf), "-g", str(fps // 2), "-bf", "2"], "yuv420p"


def describe(gpu: tuple[str, str, tuple[str, ...]] | None, crf: int, qp: int) -> str:
    """What encoded a video, in the words the sidecar and the log keep."""
    return f"{gpu[0]} graphics card ({gpu[1]}, QP {qp})" if gpu else f"CPU (x264, CRF {crf})"


def open_encoder(out: str, w: int, h: int, fps: int, audio: str, duration: float, start: float = 0.0,
                 crf: int = 16, preset: str = "medium", gpu: tuple[str, str, tuple[str, ...]] | None = None,
                 qp: int = 16) -> subprocess.Popen:
    """Popen whose stdin takes w*h*3 bytes per frame (RGB, top row first). Close stdin, then wait().

    - H.264 High, 4:2:0, closed GOP of fps/2, 2 B-frames, +faststart: YouTube's upload spec.
    - gpu: gpu_encoder()'s answer, to encode on the graphics card with every frame at quantizer qp; None: x264 at crf.
    - The scale filter is told BT.709 + limited range explicitly (older ffmpeg converts RGB
      with the BT.601 matrix by default and every colour comes out slightly wrong).
    - setparams tags the frames. On ffmpeg 7+ the -color_primaries / -color_trc output options
      alone leave the stream tagged "unknown" (checked with ffprobe on ffmpeg 8.0.1). A graphics card encoder gets both.
    - AAC audio is stream-copied (no second lossy generation); anything else becomes AAC 384k.
    - duration is always passed: it also trims the silence the old pipeline padded on.
    """
    acodec = ["copy"] if audio_codec(audio) == "aac" else ["aac", "-b:a", "384k"]
    video, pix = video_args(fps, crf, preset, gpu, qp)
    cmd = ["ffmpeg", "-y", "-hide_banner", "-loglevel", "error",
           "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}", "-r", str(fps), "-i", "-",
           "-ss", f"{start:.3f}", "-i", audio,
           "-map", "0:v:0", "-map", "1:a:0",
           "-vf", f"scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,format={pix},"
                  "setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709",
           *video,
           "-c:a", *acodec, "-t", f"{duration:.3f}", "-movflags", "+faststart", out]
    # Own process group: Ctrl+C in the console reaches only Python, which then kills ffmpeg and
    # deletes the partial file. Otherwise ffmpeg dies first and the failed write can look like
    # an ordinary encoder error, and the batch would carry on to the next song.
    return subprocess.Popen(cmd, stdin=subprocess.PIPE, creationflags=getattr(subprocess, "CREATE_NEW_PROCESS_GROUP", 0))
