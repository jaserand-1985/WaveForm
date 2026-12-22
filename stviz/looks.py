"""Choose a look for a song: main scene (world), optional drop scene, ring style, palette, seed (PLAN.md 6.1).

Given the song's mood (stviz/mood.py), the main scene is the one that fits it: the nearest on the
(energy, brightness) map in each scene's meta. Scenes used for the last few songs step aside so a
batch does not look all the same. The ring style comes from the world's own "rings" list and
follows the song's energy the same way.

A look can also be asked for (python -m stviz --look, the menu): "random" is the above, "default" is
the channel's own look (config.toml [look] default: the emblem with the bars round it and the cover
as a faint backdrop), or one visual by name. The channel looks (emblem and the numbered versions
of Default) have the role "optin": they are never picked by the program. Nor is a
"legacy" visual (ridgeline): retired, kept, there when asked for by name.

config.toml [look]:
- pin: {song title: scene} decides outright (unless a look was asked for).
- title_pairing (default false, or --pair-titles): a song whose title has a scene's affinity word
  at a word start gets that scene, if the scene was not used for one of the last 3 songs.
- circle = false: every song gets the ring style "none" (disc, rim and shared effects only).
- rings: {world: style}: that world's ring, when its "rings" list has it (the app's Ring row, user.json).

Without a mood, shuffle bags give variety: no scene or ring style repeats until every one has
been used. Palettes come from the album cover, or from their own bag.
"""
from __future__ import annotations

import json
import math
import time
import re
from dataclasses import dataclass, replace
from pathlib import Path

from . import config, gl


@dataclass
class Look:
    main: str            # scene id
    drop: str | None     # scene id or None
    palette: str         # palettes.json name, or "cover": colours from the album cover
    seed: float          # 0..1, 4 decimals
    circle: str | None = None    # ring style, circle_*.glsl, drawn around the world's disc
    mood: list | None = None     # [energy, brightness] the scene was fitted to (mood.place)
    drop_circle: str | None = None    # the drop scene's ring, when that scene was asked for: it then has the whole of every drop
    appearance: dict | None = None    # colours, framing and reactions asked for with the look (cover.tuning), in place of the song's own

    def asked(self) -> dict:
        """The parts only a look that was asked for has, for its records."""
        return {k: v for k, v in (("drop_circle", self.drop_circle), ("appearance", self.appearance)) if v}


def read(d: dict) -> Look:
    """A look as a record keeps it (looks.json, a video's sidecar)."""
    return Look(d["main"], d.get("drop"), d.get("palette", "cover"), float(d["seed"]), d.get("circle"), d.get("mood"),
                d.get("drop_circle"), d.get("appearance"))


def _matches(meta: dict, title: str) -> bool:
    """An affinity word at the start of a word of the title. Word start, not substring: "low" must
    not fire inside "Halloween"."""
    t = title.lower()
    return any(re.search(r"\b" + re.escape(w), t) for w in meta.get("affinity", []))


def _draw(key, candidates, state, rng):
    """Take one item from the shuffle bag state[key], refilling it when it runs out."""
    if not candidates:
        raise ValueError(f"nothing to choose from: check the [look] {key} list in config.toml")
    bag = [k for k in state.get(key, []) if k in candidates] or list(candidates)
    pick = rng.choice(bag)
    bag.remove(pick)
    state[key] = [k for k in state.get(key, []) if k not in candidates] + bag    # other worlds' styles stay in the bag
    return pick


def _fresh(k: str, recent: list) -> float:
    """1 for a scene not used lately, 0.3 if one of the last 3 songs had it, 0.6 for the 3 before."""
    return 1.0 if k not in recent else (0.3 if recent[::-1].index(k) < 3 else 0.6)


def _fit(ids, man, mood, state, rng) -> str:
    """The scene nearest the song on the mood map; energy counts more than brightness."""
    e, b = mood
    recent = state.get("recent", [])

    def score(k):
        se, sb = man[k].get("mood", (0.5, 0.5))
        fit = math.exp(-0.5 * (((se - e) / 0.22) ** 2 + ((sb - b) / 0.35) ** 2))
        return fit * _fresh(k, recent) * rng.uniform(0.85, 1.15)

    return max(ids, key=score)


def ring_ids(main: str, cfg: dict, man: dict | None = None) -> list[str]:
    """The ring styles (circle_* scene ids) the world accepts; only "none" when [look] circle is off."""
    if not cfg["look"].get("circle", True):
        return ["circle_none"]
    man = man or gl.manifest()
    return ["circle_" + r for r in gl.disc_spec(man[main])[1]]


def pick_circle(cfg: dict, state: dict, rng, mood=None, main: str | None = None) -> str:
    """A ring style from the world's "rings" list (every style when main is None). The one chosen for the world
    ([look] rings, the app's Ring row) when it lists it. Else, with a mood: the style whose energy (meta 1..3) is
    nearest the song's, the last two used stepping aside. Without: a shuffle bag."""
    man = gl.manifest()
    ids = ring_ids(main, cfg, man) if main else (
        [k for k, m in man.items() if "circle" in m["roles"]] if cfg["look"].get("circle", True) else ["circle_none"])
    own = f"circle_{(cfg['look'].get('rings') or {}).get(main)}"
    if len(ids) == 1:
        pick = ids[0]
    elif own in ids:
        pick = own
    elif mood is None:
        pick = _draw("circles", ids, state, rng)
    else:
        recent = state.get("recent_circles", [])
        pick = max(ids, key=lambda k: math.exp(-0.5 * (((man[k]["energy"] - 1) / 2 - mood[0]) / 0.3) ** 2)
                   * (0.3 if k in recent[-2:] else 1.0) * rng.uniform(0.7, 1.3))
    state["recent_circles"] = (state.get("recent_circles", []) + [pick])[-4:]
    return pick


def visuals(man: dict | None = None) -> list[str]:
    """The visuals a look can be asked for by name: every world, new worlds waiting for the owner (role
    "pick": never picked by the program yet), the channel looks (role "optin": the default and its
    later versions) and the legacy ones (role "legacy": kept, shown last, never picked for a song by
    the program)."""
    man = man or gl.manifest()
    return [k for k, m in man.items() if {"main", "pick", "optin", "legacy"} & set(m["roles"])]


def legacy(man: dict | None = None) -> list[str]:
    """The visuals that were retired but kept (role "legacy"): only ever used when asked for by name."""
    man = man or gl.manifest()
    return [k for k, m in man.items() if "legacy" in m["roles"]]


# Short names the menu and --look take besides a scene's own.
ALIAS = {"d2": "default_v2", "v2": "default_v2", "default2": "default_v2",
         "d3": "default_v3", "v3": "default_v3", "default3": "default_v3",
         "d4": "default_v4", "v4": "default_v4", "default4": "default_v4", "default v4": "default_v4",
         "glasswing": "default_v4",                     # Default v4's name since it was finished (its id stays)
         "gargantua": "periapsis"}                      # Periapsis' name, the same way


def resolve(name: str | None, cfg: dict) -> str | None:
    """What was asked for (--look, the menu) as a scene id: None for "random" or nothing (each song
    gets the visual that fits it), the channel look for "default", else that visual. ValueError,
    naming the choices, when there is no such visual."""
    name = (name or "random").strip().lower()
    if name in ("random", "r", ""):
        return None
    ids = visuals()
    sid = cfg["look"].get("default", "emblem") if name in ("default", "d", "d1", "v1", "default_v1") else ALIAS.get(name, name)
    if sid not in ids:
        raise ValueError(f'no visual called "{sid}". Choose random, default or one of: {", ".join(ids)}')
    return sid


def resolve_drop(name: str | None, main: str | None, cfg: dict) -> str | None:
    """The look asked for in the drops of main. None when that is main itself."""
    sid = resolve(name, cfg)
    return None if sid == main else sid


def _palette(main: str, man: dict, cfg: dict, state: dict, rng, saved: str | None = None) -> str:
    """The look's palette: "cover" (colours from the album cover), a palettes.json name, or, for the
    channel look only, "emblem" (the channel's own colours; config.toml [look] emblem_colors)."""
    if man[main].get("disc_art") == "emblem":
        return saved if saved in ("cover", "emblem") else cfg["look"].get("emblem_colors", "cover")
    if cfg["look"]["palette_source"] == "cover":
        return "cover"
    if saved in gl.palettes():
        return saved
    return _draw("palettes", [p for p in gl.palettes() if not cfg["look"]["palettes"] or p in cfg["look"]["palettes"]], state, rng)


def _pin(title: str, cfg: dict, man: dict) -> str | None:
    pin = cfg["look"].get("pin", {}).get(title)
    if pin is not None and pin not in man:
        raise ValueError(f'config.toml [look.pin] pins "{title}" to "{pin}", which is not a scene')
    return pin


def choose(title: str, has_drops: bool, cfg: dict, state: dict, rng, mood=None, want: str | None = None,
           want_drop: str | None = None, appearance: dict | None = None) -> Look:
    """state holds the shuffle bags and the recently used scenes; mutated.
    mood: (energy, brightness) from mood.place, or None to draw from the shuffle bag.
    want: a scene id that was asked for (resolve): that visual, whatever the song and its pin.
    want_drop, appearance: the look its drops switch to and the colours asked for with it."""
    man, only = gl.manifest(), cfg["look"]["scenes"]
    allowed = lambda k: not only or k in only
    mains = [k for k, m in man.items() if "main" in m["roles"] and allowed(k)]
    if not mains:
        raise ValueError("nothing to choose from: check the [look] scenes list in config.toml")
    recent = state.get("recent", [])
    paired = [k for k in mains if _matches(man[k], title) and _fresh(k, recent[-3:]) == 1.0] \
        if cfg["look"].get("title_pairing", False) else []
    main = want or _pin(title, cfg, man)
    if main is None:
        if mood is None:
            main = rng.choice(paired) if paired else _draw("scenes", mains, state, rng)
        else:
            main = _fit(paired or mains, man, mood, state, rng)
    if main in state.get("scenes", []):
        state["scenes"].remove(main)
    state["recent"] = (recent + [main])[-6:]
    palette = _palette(main, man, cfg, state, rng)
    drop = None
    if has_drops and rng.random() < cfg["look"]["drop_scene_chance"]:
        m = man[main]
        # blob (energy 3, geometry) gets no partner on purpose: it carries a drop alone
        partners = [k for k, d in man.items() if "drop" in d["roles"] and k != main and allowed(k)
                    and d["energy"] >= m["energy"] and d["family"] != m["family"]]
        if partners:
            drop = rng.choice(partners)
    look = Look(main, drop, palette, round(rng.random(), 4), pick_circle(cfg, state, rng, mood, main),
                list(mood) if mood else None, appearance=appearance)
    if want_drop and want_drop != main:
        look.drop, look.drop_circle = want_drop, pick_circle(cfg, state, rng, mood, want_drop)
    return look


def keep(look: Look, title: str, has_drops: bool, cfg: dict, state: dict, rng, mood=None) -> Look:
    """A saved look brought up to today's settings for a keep-look re-render: the scene and seed stay,
    unless the song is pinned elsewhere or the scene no longer exists (then the whole look is picked
    again). The ring is picked again when it is missing or not in the world's rings list any more.
    No drop scene while drop_scene_chance is 0, unless it was asked for; cover colours when palette_source is "cover" (the
    channel look keeps the colours it was made with)."""
    man = gl.manifest()
    pin = _pin(title, cfg, man)
    if look.main not in visuals(man) or (pin and pin != look.main):
        return choose(title, has_drops, cfg, state, rng, mood)
    drop = look.drop if (look.drop_circle or cfg["look"]["drop_scene_chance"]) and look.drop in man else None
    palette = _palette(look.main, man, cfg, state, rng, saved=look.palette)
    ring = lambda world, kept: kept if kept in ring_ids(world, cfg, man) else pick_circle(cfg, state, rng, mood, world)
    circle = ring(look.main, look.circle)
    return replace(look, drop=drop, palette=palette, circle=circle,
                   drop_circle=ring(drop, look.drop_circle) if drop and look.drop_circle else None)


LOOKS = gl.ROOT / "looks.json"         # every song's look, by title: the copy that does not live beside the videos


def remember(look: Look, title: str, path=None) -> None:
    """Keep a song's look in looks.json (project folder). The sidecar beside the video says the same,
    but a video folder gets emptied: on 2026-12-08 all of output/ went during a render, and with the
    sidecars went every song's scene, ring and seed (a --keep-look render then picked new ones)."""
    path = Path(path or LOOKS)
    for attempt in range(20):                          # another engine process may be replacing it this moment
        try:
            book = json.loads(path.read_text(encoding="utf-8"))
            break
        except FileNotFoundError:
            book = {}
            break
        except PermissionError:
            if attempt == 19:
                raise
            time.sleep(0.05)
        except (OSError, ValueError) as e:             # never write over every other song's look
            raise ValueError(f"{path} could not be read ({e}); it holds every song's look, so it was left as it is. "
                             "Fix it or close what holds it, then render again.") from None
    if not isinstance(book, dict):
        raise ValueError(f"{path} is not a table of looks; it was left as it is.")
    book[title] = {"main": look.main, "drop": look.drop, "circle": look.circle, "palette": look.palette,
                   "seed": look.seed, "mood": look.mood, **look.asked()}
    config.write_atomic(path, json.dumps(dict(sorted(book.items())), indent=1))


def recall(title: str, path=None) -> Look | None:
    """The look remember() kept for this song, or None."""
    try:
        return read(json.loads(Path(path or LOOKS).read_text(encoding="utf-8"))[title])
    except (OSError, ValueError, KeyError, TypeError):
        return None


def load_state(path) -> dict:
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}


def save_state(path, state: dict) -> None:
    config.write_atomic(path, json.dumps(state))
