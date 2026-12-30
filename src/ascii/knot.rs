use super::{Grid, hash, ink, mix, ramp};
use crate::render::Frame;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Default)]
pub(super) struct Hit {
    depth: f32,
    nx: f32,
    ny: f32,
    nz: f32,
    u: f32,
}

fn rotate(x: f32, y: f32, (s, c): (f32, f32)) -> (f32, f32) {
    (x * c - y * s, x * s + y * c)
}

/// Sweep a tube along a 3D trefoil, resolving visibility at character
/// centers before assigning the ink. The strand can cross in front of itself.
pub(super) fn draw(grid: &mut Grid, f: &Frame) {
    let a = f.sound;
    let t = f.time;
    let w = grid.cols as f32;
    let h = grid.rows as f32;
    let scale = h.min(w * 2. / 3.);
    let ox = w * 0.5 - 0.5 - f.pan * scale * 0.85;
    let oy = h * 0.5 - 0.5;
    let rx = (0.53 * (t * 0.4).sin()).sin_cos();
    let ry = (0.7 * (t * 0.36 + 1.).cos()).sin_cos();
    let rz = (0.175 * t + 0.31).sin_cos();
    let samples = (scale * 6.0).ceil().max(120.) as usize;
    grid.depth.resize(grid.cells.len(), Hit::default());
    grid.depth.fill(Hit::default());
    for step in 0..samples {
        let u = TAU * step as f32 / samples as f32;
        let (s, c) = u.sin_cos();
        let (s2, c2) = (u * 2.).sin_cos();
        let (x, y, z) = (s + 2. * s2, c - 2. * c2, -(3. * u).sin());
        let (y, z) = rotate(y, z, rx);
        let (x, z) = rotate(x, z, ry);
        let (x, y) = rotate(x, y, rz);
        let perspective = 1. / (1. - 0.046 * z);
        let unit = 0.121 * scale * perspective;
        let cx = ox + 1.5 * x * unit;
        let cy = oy + y * unit;
        let d = (z + 4.) * 0.121 * scale;
        let radius = unit * (0.54 + 0.084 * a.bass + 0.034 * (u * 5. - t * 1.41).sin());
        let x0 = (cx - 1.5 * radius).floor().max(0.) as usize;
        let x1 = (cx + 1.5 * radius).ceil().min(w) as usize;
        let y0 = (cy - radius).floor().max(0.) as usize;
        let y1 = (cy + radius).ceil().min(h) as usize;
        for row in y0..y1 {
            let ny = (row as f32 - cy) / radius;
            let remaining = 1. - ny * ny;
            for col in x0..x1 {
                let nx = (col as f32 - cx) / (1.5 * radius);
                let d2 = remaining - nx * nx;
                if d2 <= 0. {
                    continue;
                }
                let nz = d2.sqrt();
                let depth = d + nz * radius;
                let hit = &mut grid.depth[row * grid.cols + col];
                if depth > hit.depth {
                    *hit = Hit {
                        depth,
                        nx,
                        ny,
                        nz,
                        u,
                    };
                }
            }
        }
    }

    let (sy, cx) = (t * 0.53).sin_cos();
    for (i, (&hit, cell)) in grid.depth.iter().zip(grid.cells.iter_mut()).enumerate() {
        let Hit {
            nx,
            ny,
            nz,
            u,
            depth,
        } = hit;
        if depth == 0. {
            continue;
        }
        let diffuse = (nx * cx * 0.43 + ny * (-0.55 + 0.16 * sy) + nz * 0.58).max(0.);
        let rim = (1. - nz).powi(2);
        let twist = (u * 6. - t * 1.17 + ny * 2.7 + nx).sin();
        let spec = (0.53 * nx - 0.41 * ny + 0.74 * nz).max(0.).powi(19);
        let travel = (0.5 + 0.5 * (u - 3.4 * a.age).cos()).powi(32) * (1. - a.age * 0.6).max(0.);
        let sparks = (hash(i, 52) > 0.93) as u8 as f32 * a.highs;
        let power = 0.16
            + 0.49 * diffuse
            + 0.48 * rim
            + 0.38 * spec
            + 0.13 * twist
            + 0.37 * travel
            + sparks;
        let hot = mix([1., 0.27, 0.095], [1., 0.69, 0.24], 0.46 + twist * 0.49);
        let color = mix(
            hot,
            [1., 0.95, 0.79],
            spec + rim * 0.83 + travel * 0.56 + 0.19 * diffuse,
        );
        let attenuation = (0.50 + 0.89 * depth / scale).clamp(0.55, 1.12);
        let ch = ramp(b".:~!+xoa%#@M", power * attenuation);
        *cell = ink(ch, color, (power * 1.27 + 0.12 * a.volume) * attenuation);
    }
}
