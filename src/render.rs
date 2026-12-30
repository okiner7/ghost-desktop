//! A single EGL context, owned by the render thread. A pbuffer uses exactly
//! the same shader and uniforms as the compositor-backed surface.
use crate::{
    Scene, Size, Weather,
    ascii::{Grid, Palette, font},
    inputs::Levels,
};
use anyhow::{Context, Result, anyhow, bail, ensure};
use glow::{HasContext, UniformLocation};
use khronos_egl::{self as egl, API};
use std::{fs::File, io::BufWriter, path::Path, ptr};
use wayland_client::{Connection, Proxy, protocol::wl_surface::WlSurface};
use wayland_egl::WlEglSurface;

const PLATFORM_WAYLAND: u32 = 0x31D8;
const PLATFORM_SURFACELESS_MESA: u32 = 0x31DD;
const VERTEX: &str = r#"#version 300 es
void main() {
    vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}"#;

#[derive(Default)]
pub struct Frame {
    pub time: f32,
    pub daylight: f32,
    pub sound: Levels,
    pub palette: Palette,
    pub scale: Option<u8>,
    pub pan: f32,
    pub weather: Weather,
}

struct Program {
    id: glow::Program,
    resolution: Option<UniformLocation>,
    time: Option<UniformLocation>,
    sound: Option<UniformLocation>,
    daylight: Option<UniformLocation>,
    pan: Option<UniformLocation>,
    weather: Option<UniformLocation>,
    scale: Option<UniformLocation>,
}

struct Textures {
    grid: Grid,
    cells: glow::Texture,
    font: glow::Texture,
}

impl Textures {
    fn new(gl: &glow::Context) -> Result<Self> {
        // SAFETY: both textures are owned by the current GL context. Atlas
        // rows contain a multiple of four bytes, as required by UNPACK_ALIGNMENT.
        unsafe {
            let font = gl.create_texture().map_err(|e| anyhow!(e))?;
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(font));
            for filter in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, filter, glow::NEAREST as i32);
            }
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::R8 as i32,
                (font::WIDTH * font::GLYPHS) as i32,
                font::HEIGHT as i32,
                0,
                glow::RED,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&font::atlas())),
            );
            gl.active_texture(glow::TEXTURE0);
            let cells = gl.create_texture().map_err(|e| anyhow!(e))?;
            gl.bind_texture(glow::TEXTURE_2D, Some(cells));
            for filter in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, filter, glow::LINEAR as i32);
            }
            for axis in [glow::TEXTURE_WRAP_S, glow::TEXTURE_WRAP_T] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, axis, glow::CLAMP_TO_EDGE as i32);
            }
            ensure!(
                gl.get_error() == glow::NO_ERROR,
                "could not initialize glyph textures"
            );
            Ok(Self {
                grid: Grid::default(),
                cells,
                font,
            })
        }
    }

    fn upload(
        &mut self,
        gl: &glow::Context,
        scene: Scene,
        size: Size,
        frame: &Frame,
    ) -> Result<()> {
        let old = (self.grid.cols, self.grid.rows);
        self.grid.draw(scene, size, frame);
        let (cols, rows) = (self.grid.cols, self.grid.rows);
        let pixels = glow::PixelUnpackData::Slice(Some(self.grid.bytes()));
        // SAFETY: exactly four bytes per grid cell. Reallocate only when
        // the output dimensions or the glyph magnification change.
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.cells));
            if (cols, rows) != old {
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    cols as i32,
                    rows as i32,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    pixels,
                );
                ensure!(
                    gl.get_error() == glow::NO_ERROR,
                    "could not allocate the character grid"
                );
            } else {
                gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    0,
                    cols as i32,
                    rows as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    pixels,
                );
            }
        }
        Ok(())
    }
}

pub struct Renderer {
    display: egl::Display,
    context: egl::Context,
    surface: egl::Surface,
    gl: glow::Context,
    program: Option<Program>,
    ascii: Option<Scene>,
    textures: Option<Textures>,
    window: Option<WlEglSurface>,
    // Keep the connection alive through eglTerminate and wl_egl_window_destroy.
    _conn: Option<Connection>,
}

impl Renderer {
    pub fn headless(size: Size) -> Result<Self> {
        // SAFETY: the surfaceless platform requires EGL_DEFAULT_DISPLAY.
        let display = unsafe {
            API.get_platform_display(
                PLATFORM_SURFACELESS_MESA,
                egl::DEFAULT_DISPLAY,
                &[egl::ATTRIB_NONE],
            )
        }
        .context("surfaceless EGL unavailable")?;
        Self::new(display, None, None, size)
    }

    pub fn wayland(conn: &Connection, wl: &WlSurface, size: Size) -> Result<Self> {
        let window = WlEglSurface::new(wl.id(), size.0, size.1)?;
        // SAFETY: the system Wayland backend owns this display and is retained in Self.
        let display = unsafe {
            API.get_platform_display(
                PLATFORM_WAYLAND,
                conn.backend().display_ptr().cast(),
                &[egl::ATTRIB_NONE],
            )
        }?;
        Self::new(display, Some(conn.clone()), Some(window), size)
    }

    fn new(
        display: egl::Display,
        conn: Option<Connection>,
        window: Option<WlEglSurface>,
        size: Size,
    ) -> Result<Self> {
        API.initialize(display).context("initializing EGL")?;
        API.bind_api(egl::OPENGL_ES_API)?;
        let kind = if window.is_some() {
            egl::WINDOW_BIT
        } else {
            egl::PBUFFER_BIT
        };
        let config = API
            .choose_first_config(
                display,
                &[
                    egl::SURFACE_TYPE,
                    kind,
                    egl::RENDERABLE_TYPE,
                    egl::OPENGL_ES3_BIT,
                    egl::RED_SIZE,
                    8,
                    egl::GREEN_SIZE,
                    8,
                    egl::BLUE_SIZE,
                    8,
                    egl::NONE,
                ],
            )?
            .context("no matching OpenGL ES 3 config")?;
        let context = API.create_context(
            display,
            config,
            None,
            &[egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE],
        )?;
        let surface = match &window {
            // SAFETY: the native EGL window lives until after destroy_surface.
            Some(w) => {
                unsafe { API.create_window_surface(display, config, w.ptr().cast_mut(), None) }?
            }
            None => API.create_pbuffer_surface(
                display,
                config,
                &[egl::WIDTH, size.0, egl::HEIGHT, size.1, egl::NONE],
            )?,
        };
        API.make_current(display, Some(surface), Some(surface), Some(context))?;
        if window.is_some() {
            // Wayland frame callbacks and our own cap pace the rendering.
            API.swap_interval(display, 0)?;
        }
        // SAFETY: this EGL context is current and all GL calls stay on this thread.
        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                API.get_proc_address(name)
                    .map_or(ptr::null(), |p| p as *const _)
            })
        };
        Ok(Self {
            display,
            context,
            surface,
            gl,
            program: None,
            ascii: None,
            textures: None,
            window,
            _conn: conn,
        })
    }

    pub fn load(&mut self, scene: Scene, custom: Option<&str>) -> Result<()> {
        let source = custom.or_else(|| scene.shader());
        if source.is_none() && self.ascii.is_some() {
            self.ascii = Some(scene);
            return Ok(());
        }
        let fragment = if let Some(source) = source {
            format!(
                "{}\n#line 1\n{}\n{}",
                include_str!("../shaders/common.glsl"),
                source,
                include_str!("../shaders/finish.glsl")
            )
        } else {
            if self.textures.is_none() {
                self.textures = Some(Textures::new(&self.gl)?);
            }
            include_str!("../shaders/ascii.glsl").to_owned()
        };
        let gl = &self.gl;
        // SAFETY: shader handles belong to this current context. Only replace
        // the old program after both stages compile and the new program links.
        unsafe {
            let id = gl.create_program().map_err(|e| anyhow!(e))?;
            for (kind, source) in [
                (glow::VERTEX_SHADER, VERTEX),
                (glow::FRAGMENT_SHADER, &fragment),
            ] {
                let shader = gl.create_shader(kind).map_err(|e| anyhow!(e))?;
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    let log = gl.get_shader_info_log(shader);
                    gl.delete_shader(shader);
                    gl.delete_program(id);
                    bail!("GLSL compilation failed: {log}");
                }
                gl.attach_shader(id, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(id);
            if !gl.get_program_link_status(id) {
                let log = gl.get_program_info_log(id);
                gl.delete_program(id);
                bail!("GLSL link failed: {log}");
            }
            gl.use_program(Some(id));
            if let Some(old) = self.program.take() {
                gl.delete_program(old.id);
            }
            let uniform = |name| gl.get_uniform_location(id, name);
            self.ascii = source.is_none().then_some(scene);
            if self.ascii.is_some() {
                gl.uniform_1_i32(uniform("cells").as_ref(), 0);
                gl.uniform_1_i32(uniform("font").as_ref(), 1);
            }
            self.program = Some(Program {
                id,
                resolution: uniform("resolution"),
                time: uniform("time"),
                sound: uniform("sound"),
                daylight: uniform("daylight"),
                pan: uniform("pan"),
                weather: uniform("weather"),
                scale: uniform("scale"),
            });
        }
        Ok(())
    }

    pub fn resize(&self, size: Size) {
        if let Some(window) = &self.window {
            window.resize(size.0, size.1, 0, 0);
        }
    }

    pub fn draw(&mut self, size: Size, frame: &Frame) -> Result<()> {
        let gl = &self.gl;
        let p = self.program.as_ref().expect("load a shader before drawing");
        if let Some(scene) = self.ascii {
            let textures = self.textures.as_mut().expect("ASCII textures initialized");
            textures.upload(gl, scene, size, frame)?;
            // SAFETY: the ASCII program is active and scale is its int uniform.
            unsafe {
                gl.uniform_1_i32(p.scale.as_ref(), textures.grid.scale as i32);
            }
        }
        // SAFETY: uniforms were obtained from the active program. The vertex
        // shader uses gl_VertexID only, with no external vertex buffers.
        unsafe {
            gl.viewport(0, 0, size.0, size.1);
            gl.uniform_2_f32(p.resolution.as_ref(), size.0 as f32, size.1 as f32);
            gl.uniform_1_f32(p.time.as_ref(), frame.time);
            gl.uniform_1_f32(p.daylight.as_ref(), frame.daylight);
            gl.uniform_2_f32(p.sound.as_ref(), frame.sound.bass, frame.sound.volume);
            gl.uniform_1_f32(p.pan.as_ref(), frame.pan);
            gl.uniform_1_i32(p.weather.as_ref(), frame.weather as i32);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
        Ok(())
    }

    pub fn present(&self) -> Result<()> {
        API.swap_buffers(self.display, self.surface)?;
        Ok(())
    }

    pub fn read_pixels(&self, Size(w, h): Size, pixels: &mut [u8]) -> Result<()> {
        ensure!(pixels.len() == (w * h * 4) as usize, "wrong readback size");
        // SAFETY: one RGBA8 pixel per texel, tightly packed with four-byte alignment.
        unsafe {
            self.gl.read_pixels(
                0,
                0,
                w,
                h,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(pixels)),
            );
            ensure!(self.gl.get_error() == glow::NO_ERROR, "GL readback failed");
        }
        let stride = w as usize * 4;
        for i in 0..h as usize / 2 {
            let (top, bottom) = pixels.split_at_mut((h as usize - i - 1) * stride);
            top[i * stride..(i + 1) * stride].swap_with_slice(&mut bottom[..stride]);
        }
        Ok(())
    }
}

pub fn save_png(Size(w, h): Size, pixels: &[u8], path: &Path) -> Result<()> {
    let file = File::create(path).with_context(|| format!("creating {}", path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(pixels)?;
    writer.finish()?;
    Ok(())
}

impl Drop for Renderer {
    fn drop(&mut self) {
        // SAFETY: release the active program before tearing down its context.
        if let Some(p) = self.program.take() {
            unsafe { self.gl.delete_program(p.id) }
        }
        if let Some(tex) = self.textures.take() {
            // SAFETY: neither glyph texture outlives the context.
            unsafe {
                self.gl.delete_texture(tex.cells);
                self.gl.delete_texture(tex.font);
            }
        }
        let _ = API.make_current(self.display, None, None, None);
        let _ = API.destroy_surface(self.display, self.surface);
        let _ = API.destroy_context(self.display, self.context);
        let _ = API.terminate(self.display);
    }
}
