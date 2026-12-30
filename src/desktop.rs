use crate::{
    Args, Scene, Size, Weather,
    ascii::Palette,
    inputs::{Atmosphere, Audio, Levels, daylight},
    render::{Frame, Renderer},
    workspace::Workspace,
};
use anyhow::{Context, Result};

use std::time::{Duration, Instant};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_callback, wl_compositor, wl_keyboard, wl_output, wl_region, wl_registry, wl_seat,
        wl_surface,
    },
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1 as shell, zwlr_layer_surface_v1 as layer,
};
use xkbcommon::xkb::{self, Keysym as K};

struct Output {
    proxy: wl_output::WlOutput,
    name: String,
    scale: i32,
}

struct State {
    outputs: Vec<Output>,
    size: Size,
    scale: i32,
    ready: bool,
    configured: bool,
    quit: bool,
    paused: bool,
    scene: Scene,
    weather: Weather,
    palette: Palette,
    magnification: Option<u8>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    keymap: Option<xkb::Keymap>,
    custom: bool,
}

impl State {
    fn configure(&mut self, w: i32, h: i32) {
        if w > 0 {
            self.size.0 = w;
        }
        if h > 0 {
            self.size.1 = h;
        }
    }

    fn pixels(&self) -> Result<Size> {
        let scale = |n: i32| {
            n.checked_mul(self.scale)
                .filter(|x| *x > 0)
                .context("invalid surface dimensions")
        };
        Ok(Size(scale(self.size.0)?, scale(self.size.1)?))
    }
}

pub fn run(args: &Args, custom: Option<&str>) -> Result<()> {
    let conn = Connection::connect_to_env().context("connect to Wayland or use --snapshot FILE")?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn)?;
    let q = &queue.handle();
    let mut state = State {
        outputs: vec![],
        size: args.size,
        scale: 1,
        ready: true,
        configured: false,
        quit: false,
        paused: false,
        scene: args.scene,
        weather: args.weather,
        palette: args.palette,
        magnification: args.scale,
        keyboard: None,
        keymap: None,
        custom: custom.is_some(),
    };
    for g in globals.contents().clone_list() {
        if g.interface == "wl_output" {
            let index = state.outputs.len();
            let proxy = globals.registry().bind(g.name, g.version.min(4), q, index);
            state.outputs.push(Output {
                proxy,
                name: format!("output-{index}"),
                scale: 1,
            });
        }
    }
    queue.roundtrip(&mut state)?;
    if args.list_outputs {
        for out in state.outputs {
            println!("{} (scale {})", out.name, out.scale);
        }
        return Ok(());
    }
    let compositor: wl_compositor::WlCompositor = globals.bind(q, 3..=6, ())?;
    let surface = compositor.create_surface(q, ());
    let mut workspace = None;
    let mut title = None;
    if args.wallpaper {
        let out = state
            .outputs
            .iter()
            .find(|o| args.output.as_ref().is_none_or(|name| name == &o.name))
            .context("no matching output, run --list-outputs")?;
        state.scale = out.scale;
        let shell: shell::ZwlrLayerShellV1 = globals
            .bind(q, 1..=4, ())
            .context("wallpaper mode requires wlr-layer-shell")?;
        let layer = shell.get_layer_surface(
            &surface,
            Some(&out.proxy),
            shell::Layer::Background,
            "ghost-desktop".to_owned(),
            q,
            (),
        );
        use layer::Anchor;
        layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
        layer.set_size(0, 0);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(layer::KeyboardInteractivity::None);
        let empty = compositor.create_region(q, ());
        surface.set_input_region(Some(&empty));
        empty.destroy();
        workspace = Workspace::watch(&out.name);
        eprintln!("Background on {}", out.name);
    } else {
        let wm: xdg_wm_base::XdgWmBase = globals.bind(q, 1..=5, ())?;
        let xdg = wm.get_xdg_surface(&surface, q, ());
        let top = xdg.get_toplevel(q, ());
        top.set_app_id("ghost-desktop".into());
        top.set_title("Ghost Desktop".into());
        title = Some(top);
        // A preview also works on headless compositors without a seat.
        let _seat: Result<wl_seat::WlSeat, _> = globals.bind(q, 1..=7, ());
    }
    surface.commit();
    while !state.configured && !state.quit {
        queue.blocking_dispatch(&mut state)?;
    }
    if state.quit {
        return Ok(());
    }
    let mut size = state.pixels()?;
    surface.set_buffer_scale(state.scale);
    let mut renderer = Renderer::wayland(&conn, &surface, size)?;
    renderer.load(state.scene, custom)?;
    let mut loaded = state.scene;
    let atmosphere = Atmosphere::new(args.weather, args.location);
    let audio = args.audio.then(Audio::start).transpose()?;
    let mut frame = Frame::default();
    let mut last = Instant::now();
    let interval = Duration::from_secs_f64(1.0 / args.fps as f64);
    let mut count = 0;
    let mut last_scale = state.scale;
    loop {
        queue.dispatch_pending(&mut state)?;
        if state.quit {
            break;
        }
        if !state.ready || state.paused {
            queue.blocking_dispatch(&mut state)?;
            if state.paused {
                last = Instant::now();
            }
            continue;
        }
        let ws = workspace.as_ref().map(Workspace::read).unwrap_or_default();
        if count > 0 && ws.fullscreen {
            // No frame is pending here. Check for workspace changes without spinning.
            std::thread::sleep(Duration::from_millis(200));
            queue.roundtrip(&mut state)?;
            last = Instant::now();
            continue;
        }
        if count > 0 {
            std::thread::sleep(interval.saturating_sub(last.elapsed()));
        }
        let now = Instant::now();
        let delta = (now - last).as_secs_f32().min(0.25);
        last = now;
        if state.pixels()? != size || last_scale != state.scale {
            size = state.pixels()?;
            renderer.resize(size);
            surface.set_buffer_scale(state.scale);
            last_scale = state.scale;
        }
        let scene_changed = loaded != state.scene && custom.is_none();
        if scene_changed {
            renderer.load(state.scene, None)?;
            loaded = state.scene;
        }
        if args.location.is_some() {
            state.weather = atmosphere.get();
        }
        if let Some(top) = &title
            && (count == 0
                || frame.weather != state.weather
                || scene_changed
                || frame.palette != state.palette
                || frame.scale != state.magnification)
        {
            let label = if custom.is_some() {
                "Custom".to_owned()
            } else {
                format!("{:?}", state.scene)
            };
            let style = if custom.is_none() && state.scene.shader().is_none() {
                format!(" · ASCII · {:?}", state.palette)
            } else {
                String::new()
            };
            top.set_title(format!(
                "Ghost Desktop · {label}{style} · {:?}",
                state.weather
            ));
        }
        frame.time += delta;
        frame.daylight = daylight(args.hour);
        frame.pan += (ws.pan - frame.pan) * (1.0 - (-5.0 * delta).exp());
        frame.weather = state.weather;
        frame.sound = if args.demo {
            Levels::demo(frame.time)
        } else {
            audio.as_ref().map(Audio::levels).unwrap_or_default()
        };
        frame.palette = state.palette;
        frame.scale = state.magnification;
        renderer.draw(size, &frame)?;
        // Only draw another frame when the compositor requests one. Occluded
        // surfaces can sleep indefinitely without submitting GPU work.
        state.ready = false;
        surface.frame(q, ());
        renderer.present()?;
        count += 1;
        if args.frames == Some(count) {
            break;
        }
    }
    drop(renderer);
    Ok(())
}

delegate_noop!(State: ignore wl_compositor::WlCompositor);
delegate_noop!(State: ignore wl_region::WlRegion);
delegate_noop!(State: ignore shell::ZwlrLayerShellV1);

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<wl_output::WlOutput, usize> for State {
    fn event(
        s: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_output::Event::Name { name } => s.outputs[*index].name = name,
            wl_output::Event::Scale { factor } => s.outputs[*index].scale = factor.max(1),
            _ => {}
        }
    }
}
impl Dispatch<wl_surface::WlSurface, ()> for State {
    fn event(
        s: &mut Self,
        _: &wl_surface::WlSurface,
        event: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_surface::Event::PreferredBufferScale { factor } = event {
            s.scale = factor.max(1);
        }
    }
}
impl Dispatch<layer::ZwlrLayerSurfaceV1, ()> for State {
    fn event(
        s: &mut Self,
        proxy: &layer::ZwlrLayerSurfaceV1,
        event: layer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            layer::Event::Configure {
                serial,
                width,
                height,
            } => {
                proxy.ack_configure(serial);
                s.configure(width as i32, height as i32);
                s.configured = true;
            }
            layer::Event::Closed => s.quit = true,
            _ => {}
        }
    }
}
impl Dispatch<xdg_wm_base::XdgWmBase, ()> for State {
    fn event(
        _: &mut Self,
        wm: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm.pong(serial);
        }
    }
}
impl Dispatch<xdg_surface::XdgSurface, ()> for State {
    fn event(
        s: &mut Self,
        proxy: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            proxy.ack_configure(serial);
            s.configured = true;
        }
    }
}
impl Dispatch<xdg_toplevel::XdgToplevel, ()> for State {
    fn event(
        s: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, .. } => s.configure(width, height),
            xdg_toplevel::Event::Close => s.quit = true,
            _ => {}
        }
    }
}
impl Dispatch<wl_callback::WlCallback, ()> for State {
    fn event(
        s: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        s.ready = true;
    }
}
impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        s: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        {
            if caps.contains(wl_seat::Capability::Keyboard) {
                if s.keyboard.is_none() {
                    s.keyboard = Some(seat.get_keyboard(q, ()));
                }
            } else if let Some(keyboard) = s.keyboard.take()
                && keyboard.version() >= 3
            {
                keyboard.release();
                s.keymap = None;
            }
        }
    }
}
impl Dispatch<wl_keyboard::WlKeyboard, ()> for State {
    fn event(
        s: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Keymap {
                format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1),
                fd,
                size,
            } => {
                s.keymap = crate::keys::read_map(fd, size);
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => {
                if let Some(key) = s
                    .keymap
                    .as_ref()
                    .and_then(|map| crate::keys::symbol(map, key))
                {
                    s.handle_key(key);
                }
            }
            _ => {}
        }
    }
}

impl State {
    fn handle_key(&mut self, key: K) {
        let ascii = !self.custom && self.scene.shader().is_none();
        match key {
            K::Escape | K::q | K::Q => self.quit = true,
            K::_1 | K::_2 | K::_3 | K::_4 if !self.custom => {
                self.scene = self.scene.bank()[(key.raw() - K::_1.raw()) as usize]
            }
            K::Tab if !self.custom => self.scene = self.scene.switch_bank(),
            K::p | K::P if ascii => self.palette = self.palette.next(),
            K::minus | K::equal | K::plus | K::KP_Add | K::KP_Subtract if ascii => {
                let auto = crate::ascii::auto_scale(self.size.1.saturating_mul(self.scale));
                let current = self.magnification.unwrap_or(auto);
                self.magnification = Some(if matches!(key, K::minus | K::KP_Subtract) {
                    current.saturating_sub(1).max(1)
                } else {
                    (current + 1).min(6)
                });
            }
            K::w | K::W => self.weather = self.weather.next(),
            K::space => self.paused = !self.paused,
            _ => {}
        }
    }
}
