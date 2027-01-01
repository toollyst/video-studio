use kino_math::color::{REC709, Space, to_xyz};

use super::*;

const ALL: [Transform; 3] = [Transform::Plain, Transform::Aces2, Transform::Agx];

fn gpu() -> Option<Gpu> {
    match pollster::block_on(Gpu::open()) {
        Ok(gpu) => Some(gpu),
        Err(_) if std::env::var_os("KINO_GPU").is_none() => None,
        Err(e) => panic!("{e}"),
    }
}

fn with(transform: Transform, compress: bool) -> Finish {
    Finish {
        transform,
        compress,
        ..Finish::default()
    }
}

/// As a picture for light holds it: the bits, and the number that is. Nothing below 0.
fn half(x: f64) -> (u16, f64) {
    let power = (x.max(1e-9).log2().floor() as i32).max(-14);
    let step = 2.0_f64.powi(power - 10);
    let steps = (x / step).round();
    // The first of the 1024 steps of a power stands for the power itself.
    let bits = (f64::from(power + 14) * 1024.0 + steps) as u16;
    (bits, steps * step)
}

/// Finishes light that stands next to each other in a picture.
struct Card(Gpu, Finishing);

impl Card {
    fn new() -> Option<Self> {
        let gpu = gpu()?;
        let finishing = Finishing::new(&gpu);
        Some(Self(gpu, finishing))
    }

    fn finish(&mut self, light: &[[f64; 3]], finish: Finish) -> Vec<[u8; 3]> {
        let Self(gpu, finishing) = self;
        let all = light.iter().flat_map(|[r, g, b]| [*r, *g, *b, 1.0]);
        let bytes: Vec<u8> = all.flat_map(|x| half(x).0.to_le_bytes()).collect();
        let moment = Moment {
            finish,
            ..Moment::default()
        };
        let picture = gpu.picture(light.len() as u32, 1, |view| {
            finishing.draw(gpu, view, &moment, None, |light, _| {
                let to = light.texture();
                let (all, rows) = (to.as_image_copy(), Default::default());
                gpu.queue.write_texture(all, &bytes, rows, to.size());
            });
        });
        let picture = pollster::block_on(picture).unwrap();
        let points = picture.rgba.as_chunks::<4>().0.iter();
        points.map(|[r, g, b, _]| [*r, *g, *b]).collect()
    }
}

/// Light, and what OpenColorIO makes of it with ACES 2.0.
fn answers() -> Vec<[[f64; 3]; 2]> {
    let lines = include_str!("../../../tests/colors/aces2.txt").lines();
    let lines = lines.filter(|line| !line.starts_with('#')).map(|line| {
        let all: Vec<f64> = line
            .split_whitespace()
            .map(|x| x.parse().unwrap())
            .collect();
        [[all[0], all[1], all[2]], [all[3], all[4], all[5]]]
    });
    lines.collect()
}

fn largest(pairs: impl Iterator<Item = ([f64; 3], [f64; 3])>) -> f64 {
    let each = pairs.flat_map(|(a, b)| [0, 1, 2].map(|i| (a[i] - b[i]).abs()));
    each.fold(0.0, f64::max)
}

#[test]
fn aces_is_what_others_make_of_it() {
    let answers = answers();
    assert_eq!(answers.len(), 100);
    let ours = answers.iter().map(|[light, wanted]| {
        let is = finish(*light, &with(Transform::Aces2, false));
        (is, *wanted)
    });
    let most = largest(ours) * 255.0;
    println!("largest difference: {most:.4} of 255");
    assert!(most <= 1.0);
}

#[test]
fn the_card_makes_what_the_formula_says() {
    let Some(mut card) = Card::new() else { return };
    let mut light: Vec<_> = answers().iter().map(|[light, _]| *light).collect();
    let mut seed = 7_u64;
    let mut dice = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 11) as f64 / (1_u64 << 53) as f64
    };
    light.extend((0..2000).map(|_| [(); 3].map(|()| 0.0005 * 400_000_f64.powf(dice()))));
    let light: Vec<_> = light.iter().map(|one| one.map(|x| half(x).1)).collect();
    for transform in ALL {
        for compress in [false, true] {
            let how = with(transform, compress);
            let ours = light.iter().map(|one| finish(*one, &how));
            let drawn = card.finish(&light, how);
            let drawn = drawn.iter().map(|one| one.map(|x| f64::from(x) / 255.0));
            let most = largest(ours.zip(drawn)) * 255.0;
            println!("{transform:?} {compress}: {most:.4} of 255");
            assert!(most <= 1.0, "{transform:?} {compress} {most}");
        }
    }
}

#[test]
fn grey_stays_grey_and_never_gets_darker() {
    let Some(mut card) = Card::new() else { return };
    let grey: Vec<_> = (0..200)
        .map(|i| [0.001 * 100_000_f64.powf(f64::from(i) / 199.0); 3])
        .collect();
    for transform in ALL {
        let drawn = card.finish(&grey, with(transform, false));
        for (one, next) in drawn.iter().zip(&drawn[1..]) {
            let (least, most) = (one.iter().min().unwrap(), one.iter().max().unwrap());
            assert!(most - least <= 1, "{transform:?} {one:?}");
            assert!(one.iter().zip(next).all(|(a, b)| a <= b), "{transform:?}");
        }
        assert!(drawn[0][1] < 10 && drawn[199][1] > 250, "{transform:?}");
    }
}

#[test]
fn a_blue_light_that_gets_brighter_never_looks_darker() {
    let Some(mut card) = Card::new() else { return };
    let blue = Space::Srgb.to_acescg([0.0, 0.0, 1.0]);
    let light: Vec<_> = (0..256)
        .map(|i| blue.map(|x| x * 50.0 * f64::from(i) / 255.0))
        .collect();
    let [_, y, _] = to_xyz(REC709);
    for transform in ALL {
        for compress in [false, true] {
            let how = with(transform, compress);
            let fine = |x: &f64| x.is_finite() && *x >= 0.0;
            assert!(light.iter().all(|one| finish(*one, &how).iter().all(fine)));
            let drawn = card.finish(&light, how);
            let bright: Vec<_> = drawn
                .iter()
                .map(|one| {
                    let light = one.map(|x| kino_math::color::light(f64::from(x) / 255.0));
                    255.0 * on_screen(kino_math::dot(y, light))
                })
                .collect();
            for (one, next) in bright.iter().zip(&bright[1..]) {
                assert!(next - one >= -2.0, "{transform:?} {compress} {one} {next}");
            }
        }
    }
}

#[test]
fn the_grade_does_what_it_says() {
    let Some(mut card) = Card::new() else { return };
    let light: Vec<_> = answers().iter().map(|[light, _]| *light).collect();
    for transform in ALL {
        let usual = with(transform, false);
        let twice: Vec<_> = light.iter().map(|one| one.map(|x| 2.0 * x)).collect();
        let brighter = card.finish(
            &light,
            Finish {
                bright: 1.0,
                ..usual
            },
        );
        let drawn = card.finish(&twice, usual);
        let same = |(a, b): (&[u8; 3], &[u8; 3])| a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= 1);
        assert!(brighter.iter().zip(&drawn).all(same));

        let mut grey = |how: Finish| {
            let is = finish([0.18; 3], &how);
            let drawn = card.finish(&[[0.18; 3]], how)[0];
            assert!(
                is.iter()
                    .zip(drawn)
                    .all(|(a, b)| (a * 255.0 - f64::from(b)).abs() <= 1.0)
            );
            drawn
        };
        let [cold, warm] = [3000.0, 9000.0].map(|temperature| {
            grey(Finish {
                temperature,
                ..usual
            })
        });
        assert!(cold[2] > cold[0] && warm[0] > warm[2], "{cold:?} {warm:?}");
        let [magenta, green] = [50.0, -50.0].map(|tint| grey(Finish { tint, ..usual }));
        assert!(
            magenta[1] < magenta[0] && magenta[1] < magenta[2],
            "{magenta:?}"
        );
        assert!(green[1] > green[0] && green[1] > green[2], "{green:?}");
    }
    for is in [0.18, 0.5, 4.0] {
        let middle = grade::contrast([is; 3], 2.0, is);
        assert!(middle.iter().all(|x| (x - is).abs() <= 1e-6 * is));
        let [dark, bright] = [0.5, 2.0].map(|by| grade::contrast([is * by; 3], 2.0, is)[0]);
        assert!(dark < is * 0.3 && bright > is * 3.0, "{dark} {bright}");
    }

    // Whatever is allowed gives a picture.
    for (temperature, tint) in [(1000.0, 150.0), (1000.0, -150.0), (15000.0, 150.0)] {
        for (bright, contrast, middle) in [
            (20.0, 10.0, 0.18),
            (-20.0, 10.0, 10_000.0),
            (20.0, 0.0, 0.0001),
        ] {
            for transform in ALL {
                let how = Finish {
                    transform,
                    bright,
                    contrast,
                    middle,
                    temperature,
                    tint,
                    compress: true,
                    stripes: false,
                    ..Finish::default()
                };
                let ours = light.iter().map(|one| finish(*one, &how));
                assert!(ours.flatten().all(|x| (0.0..=1.0).contains(&x)), "{how:?}");
            }
        }
    }
}
