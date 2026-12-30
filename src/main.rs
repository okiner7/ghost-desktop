mod ascii;
mod desktop;
mod inputs;
mod keys;
mod render;
mod workspace;

use anyhow::{Context, Result, ensure};
use ascii::{Grid, Palette};
use clap::{ArgGroup, Parser, ValueEnum};
use inputs::{Levels, Location, Track, Weather};
use render::{Frame, Renderer};
use std::{
    fs,
    io::{self, IsTerminal, Write},
    path::PathBuf,
};

#[derive(Clone, Copy, PartialEq, Debug, ValueEnum)]
enum Scene {
    Pulsar,
    Tide,
    Knot,
    Cascade,
    Void,
    Orbit,
    Silk,
    Fluid,
}

impl Scene {
    const ASCII: [Self; 4] = [Self::Pulsar, Self::Tide, Self::Knot, Self::Cascade];
    const CLASSIC: [Self; 4] = [Self::Void, Self::Orbit, Self::Silk, Self::Fluid];

    fn shader(self) -> Option<&'static str> {
        match self {
            Self::Void => Some(include_str!("../shaders/void.glsl")),
            Self::Orbit => Some(include_str!("../shaders/orbit.glsl")),
            Self::Silk => Some(include_str!("../shaders/silk.glsl")),
            Self::Fluid => Some(include_str!("../shaders/fluid.glsl")),
            _ => None,
        }
    }

    fn bank(self) -> [Self; 4] {
        if self.shader().is_some() {
            Self::CLASSIC
        } else {
            Self::ASCII
        }
    }

    fn switch_bank(self) -> Self {
        let slot = self.bank().iter().position(|&s| s == self).unwrap();
        if self.shader().is_some() {
            Self::ASCII[slot]
        } else {
            Self::CLASSIC[slot]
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
    group(ArgGroup::new("export").args(["snapshot","stream","text"])),
    version,
    about,
    after_help = "Preview keys: 1–4 scene, Tab ASCII/classic, +/- scale, P palette, W weather, Space pause, Esc quit."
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
    /// Choose an ASCII scene or a classic shader
    #[arg(short, long, value_enum, default_value_t = Scene::Pulsar)]
    scene: Scene,
    /// ASCII pixel magnification (auto by default)
    #[arg(long, value_parser=clap::value_parser!(u8).range(1..=6))]
    scale: Option<u8>,
    /// ASCII ink palette
    #[arg(long, value_enum, default_value_t=Palette::Native)]
    palette: Palette,
    /// Print one plain ASCII frame to stdout without opening EGL
    #[arg(long, conflicts_with = "shader")]
    text: bool,
    /// Silent test pulses for audio-reactive motion, no audio device needed
    #[arg(long, conflicts_with = "audio")]
    demo: bool,
    /// Sync an export to a local audio track through FFmpeg
    #[arg(long, requires="export", conflicts_with_all=["audio","demo"],value_name="PATH")]
    audio_file: Option<PathBuf>,
    /// Local GLSL file implementing vec3 scene(vec2 p)
    #[arg(long, conflicts_with = "scene")]
    shader: Option<PathBuf>,
    /// Frame rate limit
    #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u32).range(1..=240))]
    fps: u32,
    /// Preview or export dimensions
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
    time: f64,
    /// Close after this many frames
    #[arg(long, conflicts_with_all=["snapshot","text"], value_parser=clap::value_parser!(u64).range(1..))]
    frames: Option<u64>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    ensure!(
        (args.time as f32).is_finite() && args.time >= 0.0,
        "time must be finite and non-negative"
    );
    if args.shader.is_some() || args.scene.shader().is_some() {
        ensure!(
            !args.text && args.scale.is_none() && args.palette == Palette::Native,
            "--text, --scale and custom palettes need an ASCII scene"
        );
    }
    let custom = args
        .shader
        .as_ref()
        .map(|p| fs::read_to_string(p).with_context(|| format!("reading {}", p.display())))
        .transpose()?;
    if args.snapshot.is_some() || args.stream || args.text {
        let mut track = args
            .audio_file
            .as_deref()
            .map(|p| Track::open(p, args.time))
            .transpose()?;
        let mut levels = |index: u64| -> Result<Levels> {
            let time = args.time + index as f64 / f64::from(args.fps);
            if let Some(track) = track.as_mut() {
                track.at(time)
            } else if args.demo {
                Ok(Levels::demo(time as f32))
            } else {
                Ok(Levels::default())
            }
        };
        let mut frame = Frame {
            time: args.time as f32,
            daylight: inputs::daylight(args.hour),
            sound: levels(0)?,
            weather: args.weather,
            scale: args.scale,
            palette: args.palette,
            ..Frame::default()
        };
        if args.text {
            let mut grid = Grid::default();
            grid.draw(args.scene, args.size, &frame);
            grid.write_text(io::stdout().lock())?;
            return Ok(());
        }
        let mut renderer = Renderer::headless(args.size)?;
        renderer.load(args.scene, custom.as_deref())?;
        let mut pixels = vec![0u8; (args.size.0 * args.size.1 * 4) as usize];
        if let Some(path) = &args.snapshot {
            renderer.draw(args.size, &frame)?;
            renderer.read_pixels(args.size, &mut pixels)?;
            return render::save_png(args.size, &pixels, path);
        }
        let mut out = io::stdout().lock();
        ensure!(
            !out.is_terminal(),
            "pipe --stream to FFmpeg or redirect it to a file"
        );
        for index in 0..args.frames.context("--stream requires --frames")? {
            frame.time = (args.time + index as f64 / f64::from(args.fps)) as f32;
            frame.sound = levels(index)?;
            renderer.draw(args.size, &frame)?;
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
            "--text --time 1 --palette mono --scale 2",
            "--scene knot --demo",
            "--stream --frames 12 --audio-file clip.wav",
        ] {
            Args::try_parse_from(std::iter::once("ghost").chain(args.split_whitespace())).unwrap();
        }
        for args in [
            "--wallpaper --snapshot a.png",
            "--fps 0",
            "--scale 0",
            "--scale 7",
            "--audio --demo",
            "--audio-file track.wav",
            "--text --audio-file clip.wav --demo",
            "--text --frames 2",
            "--stream --frames 1 --text",
            "--text --shader example.glsl",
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
