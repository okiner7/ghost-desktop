//! Text is the source of each ASCII frame. The very same grid feeds stdout
//! and the glyph shader, so an exported frame contains actual characters.
mod cascade;
pub mod font;
mod knot;
mod pulsar;
mod tide;

use crate::{Scene, Size, Weather, render::Frame};
use clap::ValueEnum;
use std::io::{self, Write};

#[derive(Debug, Clone, Copy, PartialEq, Default, ValueEnum)]
pub enum Palette {
    #[default]
    Native,
    Mono,
    Amber,
    Mint,
}

impl Palette {
    pub fn next(self) -> Self {
        let options = Self::value_variants();
        options[(self as usize + 1) % options.len()]
    }

    fn apply(self, rgb: Color) -> Color {
        let peak = rgb[0].max(rgb[1]).max(rgb[2]);
        match self {
            Self::Native => rgb,
            Self::Mono => [peak; 3],
            Self::Amber => [peak, 0.68 * peak, 0.24 * peak],
            Self::Mint => [0.31 * peak, peak, 0.73 * peak],
        }
    }
}

type Color = [f32; 3];
type Cell = [u8; 4]; // RGB ink + printable ASCII byte
const BLANK: Cell = [0, 0, 0, b' '];

fn ink(ch: u8, color: Color, intensity: f32) -> Cell {
    debug_assert!((32..=126).contains(&ch));
    let [r, g, b] = color.map(|c| (c * intensity * 255.) as u8);
    if r.max(g).max(b) < 4 {
        BLANK
    } else {
        [r, g, b, ch]
    }
}

fn mix(a: Color, b: Color, x: f32) -> Color {
    let x = x.clamp(0., 1.);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * x)
}

fn ramp(chars: &[u8], v: f32) -> u8 {
    chars[((v.clamp(0., 1.) * (chars.len() - 1) as f32) + 0.5) as usize]
}

// Stable noise indexed by cell and animation phase. Nothing depends on render FPS.
fn hash(x: usize, y: usize) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e3779b9) ^ (y as u32).wrapping_mul(0x85ebca6b);
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    ((n ^ (n >> 16)) >> 8) as f32 / 16777216.
}

#[derive(Default)]
pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    pub scale: u8,
    cells: Vec<Cell>,
    depth: Vec<knot::Hit>,
}

pub fn auto_scale(height: i32) -> u8 {
    (height / 900).clamp(1, 6) as u8
}

impl Grid {
    pub fn bytes(&self) -> &[u8] {
        self.cells.as_flattened()
    }

    pub fn write_text(&self, mut writer: impl Write) -> io::Result<()> {
        let mut line = vec![b'\n'; self.cols + 1];
        for row in self.cells.chunks(self.cols) {
            for (dest, cell) in line.iter_mut().zip(row) {
                *dest = cell[3];
            }
            writer.write_all(&line)?;
        }
        Ok(())
    }

    pub fn draw(&mut self, scene: Scene, Size(width, height): Size, frame: &Frame) {
        let scale = frame.scale.unwrap_or_else(|| auto_scale(height));
        self.cols = (width as usize / (font::WIDTH * scale as usize)).max(1);
        self.rows = (height as usize / (font::HEIGHT * scale as usize)).max(1);
        self.scale = scale;
        self.cells.resize(self.cols * self.rows, BLANK);
        self.cells.fill(BLANK);
        match scene {
            Scene::Pulsar => pulsar::draw(self, frame),
            Scene::Tide => tide::draw(self, frame),
            Scene::Knot => knot::draw(self, frame),
            Scene::Cascade => cascade::draw(self, frame),
            _ => unreachable!("classic scenes have their own shader"),
        }
        if frame.weather != Weather::Clear {
            self.weather(frame);
        }
        if frame.palette != Palette::Native {
            for cell in &mut self.cells {
                let rgb = frame
                    .palette
                    .apply([cell[0] as f32, cell[1] as f32, cell[2] as f32]);
                cell[..3].copy_from_slice(&rgb.map(|x| x as u8));
            }
        }
    }

    fn weather(&mut self, f: &Frame) {
        // Atmospheric effects are characters too. Leave the bright strokes intact.
        for (i, c) in self.cells.iter_mut().enumerate() {
            if c[0].max(c[1]).max(c[2]) > 96 {
                continue;
            }
            let col = i % self.cols;
            let row = i / self.cols;
            let speed = 0.65 + 0.7 * hash(col, 72);
            let dropped = |rate: f32| row.wrapping_sub((f.time * rate * speed) as usize);
            let ice = [0.63, 0.82, 1.];
            match f.weather {
                Weather::Rain if hash(col, dropped(26.)) > 0.976 => {
                    *c = ink(b'|', ice, 0.45 * speed)
                }
                Weather::Snow if hash(col, dropped(5.)) > 0.986 => {
                    *c = ink(b'*', ice, 0.69 * speed)
                }
                Weather::Fog => {
                    let mist = (row as f32 / self.rows as f32
                        + 0.2 * (col as f32 * 0.06 + f.time * 0.35).sin())
                    .clamp(0., 1.);
                    if hash(col, row) < mist * 0.55 {
                        *c = ink(b'.', ice, mist * 0.46);
                    }
                }
                _ => {}
            }
        }
    }
}
