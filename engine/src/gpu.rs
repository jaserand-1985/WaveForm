//! A hidden OpenGL 3.3 core context and what is made in it: programs, textures and the targets drawn into.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use glow::HasContext;
use serde_json::Value;

use crate::shaders::{FULL, Source};
use crate::solid::{Batch, Copy, Shape};

pub use glow::Texture;

/// An OpenGL context without a visible window, current on the thread that opened it until it is dropped. It cannot move
/// to another thread. Opening a second one on the same thread takes over from the first.
pub struct Context {
    pub gl: glow::Context,
    pub renderer: String,
    pub version: String,
    /// Without points of its own, for the shaders that make theirs.
    vertices: glow::VertexArray,
    _window: wgl::Window,
}

impl Context {
    pub fn open() -> Result<Self, String> {
        let window = wgl::Window::open()?;
        // SAFETY: the window's context is current on this thread, and it outlives `gl` in this struct.
        unsafe {
            let gl = glow::Context::from_loader_function_cstr(|name| window.address(name));
            let version = gl.get_parameter_string(glow::VERSION);
            let found = (gl.get_parameter_i32(glow::MAJOR_VERSION), gl.get_parameter_i32(glow::MINOR_VERSION));
            if found < (3, 3) {
                return Err(format!("the driver offers OpenGL {version}"));
            }
            let renderer = gl.get_parameter_string(glow::RENDERER);
            // OpenGL draws nothing in a core context without a vertex array, though every shader here makes its own vertices.
            let vertices = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vertices));
            // Rows of pixels follow each other without padding, both ways.
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            Ok(Self { gl, renderer, version, vertices, _window: window })
        }
    }

    pub fn program(&self, source: &Source) -> Result<Program, String> {
        let gl = &self.gl;
        // SAFETY: the context is current, and every object used here was made by it.
        unsafe {
            let program = gl.create_program()?;
            let mut stages = Vec::new();
            let built = (|| {
                for (kind, name, text) in [(glow::VERTEX_SHADER, "vertex", &source.vertex), (glow::FRAGMENT_SHADER, "fragment", &source.fragment)] {
                    let shader = gl.create_shader(kind)?;
                    stages.push(shader);
                    gl.shader_source(shader, text);
                    gl.compile_shader(shader);
                    if !gl.get_shader_compile_status(shader) {
                        return Err(format!("{name} shader: {}", gl.get_shader_info_log(shader).trim_end()));
                    }
                    gl.attach_shader(program, shader);
                }
                gl.link_program(program);
                if gl.get_program_link_status(program) { Ok(()) } else { Err(format!("linking: {}", gl.get_program_info_log(program).trim_end())) }
            })();
            for shader in stages {
                gl.delete_shader(shader);
            }
            if let Err(e) = built {
                gl.delete_program(program);
                return Err(e);
            }
            let mut uniforms = BTreeMap::new();
            for i in 0..gl.get_program_parameter_i32(program, glow::ACTIVE_UNIFORMS) as u32 {
                if let Some(u) = gl.get_active_uniform(program, i)
                    && let Some(location) = gl.get_uniform_location(program, &u.name)
                {
                    let name = u.name.split('[').next().unwrap_or_default().to_string();
                    uniforms.insert(name, Uniform { location, len: u.size as usize });
                }
            }
            Ok(Program { id: program, uniforms })
        }
    }

    /// Compile a scene, its ribbons if it has some, and the pass that marks what they hide. `meta` is `scenes::scene_meta`'s.
    pub fn scene(&self, root: &Path, meta: &Value) -> Result<(Program, Option<Program>, Option<Program>), String> {
        let id = meta.get("id").and_then(Value::as_str).unwrap_or("?");
        let made = |source: Source| self.program(&source).map_err(|e| format!("scene '{id}' failed to compile (line numbers are for {id}.glsl):\n{e}"));
        Ok((made(Source::scene(root, meta)?)?, Source::ribbons(root, meta)?.map(made).transpose()?, Source::hiding(root, meta)?.map(made).transpose()?))
    }
}

/// What a texture holds.
#[derive(Clone, Copy)]
pub enum Format {
    Grey,
    Rgba,
    /// Two floats, for the waveform.
    Pair,
    /// Four half floats, for light.
    Light,
    /// Two numbers from 0 to 1 in 65,535 steps, for a look's own maps.
    Fine,
}

impl Format {
    /// Internal format, format, type.
    fn names(self) -> (u32, u32, u32) {
        match self {
            Self::Grey => (glow::R8, glow::RED, glow::UNSIGNED_BYTE),
            Self::Rgba => (glow::RGBA8, glow::RGBA, glow::UNSIGNED_BYTE),
            Self::Pair => (glow::RG32F, glow::RG, glow::FLOAT),
            Self::Light => (glow::RGBA16F, glow::RGBA, glow::HALF_FLOAT),
            Self::Fine => (glow::RG16, glow::RG, glow::UNSIGNED_SHORT),
        }
    }
}

/// A texture that can be drawn into.
pub struct Target {
    pub texture: Texture,
    framebuffer: glow::Framebuffer,
    /// It can keep marks (`Context::hide`).
    deep: bool,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy)]
pub enum Blend {
    Off,
    /// Light adds up.
    Add,
    /// The new color covers the old by its alpha.
    Over,
    /// Light through colored glass: the shader's first color adds to what its second color lets through of what is there.
    Glass,
}

/// What a pass has to do with the marks of a deep target.
#[derive(Clone, Copy, PartialEq)]
pub enum Hide {
    /// Nothing.
    Off,
    /// It leaves marks, and no light.
    Mark,
    /// It stays off the marked places: its shader is not even run there.
    Behind,
    /// It is solid: it shows where it is nearer than what is there, and hides what is farther.
    Solid,
    /// It shows where it is nearer than what is solid, and hides nothing.
    Before,
}

/// Solid models on the graphics card, and where their copies are.
pub struct Models {
    array: glow::VertexArray,
    copies: glow::Buffer,
    /// Of each shape: the number of its first point, and where each fineness begins in the list of triangles and how long it is.
    shapes: Vec<(i32, Vec<(i32, i32)>)>,
}

// SAFETY for every block below: the context is current on this thread for as long as `self` lives, the objects were made
// by it, and each slice handed to the driver is checked against the size it is told.
impl Context {
    /// A texture read with linear filtering that stops at its edges. `data` is its rows, or `None` for a blank one.
    pub fn texture(&self, width: u32, height: u32, format: Format, data: Option<&[u8]>) -> Result<Texture, String> {
        let (inside, outside, kind) = format.names();
        check(width, height, format, data);
        unsafe {
            let texture = self.gl.create_texture()?;
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            let pixels = glow::PixelUnpackData::Slice(data);
            self.gl.tex_image_2d(glow::TEXTURE_2D, 0, inside as i32, width as i32, height as i32, 0, outside, kind, pixels);
            for (key, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                self.gl.tex_parameter_i32(glow::TEXTURE_2D, key, value as i32);
            }
            Ok(texture)
        }
    }

    /// Replace everything in a texture.
    pub fn write(&self, texture: Texture, width: u32, height: u32, format: Format, data: &[u8]) {
        let (_, outside, kind) = format.names();
        check(width, height, format, Some(data));
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            let pixels = glow::PixelUnpackData::Slice(Some(data));
            self.gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, width as i32, height as i32, outside, kind, pixels);
        }
    }

    /// Work out a texture's smaller sizes from what it holds now, and read it with them.
    pub fn mipmap(&self, texture: Texture) {
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            self.gl.generate_mipmap(glow::TEXTURE_2D);
            self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
        }
    }

    /// Read a mipmapped texture that is seen smaller one way than the other at up to `most` places along the long side, so
    /// it stays sharp.
    pub fn sharpen(&self, texture: Texture, most: f32) {
        unsafe {
            let able = self.gl.get_parameter_f32(glow::MAX_TEXTURE_MAX_ANISOTROPY);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            self.gl.tex_parameter_f32(glow::TEXTURE_2D, glow::TEXTURE_MAX_ANISOTROPY, most.min(able).max(1.));
        }
    }

    /// A cube of RGBA bytes that repeats.
    pub fn cube(&self, side: u32, data: &[u8]) -> Result<Texture, String> {
        assert_eq!(data.len(), 4 * (side as usize).pow(3), "a cube's size");
        unsafe {
            let texture = self.gl.create_texture()?;
            self.gl.bind_texture(glow::TEXTURE_3D, Some(texture));
            let (n, pixels) = (side as i32, glow::PixelUnpackData::Slice(Some(data)));
            self.gl.tex_image_3d(glow::TEXTURE_3D, 0, glow::RGBA8 as i32, n, n, n, 0, glow::RGBA, glow::UNSIGNED_BYTE, pixels);
            for key in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                self.gl.tex_parameter_i32(glow::TEXTURE_3D, key, glow::LINEAR as i32);
            }
            Ok(texture)
        }
    }

    pub fn free(&self, texture: Texture) {
        unsafe { self.gl.delete_texture(texture) }
    }

    /// Have the shaders' texture unit `unit` read this texture.
    pub fn bind(&self, unit: u32, texture: Texture) {
        self.bind_as(glow::TEXTURE_2D, unit, texture);
    }

    pub fn bind_cube(&self, unit: u32, texture: Texture) {
        self.bind_as(glow::TEXTURE_3D, unit, texture);
    }

    fn bind_as(&self, kind: u32, unit: u32, texture: Texture) {
        unsafe {
            self.gl.active_texture(glow::TEXTURE0 + unit);
            self.gl.bind_texture(kind, Some(texture));
        }
    }

    /// A black target.
    pub fn target(&self, width: u32, height: u32, format: Format) -> Result<Target, String> {
        let texture = self.texture(width, height, format, None)?;
        let framebuffer = unsafe {
            let framebuffer = self.gl.create_framebuffer()?;
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            self.gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
            let status = self.gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("the graphics card cannot draw into a {width}x{height} picture (status {status:#x})"));
            }
            framebuffer
        };
        let target = Target { texture, framebuffer, deep: false, width, height };
        self.clear(&target);
        Ok(target)
    }

    /// A black target that can keep marks (`hide`).
    pub fn deep_target(&self, width: u32, height: u32, format: Format) -> Result<Target, String> {
        let mut target = self.target(width, height, format)?;
        unsafe {
            let marks = self.gl.create_renderbuffer()?;
            self.gl.bind_renderbuffer(glow::RENDERBUFFER, Some(marks));
            self.gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, width as i32, height as i32);
            self.gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(marks));
            let status = self.gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("the graphics card cannot keep marks in a {width}x{height} picture (status {status:#x})"));
            }
        }
        target.deep = true;
        self.clear(&target);
        Ok(target)
    }

    /// Draw into `target` from here on.
    pub fn aim(&self, target: &Target) {
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.framebuffer));
            self.gl.viewport(0, 0, target.width as i32, target.height as i32);
        }
    }

    /// Aim at `target` and make it black and transparent, without a mark.
    pub fn clear(&self, target: &Target) {
        self.aim(target);
        unsafe {
            self.gl.clear_color(0., 0., 0., 0.);
            self.gl.clear(glow::COLOR_BUFFER_BIT | if target.deep { glow::DEPTH_BUFFER_BIT } else { 0 });
        }
    }

    pub fn blend(&self, how: Blend) {
        unsafe {
            match how {
                Blend::Off => return self.gl.disable(glow::BLEND),
                Blend::Add => self.gl.blend_func(glow::ONE, glow::ONE),
                Blend::Over => self.gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA),
                Blend::Glass => self.gl.blend_func_separate(glow::ONE, glow::SRC1_COLOR, glow::ZERO, glow::SRC1_ALPHA),
            }
            self.gl.enable(glow::BLEND);
        }
    }

    /// Whatever fills the picture is drawn at one depth, so a mark is that depth, and only what lies before it can be drawn on it:
    /// nothing but solid models, which are all nearer (`shaders::SOLID_VERTEX`).
    pub fn hide(&self, how: Hide) {
        let (light, marks) = (how != Hide::Mark, !matches!(how, Hide::Behind | Hide::Before));
        unsafe {
            self.gl.color_mask(light, light, light, light);
            self.gl.depth_mask(marks);
            match how {
                Hide::Off => return self.gl.disable(glow::DEPTH_TEST),
                Hide::Mark => self.gl.depth_func(glow::ALWAYS),
                Hide::Behind | Hide::Solid | Hide::Before => self.gl.depth_func(glow::LESS),
            }
            self.gl.enable(glow::DEPTH_TEST);
        }
    }

    /// Let the vertex shader choose how large a point is.
    pub fn sized_points(&self, on: bool) {
        unsafe { if on { self.gl.enable(glow::PROGRAM_POINT_SIZE) } else { self.gl.disable(glow::PROGRAM_POINT_SIZE) } }
    }

    pub fn triangles(&self, vertices: Range<usize>) {
        unsafe { self.gl.draw_arrays(glow::TRIANGLES, vertices.start as i32, vertices.len() as i32) }
    }

    pub fn points(&self, vertices: Range<usize>) {
        unsafe { self.gl.draw_arrays(glow::POINTS, vertices.start as i32, vertices.len() as i32) }
    }

    pub fn models(&self, shapes: &[Shape]) -> Result<Models, String> {
        let gl = &self.gl;
        let (mut points, mut triangles, mut told) = (Vec::<[f32; 6]>::new(), Vec::<u32>::new(), vec![]);
        for shape in shapes {
            let first = points.len() as i32;
            points.extend(&shape.points);
            let mut levels = vec![];
            for level in &shape.levels {
                assert!(level.iter().all(|&k| (k as usize) < shape.points.len()), "a triangle has a point that is not there");
                levels.push((4 * triangles.len() as i32, level.len() as i32));
                triangles.extend(level);
            }
            told.push((first, levels));
        }
        // Little-endian, as the graphics card reads them.
        let points: Vec<u8> = points.as_flattened().iter().flat_map(|c| c.to_le_bytes()).collect();
        let triangles: Vec<u8> = triangles.iter().flat_map(|k| k.to_le_bytes()).collect();
        unsafe {
            let array = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(array));
            let buffer = |kind: u32, bytes: &[u8]| -> Result<glow::Buffer, String> {
                let buffer = gl.create_buffer()?;
                gl.bind_buffer(kind, Some(buffer));
                gl.buffer_data_u8_slice(kind, bytes, glow::STATIC_DRAW);
                Ok(buffer)
            };
            buffer(glow::ARRAY_BUFFER, &points)?;
            for at in 0..2 {
                gl.enable_vertex_attrib_array(at);
                gl.vertex_attrib_pointer_f32(at, 3, glow::FLOAT, false, 24, 12 * at as i32);
            }
            buffer(glow::ELEMENT_ARRAY_BUFFER, &triangles)?;
            let copies = gl.create_buffer()?;
            for at in 2..4 {
                gl.enable_vertex_attrib_array(at);
                gl.vertex_attrib_divisor(at, 1);
            }
            gl.bind_vertex_array(Some(self.vertices));
            match gl.get_error() {
                glow::NO_ERROR => Ok(Models { array, copies, shapes: told }),
                code => Err(format!("the graphics card has no room for the models (error {code:#x})")),
            }
        }
    }

    /// Say where the models' copies are.
    pub fn place(&self, models: &Models, copies: &[Copy]) {
        let bytes: Vec<u8> = copies.as_flattened().iter().flat_map(|c| c.to_le_bytes()).collect();
        unsafe {
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(models.copies));
            self.gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STREAM_DRAW);
        }
    }

    /// Draw copies that `place` was told of, with the program in use: their outsides only.
    pub fn solids<'a>(&self, models: &Models, batches: impl IntoIterator<Item = &'a Batch>) {
        unsafe {
            self.gl.bind_vertex_array(Some(models.array));
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(models.copies));
            // What a camera has to its right is y when it looks along x with z up (`solid::Eye`): a mirror image of OpenGL's own way.
            self.gl.cull_face(glow::FRONT);
            self.gl.enable(glow::CULL_FACE);
            for batch in batches {
                let (first, levels) = &models.shapes[batch.shape];
                let (from, count) = levels[batch.level];
                // OpenGL 3.3 has no way to say which copy is the first, so the list is read from there on.
                for at in 0..2 {
                    self.gl.vertex_attrib_pointer_f32(2 + at, 4, glow::FLOAT, false, 32, (32 * batch.copies.start) as i32 + 16 * at as i32);
                }
                self.gl.draw_elements_instanced_base_vertex(glow::TRIANGLES, count, glow::UNSIGNED_INT, from, batch.copies.len() as i32, *first);
            }
            self.gl.disable(glow::CULL_FACE);
            self.gl.bind_vertex_array(Some(self.vertices));
        }
    }

    /// Fill a texture with what a full-screen program draws, once, with all its smaller sizes. It goes on past its right edge from its left
    /// one. It is drawn twice as fine if the card has room for that, and the card gets it in pieces, so the desktop stays responsive.
    pub fn map(&self, program: &Program, width: u32, height: u32) -> Result<Texture, String> {
        const PIECE: u32 = 512;
        let made = self.target(width, height, Format::Fine)?;
        let finer = if 2 * width.max(height) <= 8192 { Some(self.target(2 * width, 2 * height, Format::Fine)?) } else { None };
        let drawn = finer.as_ref().unwrap_or(&made);
        self.aim(drawn);
        self.blend(Blend::Off);
        self.start(program).set("u_map_size", [f64::from(drawn.width), f64::from(drawn.height)]);
        unsafe {
            self.gl.enable(glow::SCISSOR_TEST);
            for y in (0..drawn.height).step_by(PIECE as usize) {
                for x in (0..drawn.width).step_by(PIECE as usize) {
                    self.gl.scissor(x as i32, y as i32, PIECE as i32, PIECE as i32);
                    self.triangles(0..FULL);
                    self.gl.finish();
                }
            }
            self.gl.disable(glow::SCISSOR_TEST);
            if let Some(finer) = finer {
                let [w, h] = [width as i32, height as i32];
                self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(finer.framebuffer));
                self.gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(made.framebuffer));
                self.gl.blit_framebuffer(0, 0, 2 * w, 2 * h, 0, 0, w, h, glow::COLOR_BUFFER_BIT, glow::LINEAR);
                self.gl.delete_framebuffer(finer.framebuffer);
                self.gl.delete_texture(finer.texture);
            }
            self.gl.delete_framebuffer(made.framebuffer);
            self.mipmap(made.texture);
            self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
            match self.gl.get_error() {
                glow::NO_ERROR => Ok(made.texture),
                code => Err(format!("the graphics card could not draw a map of {width}x{height} (error {code:#x})")),
            }
        }
    }

    /// Hand the work so far to the graphics card without waiting for it.
    pub fn flush(&self) {
        unsafe { self.gl.flush() }
    }

    /// Wait for `target` and read its RGB bytes, the bottom row first.
    pub fn read(&self, target: &Target) -> Result<Vec<u8>, String> {
        let mut out = vec![0; 3 * target.width as usize * target.height as usize];
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.framebuffer));
            let pixels = glow::PixelPackData::Slice(Some(&mut out));
            self.gl.read_pixels(0, 0, target.width as i32, target.height as i32, glow::RGB, glow::UNSIGNED_BYTE, pixels);
            match self.gl.get_error() {
                glow::NO_ERROR => Ok(out),
                code => Err(format!("the graphics card reported error {code:#x}")),
            }
        }
    }

    /// Use a program from here on. Its uniforms can be set until another one is used.
    pub fn start<'a>(&'a self, program: &'a Program) -> Running<'a> {
        unsafe { self.gl.use_program(Some(program.id)) }
        Running { gl: &self.gl, program }
    }
}

fn check(width: u32, height: u32, format: Format, data: Option<&[u8]>) {
    let bytes = match format {
        Format::Grey => 1,
        Format::Rgba | Format::Fine => 4,
        Format::Pair | Format::Light => 8,
    };
    assert!(data.is_none_or(|d| d.len() == bytes * width as usize * height as usize), "a {width}x{height} picture's size");
}

/// The program in use.
pub struct Running<'a> {
    gl: &'a glow::Context,
    program: &'a Program,
}

impl Running<'_> {
    /// Set a uniform. One the driver left out, because the shader never reads it, is skipped.
    pub fn set(&self, name: &str, value: impl Uniformable) -> &Self {
        if let Some(uniform) = self.program.uniforms.get(name) {
            // SAFETY: the program is in use, and `len` keeps an array within what the driver kept of it.
            unsafe { value.send(self.gl, uniform) }
        }
        self
    }
}

/// A value a uniform can take.
pub trait Uniformable {
    /// # Safety
    /// The uniform's program must be in use in `gl`.
    unsafe fn send(self, gl: &glow::Context, to: &Uniform);
}

macro_rules! uniformable {
    ($($kind:ty: |$gl:ident, $at:ident, $len:ident, $v:ident| $call:expr;)*) => {$(
        impl Uniformable for $kind {
            unsafe fn send(self, $gl: &glow::Context, to: &Uniform) {
                let ($at, $len, $v) = (Some(&to.location), to.len, self);
                let _ = $len;
                unsafe { $call }
            }
        }
    )*};
}

uniformable! {
    i32: |gl, at, len, v| gl.uniform_1_i32(at, v);
    f32: |gl, at, len, v| gl.uniform_1_f32(at, v);
    f64: |gl, at, len, v| gl.uniform_1_f32(at, v as f32);
    [f64; 2]: |gl, at, len, v| gl.uniform_2_f32(at, v[0] as f32, v[1] as f32);
    [f64; 3]: |gl, at, len, v| gl.uniform_3_f32(at, v[0] as f32, v[1] as f32, v[2] as f32);
    [f64; 4]: |gl, at, len, v| gl.uniform_4_f32(at, v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32);
    &[f32]: |gl, at, len, v| gl.uniform_1_f32_slice(at, &v[..len.min(v.len())]);
    &[[f32; 3]]: |gl, at, len, v| gl.uniform_3_f32_slice(at, v[..len.min(v.len())].as_flattened());
    &[[f32; 4]]: |gl, at, len, v| gl.uniform_4_f32_slice(at, v[..len.min(v.len())].as_flattened());
}

/// A linked program and the uniforms the driver kept. It lives as long as its context.
pub struct Program {
    pub id: glow::Program,
    pub uniforms: BTreeMap<String, Uniform>,
}

pub struct Uniform {
    pub location: glow::UniformLocation,
    /// Elements of an array, or 1. The driver may trim an array to the elements in use.
    pub len: usize,
}

/// Check that the graphics card can start the renderer: open a context and compile the passes every video needs.
pub fn probe(root: &Path) -> Result<(), String> {
    let context = Context::open()?;
    for name in ["down", "up", "composite", "add"] {
        context.program(&Source::post(root, name)?).map_err(|e| format!("{name}.glsl: {e}"))?;
    }
    Ok(())
}

#[cfg(windows)]
mod wgl {
    use std::ffi::{CStr, c_void};
    use std::io::Error;
    use std::mem;
    use std::ptr::{null, null_mut};
    use std::sync::OnceLock;

    use windows_sys::Win32::Foundation::{HMODULE, HWND};
    use windows_sys::Win32::Graphics::Gdi::{GetDC, HDC, ReleaseDC};
    use windows_sys::Win32::Graphics::OpenGL::{
        ChoosePixelFormat, HGLRC, PFD_DRAW_TO_WINDOW, PFD_MAIN_PLANE, PFD_SUPPORT_OPENGL, PFD_TYPE_RGBA, PIXELFORMATDESCRIPTOR, SetPixelFormat,
        wglCreateContext, wglDeleteContext, wglGetProcAddress, wglMakeCurrent,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{CS_OWNDC, CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WNDCLASSW, WS_POPUP};
    use windows_sys::w;

    /// `wglCreateContextAttribsARB`: device, context to share with, zero-ended list of names and values.
    type CreateContextAttribs = unsafe extern "system" fn(HDC, HGLRC, *const i32) -> HGLRC;
    const CORE_3_3: [i32; 7] = [
        0x2091, 3, // WGL_CONTEXT_MAJOR_VERSION_ARB
        0x2092, 3, // WGL_CONTEXT_MINOR_VERSION_ARB
        0x9126, 1, // WGL_CONTEXT_PROFILE_MASK_ARB, WGL_CONTEXT_CORE_PROFILE_BIT_ARB
        0,
    ];

    /// A window that is never shown and the context drawn through it. Dropping it frees whatever it holds so far.
    pub struct Window {
        hwnd: HWND,
        dc: HDC,
        context: HGLRC,
        opengl: HMODULE,
    }

    fn failed(what: &str) -> String {
        format!("{what}: {}", Error::last_os_error())
    }

    impl Window {
        pub fn open() -> Result<Self, String> {
            static CLASS: OnceLock<bool> = OnceLock::new();
            let class = w!("WaveFormEngine");
            // SAFETY: plain Win32 calls on handles made here. Each result is checked before it is used, and `Drop`
            // releases what was made if a later step fails.
            unsafe {
                let instance = GetModuleHandleW(null());
                let registered = CLASS.get_or_init(|| {
                    let kind = WNDCLASSW { style: CS_OWNDC, lpfnWndProc: Some(DefWindowProcW), hInstance: instance, lpszClassName: class, ..mem::zeroed() };
                    RegisterClassW(&kind) != 0
                });
                if !registered {
                    return Err(failed("no window class"));
                }
                let mut it = Self { hwnd: null_mut(), dc: null_mut(), context: null_mut(), opengl: LoadLibraryW(w!("opengl32.dll")) };
                if it.opengl.is_null() {
                    return Err(failed("opengl32.dll"));
                }
                it.hwnd = CreateWindowExW(0, class, class, WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), instance, null());
                if it.hwnd.is_null() {
                    return Err(failed("no window"));
                }
                it.dc = GetDC(it.hwnd);
                let wanted = PIXELFORMATDESCRIPTOR {
                    nSize: mem::size_of::<PIXELFORMATDESCRIPTOR>() as u16,
                    nVersion: 1,
                    dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL,
                    iPixelType: PFD_TYPE_RGBA,
                    cColorBits: 32,
                    iLayerType: PFD_MAIN_PLANE as u8,
                    ..mem::zeroed()
                };
                let format = ChoosePixelFormat(it.dc, &wanted);
                if format == 0 || SetPixelFormat(it.dc, format, &wanted) == 0 {
                    return Err(failed("no pixel format"));
                }
                // Only a current context can say where the function that makes a newer one is.
                let first = wglCreateContext(it.dc);
                if first.is_null() {
                    return Err(failed("no OpenGL context"));
                }
                wglMakeCurrent(it.dc, first);
                let create = it.address(c"wglCreateContextAttribsARB");
                if !create.is_null() {
                    let create: CreateContextAttribs = mem::transmute(create);
                    it.context = create(it.dc, null_mut(), CORE_3_3.as_ptr());
                }
                let error = failed("the driver has no OpenGL 3.3 core context");
                wglMakeCurrent(null_mut(), null_mut());
                wglDeleteContext(first);
                if it.context.is_null() {
                    return Err(error);
                }
                if wglMakeCurrent(it.dc, it.context) == 0 {
                    return Err(failed("the OpenGL context did not start"));
                }
                Ok(it)
            }
        }

        /// Where the driver, or for the oldest functions `opengl32.dll`, keeps an OpenGL function.
        pub fn address(&self, name: &CStr) -> *const c_void {
            // SAFETY: `name` ends in a zero, and `opengl` is a loaded library.
            unsafe {
                let found = wglGetProcAddress(name.as_ptr().cast()).map_or(0, |f| f as usize);
                // Some drivers answer 1, 2, 3 or -1 instead of null.
                if matches!(found, 0..=3 | usize::MAX) {
                    GetProcAddress(self.opengl, name.as_ptr().cast()).map_or(null(), |f| f as *const c_void)
                } else {
                    found as *const c_void
                }
            }
        }
    }

    impl Drop for Window {
        fn drop(&mut self) {
            // SAFETY: the handles are this window's own, each null until it was made.
            unsafe {
                if !self.context.is_null() {
                    wglMakeCurrent(null_mut(), null_mut());
                    wglDeleteContext(self.context);
                }
                if !self.dc.is_null() {
                    ReleaseDC(self.hwnd, self.dc);
                }
                if !self.hwnd.is_null() {
                    DestroyWindow(self.hwnd);
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod wgl {
    pub enum Window {}

    impl Window {
        pub fn open() -> Result<Self, String> {
            Err("the renderer runs on Windows only".to_string())
        }

        pub fn address(&self, _name: &std::ffi::CStr) -> *const std::ffi::c_void {
            match *self {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shaders::{RIBBON, STRIPS};

    /// Run with `cargo test -- --ignored`.
    #[test]
    #[ignore = "needs a graphics card with OpenGL 3.3"]
    fn the_bands_cover_every_pixel_once() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for (w, h) in [(64, 36), (1280, 720)] {
            let context = Context::open().unwrap();
            let mut source = Source::post(root, "down").unwrap();
            source.fragment =
                "#version 330 core\nout vec4 c;\nvoid main(){ c = vec4(mod(floor(gl_FragCoord.xy), 128.0) / 255.0, 10.0 / 255.0, 0.0); }".to_string();
            let program = context.program(&source).unwrap();
            let target = context.target(w, h, Format::Rgba).unwrap();
            context.blend(Blend::Add);
            context.start(&program);
            for band in (0..FULL).step_by(FULL / STRIPS) {
                context.triangles(band..band + FULL / STRIPS);
            }
            let px = context.read(&target).unwrap();
            // Blending adds, so a pixel drawn twice would hold double and a missed one zero.
            for (i, p) in px.chunks(3).enumerate() {
                let (x, y) = (i as u32 % w, i as u32 / w);
                assert_eq!(p, [(x % 128) as u8, (y % 128) as u8, 10], "{w}x{h}, pixel {i}");
            }
        }
    }

    /// Four ribbons over a grey picture: a solid red one, a pane of glass half over it, one that is not there and one that
    /// went wrong. Every step of a pane is drawn once, or its seams would hold back the light twice.
    #[test]
    #[ignore = "needs a graphics card with OpenGL 3.3"]
    fn light_shines_through_a_ribbon_on_what_is_behind_it() {
        const PANES: &str = "
vec4 scene(vec2 p, vec2 uv){ return vec4(0.6); }
#ifdef WF_RIBBON
#ifdef WF_VERTEX
flat out int v_id;
void ribbon(int id, vec2 at, out vec2 p){
    v_id = id;
    p = vec2((id == 0 ? -4.0 : id == 1 ? -2.0 : 2.0) + (id == 3 ? 2.0 : 4.0) * at.x, 2.0 * at.y);
    if(id == 2) p = vec2(9.0);
}
#else
flat in int v_id;
void ribbon(out vec3 light, out vec3 through){
    light = v_id == 0 ? vec3(0.4, 0.0, 0.0) : v_id == 1 ? vec3(0.0, 0.2, 0.0) : vec3(1.0);
    through = v_id == 1 ? vec3(0.5, 1.0, 0.0) : vec3(0.0);
    if(v_id == 3) light /= vec3(0.0 * u_res.x);
}
#endif
#endif
";
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("shaders/lib/common.glsl");
        let root = std::env::temp_dir().join(format!("waveform-panes-{}", std::process::id()));
        for folder in ["shaders/lib", "shaders/scenes"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        std::fs::copy(from, root.join("shaders/lib/common.glsl")).unwrap();
        std::fs::write(root.join("shaders/scenes/panes.glsl"), PANES).unwrap();
        let context = Context::open().unwrap();
        let made = context.scene(&root, &serde_json::json!({"id": "panes", "ribbons": 4}));
        std::fs::remove_dir_all(&root).unwrap();
        let (scene, ribbons, hiding) = made.unwrap();
        assert!(hiding.is_none());
        let (w, h) = (256, 64);
        let target = context.target(w, h, Format::Rgba).unwrap();
        for (program, blend, vertices) in [(&scene, Blend::Add, FULL), (&ribbons.unwrap(), Blend::Glass, 4 * RIBBON)] {
            context.blend(blend);
            context.start(program).set("u_res", [f64::from(w), f64::from(h)]).set("u_weight", 1.);
            context.triangles(0..vertices);
        }
        for (i, p) in context.read(&target).unwrap().chunks(3).enumerate() {
            let quarter = i as u32 % w / (w / 4);
            let right: [u8; 3] = [[102, 0, 0], [51, 51, 0], [77, 204, 0], [153, 153, 153]][quarter as usize];
            assert!(p.iter().zip(right).all(|(a, b)| a.abs_diff(b) <= 1), "quarter {quarter}, pixel {i}: {p:?}, not {right:?}");
        }
    }
}
