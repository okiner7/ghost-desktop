use super::{Grid, hash, ink, mix, ramp};
use crate::render::Frame;

/// Each column has a clock and a repeating train of symbols. The leading
/// cell rewrites first, leaving a stable string behind it as the head falls.
pub(super) fn draw(grid: &mut Grid, f: &Frame) {
    const RUNES: &[u8] = b"01/\\|(){}[]:+=<>abcdef0123456789ABCDEF%?!";
    let a = f.sound;
    let t = f.time;
    let h = grid.rows as f32;
    for x in 0..grid.cols {
        let lane = hash(x, 725);
        let close = lane.powi(2);
        let length = h * (0.095 + 0.31 * hash(x, 29)) + 4.;
        let spacing = length + 3. + h * (0.09 + 0.45 * hash(x, 52));
        let speed = (7. + h * 0.17) * (0.47 + lane);
        let dx = (x as f32 / grid.cols as f32 - 0.5 + f.pan).abs();
        let pulse = (1. - (dx - a.age * 0.58).abs() * 11.).max(0.) * (1. - a.age).max(0.);
        let head = t * speed + hash(x, 31) * spacing + 3. * pulse;
        let hue = hash(x, 192);
        let trail = mix([0.10, 0.92, 0.45], [0.10, 0.74, 0.93], hue * hue);
        for y in 0..grid.rows {
            let behind = (head - y as f32).rem_euclid(spacing);
            if behind >= length {
                continue;
            }
            let age = behind / length;
            let cycle = ((head - y as f32) / spacing).floor() as i32;
            let mut seed = hash(x, y.wrapping_add((cycle as usize).wrapping_mul(269)));
            let rewrite = hash(x + 83, y) < 0.065 + 0.20 * a.highs;
            if rewrite || behind < 1. {
                seed = hash(x + 5, y.wrapping_add((t * 9.) as usize));
            }
            let mut ch = ramp(RUNES, seed);
            if lane < 0.24 {
                ch = ramp(b".:-|01", seed);
            }
            let intensity =
                (1. - age).powi(2) * (0.31 + 1.06 * close + 0.47 * pulse + 0.24 * a.volume);
            let tip = (1. - behind * 0.44).max(0.);
            let flash = if rewrite { a.highs * 0.48 } else { 0. };
            let color = mix(trail, [0.81, 1., 0.91], tip + 0.62 * pulse + flash);
            grid.cells[y * grid.cols + x] = ink(
                ch,
                color,
                intensity * (0.68 + 0.4 * seed) + tip * (0.51 + close * 0.55) + flash,
            );
        }
    }
}
