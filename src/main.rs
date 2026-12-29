mod desktop;
mod inputs;
mod render;
mod workspace;

use anyhow::{Context, Result, ensure};
use clap::{ArgGroup, Parser, ValueEnum};
use inputs::{Location, Weather};
use render::{Frame, Renderer};
use std::{
    fs,
    io::{self, IsTerminal, Write},
    path::PathBuf,
};

#[derive(Clone, Copy, PartialEq, Debug, ValueEnum)]
enum Scene {
    Midnight,
    Void,
    Silk,
    Orbit,
    Sanctuary,
    Fluid,
}

impl Scene {
    fn source(self) -> &'static str {
        match self {
            Self::Midnight => include_str!("../shaders/midnight.glsl"),
            Self::Void => include_str!("../shaders/void.glsl"),
            Self::Silk => include_str!("../shaders/silk.glsl"),
            Self::Orbit => include_str!("../shaders/orbit.glsl"),
            Self::Sanctuary => include_str!("../shaders/sanctuary.glsl"),
            Self::Fluid => include_str!("../shaders/fluid.glsl"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Size(i32, i32);

impl std::str::FromStr for Size {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (w, h) = s.split_once('x').ok_or("expected WIDTHxHEIGHT")?;
        let dimension = |s: &str| {
            s.parse::<i32>()
                .ok()
                .filter(|n| (1..=8192).contains(n))
                .ok_or("dimensions must be in 1..8192")
        };
        Ok(Self(dimension(w)?, dimension(h)?))
    }
}

#[derive(Parser, Debug)]
#[command(
    group(ArgGroup::new("export").args(["snapshot","stream"])),
    version,
    about,
    after_help = "Preview keys: 1–6 scene, W weather, Space pause, Esc quit."
)]
struct Args {
    /// Use the Wayland background layer instead of a preview window
    #[arg(long, conflicts_with = "export")]
    wallpaper: bool,
    /// Wayland connector name, e.g. DP-1 (defaults to the first advertised output)
    #[arg(long, requires = "wallpaper")]
    output: Option<String>,
    /// Print available Wayland outputs and exit
    #[arg(long, conflicts_with_all = ["export","wallpaper"])]
    list_outputs: bool,
    #[arg(short, long, value_enum, default_value_t = Scene::Midnight)]
    scene: Scene,
    /// Local GLSL file implementing vec3 scene(vec2 p)
    #[arg(long, conflicts_with = "scene")]
    shader: Option<PathBuf>,
    /// Frame rate limit
    #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u32).range(1..=240))]
    fps: u32,
    /// Preview or PNG dimensions
    #[arg(long, default_value = "1280x720", conflicts_with = "wallpaper")]
    size: Size,
    /// Animate using the default audio output monitor (requires parec)
    #[arg(long, conflicts_with = "export")]
    audio: bool,
    /// Atmospheric overlay (also the fallback for live weather)
    #[arg(long, value_enum, default_value_t = Weather::Clear)]
    weather: Weather,
    /// Opt in to Open-Meteo via curl with explicit LAT,LON
    #[arg(
        long,
        value_name = "LAT,LON",
        allow_hyphen_values = true,
        conflicts_with = "export"
    )]
    location: Option<Location>,
    /// Fixed local hour instead of the system clock
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..24))]
    hour: Option<u8>,
    /// Save a single PNG without connecting to Wayland
    #[arg(long, value_name = "FILE")]
    snapshot: Option<PathBuf>,
    /// Write uncompressed RGBA frames to stdout for FFmpeg
    #[arg(long, requires = "frames")]
    stream: bool,
    /// Initial animation time in seconds during export
    #[arg(long, requires = "export", default_value_t = 0.0)]
    time: f32,
    /// Close after this many frames
    #[arg(long, conflicts_with="snapshot", value_parser=clap::value_parser!(u64).range(1..))]
    frames: Option<u64>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    ensure!(
        args.time.is_finite() && args.time >= 0.0,
        "time must be finite and non-negative"
    );
    let custom = args
        .shader
        .as_ref()
        .map(|p| fs::read_to_string(p).with_context(|| format!("reading {}", p.display())))
        .transpose()?;
    if args.snapshot.is_some() || args.stream {
        let mut renderer = Renderer::headless(args.size)?;
        renderer.load(custom.as_deref().unwrap_or(args.scene.source()))?;
        let mut frame = Frame {
            time: args.time,
            daylight: inputs::daylight(args.hour),
            weather: args.weather,
            ..Frame::default()
        };
        let mut pixels = vec![0u8; (args.size.0 * args.size.1 * 4) as usize];
        if let Some(path) = &args.snapshot {
            renderer.draw(args.size, &frame);
            renderer.read_pixels(args.size, &mut pixels)?;
            return render::save_png(args.size, &pixels, path);
        }
        let mut out = io::stdout().lock();
        ensure!(
            !out.is_terminal(),
            "pipe --stream to FFmpeg or redirect it to a file"
        );
        for index in 0..args.frames.context("--stream requires --frames")? {
            frame.time = args.time + index as f32 / args.fps as f32;
            renderer.draw(args.size, &frame);
            renderer.read_pixels(args.size, &mut pixels)?;
            out.write_all(&pixels)?;
        }
        return Ok(());
    }
    desktop::run(&args, custom.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cli_modes() {
        for args in [
            "--wallpaper",
            "--snapshot a.png --time 2",
            "--shader test.glsl",
            "--location -5.0,12",
            "--stream --frames 45 --time 2",
        ] {
            Args::try_parse_from(std::iter::once("ghost").chain(args.split_whitespace())).unwrap();
        }
        for args in [
            "--wallpaper --snapshot a.png",
            "--fps 0",
            "--output DP-1",
            "--size 800x0",
            "--size 8193x1",
            "--stream",
            "--stream --frames 10 --audio",
            "--time 2",
            "--hour 24",
            "--location 1,181",
            "--shader a --scene void",
        ] {
            assert!(
                Args::try_parse_from(std::iter::once("ghost").chain(args.split_whitespace()))
                    .is_err(),
                "{args}"
            );
        }
    }
}
