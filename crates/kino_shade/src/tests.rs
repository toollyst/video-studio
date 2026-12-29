use std::f64::consts::PI;

use naga::valid::{Capabilities, ValidationFlags, Validator};

use super::by_hand::{Is, Known, UP, is_white, sent_back, white, wrong_paints};
use super::*;

#[test]
fn the_table_is_what_the_formula_gives() {
    let side = 0..SPLIT_SIDE;
    let all = side.clone().flat_map(|j| side.clone().map(move |i| (i, j)));
    let all: Vec<_> = all
        .map(|(i, j)| {
            let [i, j] = [i, j].map(|x| f64::from(x) / 31.0);
            sent_back((0.01 + 0.99 * i).powi(2), j)
        })
        .collect();
    if std::env::var_os("KINO_ACCEPT").is_some() {
        let numbers = all.as_flattened().iter();
        let bytes = numbers.flat_map(|x| ((x * 65535.0).round() as u16).to_le_bytes());
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/split.bin");
        std::fs::write(path, bytes.collect::<Vec<u8>>()).unwrap();
        return;
    }
    assert_eq!(split().count(), all.len());
    for (is, wanted) in split().zip(all) {
        for (is, wanted) in is.into_iter().zip(wanted) {
            assert!(
                (f64::from(is) - wanted).abs() <= 2.0 / 65535.0,
                "{is} {wanted}"
            );
        }
    }
}

#[test]
fn a_shader_keeps_its_lines_and_loses_what_only_people_read() {
    let (out, count) = bare::<99>("a = b / c; // d\n    // e\n\n  f(1,  2);\n");
    assert_eq!(as_text(&out[..count]), "a = b / c; \n\n\nf(1,  2);\n");
    for (is, file) in [
        (LIGHT, include_str!("light.wgsl")),
        (MAPS, include_str!("maps.wgsl")),
    ] {
        assert!(!is.contains("//") && is.len() < file.len());
        assert_eq!(is.lines().count(), file.lines().count());
    }
}

/// How much of the light of a sun comes back when it was everywhere once. The suns are where the
/// mirrors and where matte surfaces send much, each with the weight that makes it even.
fn of_all_suns(known: &mut Known, is: &Is, v: [f64; 3]) -> f64 {
    const FINE: usize = 144;
    let wide = is[4].powi(4) + 2.0 * is[8] * is[9].powi(4);
    let mirrors = [wide.min(1.0).powf(0.25), is[9]].map(|r| r.max(0.045).powi(2));
    let mut sum = 0.0;
    for lobe in 0..3 {
        for i in 0..FINE {
            for j in 0..FINE {
                let [i, j] = [i, j].map(|x| (x as f64 + 0.5) / FINE as f64);
                let across = |cos: f64| {
                    let (y, x) = (2.0 * PI * j).sin_cos();
                    let sin = (1.0 - cos * cos).max(0.0).sqrt();
                    [sin * x, sin * y, cos]
                };
                let l = match mirrors.get(lobe) {
                    Some(a) => {
                        let h = across(((1.0 - i) / (1.0 + (a * a - 1.0) * i)).sqrt());
                        let vh = v[0] * h[0] + v[2] * h[2];
                        [0, 1, 2].map(|k| 2.0 * vh * h[k] - v[k])
                    }
                    None => across(i.sqrt()),
                };
                if l[2] <= 0.0 {
                    continue;
                }
                let half = [0, 1, 2].map(|k| v[k] + l[k]);
                let long = half.iter().map(|x| x * x).sum::<f64>().sqrt();
                let (nh, vh) = (half[2] / long, long / 2.0);
                let often = mirrors.map(|a| {
                    let d = a * a / (PI * (nh * nh * (a * a - 1.0) + 1.0).powi(2));
                    d * nh / (4.0 * vh)
                });
                let often = often.iter().sum::<f64>() + l[2] / PI;
                sum += known.light(is, UP, v, l, [1.0, 0.0]) / (PI * often);
            }
        }
    }
    sum / (FINE * FINE) as f64
}

#[test]
fn nothing_makes_light_of_the_sun() {
    let mut known = Known::default();
    for (is, v) in white() {
        is_white(&is, of_all_suns(&mut known, &is, v), 1.002);
    }
}

/// For light that is the same from all around.
const EVEN: &str = "fn kino_evenly_lit(n: vec3f) -> vec3f { return vec3f(1.0); }
fn kino_mirrored(n: vec3f, v: vec3f, r: f32) -> vec3f { return vec3f(1.0); }";

/// What a graphics card would say.
fn read(paint: &str) -> Result<(), Wrong> {
    let rest = &(EVEN.to_owned()
        + "const kino_SRGB = mat3x3f(); const kino_P3 = mat3x3f();
        @group(0) @binding(0) var<uniform> kino_sun: vec4f;
        @group(0) @binding(1) var<storage, read> kino_rows: array<vec4f>;
        @fragment fn kino_point() -> @location(0) vec4f {
            let s = surface(Point(), Surface());
            let n = kino_sun.xyz + push(Point());
            let is = kino_ready(s, n, n, n, n.xy);
            return vec4f(is.rest + kino_from(is, n), max(1.0, kino_rows[0].x));
        }");
    let paint = Paint {
        name: "Test".into(),
        text: paint.into(),
    };
    let programs = paint.programs(LIGHT, rest, false)?;
    let pictured = paint.programs(LIGHT, rest, true)?.whole;
    for program in [&programs.alone, &programs.whole, &pictured] {
        let module = naga::front::wgsl::parse_str(program).map_err(|error| {
            let line = error.location(program).map(|at| at.line_number);
            programs.wrong(line, &error.emit_to_string(program))
        })?;
        let mut validator = Validator::new(ValidationFlags::all(), Capabilities::default());
        validator.validate(&module).map_err(|error| {
            let line = error.location(program).map(|at| at.line_number);
            programs.wrong(line, &error.emit_to_string(program))
        })?;
    }
    Ok(())
}

const OPEN: &str = "fn surface(at: Point, own: Surface) -> Surface {\n    var s = own;\n    ";
const CLOSE: &str = "\n    return s;\n}\n";

#[test]
fn a_paint_says_what_a_surface_is_like() {
    let good = [
        Paint::default().text,
        format!("{OPEN}s.roughness = fract(at.place.x);{CLOSE}"),
        format!("{OPEN}s = Surface();{CLOSE}"),
        // Comments can hold anything, and some hold others.
        format!("/* @group(0) /* kino_sun */ fn max */\n{OPEN}// @fragment kino_rows{CLOSE}// end"),
        format!("const waves = 3.0;\n{OPEN}s.normal.x += sin(at.place.x * waves);{CLOSE}"),
        format!("{OPEN}{CLOSE}fn push(at: Point) -> vec3f {{ return at.normal * 0.1; }}"),
        format!("var<private> seed: f32;\nstruct Mine {{ max: f32 }}\n{OPEN}seed = 1.0;{CLOSE}"),
    ];
    for text in good {
        assert_eq!(read(&text), Ok(()), "{text}");
    }
}

#[test]
fn a_paint_that_wants_more_is_wrong_and_says_where() {
    let inside = |line: &str| format!("{OPEN}{line}{CLOSE}");
    let whys = [
        "no definition in scope for identifier: `sun`",
        "`around`",
        "`lens`",
        "\"kino_rows\" is not for a paint",
        "\"kino_fifth\" is not for a paint",
        "\"@\"",
        "\"max\"",
        "change a copy",
    ];
    let paints = wrong_paints().into_iter().zip(whys);
    let more = [
        (inside("s.base_color = ;"), 3, "expected expression"),
        ("\nfn other() {}".into(), 1, "there is no fn surface"),
        // Good by itself, but not what is asked for.
        (
            "\n\nfn surface(x: f32) -> f32 { return x; }".into(),
            3,
            "f32",
        ),
        (
            "fn surface(at: Point, own: Surface) -> Surface { if own.ior > 1.0 { return own; } }"
                .into(),
            1,
            "return",
        ),
    ];
    for (text, line, why) in paints
        .map(|((text, line), why)| (text, line, why))
        .chain(more)
    {
        let wrong = read(&text).unwrap_err();
        assert_eq!(wrong.line, line, "{text}\n{wrong:?}");
        assert!(
            wrong.why.contains(why) && !wrong.why.contains('\n'),
            "{wrong:?}"
        );
    }
}

/// What is not used would still cost time at every point.
#[test]
fn without_pictures_the_program_has_nothing_about_them() {
    for pictured in [false, true] {
        let paint = Paint::default().programs(LIGHT, "", pictured).unwrap();
        for name in ["kino_takes", "kino_p0", "textureSample", "dpdx"] {
            assert_eq!(paint.whole.contains(name), pictured, "{name}");
            assert!(!paint.alone.contains(name), "{name}");
        }
    }
}

/// How much of the program a function is: all that it calculates, and how often it reads the
/// table, both with everything that it calls.
fn work(module: &naga::Module, function: &naga::Function) -> [usize; 2] {
    let mut all = [function.expressions.len(), 0];
    for (_, one) in function.expressions.iter() {
        let more = match one {
            naga::Expression::CallResult(other) => work(module, &module.functions[*other]),
            naga::Expression::ImageLoad { .. } => [0, 1],
            _ => continue,
        };
        all = [0, 1].map(|i| all[i] + more[i]);
    }
    all
}

/// Where a processor draws, it does all of the light for every point, also what the surface does
/// not have. A picture is as slow as this is long.
#[test]
fn the_light_does_nothing_twice() {
    let rest = &(EVEN.to_owned()
        + "@group(0) @binding(0) var<uniform> kino_sun: vec4f;
        const kino_SRGB = mat3x3f(); const kino_P3 = mat3x3f();");
    let program = Paint::default().programs(LIGHT, rest, false).unwrap().whole;
    let module = naga::front::wgsl::parse_str(&program).unwrap();
    let [[once, reads], [each, again]] = ["kino_ready", "kino_from"].map(|name| {
        let named = |(_, one): &(_, &naga::Function)| one.name.as_deref() == Some(name);
        let (_, light) = module.functions.iter().find(named).unwrap();
        work(&module, light)
    });
    println!("{once} and {each} expressions, {reads} readings of the table");
    // The table is read in four places at once: for the roughness below and that of the coat,
    // each also as the least that the sun can have, and for what the coat throws down again.
    assert_eq!(reads, 5 * 4);
    assert_eq!(again, 0);
    assert!(once + each < 1000 && each < 300, "{once} {each}");
}
