use super::{Grid, hash, ink, mix, ramp};
use crate::render::Frame;

/// Project a folded sheet of horizontal text ribbons onto the grid. The
/// glyph follows the local tangent and overlapping folds catch extra light.
pub(super) fn draw(grid: &mut Grid, f: &Frame) {
    let a = f.sound;
    let t = f.time;
    let rows = grid.rows as f32;
    let strands = (grid.rows * 2).max(42);
    let sweep = a.age * 0.91 - 0.42;
    for col in 0..grid.cols {
        let x = (col as f32 + 0.5) / grid.cols as f32 - 0.5 + f.pan * 0.32;
        let wave = (1. - (x - sweep).abs() * 5.4).max(0.);
        let swell = (0.102 + 0.048 * a.bass) * (x * 6.6 - 0.65 * t).sin();
        for j in 0..strands {
            let z = j as f32 / strands as f32;
            let phase = 8.6 * x + z * 5.3 - t * 0.62;
            let phase2 = 14.8 * x - z * 4.6 + t * 0.48;
            let ripple = 0.019 * (x * 13. + z * 8.6 + t).cos();
            let y = 0.5
                + (z - 0.5) * 0.43
                + swell
                + 0.12 * phase.sin()
                + 0.064 * phase2.sin()
                + ripple
                + 0.033 * wave * (z * 8. - t).sin();
            let row = (y * rows) as i32;
            if row < 0 || row >= grid.rows as i32 {
                continue;
            }
            let fold = (0.43 + 0.636 * phase.cos()
                - 0.294 * phase2.cos()
                - 0.163 * (x * 13. + z * 8.6 + t).sin())
            .abs();
            let shine = 1. / (1. + 14. * fold * fold);
            let edge = (1. - (z - 0.5).abs() * 2.).max(0.).sqrt();
            let thread = 0.25 * (0.5 + 0.5 * (z * 78. + phase + t).cos()).powi(3);
            let glint = hash(col, j);
            let bright = 0.29 + shine * 0.72 + thread + wave * 0.21 + 0.17 * a.volume;
            let intensity = bright * edge * (0.78 + 0.35 * glint);
            let cell = &mut grid.cells[row as usize * grid.cols + col];
            let existing = cell[2] as f32 / 255.;
            if intensity < existing * 0.84 {
                continue;
            }
            let slope =
                1.03 * phase.cos() + 0.947 * phase2.cos() + 0.67 * (x * 6.6 - 0.65 * t).cos();
            let ch = if intensity < 0.24 {
                b'.'
            } else if intensity < 0.5 {
                if slope.abs() < 0.38 {
                    b'~'
                } else if slope > 0. {
                    b'\\'
                } else {
                    b'/'
                }
            } else {
                ramp(b"=+x*%#@", (intensity - 0.5) * 1.5)
            };
            let tip = glint > 0.986 - 0.066 * a.highs;
            let color = mix(
                [0.31, 0.39, 1.],
                [0.12, 1., 0.87],
                (0.5 + 0.44 * (phase + z).cos()) * 0.9,
            );
            let light = mix(color, [0.84, 1., 1.], (intensity - 0.74) * 2.15);
            *cell = if tip {
                ink(b'+', [0.77, 1., 1.], intensity + 0.34 * a.highs)
            } else {
                ink(ch, light, intensity + 0.13 * existing)
            };
        }
    }
}
