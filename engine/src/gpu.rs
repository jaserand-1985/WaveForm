//! A hidden OpenGL 3.3 core context and the programs compiled in it (the start of `stviz/gl.py`'s Engine).

use std::collections::BTreeMap;
use std::path::Path;

use glow::HasContext;
use serde_json::Value;

use crate::shaders::Source;

/// An OpenGL context without a visible window, current on the thread that opened it until it is dropped. It cannot move
/// to another thread. Opening a second one on the same thread takes over from the first.
pub struct Context {
    pub gl: glow::Context,
    pub renderer: String,
    pub version: String,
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
            Ok(Self { gl, renderer, version, _window: window })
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

    /// Compile a scene. `meta` is `scenes::scene_meta`'s.
    pub fn scene(&self, root: &Path, meta: &Value) -> Result<Program, String> {
        let id = meta.get("id").and_then(Value::as_str).unwrap_or("?");
        self.program(&Source::scene(root, meta)?).map_err(|e| format!("scene '{id}' failed to compile (line numbers are for {id}.glsl):\n{e}"))
    }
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
    for name in ["down", "up", "composite"] {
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
    use crate::shaders::{FULL, STRIPS};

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
            let gl = &context.gl;
            let mut px = vec![0u8; w * h * 4];
            // SAFETY: the context is current and `px` holds the whole picture.
            unsafe {
                let texture = gl.create_texture().unwrap();
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    w as i32,
                    h as i32,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                let target = gl.create_framebuffer().unwrap();
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
                gl.viewport(0, 0, w as i32, h as i32);
                gl.clear(glow::COLOR_BUFFER_BIT);
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ONE, glow::ONE);
                gl.use_program(Some(program.id));
                let step = FULL / STRIPS;
                for band in 0..STRIPS {
                    gl.draw_arrays(glow::TRIANGLES, (band * step) as i32, step as i32);
                }
                gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
                assert_eq!(gl.get_error(), glow::NO_ERROR);
            }
            // Blending adds, so a pixel drawn twice would hold double and a missed one zero.
            for (i, p) in px.chunks(4).enumerate() {
                assert_eq!(p, [(i % w % 128) as u8, (i / w % 128) as u8, 10, 0], "{w}x{h}, pixel {i}");
            }
        }
    }
}
