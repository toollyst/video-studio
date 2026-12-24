//! Makes the pictures in `tests/pictures`: `cargo run -p kino_assets --example patterns`. All of
//! them are calculated, and each fits to itself on every side.

use std::error::Error;
use std::f64::consts::PI;
use std::fs;
use std::path::Path;

use kino_math::{sin, sqrt};
use kino_media::PngWriter;

const SIDE: usize = 256;

/// Smooth, from 0 to 1, with so many hills across and down.
fn noise(at: [f64; 2], hills: [usize; 2], seed: usize) -> f64 {
    let at = [0, 1].map(|i| at[i] * hills[i] as f64);
    let corner = at.map(f64::floor);
    let part = [0, 1].map(|i| at[i] - corner[i]);
    let [u, v] = part.map(|x| x * x * (3.0 - 2.0 * x));
    let hill = |x: usize, y: usize| {
        let x = (corner[0] as usize + x) % hills[0];
        let y = (corner[1] as usize + y) % hills[1];
        let mixed = (x * 7919 + y * 104_729 + seed * 1299).wrapping_mul(2_654_435_761) >> 7;
        (mixed % 1024) as f64 / 1023.0
    };
    let row = |y| hill(0, y) * (1.0 - u) + hill(1, y) * u;
    row(0) * (1.0 - v) + row(1) * v
}

/// The color, how rough it is and how high.
type Looks = fn([f64; 2]) -> ([f64; 3], f64, f64);

fn wood([x, y]: [f64; 2]) -> ([f64; 3], f64, f64) {
    let bent = x + 0.06 * noise([x, y], [2, 3], 1);
    let ring = 0.5 + 0.5 * sin(2.0 * PI * (8.0 * bent + noise([x, y], [4, 2], 2)));
    let fiber = noise([x, y], [64, 4], 3);
    let dark = 0.6 * ring + 0.4 * fiber;
    let color = [0.72 - 0.3 * dark, 0.5 - 0.27 * dark, 0.3 - 0.2 * dark];
    (color, 0.45 + 0.3 * dark, 1.0 - 0.15 * dark)
}

fn bricks([x, y]: [f64; 2]) -> ([f64; 3], f64, f64) {
    let row = (y * 8.0).floor();
    let across = x * 4.0 + 0.5 * (row % 2.0);
    let brick = (across.floor() % 4.0) as usize + 4 * row as usize;
    let edge = |at: f64, long: f64| (at - at.floor()).min(1.0 - at + at.floor()) * long;
    // In rows of bricks, so that the gaps are as wide everywhere.
    let inside = edge(across, 2.0).min(edge(y * 8.0, 1.0));
    let up = ((inside - 0.06) / 0.06).clamp(0.0, 1.0);
    let rough = noise([x, y], [32, 32], 4);
    let own = noise(
        [(brick % 8) as f64 / 8.0, (brick / 8) as f64 / 4.0],
        [8, 4],
        5,
    );
    let red = [0.5 + 0.2 * own, 0.2 + 0.1 * own, 0.14 + 0.05 * own];
    let color = red.map(|x| (x - 0.08 * rough) * up + 0.6 * (1.0 - up));
    (color, 0.75 + 0.2 * rough, 0.9 * up + 0.1 * rough)
}

type Done = Result<(), Box<dyn Error>>;

fn write(name: &str, of: impl Fn(usize, usize) -> [f64; 3]) -> Done {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/pictures");
    let file = fs::File::create(folder.join(name))?;
    let mut png = PngWriter::new(file, SIDE as u32, SIDE as u32)?;
    for y in 0..SIDE {
        let row: Vec<_> = (0..SIDE)
            .flat_map(|x| {
                let [r, g, b] = of(x, y).map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8);
                [r, g, b, 255]
            })
            .collect();
        png.row(&row)?;
    }
    png.finish()?;
    Ok(())
}

fn main() -> Done {
    let at = |x, y| [x, y].map(|x| ((x % SIDE) as f64 + 0.5) / SIDE as f64);
    let all: [(&str, Looks); 2] = [("wood", wood), ("bricks", bricks)];
    for (name, looks) in all {
        write(&format!("{name}-color.png"), |x, y| looks(at(x, y)).0)?;
        write(&format!("{name}-rough.png"), |x, y| [looks(at(x, y)).1; 3])?;
        let high = |x, y| 4.0 * looks(at(x, y)).2;
        write(&format!("{name}-normal.png"), |x, y| {
            let across = high(x + SIDE - 1, y) - high(x + 1, y);
            // Rows go down, and green points up.
            let up = high(x, y + 1) - high(x, y + SIDE - 1);
            let long = sqrt(across * across + up * up + 4.0);
            [across, up, 2.0].map(|x| 0.5 + 0.5 * x / long)
        })?;
    }
    Ok(())
}
