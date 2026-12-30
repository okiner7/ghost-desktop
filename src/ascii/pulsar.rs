use super::{Grid, hash, ink, mix, ramp};
use crate::render::Frame;

/// A bundle of orbiting filaments. Small phase differences open and close
/// gaps between strands. A bass attack travels out once, like a wavefront.
pub(super) fn draw(grid: &mut Grid, f: &Frame) {
    let a = f.sound;
    let t = f.time;
    let size = grid.rows as f32;
    let aspect = grid.cols as f32 * 2. / (3. * size);
    let extent = aspect.min(1.);
    let wave = 0.16 + a.age * 0.52;
    let core = 0.213 + 0.017 * (t * 0.9).sin() + 0.023 * a.bass;
    let purple = [0.48, 0.32, 1.];
    let pink = [1., 0.29, 0.76];
    let white = [0.94, 0.92, 1.];
    for (i, cell) in grid.cells.iter_mut().enumerate() {
        let (col, row) = (i % grid.cols, i / grid.cols);
        let x = ((col as f32 + 0.5 - grid.cols as f32 * 0.5) * 2. / (3. * size) + f.pan * 0.55)
            / extent;
        let y = (row as f32 + 0.5 - size * 0.5) / size / extent;
        let r = (x * x + y * y).sqrt();
        let seed = hash(col, row);
        let shock = (1. - (r - wave).abs() * 46.).max(0.) * (1. - a.age * 0.69).max(0.);
        let star = seed > 0.969 && r > core * 0.76;
        if star {
            let twinkle = (t * (1. + seed) + hash(row, col) * 70.).sin() * 0.22 + 0.48;
            let peak = hash(col + 1, row);
            let ch = if peak > 0.95 {
                b'+'
            } else if peak > 0.85 {
                b':'
            } else {
                b'.'
            };
            *cell = ink(
                ch,
                [0.65, 0.68, 1.],
                twinkle * (0.5 + peak * 0.75 + a.highs),
            );
        }
        if shock > 0.09 && seed > 0.18 {
            *cell = ink(ramp(b".:+*", shock), [0.51, 0.78, 1.], shock);
        }
        if !(0.105..0.49).contains(&r) {
            continue;
        }
        let theta = y.atan2(x);
        let phase = theta - t * 0.36;
        let stretch = 0.037 * (phase * 3. + t * 0.51).sin() + 0.02 * (theta * 5. - t * 0.92).cos();
        let mut strength = 0.0f32;
        let mut hue = 0.;
        let mut sign = 0.;
        for j in 0..7 {
            let k = j as f32;
            let angle = phase * 2. + k * 0.49;
            let radius = core
                + 0.014 * k
                + stretch * angle.cos()
                + 0.033 * (angle + phase + t * 0.66).sin()
                + 0.011 * k * (phase + 0.16 * k).sin();
            let d = (r - radius).abs();
            let line = (1. - d * (68. + k * 4.)).max(0.);
            let arc = 0.56 + 0.44 * (theta * 3. + k * 1.42 - t * (0.7 + 0.18 * k)).cos();
            let power = (line * 0.85 + 0.32 / (1. + 3600. * d * d)) * (0.28 + arc * 0.86);
            if power > strength {
                strength = power;
                hue = k * 0.16;
                sign = angle;
            }
        }
        let inner = (1. - (r - core + 0.052).abs() * 110.).max(0.);
        let spoke = (0.5 + 0.5 * (13. * phase + 16. * r).cos()).powi(6);
        strength += 0.43 * inner * (0.42 + spoke) + 0.30 * shock;
        let glitter = (phase * 34. + r * 71. + seed * 21.).cos();
        let sparkle = glitter > 0.946 && strength > 0.12;
        strength *= 0.92 + 0.23 * seed + 0.28 * a.volume;
        if sparkle {
            strength += 0.22 + 0.58 * a.highs;
        }
        if strength > 0.067 {
            let base = mix(purple, pink, 0.5 + 0.47 * (phase + 3.2 * hue).sin());
            let color = mix(base, white, (strength - 0.74) * 1.78);
            let ch = if sparkle {
                b'*'
            } else if (0.25..0.48).contains(&strength) {
                if sign.cos() > 0. { b'/' } else { b'\\' }
            } else {
                ramp(b"..::+xX%#@", strength)
            };
            *cell = ink(ch, color, 0.16 + 1.24 * strength);
        }
    }
}
