# Third-party notices

WaveForm itself is released under the MIT License (`LICENSE`, beside this file).

The installed app carries these files in `runtime\`, unchanged:

| Component | Version | Licence | Where |
|-----------|---------|---------|-------|
| FFmpeg (gyan.dev "essentials" build) | 8.0.1 (`build.ps1` pins it by SHA-256) | GPL-3.0-or-later (this build includes GPL libraries such as x264) | `runtime\ffmpeg\` (`LICENSE.txt`, `README.txt` there) |
| Microsoft Visual C++ runtime (`msvcp140.dll`, `vcruntime140.dll`, `vcruntime140_1.dll`, `vcomp140.dll`) | that of the Visual Studio it was built with | Microsoft Software License Terms for Visual Studio: distributable code | `runtime\vc\` |

## FFmpeg

WaveForm runs `ffmpeg.exe` and `ffprobe.exe` as separate programs; they are not linked into WaveForm.
They are the unmodified binaries of gyan.dev's FFmpeg 8.0.1 essentials build, from its GitHub release:
<https://github.com/GyanD/codexffmpeg/releases/tag/8.0.1>. The FFmpeg source for that version is at
<https://ffmpeg.org/releases/ffmpeg-8.0.1.tar.xz>; `runtime\ffmpeg\README.txt` lists the libraries built into it
and where their sources are. You may replace these two programs with any other FFmpeg build.

## The speech model (downloaded on request)

Not in the installer. When asked to (Settings, Lyrics), WaveForm downloads these to
`%LOCALAPPDATA%\WaveForm\speech`, each file pinned by version and SHA-256 (`engine/src/speech.rs`), to time lyrics:

| Component | Version | Licence |
|-----------|---------|---------|
| [whisper.cpp](https://github.com/ggml-org/whisper.cpp), with ggml | b5907 (1.9.6) | MIT |
| The Vulkan part of ggml, from [llama.cpp](https://github.com/ggml-org/llama.cpp) | b12359 | MIT |
| Whisper large-v3 turbo with 8-bit weights ([ggerganov/whisper.cpp](https://huggingface.co/ggerganov/whisper.cpp)) | commit 5359861 | MIT (OpenAI's Whisper weights) |

## The drum model (downloaded on request)

Not in the installer. When asked to (Settings, Real drums), WaveForm downloads this from Deezer's own release page, checks its
SHA-256 (`engine/src/drums.rs`) and keeps the drum network of it in `%LOCALAPPDATA%\WaveForm\drums`:

| Component | Version | Licence |
|-----------|---------|---------|
| [Spleeter](https://github.com/deezer/spleeter)'s 4-stem model (© 2019-present Deezer SA) | v1.4.0 | MIT, code and models: Hennequin, Khlif, Voituret and Moussallam, "Spleeter: a fast and efficient music source separation tool with pre-trained models", Journal of Open Source Software 5(50), 2020 |

## The app (WaveForm.exe)

Built from Rust crates under MIT, Apache-2.0, BSD, Zlib and similar licences: for the window egui, eframe, egui_extras and
rfd; for the engine image, jpeg-encoder, skrifa, glow, realfft, rayon, rand, regex, toml, flate2, sha1 and sha2; for both
serde, serde_json, windows-sys and their dependencies. `cargo about` or `cargo license` in `ui\` lists every crate with its
licence.

Parts of the engine are Rust versions of work by others, made to give the same results:

| Part | After | Licence |
|------|-------|---------|
| `engine/src/raster.rs` | the smooth rasterizer of FreeType 2.14 | FreeType License |
| `engine/src/pillow.rs` | the resizing, blur and grey conversion of Pillow (© 1997-2011 Secret Labs AB, 1995-2011 Fredrik Lundh and contributors, 2010 Jeffrey 'Alex' Clark and contributors) | MIT-CMU (HPND) |
| `engine/src/listen.rs` | faster-whisper, and Whisper by OpenAI | MIT |
| `engine/src/difflib.rs` | Python's `difflib` | PSF License |
| `engine/src/separate.rs` | the network of Deezer's Spleeter, as its model expects it | MIT |
| `engine/src/sampling.rs` | the random numbers of NumPy (© 2005-2025 NumPy Developers) | BSD-3-Clause |

Portions of this software are copyright © The FreeType Project (<https://www.freetype.org>). All rights reserved.
