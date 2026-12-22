"""GPU core: scene shader(s) -> bloom -> composite -> RGB bytes ready for ffmpeg.

All of the look lives in shaders/. This file only moves data: uniforms and textures in,
pixels out. The whole per-frame API is Engine.frame().
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

import moderngl
import numpy as np

from . import wingbeat
from .analyze import FINE, HIST, N_BANDS, RATE, SCALARS, WAVE_N, Beats, Features, beat_map, events_of, frames_at
from .badge import motion as badge_motion
from .growth import COLS as TREE_COLS, ROWS as TREE_ROWS, Growth

ROOT = Path(__file__).resolve().parent.parent
SH = ROOT / "shaders"

# Per-scene post settings (a scene's meta "post" overrides any of these). punch: the house zoom-in on each kick, times
# this (0: none, for a world whose camera flies: there it reads as the camera jolting forward). punch_impact: the same
# for a drop's zoom (1 unless a world asks for none, e.g. singularity: whole-scene zoom reads as camera shake there
# and the kick/drop LIGHT does the work). flash: the drop's white flash times this (voltage: its own strikes are the flash).
POST = dict(bloom=0.9, threshold=0.7, exposure=1.0, vignette=0.35, ca=1.0, grain=1.0, sat=1.0, contrast=1.0, punch=1.0, punch_impact=1.0, flash=1.0)

# House style: reactions every scene gets for free, so even a quiet scene lands the big moments.
# Everything a kick does is scaled by how big the moment is (hit_gain: "big"): the owner found the
# old flat reactions "too much in quiet parts and quiet songs and not enough in big drops".
HOUSE = dict(
    punch=0.0124,       # zoom-in on a kick at full size (the song's heaviest kicks inside a drop of an intense song), fraction of the frame. Was 0.019: "camera shake/zoom for normal kicks is still a little much, reduce 35%"
    punch_impact=0.045, # ... and on a drop impact
    flash=1.0,          # white flash on drop impact (hides the scene cut)
    ca=0.0015,          # resting chromatic aberration at the corners, uv units
    ca_kick=0.006,
    ca_impact=0.02,
    bloom_kick=0.14,    # bloom pump at full size. Not more: on a bright scene it lifts the whole frame on every kick (preview qa, "flash")
    bloom_impact=0.8,
    build_dim=0.12,     # exposure dip while a drop builds
    build_vignette=0.25,
    build_desat=0.15,
    grain=0.018,
    cover_haze=0.3,     # share of the frame's bloom screened over the album cover, so a hot ring glows onto it
)

# How much of a kick's light a world shows: its u_kick, the bloom pump and the colour fringe on a kick are all times
# this. 0.75 since the owner asked for "less intense normal kick brightness changes, maybe 25% less" in the channel
# look and then "apply same 25% reduction as we did to default to rest of them". A world that is tuned by hand says
# its own in meta "kick_light" (emblem: 1, its numbers already hold the reduction). The drop's ring is not a kick:
# it comes from u_hits and is untouched.
KICK_LIGHT = 0.75

# Every full-screen pass (a scene, the ring layer, bloom, the final picture) is drawn as STRIPS bands across the frame,
# not as one triangle over all of it, and a scene's bands and its particles are handed to the graphics card a piece at a
# time (Engine._pass). The card's scheduler gives its time to other programs, the desktop's compositor (DWM) first,
# between pieces of work it has been handed, not inside one. A frame handed over whole kept every other program waiting
# for the card up to 49 ms at a time (Gargantua at 4K, on a card whose dxdiag says "Graphics Preemption: Primitive"):
# the desktop stuttered for as long as a video was being made (the owner, 2026-12-20: "the Windows desktop
# will become less and less responsive over time"). In pieces it waits 5.5 ms at most, and a frame takes as long as
# before (Gargantua at 4K: 57 to 62 ms a frame before, 58 after; Voltage 27 to 36, then 28 and 29).
# Every pixel is still drawn once, by the same arithmetic from gl_FragCoord (no pass reads an interpolated value), and
# particles in the order they were, so the picture is the same to the bit. The bands' edges fall on even pixels at
# every frame size the app makes (a 2x2 block of pixels is never split between two of them).
STRIPS = 4
FULL = 6 * STRIPS                                         # the vertices of one full-screen pass: two triangles a band

if sys.platform == "win32":                               # glFlush on the current context: moderngl has finish() (it waits), no flush
    import ctypes
    _flush = ctypes.windll.opengl32.glFlush
else:
    def _flush() -> None:
        pass

_GRID = f"""
    int wfB = gl_VertexID / 6, wfK = gl_VertexID - wfB * 6;   // the band, and the corner of its two triangles
    vec2 wfV = vec2(wfK == 1 || wfK >= 4 ? 1.0 : 0.0, (float(wfB) + (wfK == 2 || wfK == 3 || wfK == 5 ? 1.0 : 0.0)) / {float(STRIPS)});
    gl_Position = vec4(wfV * 2.0 - 1.0, 0.0, 1.0);"""

_VERT = "#version 330 core\nvoid main(){" + _GRID + "\n}"

# Optional light particles. One program for both draws so that motion blur, the
# song clock and all texture bindings agree down to the sub-sample. The first
# FULL vertices are the usual full-screen pass. The others emit light only.
_POINT_VERT = """
flat out vec4 wfSpot;
void main(){
    wfSpot = vec4(0.0);
    gl_PointSize = 1.0;
    if(gl_VertexID < """ + str(FULL) + "){" + _GRID + """
        return;
    }
    vec2 p;
    float radius;
    vec3 light;
    particle(gl_VertexID - """ + str(FULL) + """, p, radius, light);
    if(!(radius > 0.0) || any(isnan(p)) || any(isinf(p)) || any(isnan(light)) || any(isinf(light))){
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
        return;
    }
    // Broaden subpixel Gaussians for the pixel aperture, conserving their flux.
    float r = min(radius * 0.5 * u_res.y, 14.0);
    float w = sqrt(r * r + 0.30);
    gl_PointSize = ceil(4.5 * w);
    gl_Position = vec4((p * u_res.y - 2.0 * u_jitter) / u_res, 0.0, 1.0);
    wfSpot = vec4(clamp(light * (r * r / (w * w)), 0.0, 64.0), gl_PointSize / w);
}"""

_FOOT = """
#ifdef WF_PARTICLES
flat in vec4 wfSpot;
#endif
out vec4 o_color;
void main(){
#ifdef WF_PARTICLES
    if(wfSpot.w > 0.0){
        vec2 v = (gl_PointCoord - 0.5) * wfSpot.w;
        o_color = vec4(wfSpot.rgb * exp(-dot(v, v)) * u_weight, 0.0);
        return;
    }
#endif
    vec2 fc = gl_FragCoord.xy + u_jitter;
    vec4 c = scene((fc - 0.5 * u_res) / (0.5 * u_res.y), fc / u_res);
    if (any(isnan(c)) || any(isinf(c))) c = vec4(0.0);   // one NaN pixel is a black square after bloom
    o_color = clamp(c, 0.0, 64.0) * u_weight;            // cap fireflies
}"""


def scene_meta(scene_id: str) -> dict:
    """A scene's metadata is the JSON inside its leading /* meta {...} */ comment, so adding a
    scene means adding one file: there is no registry to keep in sync."""
    src = (SH / "scenes" / f"{scene_id}.glsl").read_text(encoding="utf-8")
    m = re.search(r"/\*\s*meta\s*(.*?)\*/", src, re.S)
    try:
        meta = {"id": scene_id, **(json.loads(m.group(1)) if m else {})}
    except json.JSONDecodeError as e:
        raise ValueError(f"{scene_id}: its meta comment is not valid JSON ({e})") from None
    # "backdrop": the look spreads the cover across the frame behind it, so a song's own "fit" and "brightness" change it
    # (cover.framing; the brightness through art_soft): a channel look's backdrop picture, or a world that draws the cover
    # with cover_stage or reads u_cover_fit. Worked
    # out here, so a new look needs no word of it.
    meta.setdefault("backdrop", meta.get("disc_art") == "emblem" or "cover_stage(" in src or "u_cover_fit" in src)
    return meta


_SKIPPED: set = set()


def manifest() -> dict:
    """{id: meta} for every pickable scene: shaders/scenes/*.glsl minus files starting with "_". A scene whose meta is
    broken is left out (and named once on stderr, which the app keeps in engine.log): one unfinished scene must not
    stop every song from being listed. check_scenes() names it as an error, and CI and a release refuse it."""
    out, pals = {}, palettes()
    for p in sorted((SH / "scenes").glob("*.glsl")):
        if p.stem.startswith("_"):
            continue
        meta, problems = _checked(p.stem, pals)
        if not problems:
            out[p.stem] = meta
        elif p.stem not in _SKIPPED:
            _SKIPPED.add(p.stem)
            print(f"scene left out: {'; '.join(problems)}", file=sys.stderr)
    return out


# What a scene's "roles" may hold (docs/SCENES.md section 1). "pick": a new world that is only used when it is picked
# by name (the app's Pick gallery) until the owner moves it to "main", where "Fits each song" can choose it. "test": in
# testing, not in the app at all (no gallery, no render); the preview tool still draws it.
ROLES = {"main", "drop", "pick", "test", "optin", "legacy", "circle"}


def _checked(stem: str, pals: dict) -> tuple[dict, list[str]]:
    """A scene's meta and what is wrong with it (nothing: []). The one test for both the scenes the engine lists
    (manifest) and the check before a release (check_scenes): what CI would refuse never reaches the app either."""
    if stem != stem.lower():                                   # a look is asked for in lower case (looks.resolve)
        return {}, [f"{stem}: a scene's file name must be lower case"]
    try:
        meta = scene_meta(stem)
        missing = [k for k in ("title", "family", "roles", "energy", "demo_palette") if k not in meta]
        if missing:
            return meta, [f"{stem}: meta lacks {', '.join(missing)}"]
        # The app reads title and family as text and energy as a number: another type empties its whole list.
        wrong = [k for k in ("title", "family", "demo_palette") if not isinstance(meta[k], str) or not meta[k]]
        if not isinstance(meta["energy"], (int, float)) or isinstance(meta["energy"], bool):
            wrong.append("energy")
        if wrong:
            return meta, [f"{stem}: meta {', '.join(wrong)} must be text (energy: a number 1 to 3)"]
        bad = []
        if not isinstance(meta["roles"], list) or not meta["roles"] or not set(meta["roles"]) <= ROLES:
            bad.append(f"{stem}: roles {meta['roles']} must be some of {', '.join(sorted(ROLES))}")
        if meta["demo_palette"] not in pals:
            bad.append(f"{stem}: demo_palette {meta['demo_palette']!r} is not in palettes.json")
        count = meta.get("particles", 0)
        if type(count) is not int or not 0 <= count <= 2_000_000:
            bad.append(f"{stem}: particles must be a whole number from 0 to 2000000")
        mood = meta.get("mood", (0.5, 0.5))
        if len(mood) != 2 or not all(0.0 <= float(v) <= 1.0 for v in mood):
            bad.append(f"{stem}: mood must be [energy, brightness], each 0..1, not {mood}")
        disc_spec(meta)
        return meta, bad
    except (ValueError, TypeError) as e:
        return {}, [str(e) if str(e).startswith(stem) else f"{stem}: {e}"]


def check_scenes() -> list[str]:
    """Everything wrong with the scenes' meta, one sentence each; [] when all are fine. Needs no GPU, so CI runs it on
    every push and a release runs it before building. (tests/acceptance.py also compiles and draws every scene.)"""
    bad, pals = [], palettes()
    for p in sorted((SH / "scenes").glob("*.glsl")):
        if not p.stem.startswith("_"):
            bad += _checked(p.stem, pals)[1]
    return bad


# The disc system (docs/ART_DIRECTION.md section 3). A world's meta may set "disc", "rings" and
# "ring_fx"; these are the defaults: a big centred disc that accepts every ring style.
DISC = (0.0, 0.0, 0.36)                                   # centre x, y and resting radius, p units
RINGS = ("bars", "wave", "dots", "scope", "spikes")       # ring styles, without the circle_ prefix
RING_FX = dict(shade=0.6, rays=1.0, dust=1.0, shock=1.0, rim=1.0, reach=1.0, pulse=1.0)


def disc_spec(meta: dict) -> tuple[tuple, list, dict]:
    """(disc, rings, fx) of a world's meta with the defaults filled in. Raises ValueError on a
    malformed value, an unknown ring style or an unknown ring_fx key, naming the scene."""
    sid = meta.get("id", "?")
    disc = tuple(float(v) for v in meta.get("disc", DISC))
    if len(disc) != 3 or disc[2] <= 0:
        raise ValueError(f"{sid}: meta 'disc' must be [x, y, radius] with radius > 0, not {meta.get('disc')}")
    rings = list(meta.get("rings", RINGS))
    missing = [r for r in rings if not (SH / "scenes" / f"circle_{r}.glsl").is_file()]
    if not rings or missing:
        raise ValueError(f"{sid}: meta 'rings' names ring styles that do not exist: {missing or 'empty list'}")
    extra = set(meta.get("ring_fx", {})) - set(RING_FX)
    if extra:
        raise ValueError(f"{sid}: unknown ring_fx keys {sorted(extra)}; known: {', '.join(RING_FX)}")
    return disc, rings, {**RING_FX, **{k: float(v) for k, v in meta.get("ring_fx", {}).items()}}


def hit_gain(energy: float, drop: float) -> float:
    """How big the moment is, 0..1: what every kick reaction is multiplied by. Almost nothing in a
    quiet passage, a quarter in a loud groove, everything inside a drop. The only copy of this
    ramp; Engine.frame multiplies it by the song's own size (Engine.song) and the shaders get the
    product as u_big."""
    t = min(max((energy - 0.35) / 0.55, 0.0), 1.0)
    return 0.04 + 0.22 * t * t * (3.0 - 2.0 * t) + 0.74 * drop


def song_gain(mood) -> float:
    """A whole song's size, 0.35..1, from its place on the catalogue's energy scale (mood.place):
    a calm song's drop is not an intense song's drop. 1 when the mood is not known."""
    return 1.0 if not mood else 0.35 + 0.65 * float(mood[0])


def song_soft(mood) -> float:
    """How smooth a song's hits are drawn, 0..1, from its place on the catalogue's energy scale: a
    calm song's beats are slow broad swells of light, an intense song's are crisp rings. 0 when the
    mood is not known. (The owner: "songs without any kick drums or punchy bass can have smoother
    rings to reflect the smoother bass and beats", "visuals should match mood/energy".)"""
    if not mood:
        return 0.0
    t = min(max((float(mood[0]) - 0.12) / 0.43, 0.0), 1.0)
    return 1.0 - t * t * (3.0 - 2.0 * t)


HITS = 8                                                  # rings the shaders can be handed each frame (u_hits)
RUN_GAP = 0.25                                            # a kick closer than this to the next one is drawn quicker (hit_table)
DIP = 0.15                                                # the badge's wind-up before a beat kick in a groove or a drop: this share of that kick's swell
DIP_LEAD = 0.07                                           # ... eased in over this long before the kick (dip_at)


def soft_drop_start(f: Features, i: int) -> int | None:
    """The first frame of the drop that began last at or before frame i when it is a soft one (no ring); None when it is
    a main drop, or before the first drop. In frames, the drops' own (analyze.events_of: each on its nearest frame): a
    start kept in seconds and rounded up (2:24.867 is frame 8692, 144.8667 s) came after its own first frame, which then
    flashed in full (the owner, of a soft drop added to Unseen (Halloween Edition): "extra flashy")."""
    starts = [(a, main) for a, _, main in events_of(f) if a <= i]
    if not starts:
        return None
    a, main = max(starts)
    return None if main else a


def ring_drops(f: Features) -> list:
    """The frames of the drops that get a ring: the song's main drops, each on the very frame its impact is on
    (analyze.events_of). Which drops are main is decided where the drops are found (analyze._drops_from: a drop after
    at least 8 s of other music, or after its own pre-drop), or by the owner's list (config.toml [drops]). A soft drop,
    the same drop back after a short break, a pre-drop, a step up inside a drop, has its flash and no ring. The 38 songs
    have 0 to 3 main drops each."""
    return sorted({a for a, _, main in events_of(f) if main})


def _smooth(t):
    t = np.clip(t, 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def hit_table(f: Features, song: float = 1.0, soft: float = 0.0, ring_soft: float = 0.0) -> np.ndarray:
    """[m, 8] float32, one row per drum hit of the song (Features.hits): frame, amp, ring, soft, size, zoom, snap, wind.

    amp  : what the hit is worth to the light (u_kick: the glow, the bloom pump, the colour fringe, each
           world's flares), 0..1: its kick's jump (the low end's rise against the song's heaviest kicks; a snare,
           a clap or a stab nothing). It used to be every hard hit at full strength; the owner: "the brightness
           hits should follow the same logic as the badge zoom hits", and "less intense normal kick brightness
           changes". It keeps the jump alone: zoom's beat weighting below is the camera's, not the light's.
    ring : how bright its ring is, and for all rows but one per main drop that is 0. A song has one big
           ring per main drop (ring_drops), born on the very frame of the drop's impact, as bright as the song
           is big: on the hit on that frame when there is one (the finder starts a drop on its kick, to the
           frame), else on a row of its own there (frame, light, ring, softness and size only: no camera kick,
           no push, no badge pulse; a drum within 0.05 s lends it its softness and keeps its own time and
           weight). Every other hit is brightness only: u_kick's work (the glow round the disc, the bloom,
           each world's own flares). The owner got there in four steps: rings on every kick were "too much"
           outside drops; faint ones were still "distracting"; bright ones on every hard hit of a drop were too
           many; "we should only have one big kick ring per drop ... and make sure it plays on an actual kick
           on the drop, sometimes it plays on a sound before the actual drop". It used to go to the strongest
           hit within 0.05 s, one or two frames off a pinned drop's impact (14 of 76 main drops).
    soft : how smooth the hit is drawn, 0 crisp .. 1 a slow broad swell: a hit without punch is
           soft, and so is every hit of a calm song (song_soft). The hit that carries a drop's ring is
           at least as soft as ring_soft asks (a world's meta "ring_soft": its ring slow and broad, its
           kicks as crisp as the song's. Eclipse, skyline: "softer and slower, similar to the clouds one").
    size : 1.8 for the drop's ring (it goes that much further than x = 1), else 1.
    zoom : what the hit is worth to the camera (the zoom-in, the badge's swell, a flying world's push), 0..1. Only a
           kick moves it (a low-end jump of 6 dB or more; a snare, a clap or a synth stab is nothing), on a sliding
           scale: its strength is 45 % its jump (the low end's rise over what was sounding, against the song's
           heaviest kicks) and 55 % how loud its low end is against the song's loudest kicks, and a kick on the
           song's beat (_beat_grid) weighs 0.4 + 0.6 strength, one off it (a fill, a ghost note) 0.85 strength.
           The jump alone made a kick out of a pause (15-21 dB) the only one to show: a kick in a steady beat rises
           7-12 dB over the one before and weighed a fifth of it. The owner: "beat kicks are arguably more
           important for the zoom kick force feeling. the songs loudest kicks should be the biggest for sure, but a
           sliding scale"; before that, "lighter beats shouldn't have the same weight as heavier beats".
    snap : how long the camera's kick lasts, as a share of the usual: 1, or less for a kick the next one follows within
           RUN_GAP (down to a fifth at a run's quickest), so that in a run of kicks (a double bass drum, a fill) the
           camera comes back between them and every kick shows at its full weight. The light keeps its usual length,
           so a run is a steady glow, not a flicker (at most 3 flashes a second).
    wind : 1 when the badge may wind up before this kick (dip_at): a kick on the beat with room before it (the camera's
           kick before it at least RUN_GAP earlier); else 0."""
    H = getattr(f, "hits", None)
    H = np.zeros((0, 4), np.float32) if H is None else np.asarray(H, np.float32)
    if H.shape[1] < 4:
        H = np.concatenate([H, np.ones((len(H), 4 - H.shape[1]), np.float32)], axis=1)
    opens = np.zeros(len(H), bool)
    alone = []                                                  # (frame, punch) of a ring with no hit on its frame
    for fa in ring_drops(f):
        exact = np.flatnonzero(H[:, 0] == fa) if len(H) else []
        if len(exact):
            opens[exact[np.argmax(H[exact, 1])]] = True
        else:
            near = np.flatnonzero(np.abs(H[:, 0] - fa) <= 0.05 * f.fps) if len(H) else []
            alone.append((fa, float(H[near[np.argmax(H[near, 1])], 2]) if len(near) else 1.0))
    ring_w = 1.25 * (0.45 + 0.55 * song)
    rings = np.array([[fa, 1.0, ring_w, 1.0 - p * (1.0 - 0.8 * max(soft, ring_soft)), 1.8, 0.0, 1.0, 0.0] for fa, p in alone],
                     np.float32).reshape(-1, 8)
    if not len(H):
        return rings
    tab = _hit_rows(f, H, opens, song, soft, ring_soft, ring_w)
    if len(rings):                                              # in time order; a ring's row never shares a hit's frame
        tab = np.concatenate([tab, rings])
        tab = tab[np.argsort(tab[:, 0], kind="stable")]
    return tab


def _hit_rows(f, H, opens, song, soft, ring_soft, ring_w) -> np.ndarray:
    """hit_table's rows of the drum hits themselves (H: Features.hits), the hits that carry a drop's ring marked (opens).
    Every decision about a hit (on the beat or not, a kick under the bass, how heavy, a run, room for a wind-up) is made
    from its own moment (Features.hit_ticks, at FINE) and the analysis' own 60 Hz bass, so it is the same at every frame
    rate; only where it lands and how its easing is sampled are the video's (docs/AUDIO_TIMING_REVIEW.md 4)."""
    fr, punch, kk = H[:, 0], H[:, 2], H[:, 3].copy()
    ticks = getattr(f, "hit_ticks", None)
    exact = ticks is not None and len(ticks) == len(H)
    t = np.asarray(ticks, np.float64) / FINE if exact else fr / f.fps     # each hit's moment (an older analysis: its frame's)
    heavy = max(0.65, float(np.percentile(kk[kk > 0], 90))) if (kk > 0).any() else 0.65   # the song's heavy kicks (at least a 9.5 dB jump)
    beats = getattr(f, "beats", None)                           # the song's beat (analyze.picture_beats), the same at every fps
    if not isinstance(beats, Beats):                            # an analysis without one: from its own hits
        beats = beat_map(H, f.fps)
    off = beats.offset(t)
    # Where the beat is not known (no steady tempo, or a stretch of a moving one with no clear beat: NaN) every kick
    # counts as on it, as Beats.on has it.
    on = np.ones(len(H), bool) if off is None else ~(np.abs(off) >= 0.05)
    # A kick under a loud bass: on the beat, its 90-250 Hz punch rising at least 15 dB and dying at least 12 within
    # 0.2 s (analyze._hits attack, decay), though the low band hardly rises. Weighed by its punch on the kick column's
    # scale: 15 dB the least, 30 dB as a 13 dB jump. Off the beat a punch like that is as often a bass stab: not counted.
    if H.shape[1] >= 6:
        hidden = (kk <= 0) & on & (H[:, 4] >= 15.0) & (H[:, 5] >= 12.0)
        kk[hidden] = 0.40 + 0.50 * np.clip((H[hidden, 4] - 15.0) / 15.0, 0.0, 1.0)
    jump = np.clip((kk - 0.40) / (heavy - 0.40), 0.0, 1.0)
    # How loud the kick's low end is: the bass level's peak in the 0.1 s from the kick, against the song's loudest kicks.
    heard = getattr(f, "_heard", None)
    if exact and heard is not None:                             # the shared analysis' own: at RATE, from each hit's tick
        bass, at, span = np.asarray(heard.s["bass"], np.float64), frames_at(ticks, FINE, RATE), max(1, round(0.1 * RATE))
    else:
        bass = np.asarray(f.s["bass"], np.float64) if "bass" in getattr(f, "s", {}) else np.ones(1)
        at, span = fr.astype(np.int64), max(1, round(0.1 * f.fps))
    peak = np.array([bass[min(int(a), len(bass) - 1):min(int(a), len(bass) - 1) + span].max() for a in at])
    ref = float(np.percentile(peak[kk > 0], 95)) if (kk > 0).any() else 1.0
    loud = np.clip(peak / max(ref, 1e-6), 0.0, 1.0)
    strength = 0.45 * jump + 0.55 * loud
    zoom = np.where(kk > 0, np.where(on, 0.40 + 0.60 * strength, 0.85 * strength), 0.0)
    # A run of quick kicks (under 0.2 s apart, three or more: a double bass drum) is played evenly, but each kick's low
    # end rises little over the tail of the one before, so it measures light. In a run every kick is at least 60 % of the
    # run's strongest, so all of them are seen: the camera's weights, and the light's as they always were.
    for w in (zoom, jump):
        kicks = np.flatnonzero(w > 0)
        if len(kicks) > 2:
            cut = np.flatnonzero(np.diff(t[kicks]) >= 0.2) + 1
            for run in np.split(kicks, cut):
                if len(run) >= 3:
                    w[run] = np.maximum(w[run], 0.6 * w[run].max())
    amp = np.where(opens, 1.0, jump)                          # the light: the kicks by their jump; a drop's first is full
    snap = np.ones(len(fr))
    kicks = np.flatnonzero(zoom > 0)                          # the camera's kicks
    if len(kicks) > 1:
        snap[kicks[:-1]] = np.clip(np.diff(t[kicks]) / RUN_GAP, 0.2, 1.0)
    wind = np.zeros(len(fr))
    if len(kicks):
        room = np.concatenate([[np.inf], np.diff(t[kicks])]) >= RUN_GAP
        wind[kicks] = (on[kicks] & room).astype(np.float64)
    ring = np.where(opens, ring_w, 0.0)
    sm = 1.0 - punch * (1.0 - 0.8 * soft)
    sm = np.where(opens, np.maximum(sm, 1.0 - punch * (1.0 - 0.8 * max(soft, ring_soft))), sm)
    return np.stack([fr, amp, ring, sm, np.where(opens, 1.8, 1.0), zoom, snap, wind], axis=1).astype(np.float32)


def kick_push(tab: np.ndarray, f: Features, song: float = 1.0) -> np.ndarray:
    """How far the kicks have pushed a flying camera, per frame (u_kick_push): the badge's swell (hits_at's camera
    impulse: each kick as heavy as it is against the song's heaviest, a snare, a clap or a stab nothing), times how big
    the moment is as the badge takes it (0.25 + 0.75 big: a quarter in a calm part, all of it in a drop), added up over
    the song, in seconds of full swell. A world that flies on adds it to its travel: a quick surge on each kick that
    eases off as the badge settles, weighty in a drop and light in a calm part (the owner, of Nebula: "biased towards
    the kicks and beats like the badge, so it feels weighty"; a step on every bass onset jolted in calm parts)."""
    n, fps = f.n, f.fps
    zoom = np.zeros(n)
    for fr, _amp, _ring, sm, _size, zw, snap, _wind in tab:
        if zw <= 0:
            continue
        a, b = max(int(np.ceil(fr)), 0), min(n, int(fr + 2.2 * fps) + 1)
        if a >= b:
            continue
        age = (np.arange(a, b) - fr) / fps
        tz, tauz = 0.09 * sm * snap, (0.18 + 0.20 * sm) * snap          # as hits_at: the camera's rise and fall
        rise = np.where(age >= tz, 1.0, _smooth((age + 1.0 / fps) / (tz + 1.0 / fps)))
        np.maximum(zoom[a:b], zw * rise * np.exp(-np.maximum(age - tz, 0.0) / tauz), out=zoom[a:b])
    e, d = np.asarray(f.s["energy"], np.float64)[:n], np.asarray(f.s["drop"], np.float64)[:n]
    big = song * (0.04 + 0.22 * _smooth((e - 0.35) / 0.55) + 0.74 * d)    # hit_gain, for every frame
    return (np.cumsum(zoom[:len(big)] * (0.25 + 0.75 * big)) / fps).astype(np.float32)


def hits_at(tab: np.ndarray, i: int, fps: int, hold: float = 0.0) -> tuple[float, np.ndarray, float]:
    """What the drum hits amount to at frame i: the kick impulse (u_kick), the rows of u_hits
    ([HITS, 4]: seconds since the hit, its ring's brightness, how soft, its size; newest first) and the
    camera's impulse (the same shape, from each hit's zoom: only kicks, as heavy as they are).
    A crisp hit's impulse jumps to its amp and decays in 0.18 s; a soft one swells over a tenth of
    a second and takes twice as long to go.
    hold: a world whose drop sends something further than a ring goes (meta "ring_hold", seconds: Cymatics' wave
    train, which must leave the frame) keeps the newest drop's row that long, after the others. 0: as always."""
    rows = np.zeros((HITS, 4), np.float32)
    rows[:, 0] = 99.0
    k1 = int(np.searchsorted(tab[:, 0], i, side="right")) if len(tab) else 0
    kick, zoom, n = 0.0, 0.0, 0
    for fr, amp, ring, sm, size, zw, snap, _wind in tab[max(0, k1 - 40):k1][::-1]:
        age = (i - fr) / fps
        if age > 2.2:
            break
        ta, tau = 0.09 * sm, 0.18 + 0.20 * sm
        rise = 1.0 if age >= ta else float(_smooth((age + 1.0 / fps) / (ta + 1.0 / fps)))
        env = rise * float(np.exp(-max(age - ta, 0.0) / tau))
        kick = max(kick, float(amp) * env)
        if zw > 0:                                        # the camera's: as long as the room before the next kick allows
            tz, tauz = ta * snap, tau * snap
            risez = 1.0 if age >= tz else float(_smooth((age + 1.0 / fps) / (tz + 1.0 / fps)))
            zoom = max(zoom, float(zw) * risez * float(np.exp(-max(age - tz, 0.0) / tauz)))
        if ring > 0.003 and n < HITS and age < 1.25 * size:
            rows[n] = (age, ring, sm, size)
            n += 1
    if hold > 0.0 and n < HITS and k1:
        newest = np.flatnonzero(tab[:k1, 2] > 0.003)              # the drop rows (no other row has a ring)
        if len(newest):
            fr, _amp, ring, sm, size = tab[newest[-1], :5]
            age = (i - fr) / fps
            if age < hold and not (rows[:n, 0] == np.float32(age)).any():
                rows[n] = (age, ring, sm, size)
    return kick, rows, zoom


def dip_at(tab: np.ndarray, i: int, fps: int, weights: np.ndarray | None = None) -> float:
    """How far the badge winds up before the next kick at frame i, 0..1 (times that kick's camera weight): over the
    DIP_LEAD before a kick it may wind up before (hit_table's wind) it eases in, and on the kick's frame the swell starts
    from there. The contraction before the hit makes the hit read stronger without making it bigger (the owner: "have it
    contract a tiny bit beforehand for that noticeability", "for grooves and drops sequences"). The caller scales it by
    how loud the part is (Engine.scalars: grooves and drops only)."""
    if not len(tab):
        return 0.0
    k = int(np.searchsorted(tab[:, 0], i, side="right"))
    for fr, _amp, _ring, _sm, _size, zw, _snap, wind in tab[k:k + 6]:
        lead = (fr - i) / fps
        if lead > DIP_LEAD:
            return 0.0
        if zw > 0:
            if wind <= 0.5:
                return 0.0
            if weights is not None:
                j = int(fr)
                if weights[max(0, j - int(RUN_GAP * fps) + 1):j].any():
                    return 0.0                       # a recovered kick needs room to settle
                zw = weights[j]                      # a held note gets no wind-up
            return float(zw * _smooth(1.0 - lead / DIP_LEAD))
    return 0.0


def disc_radius(r0: float, pulse: float, u: dict) -> float:
    """The disc's radius this frame: it swells with the bass and the kick, as much as the moment
    is big (u["big"], hit_gain; 1 when absent). The only copy of this formula; the shaders get its
    result as u_disc.z."""
    swell = 0.045 * u["bass"] + 0.035 * u.get("zoom", u["kick"])
    if "badge" in u:
        swell += u["loud_part"] * (u["badge"] - swell)
    swell -= 0.035 * DIP * u.get("dip", 0.0)
    return r0 * (1.0 + pulse * swell * (0.25 + 0.75 * u.get("big", 1.0)))


def cover_px(h: int, *scenes) -> int:
    """Diameter in pixels to build the cover sprite at (cover.sprite) for a frame `h` pixels high:
    the largest resting disc of the given worlds, plus room for the pulse."""
    r = max([s.disc[2] for s in scenes if s is not None] or [DISC[2]])
    return max(8, int(np.ceil(r * h * 1.06)))


CLOCK_AGO = 33                                             # u_clock_ago: a look's clock now and at 32 moments before, 8 history rows apart
FLOW_SLOWEST = 0.4                                         # the musical clock's pace in a calm passage (analyze: 0.4 + 1.2 x energy)


def clock(f: Features, pace=None) -> np.ndarray:
    """A look's own clock at every frame (u_clock): what its travelling things move on. Without a pace (scene meta
    "clock") it is the musical clock (u_flow). With pace [a, b, c] it runs at a + b x the musical clock's pace while
    the song is not in a drop (that clock runs 0.4 in a calm passage, 1.6 in the hardest), and at c inside a drop,
    easing from one to the other as the drop comes and goes. The pace is summed, never multiplied into the time: a
    clock made that way cannot jump or run backwards when the music changes."""
    flow = f.s["flow"].astype(np.float64)
    if not pace:
        return flow
    a, b, c = (float(v) for v in pace)
    rate = np.gradient(flow) * f.fps if len(flow) > 1 else np.full(len(flow), FLOW_SLOWEST)
    k = _smooth(f.s["drop"].astype(np.float64))
    return np.cumsum(((a + b * rate) * (1.0 - k) + c * k) / f.fps)


def clock_ago(w: np.ndarray, i: int, fps: int, slowest: float) -> np.ndarray:
    """How far the clock `w` (one value a frame) stood behind frame i's, at CLOCK_AGO moments: frame i's own and every
    8 rows of the spectrum's history (2/15 s) before it, back through its 4.27 s. u_clock_ago: with it a shader finds
    how long ago something that travels on the clock set out (common.glsl clock_age), and so the sound of that moment.
    Before the song's first frame the clock ran at its slowest, as it does in silence."""
    at = i - np.arange(CLOCK_AGO) * (HIST / (CLOCK_AGO - 1)) * fps / RATE       # those moments, in this video's frames
    k = np.clip(at, 0.0, len(w) - 1.0)
    lo = np.floor(k).astype(int)
    hi = np.minimum(lo + 1, len(w) - 1)
    then = w[lo] + (w[hi] - w[lo]) * (k - lo) + slowest * np.minimum(at, 0.0) / fps
    return w[min(i, len(w) - 1)] - then


def hex_to_linear(colors: list[str]) -> np.ndarray:
    """["#rrggbb", ...] -> [n, 3] float32 linear rgb, the form Engine.frame takes."""
    return (np.array([[int(h[i:i + 2], 16) for i in (1, 3, 5)] for h in colors], np.float32) / 255.0) ** 2.2


def palette_hex() -> dict:
    """palettes.json as it is: {name: ["#rrggbb" x 5]}, background to hot accent."""
    return json.loads((ROOT / "palettes.json").read_text(encoding="utf-8"))


def palettes() -> dict:
    """palettes.json as {name: [5, 3] float32 linear rgb}."""
    return {k: hex_to_linear(v) for k, v in palette_hex().items()}


def _halton(i: int, b: int) -> float:
    f, r = 1.0, 0.0
    while i:
        f /= b
        r += f * (i % b)
        i //= b
    return r


def _set(prog, **kw):
    """Set uniforms, silently skipping ones the GLSL compiler optimised away."""
    for k, v in kw.items():
        m = prog.get(k, None)
        if m is not None:
            m.value = v


class Scene:
    def __init__(self, eng: "Engine", meta: dict):
        self.id, self.meta = meta["id"], meta
        self.feedback = bool(meta.get("feedback"))
        self.post = {**POST, **meta.get("post", {})}
        self.kick_light = float(meta.get("kick_light", KICK_LIGHT))
        self.disc, self.rings, self.fx = disc_spec(meta)
        src = (SH / "scenes" / f"{self.id}.glsl").read_text(encoding="utf-8")
        self.particles = meta.get("particles", 0)
        pre = "#version 330 core\n" + eng.common + "\n"
        vertex = _VERT
        if self.particles:
            pre += "#define WF_PARTICLES\n"
            vertex = pre + "#define WF_VERTEX\n#line 1\n" + src + _POINT_VERT
        try:
            self.prog = eng.ctx.program(vertex_shader=vertex, fragment_shader=pre + "#line 1\n" + src + _FOOT)
        except moderngl.Error as e:
            raise RuntimeError(f"scene '{self.id}' failed to compile (line numbers are for {self.id}.glsl):\n{e}") from None
        _set(self.prog, u_spec=0, u_wave=1, u_prev=2, u_art=3, u_noise=4, u_ring=5, u_memory=6)
        self.remembers = "u_memory" in self.prog or "u_grown" in self.prog      # the whole song so far (stviz/growth.py)
        self.flies = "u_strokes" in self.prog                                   # its wings beat on the kicks (stviz/wingbeat.py)
        self.discharge = self.prog.get("u_discharge", None)
        self.vao = eng.ctx.vertex_array(self.prog, [])
        self.tex = [eng._target(eng.w, eng.h) for _ in range(2 if self.feedback else 1)]
        self.fbo = [eng.ctx.framebuffer(t) for t in self.tex]
        self.cur = 0

    def reset(self):
        """Clear feedback history (call when a feedback scene comes back on screen)."""
        for f in self.fbo:
            f.clear()


class Engine:
    def __init__(self, width: int, height: int, samples: int = 4, shutter: float = 0.5):
        """samples: jittered sub-frames averaged per output frame (anti-aliasing + motion blur).
        shutter: fraction of the frame interval the sub-frames are spread over (0.5 = 180 degrees)."""
        self.w, self.h, self.samples, self.shutter = width, height, samples, shutter
        c = self.ctx = moderngl.create_standalone_context(require=330)
        self.common = (SH / "lib" / "common.glsl").read_text(encoding="utf-8")

        self.spec = c.texture((N_BANDS, HIST), 1, dtype="f1")
        self.wave = c.texture((WAVE_N, 1), 2, dtype="f4")
        self.spec.repeat_x = self.spec.repeat_y = self.wave.repeat_x = self.wave.repeat_y = False
        self.spec.filter = (moderngl.LINEAR_MIPMAP_LINEAR, moderngl.LINEAR)   # mipmapped for specSoft(); spec() and specAt() read level 0
        rng = np.random.default_rng(7)
        self.noise = c.texture3d((64, 64, 64), 4, rng.integers(0, 256, 64 ** 3 * 4, dtype=np.uint8).tobytes())
        self.black = c.texture((1, 1), 4, bytes(4))
        self.art, self.has_art, self.overlay, self.cover = self.black, 0.0, self.black, self.black
        self.drop_art = None                              # behind the drop scene, when it shows another picture than the main one

        self.mips = []                                    # bloom pyramid, half res downwards
        mw, mh = width // 2, height // 2
        while mh >= 16 and len(self.mips) < 7:
            t = self._target(mw, mh)
            self.mips.append((t, c.framebuffer(t)))
            mw, mh = mw // 2, mh // 2
        self.out = c.framebuffer(c.texture((width, height), 4))

        def post(name):
            p = c.program(vertex_shader=_VERT, fragment_shader=(SH / "post" / name).read_text(encoding="utf-8"))
            return p, c.vertex_array(p, [])
        self.p_down, self.v_down = post("down.glsl")
        self.p_up, self.v_up = post("up.glsl")
        self.p_comp, self.v_comp = post("composite.glsl")
        _set(self.p_down, u_a=0, u_b=1, u_r=2)
        _set(self.p_comp, u_a=0, u_b=1, u_bloom=2, u_overlay=3, u_cover=4, u_r=5, u_l0=6, u_l1=7, u_l2=8)
        self.lyrics = None                                # a lyrics.Track: drawn in the final pass when set
        self.layout = (0.0, 1.0)                          # the Default looks' lift and scale (lyrics.LAYOUT when they show)
        self.cover_k = 1.0
        self.badge_light = 0
        self.song = 1.0                                   # the song's size (song_gain): scales every kick reaction
        self.soft = 0.0                                   # how smooth its hits are drawn (song_soft)
        self.hit_soft = 0.0                               # the world's own floor on that, for its hits only (meta "hit_soft")
        self.ring_soft = 0.0                              # and for the drop's ring alone (meta "ring_soft")
        self.ring_hold = 0.0                              # how long the drop's row stays in u_hits (meta "ring_hold", hits_at)
        self.react = {}                                   # config.toml [react]: camera, kick_light, flash multipliers (1 when absent)
        self.cover_fit = 0.0                              # the song's own "fit" (cover.framing): u_cover_fit, how much of the cover cover_stage shows
        self.vignette = 1.0                               # the song's own "vignette": the look's vignette times this (u_vignette_k)
        self.cover_light = 1.0                            # the song's own "brightness" of the cover behind: u_cover_light, backdrop looks only
        self._kl = KICK_LIGHT                             # this frame's kick light: the world's, times [react] kick_light
        self._hitc = None                                 # (features, song, soft, hit_table) of the song being rendered
        self._push = self._badge = None                   # motion curves computed with the hit table
        self._discharge = None                            # optional discharge history, also built once per song
        self._strokes = (None, None)                      # (hit table, wingbeat.strokes) of the song, for a scene that reads u_strokes
        self._growth, self.memory = (None, None), None    # (features, Growth) of the song, and its u_memory: made for a scene that reads them
        self._clocks = (None, {})                         # (features, {scene id: clock()}) of the song being rendered
        self._disc = dict(u_disc=(*DISC[:2], DISC[2]), u_disc0=DISC[2], u_fx=(0.6, 1.0, 1.0, 1.0), u_fx2=(1.0, 1.0, 0.0))

    def _target(self, w, h):
        t = self.ctx.texture((w, h), 4, dtype="f2")
        t.repeat_x = t.repeat_y = False
        return t

    def close(self) -> None:
        """Free the GL context and everything in it. Call once per Engine (one per song)."""
        self.ctx.release()

    def _pass(self, vao, mode, first: int, count: int) -> None:
        """Vertices first .. first + count of vao in STRIPS draws (a scene's full-screen pass: a band each), each handed
        to the card at once (glFlush), so the desktop gets the card between them (see STRIPS). The pieces keep the one
        draw's order, so additive blending sums in the same order: the picture is the same to the bit."""
        step = -(-count // STRIPS)
        for start in range(first, first + count, step):
            vao.render(mode, vertices=min(step, first + count - start), first=start)
            _flush()

    # ------------------------------------------------------------------------------ inputs
    def load(self, scene_id: str) -> Scene:
        return Scene(self, scene_meta(scene_id))      # hidden "_" scenes load too, they are just never picked

    def set_art(self, img) -> None:
        """PIL image behind u_art: the cover's centre square (cover.square), so a world can reflect
        the disc with disc_art(). Any image works; disc_art stretches it to a square."""
        if self.art is not self.black:
            self.art.release()
        self.art, self.has_art = self._art_texture(img), 1.0
        self.set_drop_art(None)

    def set_drop_art(self, img) -> None:
        """The same for the drop scene alone, after set_art. None: it shares the main scene's."""
        if self.drop_art is not None:
            self.drop_art.release()
        self.drop_art = self._art_texture(img) if img is not None else None

    def _art_texture(self, img):
        img = img.convert("RGBA")
        t = self.ctx.texture(img.size, 4, img.tobytes())
        t.build_mipmaps()
        t.filter = (moderngl.LINEAR_MIPMAP_LINEAR, moderngl.LINEAR)
        t.repeat_x = t.repeat_y = False
        return t

    def _frame_texture(self, img):
        assert img.size == (self.w, self.h), "overlay must match the frame size"
        t = self.ctx.texture(img.size, 4, img.convert("RGBA").tobytes())
        t.repeat_x = t.repeat_y = False
        return t

    def set_overlay(self, img) -> None:
        """Title card. PIL RGBA image, frame sized, PREMULTIPLIED alpha, sRGB. Drawn after tone mapping,
        at the opacity frame(overlay=...) gives. The one before it is freed: it may be set every frame."""
        if self.overlay is not self.black:
            self.overlay.release()
        self.overlay = self._frame_texture(img)

    def set_cover(self, sprite) -> None:
        """The album cover as cover.sprite() makes it: square, premultiplied RGBA, the disc filling it
        but for one transparent pixel all round. Drawn after the grade at u_disc (it follows the pulse
        and the kick zoom), times the world's visibility, under the title. Build it at
        cover_px(height, world) pixels; it is mipmapped, so any size works. None: no cover."""
        if self.cover is not self.black:
            self.cover.release()
        self.badge_light = sprite.info.get("badge_light", 0) if sprite is not None else 0
        if self.badge_light == 2:
            left, right = sprite.info["meter_colors"]
            _set(self.p_comp, u_meter_left=left, u_meter_right=right)
        if sprite is None:
            self.cover, self.cover_k = self.black, 1.0
            return
        img = sprite.convert("RGBA")
        assert img.width == img.height, "the cover sprite must be square"
        t = self.ctx.texture(img.size, 4, img.tobytes())
        t.build_mipmaps()
        t.filter = (moderngl.LINEAR_MIPMAP_LINEAR, moderngl.LINEAR)
        t.repeat_x = t.repeat_y = False
        self.cover, self.cover_k = t, (img.width - 2) / img.width

    # ------------------------------------------------------------------------------- frame
    def frame(self, f: Features, i: int, a: Scene, b: Scene | None = None, mix: float = 0.0, *,
              pal: np.ndarray, seed: float, fade: float = 1.0, overlay: float = 0.0,
              circle: Scene | None = None, circle_b: Scene | None = None) -> bytes:
        """Render video frame i. Returns width*height*3 bytes, RGB, top row first.

        a / b / mix : main scene, optional drop scene, and how much of b is on screen (0..1).
                      A scene that is fully off screen is not rendered, except feedback scenes:
                      those keep simulating so they are already alive when they cut in.
        pal         : [5, 3] linear rgb from palettes().   seed: 0..1, constant for the render.
        fade        : global fade to black (intro / outro). overlay: title overlay opacity.
        circle      : the ring layer, a circle_*.glsl scene drawn over a / b (light added, background
                      hidden by alpha), both times the world's alpha ("disc visibility"). It turns
                      into circle_b by mix when there is one.
        The disc (u_disc, u_fx) is the main scene's, lerped toward the drop scene's by mix.
        """
        self.spec.write(f.spec_slab(i).tobytes())
        self.spec.build_mipmaps()
        self.wave.write(f.wave(i).tobytes())
        u = self.scalars(f, i)
        if a.discharge is not None or (b is not None and b.discharge is not None):
            from .voltage import timeline
            if self._discharge is None:
                self._discharge = timeline(f, self._badge[1] if self._badge is not None else f.s["kick"])
            u["discharge"] = self._discharge[i]
        if a.remembers or (b is not None and b.remembers):
            u["grown"] = self._remember(f).at(i, f.fps)
        if a.flies or (b is not None and b.flies):
            if self._strokes[0] is not self._hitc[3]:
                self._strokes = (self._hitc[3], wingbeat.strokes(self._hitc[3], f.fps, f.duration))
            u["strokes"] = wingbeat.at(self._strokes[1], i / f.fps)
        u.update(time=i / f.fps, dt=1.0 / f.fps, dur=f.duration, seed=seed,
                 dflow=float(f.s["flow"][min(i + 1, f.n - 1)] - f.s["flow"][i]),
                 clock=lambda sc: self._clock(f, i, sc))
        # A world may bring a soft drop in gradually (meta "soft_rise", seconds): the drop's light in the world and the
        # engine's flash, bloom, colour fringe and drop zoom swell in over that long, and a build-up lets go over it,
        # where a drop lands in one frame. Nebula (the owner: its soft drop's flash "should be more soft/gradual", "only
        # for nebula"). A main drop lands as it always did.
        rise = float((b or a).meta.get("soft_rise", 0.0))
        fa = soft_drop_start(f, i) if rise > 0.0 else None
        if fa is not None and (i - fa) / f.fps < rise:
            g = float(_smooth((i - fa) / f.fps / rise))
            pre = lambda k: float(f.s[k][max(fa - 1, 0)])                       # the frame before the drop: from
            for k in ("impact", "drop"):                                         # there, not from 0 (a drop just ended
                u[k] = pre(k) + g * (u[k] - pre(k))                              # still glows: no dip before the swell)
            u["build"] = max(u["build"], (1.0 - g) * pre("build"))
            u["big"] = self.song * hit_gain(u["energy"], u["drop"])
        mix = float(mix) if b is not None else 0.0
        self._kl = ((1.0 - mix) * a.kick_light + mix * (b or a).kick_light) * float(self.react.get("kick_light", 1.0))
        self._disc = self._disc_uniforms(a, b or a, mix, u)
        if self.layout != (0.0, 1.0) and a.meta.get("disc_art") == "emblem":   # lyrics: the figure makes room under it
            lift, s = self.layout
            x, y, r = self._disc["u_disc"]
            self._disc["u_disc"], self._disc["u_disc0"] = (x * s, y * s + lift, r * s), self._disc["u_disc0"] * s
        if circle is not None and circle_b is not None and mix > 0.001:           # first: a world may mirror it (u_ring)
            tr = circle.tex[0]
            circle.fbo[0].clear()
            if mix < 0.999:
                self._paint(circle, u, pal, circle.fbo[0], self.black, share=1.0 - mix)
            self._paint(circle_b, u, pal, circle.fbo[0], self.black, share=mix)
        else:
            tr = self._draw(circle, u, pal) if circle is not None else None
        ta = self._draw(a, u, pal, tr) if mix < 0.999 or a.feedback else None
        tb = self._draw(b, u, pal, tr, self.drop_art) if b is not None and (mix > 0.001 or b.feedback) else None
        P = {k: (1 - mix) * a.post[k] + mix * (b or a).post[k] for k in POST}
        # feedback scenes keep simulation state in alpha: for them visibility is 1
        sa, sb = (a, b or a) if ta is not None else (b, b)
        vis_use = (0.0 if sa.feedback else 1.0, 0.0 if sb.feedback else 1.0)
        # An opaque ring hides the scene under the badge. Each world can
        # use that space for its own light map, even through a crossfade.
        lit = tr is not None and self.badge_light != 0
        # (a Default look with "disc_meter" uses it only for the badge's own equalizer: cover.dress, common.glsl meter)
        u["disc_light"] = tuple(float(lit and bool(s.meta.get("disc_light") or (self.badge_light == 2 and s.meta.get("disc_meter"))))
                                for s in (sa, sb))
        return self._finish(ta or tb, tb or ta, mix, P, u, fade, overlay, i, tr, vis_use)

    def scalars(self, f: Features, i: int) -> dict:
        """Frame i's values as the engine hands them to the shaders: the analysis' scalars, with the
        kick impulse rebuilt from the drum hits, the camera zoom, the badge's own movement
        in loud passages, how big the moment is ("big") and the hits themselves ("hits", "soft")."""
        u = f.scalars(i)
        c = self._hitc
        hs = max(self.soft, self.hit_soft)                  # a world may draw every hit softer than the song asks (its rings slower, broader)
        if c is None or c[0] is not f or c[1:3] != (self.song, (hs, self.ring_soft)):
            table = hit_table(f, self.song, hs, self.ring_soft)
            self._push = kick_push(table, f, self.song)
            # Changing a look's softness changes camera easing, not which notes the badge follows.
            if c is None or c[0] is not f:
                self._badge = badge_motion(f, table) if getattr(f, "hits", None) is not None else None
                self._discharge = None
            c = self._hitc = (f, self.song, (hs, self.ring_soft), table)
        if getattr(f, "hits", None) is not None:
            u["kick"], u["hits"], u["zoom"] = hits_at(c[3], i, f.fps, self.ring_hold)
        else:                                               # an analysis from before the hits existed
            u["hits"], u["zoom"] = hits_at(c[3], i, f.fps, self.ring_hold)[1], u["kick"]
        u["big"] = self.song * hit_gain(u["energy"], u["drop"])
        # the wind-up before a beat kick: in grooves and drops (energy 0.45 .. 0.65, or a drop), none in a calm part
        loud = max(float(_smooth((u["energy"] - 0.45) / 0.2)), float(_smooth((u["drop"] - 0.6) / 0.35)))
        weights = None
        if self._badge is not None:
            motion, weights = self._badge
            u["loud_part"], u["badge"] = loud, float(motion[i])
        u["dip"] = dip_at(c[3], i, f.fps, weights) * loud if loud > 0 else 0.0
        u["kick_push"] = float(self._push[min(i, len(self._push) - 1)]) if len(self._push) else 0.0
        u["soft"] = self.soft
        return u

    def _remember(self, f: Features) -> Growth:
        """The song's growth, worked out once a song, its rings on the card (u_memory: x the band, y how far it had grown)."""
        if self._growth[0] is not f:
            self._growth = (f, Growth(f))
            if self.memory is None:
                self.memory = self.ctx.texture((TREE_COLS, TREE_ROWS), 1, dtype="f1")
                self.memory.repeat_x = self.memory.repeat_y = False
                self.memory.filter = (moderngl.LINEAR, moderngl.LINEAR)
            self.memory.write(self._growth[1].rings.tobytes())
        return self._growth[1]

    def _clock(self, f: Features, i: int, sc: Scene) -> tuple:
        """Scene sc's own clock at frame i: (its reading, how far it moves in this frame, clock_ago). The clock of a
        whole song is worked out once a scene."""
        if self._clocks[0] is not f:
            self._clocks = (f, {})
        pace = sc.meta.get("clock")
        w = self._clocks[1].get(sc.id)
        if w is None:
            w = self._clocks[1][sc.id] = clock(f, pace)
        i = min(i, len(w) - 1)
        slowest = float(pace[0]) + float(pace[1]) * FLOW_SLOWEST if pace else FLOW_SLOWEST
        return float(w[i]), float(w[min(i + 1, len(w) - 1)] - w[i]), clock_ago(w, i, f.fps, slowest)

    @staticmethod
    def _disc_uniforms(a: Scene, b: Scene, mix: float, u: dict) -> dict:
        lerp = lambda x, y: (1.0 - mix) * x + mix * y
        x, y, r0 = (lerp(p, q) for p, q in zip(a.disc, b.disc))
        fx = {k: lerp(a.fx[k], b.fx[k]) for k in RING_FX}
        return dict(u_disc=(x, y, disc_radius(r0, fx["pulse"], u)), u_disc0=r0,
                    u_fx=(fx["shade"], fx["rays"], fx["dust"], fx["shock"]), u_fx2=(fx["rim"], fx["reach"], 0.0))

    def _draw(self, sc: Scene, u: dict, pal: np.ndarray, ring=None, art=None):
        """Render one scene into its own texture. ring: this frame's ring layer, for a world that shows it a
        second time (a reflection on water: common.glsl ring_light); the ring layer itself gets none.
        art: the picture behind it, when it is not the main scene's."""
        dst, out = sc.fbo[sc.cur], sc.tex[sc.cur]
        prev = sc.tex[sc.cur - 1] if sc.feedback else self.black
        sc.cur = (sc.cur + 1) % len(sc.tex)
        dst.clear()
        self._paint(sc, u, pal, dst, prev, ring, art)
        return out

    def _paint(self, sc: Scene, u: dict, pal: np.ndarray, dst, prev, ring=None, art=None, share: float = 1.0) -> None:
        """Add share of one scene to a picture."""
        c, p = self.ctx, sc.prog
        n = 1 if sc.feedback else self.samples      # feedback scenes are already temporally smooth
        dst.use()
        for unit, t in enumerate((self.spec, self.wave, prev, art if art is not None else self.art, self.noise, ring if ring is not None else self.black)):
            t.use(unit)
        _set(p, u_res=(self.w, self.h), u_dt=u["dt"], u_dur=u["dur"], u_seed=u["seed"], u_has_art=self.has_art, u_big=u["big"],
             u_kick_push=u.get("kick_push", 0.0), u_badge_light=self.badge_light if ring is not None else 0, u_cover_fit=self.cover_fit,
             u_cover_light=self.cover_light if sc.meta.get("backdrop") else 1.0,      # a world's own ghost of the cover keeps its light
             **self._disc, **{"u_" + k: u[k] for k in SCALARS if k != "flow"})
        m = p.get("u_pal", None)
        if m is not None:
            m.write(np.ascontiguousarray(pal[:m.array_length], np.float32).tobytes())   # the compiler may trim unused stops
        m = p.get("u_hits", None)
        if m is not None:
            m.write(np.ascontiguousarray(u["hits"][:m.array_length], np.float32).tobytes())
        if sc.remembers:
            self.memory.use(6)
            _set(p, u_grown=u["grown"])
        if sc.flies:
            m = p["u_strokes"]
            m.write(u["strokes"][:m.array_length].tobytes())
        if sc.discharge is not None:
            sc.discharge.write(u["discharge"][:sc.discharge.array_length].tobytes())
        _set(p, u_soft=u["soft"], u_kick=u["kick"] * self._kl)   # a kick's light, as much as this world shows of it
        ago = p.get("u_clock_ago", None)            # only a scene that reads its own clock has them
        now, step, behind = u["clock"](sc) if ago is not None or p.get("u_clock", None) is not None else (0.0, 0.0, None)
        c.enable(moderngl.BLEND)
        c.blend_func = moderngl.ONE, moderngl.ONE
        if sc.particles:
            c.enable(moderngl.PROGRAM_POINT_SIZE)
        for s in range(n):                          # jittered in space AND time, averaged by additive blending
            off = ((s + 0.5) / n - 0.5) * self.shutter
            jit = (_halton(s + 1, 2) - 0.5, _halton(s + 1, 3) - 0.5) if n > 1 else (0.0, 0.0)
            _set(p, u_time=u["time"] + off * u["dt"], u_flow=u["flow"] + off * u["dflow"], u_jitter=jit, u_weight=share / n,
                 u_clock=now + off * step)
            if ago is not None:                     # behind this sub-sample's own moment, so its things join up with the frame's
                ago.write(np.ascontiguousarray((behind + off * step)[:ago.array_length], np.float32).tobytes())
            self._pass(sc.vao, moderngl.TRIANGLES, 0, FULL)
            if sc.particles:
                self._pass(sc.vao, moderngl.POINTS, FULL, sc.particles)
        if sc.particles:
            c.disable(moderngl.PROGRAM_POINT_SIZE)
        c.disable(moderngl.BLEND)

    def _finish(self, ta, tb, mix, P, u, fade, overlay, i, tr=None, vis_use=(1.0, 1.0)) -> bytes:
        c, H = self.ctx, HOUSE
        kick, imp, big, build = u["kick"], u["impact"], u["big"], u["build"]
        kl, cam, fl = self._kl, float(self.react.get("camera", 1.0)), float(self.react.get("flash", 1.0))

        sa, sb, m = ta, tb, mix                      # bloom: walk down the pyramid ...
        for k, (t, fbo) in enumerate(self.mips):
            fbo.use()
            sa.use(0)
            sb.use(1)
            (tr if tr is not None and k == 0 else self.black).use(2)    # circle layer joins in the first pass
            _set(self.p_down, u_mix=m, u_texel=(1 / sa.width, 1 / sa.height), u_inv_dst=(1 / t.width, 1 / t.height),
                 u_threshold=P["threshold"] if k == 0 else -1.0, u_vis_use=vis_use if k == 0 else (0.0, 0.0))
            self.v_down.render(moderngl.TRIANGLES, vertices=FULL)
            sa = sb = t
            m = 0.0
        c.enable(moderngl.BLEND)                     # ... and lerp each level back into the one above
        c.blend_func = moderngl.SRC_ALPHA, moderngl.ONE_MINUS_SRC_ALPHA
        for k in range(len(self.mips) - 2, -1, -1):
            (t, fbo), s = self.mips[k], self.mips[k + 1][0]
            fbo.use()
            s.use(0)
            _set(self.p_up, u_texel=(1 / s.width, 1 / s.height), u_inv_dst=(1 / t.width, 1 / t.height), u_r=0.65)
            self.v_up.render(moderngl.TRIANGLES, vertices=FULL)
        c.disable(moderngl.BLEND)

        self.out.use()
        for unit, t in enumerate((ta, tb, self.mips[0][0], self.overlay, self.cover, tr if tr is not None else self.black)):
            t.use(unit)
        _set(self.p_comp, u_res=(self.w, self.h), u_mix=mix, u_frame=float(i), u_fade=fade, u_overlay_a=overlay,
             u_disc_light=u["disc_light"],
             u_disc=self._disc["u_disc"], u_cover_k=self.cover_k, u_vis_use=vis_use, u_cover_haze=H["cover_haze"],
             u_bloom_k=P["bloom"] * (1 + H["bloom_kick"] * kl * kick * (0.2 + 0.8 * big) + H["bloom_impact"] * fl * imp),
             u_exposure=P["exposure"] * (1 - H["build_dim"] * build),
             u_vignette=P["vignette"] + H["build_vignette"] * build, u_vignette_k=self.vignette,
             u_ca=P["ca"] * (H["ca"] + H["ca_kick"] * kl * kick * big + H["ca_impact"] * fl * imp),
             u_grain=P["grain"] * H["grain"],
             u_sat=P["sat"] * (1 - H["build_desat"] * build),
             u_contrast=P["contrast"],
             u_flash=H["flash"] * P["flash"] * fl * imp ** 6,     # ~5 frames: a flash, not a fog
             u_punch=cam * (P["punch"] * H["punch"] * u.get("zoom", kick) * big + P["punch_impact"] * H["punch_impact"] * imp * self.song))
        if self.lyrics is not None:
            self.lyrics.bind(self.p_comp, u["time"], u, self._disc["u_disc"])
        else:
            _set(self.p_comp, u_lyr_on=0.0)
        self.v_comp.render(moderngl.TRIANGLES, vertices=FULL)
        return self.out.read(components=3, alignment=1)
