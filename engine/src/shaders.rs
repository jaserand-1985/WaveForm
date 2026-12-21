//! The GLSL handed to the graphics card, put together from `shaders/` exactly as `stviz/gl.py` does.

use std::fs;
use std::path::Path;

use serde_json::Value;

/// A full-screen pass is drawn as this many bands, and a scene's bands and particles go to the card a piece at a time.
/// The card serves other programs between pieces, so the desktop stays responsive during a render.
pub const STRIPS: usize = 4;
/// Vertices of one full-screen pass: two triangles a band. A scene's particles follow them.
pub const FULL: usize = 6 * STRIPS;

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
    o_color = clamp(c, 0.0, 64.0) * u_weight;            // cap fireflies
}";

/// The two stages of one program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub vertex: String,
    pub fragment: String,
}

impl Source {
    /// One of the passes after the scenes: "down", "up" or "composite".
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
}

/// How many light particles a scene draws after its full-screen pass.
pub fn particles(meta: &Value) -> usize {
    meta.get("particles").and_then(Value::as_u64).unwrap_or(0) as usize
}

fn read(root: &Path, folder: &str, name: &str) -> Result<String, String> {
    let path = root.join("shaders").join(folder).join(format!("{name}.glsl"));
    fs::read_to_string(&path).map(|s| s.replace("\r\n", "\n")).map_err(|e| format!("{}: {e}", path.display()))
}
