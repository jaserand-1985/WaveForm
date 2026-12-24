//! The GLSL handed to the graphics card, put together from `shaders/` exactly as `stviz/gl.py` does.

use std::fs;
use std::path::Path;

use serde_json::Value;

/// A full-screen pass is drawn as this many bands, and a scene's bands and particles go to the card a piece at a time.
/// The card serves other programs between pieces, so the desktop stays responsive during a render.
pub const STRIPS: usize = 4;
/// Vertices of one full-screen pass: two triangles a band. A scene's particles follow them.
pub const FULL: usize = 6 * STRIPS;
/// The steps a ribbon is drawn in, from its one end to the other, and the vertices those are: two triangles a step.
const STEPS: usize = 40;
pub const RIBBON: usize = 6 * STEPS;

const VERSION: &str = "#version 330 core\n";

/// Places vertex `gl_VertexID` of a full-screen pass.
fn grid() -> String {
    format!(
        "
    int wfB = gl_VertexID / 6, wfK = gl_VertexID - wfB * 6;   // the band, and the corner of its two triangles
    vec2 wfV = vec2(wfK == 1 || wfK >= 4 ? 1.0 : 0.0, (float(wfB) + (wfK == 2 || wfK == 3 || wfK == 5 ? 1.0 : 0.0)) / {:.1});
    gl_Position = vec4(wfV * 2.0 - 1.0, 0.0, 1.0);",
        STRIPS as f64
    )
}

fn screen_vertex() -> String {
    format!("{VERSION}void main(){{{}\n}}", grid())
}

/// The vertex stage of a scene with particles. It draws the full-screen pass and the particles with one program.
fn point_vertex() -> String {
    const HEAD: &str = "
flat out vec4 wfSpot;
void main(){
    wfSpot = vec4(0.0);
    gl_PointSize = 1.0;
    if(gl_VertexID < ";
    const TAIL: &str = ", p, radius, light);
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
}";
    format!(
        "{HEAD}{FULL}){{{}
        return;
    }}
    vec2 p;
    float radius;
    vec3 light;
    particle(gl_VertexID - {FULL}{TAIL}",
        grid()
    )
}

/// The vertex stage of a scene's ribbons: `at` is how far along one a vertex is, 0 to 1, and which edge of it that is, -1 or 1.
fn ribbon_vertex() -> String {
    format!(
        "
void main(){{
    int wfB = gl_VertexID / 6, wfK = gl_VertexID - wfB * 6, wfI = wfB / {STEPS};
    vec2 at = vec2((float(wfB - wfI * {STEPS}) + (wfK == 2 || wfK == 3 || wfK == 5 ? 1.0 : 0.0)) / {:.1}, wfK == 1 || wfK >= 4 ? 1.0 : -1.0), p;
    ribbon(wfI, at, p);
    if(any(isnan(p)) || any(isinf(p))) p = vec2(9.0);
    gl_Position = vec4((p * u_res.y - 2.0 * u_jitter) / u_res, 0.0, 1.0);
}}",
        STEPS as f64
    )
}

/// The fragment stage of a scene's ribbons: the light each gives off, and how much of each color it lets through from behind.
const RIBBON_FOOT: &str = "
layout(location = 0, index = 0) out vec4 o_light;
layout(location = 0, index = 1) out vec4 o_through;
void main(){
    vec3 light = vec3(0.0), through = vec3(1.0);
    ribbon(light, through);
    if(any(isnan(light)) || any(isinf(light)) || any(isnan(through))){ light = vec3(0.0); through = vec3(1.0); }
    o_light = vec4(clamp(light, 0.0, 64.0), 0.0);
    through = clamp(through, 0.0, 1.0);
    o_through = vec4(through, dot(through, vec3(1.0 / 3.0)));
}";

/// The fragment stage of the pass that marks where a scene's ribbons hide its full-screen pass.
const HIDE_FOOT: &str = "
out vec4 o_none;
void main(){
    if(!hides()) discard;
    o_none = vec4(0.0);
}";

/// Follows a scene's own source: calls its `scene()` and guards the result.
const FOOT: &str = "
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
#ifndef WF_LEAST
#define WF_LEAST 0.0
#endif
    o_color = clamp(c, WF_LEAST, 64.0) * u_weight;       // cap fireflies
}";

/// The two stages of one program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub vertex: String,
    pub fragment: String,
}

impl Source {
    /// One of the passes that are no scene: "down", "up", "composite" or "add".
    pub fn post(root: &Path, name: &str) -> Result<Self, String> {
        Ok(Self { vertex: screen_vertex(), fragment: read(root, "post", name)? })
    }

    /// A scene, with `common.glsl` before it. `meta` is `scenes::scene_meta`'s.
    pub fn scene(root: &Path, meta: &Value) -> Result<Self, String> {
        let id = meta.get("id").and_then(Value::as_str).ok_or("a scene's meta has no id")?;
        let body = read(root, "scenes", id)?;
        let mut head = format!("{VERSION}{}\n", read(root, "lib", "common")?);
        let vertex = if particles(meta) == 0 {
            screen_vertex()
        } else {
            head.push_str("#define WF_PARTICLES\n");
            format!("{head}#define WF_VERTEX\n#line 1\n{body}{}", point_vertex())
        };
        Ok(Self { vertex, fragment: format!("{head}#line 1\n{body}{FOOT}") })
    }

    /// A scene's ribbons, if it has some: its file once more, with WF_RIBBON defined.
    pub fn ribbons(root: &Path, meta: &Value) -> Result<Option<Self>, String> {
        if ribbons(meta) == 0 { Ok(None) } else { Self::of_ribbons(root, meta, "", RIBBON_FOOT).map(Some) }
    }

    /// The pass that marks where a scene's ribbons hide its full-screen pass, if it says that they do: its file a third time, with
    /// WF_HIDE defined as well.
    pub fn hiding(root: &Path, meta: &Value) -> Result<Option<Self>, String> {
        if ribbons(meta) == 0 || !hides(meta) { Ok(None) } else { Self::of_ribbons(root, meta, "#define WF_HIDE\n", HIDE_FOOT).map(Some) }
    }

    fn of_ribbons(root: &Path, meta: &Value, more: &str, foot: &str) -> Result<Self, String> {
        let id = meta.get("id").and_then(Value::as_str).ok_or("a scene's meta has no id")?;
        let body = read(root, "scenes", id)?;
        let head = format!("{VERSION}{}\n#define WF_RIBBON\n{more}", read(root, "lib", "common")?);
        let vertex = format!("{head}#define WF_VERTEX\n#line 1\n{body}{}", ribbon_vertex());
        Ok(Self { vertex, fragment: format!("{head}#line 1\n{body}{foot}") })
    }
}

/// How many light particles a scene draws after its full-screen pass.
pub fn particles(meta: &Value) -> usize {
    count(meta, "particles")
}

/// How many ribbons a scene draws between the two, the first one hindmost.
pub fn ribbons(meta: &Value) -> usize {
    count(meta, "ribbons")
}

/// Whether its ribbons say where they hide the full-screen pass, which then is not drawn there.
fn hides(meta: &Value) -> bool {
    meta.get("hides").and_then(Value::as_bool).unwrap_or(false)
}

fn count(meta: &Value, key: &str) -> usize {
    meta.get(key).and_then(Value::as_u64).unwrap_or(0) as usize
}

fn read(root: &Path, folder: &str, name: &str) -> Result<String, String> {
    let path = root.join("shaders").join(folder).join(format!("{name}.glsl"));
    fs::read_to_string(&path).map(|s| s.replace("\r\n", "\n")).map_err(|e| format!("{}: {e}", path.display()))
}
