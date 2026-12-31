//! Which lights there are for the card, and which of them reach which part of a picture.
//!
//! The picture is cut into cells, 16 across, 9 down and 24 into the distance, as in Olsson,
//! Billeter and Assarsson, "Clustered deferred and forward shading" (2012). Each has a bit for
//! every light, so there is no light that has no room, and every point adds up what reaches it in
//! the same order.

use std::f64::consts::PI;

use kino_frame::{Lamp, Light, Photo};
use kino_math::{dot, log2, pow, sqrt, subtract, unit};

use crate::scene_pass::{Axes, BRIGHTEST, seen_from};
use crate::shadows::Plan;

const ACROSS: usize = 16;
const DOWN: usize = 9;
const DEEP: usize = 24;

/// What lies closer to the end of a cell than this part of it is in both.
const BESIDE: f64 = 1e-3;

/// All lights as the shader wants them.
#[derive(Default)]
pub(crate) struct Lamps {
    /// What a white surface sends of the light from all around.
    pub(crate) around: [f32; 3],
    /// Four times four numbers for each, and behind them two such rows for each slice that a light
    /// looks at.
    pub(crate) rows: Vec<[f32; 16]>,
    /// How many of these are lights.
    pub(crate) count: usize,
    /// What to do with a place to find its cell.
    pub(crate) cells: [f32; 4],
    /// The bits of all cells, and how many numbers each has.
    pub(crate) bits: Vec<u32>,
    pub(crate) words: usize,
}

/// A part of the world that is a little larger than what a lamp lights. The middle is as the
/// camera sees it.
struct Ball {
    number: usize,
    middle: [f64; 3],
    radius: f64,
}

/// Through what the lights are seen: the camera, its lens as in the shader, and how large the
/// picture is. A flat picture has the lens `None`.
pub(crate) struct Seen<'a> {
    pub(crate) axes: &'a Axes,
    pub(crate) from: [f64; 3],
    pub(crate) lens: Option<[f32; 3]>,
    /// See [`kino_frame::Camera::shift`].
    pub(crate) shift: [f64; 2],
    pub(crate) size: [u32; 2],
    /// The light that is white.
    pub(crate) white: f64,
    /// Where they stop, as [`crate::Quality`] says it.
    pub(crate) faint: f64,
    /// What throws shadows in which light.
    pub(crate) shadows: &'a Plan,
}

/// Puts them together, and says how many cannot be used.
pub(crate) fn lamps(lights: &[Light], seen: &Seen<'_>) -> (Lamps, u32) {
    let (mut all, mut around, mut left_out) = (Lamps::default(), None, 0);
    let (mut suns, mut balls) = (Vec::new(), Vec::new());
    let faint = faint(lights, seen.faint);
    for (at, light) in lights.iter().enumerate() {
        let number = all.rows.len();
        let light = match *light {
            // Whoever has the photo says better how much comes from where.
            Light::Photo(Photo { lux, .. }) => Light::Around {
                lux,
                color: [1.0; 3],
            },
            light => light,
        };
        let size = match light {
            Light::Sun { size, .. } => size,
            _ => 0.0,
        };
        let row = match light {
            Light::Around { lux, color } if around.is_none() => {
                around = sent(lux, color, seen.white);
                left_out += u32::from(around.is_none());
                continue;
            }
            Light::Around { .. } | Light::Photo(_) => None,
            Light::Sun {
                toward, lux, color, ..
            } => {
                let way = unit(toward.map(f64::from)).map(|way| seen_from(seen.axes, way));
                let row = way.zip(sent(lux, color, seen.white));
                row.map(|([x, y, z], [r, g, b])| {
                    suns.push(number);
                    [x, y, z, -1.0, r, g, b, 0.0, 0.0, 0.0, 0.0, 0.0]
                })
            }
            Light::Lamp(lamp) => row(&lamp, seen, faint).map(|(row, middle, radius)| {
                balls.push(Ball {
                    number,
                    middle,
                    radius,
                });
                row
            }),
        };
        match row {
            Some(row) => {
                // Where its slices are is counted from behind the last light.
                let mut whole = [0.0; 16];
                whole[..12].copy_from_slice(&row);
                whole[12..].copy_from_slice(&seen.shadows.row_of(at, size));
                all.rows.push(whole);
            }
            None => left_out += 1,
        }
    }
    all.around = around.unwrap_or_default();
    all.words = all.rows.len().div_ceil(32);
    let count = all.rows.len();
    all.count = count;
    for row in &mut all.rows {
        row[12] = (count as f32) + 2.0 * row[12];
    }
    let slices = seen.shadows.slices.iter().flat_map(|slice| slice.rows);
    all.rows.extend(slices);
    match seen.lens.filter(|_| !balls.is_empty()) {
        Some(lens) => cut(&mut all, &suns, &balls, (lens, seen.shift), seen.size),
        // One cell for all of it.
        None => {
            all.bits = vec![0; all.words];
            for number in suns.into_iter().chain(balls.iter().map(|ball| ball.number)) {
                mark(&mut all.bits, number);
            }
        }
    }
    (all, left_out)
}

fn mark(cell: &mut [u32], number: usize) {
    if let Some(word) = cell.get_mut(number / 32) {
        *word |= 1 << (number % 32);
    }
}

/// What a white surface that faces the light sends to the camera, where 1 is white.
pub(crate) fn sent(lux: f32, color: [f32; 3], white: f64) -> Option<[f32; 3]> {
    let fine = lux.is_finite() && color.iter().all(|x| x.is_finite());
    fine.then(|| {
        color.map(|x| {
            let sent = f64::from(lux) * f64::from(x) / PI / white;
            sent.clamp(-BRIGHTEST, BRIGHTEST) as f32
        })
    })
}

/// Where a lamp among these ends that has no end of its own, when all together end at `all`. A
/// thousand that are faint can still be bright.
pub(crate) fn faint(lights: &[Light], all: f64) -> f64 {
    let endless = |light: &&Light| matches!(light, Light::Lamp(lamp) if lamp.reach.is_none());
    all / lights.iter().filter(endless).count().max(1) as f64
}

/// What a white surface one metre away sends of the light of a lamp, at most, where 1 is white,
/// and how far it reaches.
pub(crate) fn reach(lamp: &Lamp, white: f64, faint: f64) -> Option<(f64, f64)> {
    let color = sent(lamp.candela, lamp.color, white)?;
    let most = color
        .iter()
        .fold(0.0, |most: f64, x| most.max(f64::from(*x)));
    let reach = lamp.reach.map_or(sqrt(most / faint), f64::from);
    Some((most, reach.clamp(1e-3, 1e12)))
}

/// A lamp as the shader wants it, and a ball around what it lights.
fn row(lamp: &Lamp, seen: &Seen<'_>, faint: f64) -> Option<([f32; 12], [f64; 3], f64)> {
    let color = sent(lamp.candela, lamp.color, seen.white)?;
    let away = subtract(lamp.at, seen.from);
    let at = seen_from(seen.axes, away);
    let size = f64::from(lamp.size).clamp(1e-3, 1e6);
    let (_, reach) = reach(lamp, seen.white, faint)?;
    let (mut cone, mut middle, mut radius) = ([0.0, 0.0, 0.0, 1.0], away, reach);
    if let Some(is) = lamp.cone {
        let toward = unit(is.toward.map(f64::from))?;
        let [inside, outside] = is.cos.map(f64::from);
        let steep = 1.0 / (inside - outside).max(1e-4);
        let [x, y, z] = seen_from(seen.axes, toward.map(|x| -x * steep));
        cone = [x, y, z, (-outside * steep) as f32];
        // The smallest ball around the part of a ball that a cone cuts out.
        let along = if outside > std::f64::consts::FRAC_1_SQRT_2 {
            radius = reach / (2.0 * outside);
            radius
        } else if outside > 0.0 {
            radius = reach * sqrt(1.0 - outside * outside);
            reach * outside
        } else {
            0.0
        };
        middle = [0, 1, 2].map(|i| away[i] + toward[i] * along);
    }
    let middle = seen.axes.map(|axis| dot(middle, axis));
    let [x, y, z] = at;
    let [r, g, b] = color;
    let [cx, cy, cz, c] = cone;
    let (size, end) = ((size * size) as f32, (1.0 / reach / reach) as f32);
    let row = [x, y, z, size, r, g, b, end, cx, cy, cz, c];
    let fine = row.iter().all(|x| x.is_finite());
    fine.then_some((row, middle, radius))
}

/// Finds the cells that each ball touches.
fn cut(
    all: &mut Lamps,
    suns: &[usize],
    balls: &[Ball],
    (lens, shift): ([f32; 3], [f64; 2]),
    size: [u32; 2],
) {
    let [sx, sy, near] = lens.map(f64::from);
    let words = all.words;
    let far = |ball: &Ball| -ball.middle[2] + ball.radius;
    let first = |ball: &Ball| -ball.middle[2] - ball.radius;
    let last = balls.iter().map(far).fold(near, f64::max) * (1.0 + BESIDE);
    let begins = balls.iter().map(first).fold(last, f64::min);
    let begins = begins.max(near).max(last * 1e-4);
    // The distances of the cells grow evenly in how many times the last one they are.
    let more = DEEP as f64 / log2(last / begins).max(1e-6);
    let less = -log2(begins) * more;
    let ends = |deep: usize| pow(2.0, (deep as f64 - less) / more);
    let part = |deep: f64| (log2(deep.max(near)) * more + less).clamp(0.0, DEEP as f64 - 1.0);

    let mut cell = vec![0; words];
    for number in suns {
        mark(&mut cell, *number);
    }
    all.bits = cell.repeat(ACROSS * DOWN * DEEP);
    for ball in balls {
        let ([x, y, z], radius) = (ball.middle, ball.radius * (1.0 + BESIDE));
        let deep = -z;
        if deep + radius <= near {
            continue;
        }
        let from = part((deep - radius) * (1.0 - BESIDE)) as usize;
        let to = part((deep + radius) * (1.0 + BESIDE)) as usize;
        for slice in from..=to {
            // The piece of the ball that is so far away, in a box.
            let mut nearest = (deep - radius).max(near);
            let mut farthest = deep + radius;
            if slice > 0 {
                nearest = nearest.max(ends(slice) * (1.0 - BESIDE));
            }
            if slice + 1 < DEEP {
                farthest = farthest.min(ends(slice + 1) * (1.0 + BESIDE));
            }
            let beside = deep - deep.clamp(nearest.min(farthest), farthest.max(nearest));
            let wide = sqrt((radius * radius - beside * beside).max(0.0));
            let span = |at: f64, (scale, shift): (f64, f64), count: usize| {
                let over = |x: f64, by: [f64; 2]| x * scale / if x < 0.0 { by[0] } else { by[1] };
                let low = over(at - wide, [nearest, farthest]);
                let high = over(at + wide, [farthest, nearest]);
                let cells = |x: f64| (x - scale * shift + 1.0) / 2.0 * count as f64;
                let [low, high] = [cells(low) - BESIDE, cells(high) + BESIDE];
                let last = count as f64;
                (low < last && high >= 0.0).then(|| {
                    let to = high.min(last - 1.0) as usize;
                    low.max(0.0) as usize..=to
                })
            };
            let across = span(x, (sx, shift[0]), ACROSS);
            let down = span(-y, (sy, -shift[1]), DOWN);
            let Some((across, down)) = across.zip(down) else {
                continue;
            };
            for row in down {
                for column in across.clone() {
                    let at = ((slice * DOWN + row) * ACROSS + column) * words;
                    mark(&mut all.bits[at..at + words], ball.number);
                }
            }
        }
    }
    let [wide, high] = size.map(f64::from);
    let cells = [ACROSS as f64 / wide, DOWN as f64 / high, more, less];
    all.cells = cells.map(|x| x as f32);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::by_hand::Dice;

    const AXES: Axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    /// Points in the light of a lamp, looked up as the shader does it.
    #[test]
    fn the_cell_of_every_lit_point_has_the_bit() {
        let mut dice = Dice(5);
        let size = [1920, 1080];
        let lens = [35.0_f32 / 18.0, 35.0 / 18.0 * 16.0 / 9.0, 0.1];
        let seen = Seen {
            axes: &AXES,
            from: [0.0; 3],
            lens: Some(lens),
            shift: [0.0; 2],
            size,
            white: 100.0,
            faint: 0.0005,
            shadows: &Plan::default(),
        };
        let far = |dice: &mut Dice| kino_math::pow(10.0, dice.between(-1.0, 3.0));
        for _ in 0..20 {
            let lights = (0..100).map(|_| {
                let deep = far(&mut dice);
                let mut across = || dice.between(-0.8, 0.8) * deep;
                let at = [across(), across(), -deep];
                Light::Lamp(Lamp {
                    at,
                    candela: 100.0,
                    color: [1.0; 3],
                    size: 0.05,
                    blurs: 1.0,
                    aside: [0.0; 3],
                    reach: Some((far(&mut dice) / 10.0) as f32),
                    cone: None,
                    shadows: false,
                })
            });
            let lights: Vec<_> = lights.collect();
            let (all, _) = lamps(&lights, &seen);
            let (mut found, mut set) = (0, 0);
            for (number, light) in lights.iter().enumerate() {
                let Light::Lamp(lamp) = light else { continue };
                let reach = f64::from(lamp.reach.unwrap_or_default());
                for _ in 0..200 {
                    let place = lamp.at.map(|x| x + dice.between(-1.0, 1.0) * reach * 0.57);
                    let [x, y, z] = place;
                    let [sx, sy, near] = lens.map(f64::from);
                    let [x, y] = [x * sx / -z, y * sy / -z];
                    if -z < near || x.abs() >= 1.0 || y.abs() >= 1.0 {
                        continue;
                    }
                    let [a, b, more, less] = all.cells;
                    let column = ((x + 1.0) / 2.0 * f64::from(size[0])) as f32 * a;
                    let row = ((1.0 - y) / 2.0 * f64::from(size[1])) as f32 * b;
                    let deep = (kino_math::log2(-z) as f32 * more + less).clamp(0.0, 23.0);
                    let cell = (deep as usize * DOWN + row as usize) * ACROSS + column as usize;
                    let word = all.bits[cell * all.words + number / 32];
                    assert!(word & 1 << (number % 32) != 0, "{lamp:?} {place:?}");
                    found += 1;
                }
            }
            set += all.bits.iter().map(|word| word.count_ones()).sum::<u32>();
            let part = f64::from(set) / (100 * ACROSS * DOWN * DEEP) as f64;
            assert!(found > 1000 && part < 0.3, "{found} {part}");
        }
    }

    /// `cargo nextest run -p kino_render --release --run-ignored only --no-capture a_thousand_lamps`
    #[test]
    #[ignore = "measures time"]
    #[allow(clippy::disallowed_methods)]
    fn a_thousand_lamps_take_little_time() {
        let mut dice = Dice(5);
        let seen = Seen {
            axes: &AXES,
            from: [0.0; 3],
            lens: Some([2.0, 3.5, 0.1]),
            shift: [0.0; 2],
            size: [1920, 1080],
            white: 100.0,
            faint: 0.0005,
            shadows: &Plan::default(),
        };
        let lights = (0..1024).map(|_| {
            let at = [0; 3].map(|_| dice.between(-20.0, 20.0));
            Light::Lamp(Lamp {
                at,
                candela: 100.0,
                color: [1.0; 3],
                size: 0.05,
                blurs: 1.0,
                aside: [0.0; 3],
                reach: Some(3.0),
                cone: None,
                shadows: false,
            })
        });
        let lights: Vec<_> = lights.collect();
        let begins = std::time::Instant::now();
        for _ in 0..100 {
            assert_eq!(lamps(&lights, &seen).1, 0);
        }
        println!("{:?} for each picture", begins.elapsed() / 100);
    }
}
