//! V-15: no fixed value is one that nothing can have. Commands ask here too, so that whatever one
//! of them does not take cannot be written in another way either. Of values that change with time
//! only the keys in layers and of a sky are looked at, not what comes out between them. What only a newer
//! version can know is not looked at either.

use kino_math::color::Space;
use kino_math::{FrameRate, Time, Timecode};

use super::{Broken, Rule, field, is_beyond, motion, placed, times, way};
use crate::change::{Place, Step};
use crate::data::Piece;
use crate::date::day_of;
use crate::entity_records::Map;
use crate::field::Field;
use crate::files::Project;
use crate::json::{Is, Json};
use crate::keyable::{Own, surface_way};
use crate::openpbr::{Property, Sort};
use crate::records::{Body, Point};
use crate::scene_records::{Clock, Fog, Follow, Row, World};
use crate::value::{Color, Value};

/// A value that nothing can have.
#[derive(Clone, Debug, PartialEq)]
pub struct Limit {
    /// One of [`LIMITS`].
    pub name: &'static str,
    /// The way to it, from what was looked at.
    pub path: Vec<Step>,
    /// Why, for people.
    pub say: String,
    /// What can be there.
    pub fix: String,
    /// The numbers that are wrong. Whoever corrects one of two sees by this that the other one is
    /// not new.
    pub bad: Vec<String>,
}

/// What all of them are called.
pub const LIMITS: [&str; 90] = [
    "power",
    "size.box",
    "size.plane",
    "size.lamp",
    "size.keys",
    "radius",
    "height",
    "length",
    "round",
    "count",
    "sensor",
    "lens",
    "exposure",
    "shutter",
    "filter",
    "brighter",
    "motionBlur",
    "opens",
    "ev",
    "daylight",
    "loud",
    "fade",
    "unit",
    "temperature",
    "cone",
    "disc",
    "soft",
    "sky.color",
    "sky.nits",
    "sky.least",
    "sky.most",
    "sky.time",
    "sky.date",
    "sky.haze",
    "sky.cover",
    "sky.turn",
    "sky.lux",
    "sky.toward",
    "sky.finds",
    "world.suns",
    "world.light",
    "world.warm",
    "world.size",
    "world.angle",
    "world.long",
    "world.every",
    "world.far",
    "world.takes",
    "world.ahead",
    "world.part",
    "world.darker",
    "fog.density",
    "fog.height",
    "fog.falloff",
    "fog.start",
    "fog.glow",
    "fog.max",
    "fog.dims",
    "fog.ahead",
    "corners.reach",
    "corners.amount",
    "earth.lat",
    "earth.long",
    "earth.north",
    "earth.zone",
    "value.color",
    "value.nits",
    "value.least",
    "value.most",
    "value.number",
    "value.switch",
    "value.factor",
    "value.direction",
    "value.range",
    "picture",
    "grade.bright",
    "grade.contrast",
    "grade.temperature",
    "grade.tint",
    "grade.middle",
    "timecode",
    "reach",
    "follow",
    "far",
    "stay.least",
    "stay.most",
    "word",
    "item",
    "hold.len",
    "step.every",
];

/// How far each number of a grade can go: where the formulas hold, and where nothing gets larger
/// than a picture can hold.
pub const RANGES: [(&str, f64, f64); 5] = [
    ("bright", -20.0, 20.0),
    ("contrast", 0.0, 10.0),
    ("temperature", 1000.0, 1_000_000.0),
    ("tint", -150.0, 150.0),
    ("middle", 0.0001, 10_000.0),
];
/// What a sensor, a lens, an aperture and a speed can be. Nobody makes a picture with more.
const RANGE_OF_CAMERA: [f64; 2] = [0.001, 1_000_000.0];
/// Whether a side of a sensor or a lens can be so many millimeters.
pub(crate) fn is_of_camera(is: f64) -> bool {
    (RANGE_OF_CAMERA[0]..=RANGE_OF_CAMERA[1]).contains(&is)
}
/// How many times light can be doubled or halved, and which exposure values there are.
pub const STOPS: f64 = 60.0;
/// Nobody sees more of a way than so many times of it.
const MOST_BLUR: f64 = 10.0;
/// The loudest that anything can be made, in dB.
pub const LOUDEST: f64 = 100.0;
const GRADES: [&str; 5] = [
    "grade.bright",
    "grade.contrast",
    "grade.temperature",
    "grade.tint",
    "grade.middle",
];

/// Nothing when nothing is `bad`. `path` is empty when it is all of what was looked at.
pub(crate) fn limit(
    name: &'static str,
    path: &'static str,
    at: usize,
    bad: Vec<String>,
    say: &str,
    fix: &str,
) -> Vec<Limit> {
    if bad.is_empty() {
        return Vec::new();
    }
    let (say, fix) = (say.to_string(), fix.to_string());
    let path = match path {
        "" => Vec::new(),
        _ => way(&[], path, &[at]),
    };
    vec![Limit {
        name,
        path,
        say,
        fix,
        bad,
    }]
}

/// As it stands in a file.
fn written(is: &dyn Field) -> String {
    let mut line = String::new();
    is.write().write_line(&mut line);
    line
}

/// Those of them that are wrong.
fn those(all: &[f64], wrong: &dyn Fn(f64) -> bool) -> Vec<String> {
    let all = all.iter().filter(|x| wrong(**x));
    all.map(|x| written(x)).collect()
}

/// What an entity is made of.
#[must_use]
pub fn body(body: &Body) -> Vec<Limit> {
    let mut out = Vec::new();
    let mut length = |name, path: &'static str, all: &[f64], from_0: bool| {
        let field = path.rsplit('.').next().unwrap_or_default();
        let bad = those(all, &|x| x < 0.0 || x == 0.0 && !from_0);
        let (say, fix) = match from_0 {
            true => (format!("\"{field}\" cannot be below 0"), "write 0 or more"),
            false => {
                let say = format!("\"{field}\" has to be more than 0");
                (say, "write only numbers above 0")
            }
        };
        out.extend(limit(name, path, 0, bad, &say, fix));
    };
    for (path, is) in body.lengths().into_iter().flatten() {
        let all = is.fixed().unwrap_or_default();
        let (name, from_0) = match path {
            "params.size" if all.len() == 2 => ("size.plane", false),
            "params.size" if all.len() == 1 => ("size.lamp", true),
            "params.reach" => ("size.lamp", false),
            "params.size" => ("size.box", false),
            "params.radius" => ("radius", false),
            "params.height" => ("height", false),
            "params.length" => ("length", true),
            "params.round" => ("round", true),
            "params.power" => ("power", true),
            // All others have two ends.
            _ => continue,
        };
        length(name, path, all, from_0);
    }
    if let Body::Camera(is) = body {
        out.extend(of_camera("sensor", "sensor", &is.sensor));
    }
    for (path, is) in body.lengths().into_iter().flatten() {
        let all = is.fixed().unwrap_or_default();
        out.extend(match body {
            Body::Camera(_) => of_camera(path, path, all),
            Body::Sun(_) if path == "params.size" => of_light("disc", path, all),
            _ => [too_far(path, all), of_light(path, path, all)].concat(),
        });
    }
    if let Some(unit) = body.unit()
        && !Body::UNITS.contains(&unit)
    {
        let (say, fix) = ("a lamp has no such \"unit\"", "write lumen or candela");
        out.extend(limit("unit", "params.unit", 0, vec![unit.into()], say, fix));
    }
    for (path, is, [least, most]) in body.counts().into_iter().flatten() {
        let bad = Vec::from_iter((is < least || is > most).then(|| is.to_string()));
        let field = path.rsplit('.').next().unwrap_or_default();
        let say = format!("\"{field}\" is a whole number from {least} to {most}");
        let fix = format!("write a number from {least} to {most}");
        out.extend(limit("count", path, 0, bad, &say, &fix));
    }
    let colored = match body {
        Body::Point(is) => is.color.as_ref().map(|is| (vec![field("color")], is)),
        _ => {
            let tone = body.tone().and_then(Value::fixed);
            tone.map(|is| (vec![field("params"), field("color")], &is.0))
        }
    };
    if let Some((way, json)) = colored {
        out.extend(tone(json).into_iter().map(|one| {
            let path = [&way[..], &one.path[..]].concat();
            Limit { path, ..one }
        }));
    }
    out
}

/// Whether a length goes further than any can. How bright a light is has no end.
fn too_far(path: &'static str, all: &[f64]) -> Vec<Limit> {
    let bad = match path {
        "params.power" => Vec::new(),
        _ => those(all, &is_beyond),
    };
    let field = path.rsplit('.').next().unwrap_or_default();
    let say = format!("\"{field}\" is further than anything can be");
    limit("far", path, 0, bad, &say, SHORTER)
}

const SHORTER: &str = "write at most 10000000000000000, which is a year of light";

/// A color that says how much of the light is left.
fn tone(json: &Json) -> Vec<Limit> {
    let names = ["value.color", "value.nits", "value.least", "value.most"];
    color(names, "color", Some(json), true)
}

/// What a number of a light can be, when that has two ends. `path` is where it is written.
fn of_light(name: &str, path: &'static str, all: &[f64]) -> Vec<Limit> {
    let (name, least, most, say, fix) = match name {
        "params.temperature" => (
            "temperature",
            // The coldest that is still something.
            f64::MIN_POSITIVE,
            f64::MAX,
            "\"temperature\" is more than 0 kelvins",
            "write 2700 for a warm bulb, or 6500 for white",
        ),
        "params.cone" => (
            "cone",
            1.0,
            180.0,
            "\"cone\" goes from 1 to 180 degrees",
            "write how wide it shines, or make it shine all around",
        ),
        // With 90 it is half of the sky. That none is below 0 is said of all lamps.
        "disc" => (
            "disc",
            f64::MIN,
            90.0,
            "\"size\" of a sun goes from 0 to 90 degrees",
            "write 0.53 for the sun as it looks from the earth",
        ),
        "params.soft" => (
            "soft",
            0.0,
            1.0,
            "\"soft\" goes from 0 to 1",
            "write 0 for a sharp edge",
        ),
        _ => return Vec::new(),
    };
    let bad = those(all, &|x| !(least..=most).contains(&x));
    limit(name, path, 0, bad, say, fix)
}

/// What a number of a camera can be. `path` is where it is written.
fn of_camera(field: &str, path: &'static str, all: &[f64]) -> Vec<Limit> {
    let last = field.rsplit('.').next().unwrap_or_default();
    let (name, [least, most]) = match last {
        "sensor" => ("sensor", RANGE_OF_CAMERA),
        "lens" => ("lens", RANGE_OF_CAMERA),
        "shutter" => ("shutter", [RANGE_OF_CAMERA[0], 360.0]),
        "filter" => ("filter", [0.0, STOPS]),
        "brighter" => ("brighter", [-STOPS, STOPS]),
        "motionBlur" => ("motionBlur", [0.0, MOST_BLUR]),
        // The moment of the picture is one of those in which it is open.
        "opens" => ("opens", [-1.0, 0.0]),
        _ => ("exposure", RANGE_OF_CAMERA),
    };
    between(name, path, last, all, [least, most])
}

/// The numbers called `field` that are not from `least` to `most`.
pub(crate) fn between(
    name: &'static str,
    path: &'static str,
    field: &str,
    all: &[f64],
    [least, most]: [f64; 2],
) -> Vec<Limit> {
    let bad = those(all, &|x| !(least..=most).contains(&x));
    let range = format!("from {least} to {most}");
    let say = format!("\"{field}\" goes {range}");
    limit(name, path, 0, bad, &say, &format!("write a number {range}"))
}

/// How bright a scene is to its cameras.
#[must_use]
pub fn ev(is: f64) -> Vec<Limit> {
    between("ev", "", "ev", &[is], [-STOPS, STOPS])
}

/// How much of the light of the day comes in.
#[must_use]
pub fn daylight(is: f64) -> Vec<Limit> {
    between("daylight", "", "daylight", &[is], [0.0, STOPS])
}

/// When it is in a scene, in seconds after midnight. After a day comes the next one.
#[must_use]
pub fn hour(is: f64) -> Vec<Limit> {
    let range = "from 0 to 3155760000 seconds, or 876600 hours";
    let bad = those(&[is], &|x| !(0.0..=3_155_760_000.0).contains(&x));
    let fix = format!("write a number {range}");
    limit(
        "sky.time",
        "",
        0,
        bad,
        &format!("\"time\" goes {range}"),
        &fix,
    )
}

/// How much floats in the air.
#[must_use]
pub fn haze(is: f64) -> Vec<Limit> {
    between("sky.haze", "", "haze", &[is], [0.0, 20.0])
}

/// How much of the sky the clouds cover.
#[must_use]
pub fn cover(is: f64) -> Vec<Limit> {
    between("sky.cover", "", "clouds", &[is], [0.0, 1.0])
}

/// One of [`Corners::VALUES`].
#[must_use]
pub fn corners(name: &str, is: f64) -> Vec<Limit> {
    let (limit, range) = match name {
        "reach" => ("corners.reach", [0.0, 100_000.0]),
        _ => ("corners.amount", [0.0, 10.0]),
    };
    between(limit, "", name, &[is], range)
}

/// One of [`Fog::VALUES`].
#[must_use]
pub fn fog(name: &str, is: f64) -> Vec<Limit> {
    let far = 100_000.0;
    let (limit, range) = match name {
        "density" => ("fog.density", [0.0, 10.0]),
        "height" => ("fog.height", [-far, far]),
        "falloff" => ("fog.falloff", [0.01, far]),
        "start" => ("fog.start", [0.0, far]),
        "sunGlow" => ("fog.glow", [0.0, 1.0]),
        "dims" => ("fog.dims", [0.0, 1000.0]),
        // With 1 all light would go straight on, and nobody would see any of it.
        "ahead" => ("fog.ahead", [-0.99, 0.99]),
        _ => ("fog.max", [0.0, 1.0]),
    };
    between(limit, "", name, &[is], range)
}

/// How far the photo of a sky is turned, in degrees.
#[must_use]
pub fn sky_turn(is: f64) -> Vec<Limit> {
    between("sky.turn", "", "turn", &[is], [-360.0, 360.0])
}

/// How much light such a photo gives. The sun straight above is about 120 000.
#[must_use]
pub fn sky_lux(is: f64) -> Vec<Limit> {
    between("sky.lux", "", "lux", &[is], [0.0, 1_000_000.0])
}

/// The day of a scene.
#[must_use]
pub fn date(is: &str) -> Vec<Limit> {
    let bad = Vec::from_iter(day_of(is).is_none().then(|| format!("{is:?}")));
    let say = "\"date\" is a day such as 2026-06-21";
    limit(
        "sky.date",
        "",
        0,
        bad,
        say,
        "write the year, the month and the day",
    )
}

/// Where on earth something is, in degrees to the north and to the east.
#[must_use]
pub fn latlong([lat, long]: [f64; 2]) -> Vec<Limit> {
    let mut out = Vec::new();
    for (name, is, most, at, says) in [
        ("earth.lat", lat, 90.0, "first", "north of the equator"),
        ("earth.long", long, 180.0, "second", "east of Greenwich"),
    ] {
        let bad = those(&[is], &|x| !(-most..=most).contains(&x));
        let range = format!("from -{most} to {most}");
        let say = format!("the {at} number of \"latlong\", {says}, goes {range}");
        out.extend(limit(
            name,
            "",
            0,
            bad,
            &say,
            &format!("write a number {range}"),
        ));
    }
    out
}

/// Where north is, in degrees.
#[must_use]
pub fn north(is: f64) -> Vec<Limit> {
    between("earth.north", "", "north", &[is], [-360.0, 360.0])
}

/// How many hours clocks are ahead.
#[must_use]
pub fn zone(is: f64) -> Vec<Limit> {
    between("earth.zone", "", "zone", &[is], [-14.0, 14.0])
}

/// How much louder something is made, in dB. As quiet as one likes is all right.
#[must_use]
pub fn loud(gain: f64) -> Vec<Limit> {
    let bad = those(&[gain], &|x| x > LOUDEST);
    let say = format!("\"gain\" is at most {LOUDEST} dB");
    limit(
        "loud",
        "",
        0,
        bad,
        &say,
        "write 0 for as loud as the file is",
    )
}

/// How long a sound takes to come, or to go away. `path` is where it is written.
#[must_use]
pub fn fade(path: &'static str, len: Time) -> Vec<Limit> {
    let bad = Vec::from_iter((len < Time::default()).then(|| written(&len)));
    let say = "a sound cannot come or go away in less than no time";
    limit("fade", path, 0, bad, say, "write 0 or more")
}

/// The value of a key in `field`. It is as for a fixed one, only that what grows can begin with
/// nothing.
#[must_use]
pub fn key(field: &str, json: &Json) -> Vec<Limit> {
    if let Some(name) = surface_way(field).map(|(_, name)| name) {
        let known = Property::named(name);
        let known = known.filter(|known| !(known.sort == Sort::Color && is_newer(json)));
        return known.map_or(Vec::new(), |known| value(known, json));
    }
    let all: Vec<f64> = match &json.is {
        Is::List(all) => all.iter().filter_map(|x| x.clone().to().ok()).collect(),
        _ => json.clone().to().into_iter().collect(),
    };
    let from_0 = |name, say: &str| {
        let bad = those(&all, &|x| x < 0.0);
        limit(name, "", 0, bad, say, "write 0 or more")
    };
    // What is true of the body of one part is true of all.
    let field = match field.find(".body.") {
        Some(at) if field.starts_with("parts.") => &field[at + 1..],
        _ => field,
    };
    match field {
        "body.sensor" | "body.lens" => of_camera(field, "", &all),
        "body.params.power" => from_0("power", "\"power\" cannot be below 0"),
        "body.params.color" if !is_newer(json) => tone(json),
        "body.params.color" => Vec::new(),
        "body.params.temperature" | "body.params.cone" | "body.params.soft" => {
            of_light(&field["body.".len()..], "", &all)
        }
        _ if field.starts_with("body.exposure.") => of_camera(field, "", &all),
        _ if field.starts_with("body.params.") => {
            from_0("size.keys", &format!("\"{field}\" has to be 0 or more"))
        }
        _ => Vec::new(),
    }
}

/// The color of a sky.
#[must_use]
pub fn sky(json: Option<&Json>) -> Vec<Limit> {
    let names = ["sky.color", "sky.nits", "sky.least", "sky.most"];
    color(names, "color", json, false)
}

/// That of a `surface` only says how much of the light it sends back. `called` is what the
/// color is called where it is written.
pub(crate) fn color(
    [unread, nits, least, most]: [&'static str; 4],
    called: &str,
    json: Option<&Json>,
    surface: bool,
) -> Vec<Limit> {
    let Some(color) = json.and_then(Color::of) else {
        let bad = vec![json.map(|json| written(json)).unwrap_or_default()];
        let say = format!("\"{called}\" cannot be read");
        let fix =
            r#"{"space":"srgb","v":[0,0.5,1]}, and the spaces are srgb, p3, acescg and linear"#;
        return limit(unread, "", 0, bad, &say, fix);
    };
    let bad = those(color.nits.as_slice(), &|x| surface || x <= 0.0);
    let why = "is how bright a color on the screen is, and more than 0";
    let say = format!("\"nits\" in \"{called}\" {why}");
    let fix = match surface {
        true => "take \"nits\" away",
        false => "write \"nits\" above 0, or take it away",
    };
    let mut all = limit(nits, "nits", 0, bad, &say, fix);

    let light = color.space.is_light() && !surface;
    let say = format!("each number of \"{called}\" goes from 0 to 1");
    let mut beyond = |name, wrong: &dyn Fn(f64) -> bool, fix| {
        let first = color.v.iter().position(|x| wrong(*x)).unwrap_or_default();
        all.extend(limit(name, "v.#", first, those(&color.v, wrong), &say, fix));
    };
    beyond(least, &|x| x < 0.0, "write 0 or more");
    beyond(most, &|x| x > 1.0 && !light, "write 1 or less");
    all
}

/// A fixed value of a surface.
#[must_use]
pub fn value(known: &Property, json: &Json) -> Vec<Limit> {
    let (name, most) = (known.name, known.most);
    let (sort, what, count) = match known.sort {
        Sort::Color => {
            let names = ["value.color", "value.nits", "value.least", "value.most"];
            return color(names, name, Some(json), most.is_some());
        }
        Sort::Number => ("value.number", "a number", 1),
        Sort::Switch => ("value.switch", "1 or 0", 1),
        Sort::Factor => ("value.factor", "a list of 3 numbers", 3),
        Sort::Direction => ("value.direction", "a list of 3 numbers", 3),
    };
    let Some(all) = known.read(json) else {
        let say = format!("\"{name}\" should be {what}");
        let fix = format!("write {what}");
        return limit(sort, "", 0, vec![written(json)], &say, &fix);
    };
    let bad = those(&all[..count], &|x| known.within(x) != x);
    let to = most.map_or("up".into(), |most| format!("to {most}"));
    let range = format!("from {} {to}", known.least);
    let (say, fix) = (
        format!("\"{name}\" goes {range}"),
        ["write a number ", &range],
    );
    limit("value.range", "", 0, bad, &say, &fix.concat())
}

/// A picture on a surface.
#[must_use]
pub fn picture(map: &Map) -> Vec<Limit> {
    let size = map.size.fixed().map_or(&[][..], |all| &all[..]);
    let bad = those(size, &|x| !Map::is_size(x));
    let say = "\"size\" cannot be 0";
    let fix = "write a size that is not 0, where 1 is all of the shape";
    limit("picture", "size", 0, bad, say, fix)
}

/// One of the numbers in [`RANGES`].
#[must_use]
pub fn grade(at: usize, is: f64) -> Vec<Limit> {
    let (name, least, most) = RANGES[at];
    let bad = those(&[is], &|x| !(least..=most).contains(&x));
    let range = format!("from {least} to {most}");
    let (say, fix) = (
        format!("\"{name}\" goes {range}"),
        ["write a number ", &range],
    );
    limit(GRADES[at], name, 0, bad, &say, &fix.concat())
}

/// What the first picture of a film is called.
#[must_use]
pub fn timecode(start: &str, [frames, seconds]: [u32; 2]) -> Vec<Limit> {
    let why = FrameRate::new(frames, seconds).and_then(|fps| Timecode::new(start, fps).err());
    why.map_or(Vec::new(), |why| {
        let say = format!("\"startTimecode\" should not be \"{start}\": {}", why.say);
        // Only the start. With the rate in here, another rate would be a new mistake.
        limit("timecode", "", 0, vec![start.into()], &say, &why.fix)
    })
}

/// Over how much of its path something turns.
#[must_use]
pub fn reach(reach: f64) -> Vec<Limit> {
    let bad = those(&[reach], &|x| !(x >= 0.0 && x.is_finite()));
    let say = "\"reach\" is a length of 0 or more";
    limit("reach", "", 0, bad, say, "write 0 or more")
}

/// How far away something follows, over how long it comes too late, and how far at most.
#[must_use]
pub fn follow(is: &Follow) -> Vec<Limit> {
    let [far, most] = [is.distance, is.most].map(Option::unwrap_or_default);
    let all = [("distance", far), ("soft", is.soft), ("most", most)];
    let field = all.iter().find(|(_, x)| *x < 0.0).map_or("", |one| one.0);
    let bad = those(&all.map(|one| one.1), &|x| x < 0.0);
    let say = match field {
        "most" => "the limit of how late it follows is less than 0".into(),
        _ => format!("\"{field}\" of what it follows is less than 0"),
    };
    let mut out = limit("follow", field, 0, bad, &say, "write 0 or more");
    out.extend(too_far("distance", &[far]));
    out.extend(too_far("most", &[most]));
    out.extend(too_far("offset", &is.offset.unwrap_or_default()));
    out
}

/// Whether numbers go as far as a point and its handles.
#[must_use]
pub fn far(point: &Point) -> Vec<Limit> {
    let (mut first, mut bad) = ("", Vec::new());
    for (name, handle) in [("p", None), ("in", point.r#in), ("out", point.out)] {
        let end = kino_math::add(point.p, handle.unwrap_or_default());
        if end.into_iter().any(is_beyond) {
            first = if first.is_empty() { name } else { first };
            bad.push(written(&point.p) + &written(&handle.unwrap_or_default()));
        }
    }
    let say = "a point of its path would be further away than anything can be";
    limit("far", first, 0, bad, say, "bring the point nearer")
}

/// How long something is at a point.
#[must_use]
pub fn stay(point: &Point) -> Vec<Limit> {
    let (t, stay) = (point.t.unwrap_or_default().flicks(), point.stay.flicks());
    if stay < 0 {
        let (bad, say) = (vec![stay.to_string()], "nothing stays less than no time");
        return limit("stay.least", "stay", 0, bad, say, "write 0 or more");
    }
    if t.checked_add(stay).is_some() {
        return Vec::new();
    }
    let (bad, say) = (vec![format!("{t}/{stay}")], "it would stay endlessly long");
    limit("stay.most", "stay", 0, bad, say, "write a shorter time")
}

/// After how many bytes of data something of the same kind comes.
#[must_use]
pub fn word(word: u32) -> Vec<Limit> {
    let bad = Vec::from_iter((word > 255).then(|| word.to_string()));
    let say = "\"word\" goes from 1 to 255";
    limit("word", "word", 0, bad, say, "write a number from 1 to 255")
}

/// Whether an `item` of data is torn apart by one of these pieces. There can be very many, so
/// this only tells about the first.
#[must_use]
pub fn item(parts: &[Piece], item: u32) -> Vec<Limit> {
    let (mut first, mut bad) = (0, Vec::new());
    for (at, one) in parts.iter().enumerate() {
        if !one.full.is_multiple_of(item) {
            first = if bad.is_empty() { at } else { first };
            bad.push(format!("{item}/{}", one.full));
        }
    }
    let full = parts.get(first).map_or(0, |one| one.full);
    let say = format!("a piece of {full} bytes would tear apart something, each has {item}");
    let fix = "correct \"full\", or give \"item\" a number that divides all of them";
    limit("item", "parts.#.full", first, bad, &say, fix)
}

/// How time goes for one placement.
#[must_use]
pub fn clock(clock: &Clock) -> Vec<Limit> {
    let mut all = Vec::new();
    for (at, hold) in clock.hold.iter().enumerate() {
        let bad = Vec::from_iter((hold.len <= Time::default()).then(|| written(&hold.len)));
        let say = "\"len\" is how long it holds still, and more than 0";
        let fix = "write more than 0, or take it out";
        all.extend(limit("hold.len", "hold.#.len", at, bad, say, fix));
    }
    for (at, step) in clock.step.iter().enumerate() {
        let bad = Vec::from_iter((step.every < 1).then(|| written(&step.every)));
        let say = "\"every\" is how many frames it waits, and at least 1";
        let fix = "write 1 or more";
        all.extend(limit("step.every", "step.#.every", at, bad, say, fix));
    }
    all
}

/// Whether a color is of a space that is not known here, so that nobody can say more about it.
pub(crate) fn is_newer(json: &Json) -> bool {
    let space = json.get("space").and_then(|space| space.is.text());
    space.is_some_and(|space| Space::named(space).is_none())
}

pub(super) fn look(project: &Project, at: Place, out: &mut Vec<Broken>) {
    let say: &mut dyn FnMut(&[Step], Vec<Limit>) = &mut |to, all| {
        for one in all {
            let path = [to, &one.path].concat();
            let say = format!("{}, in {}", one.say, project.call(at));
            let broken = Broken::new(Rule::Range, at, path, say, one.fix);
            let (name, bad) = (one.name, one.bad);
            out.push(Broken {
                name,
                bad,
                ..broken
            });
        }
    };
    match at {
        Place::Entity(id) if let Some(entity) = project.entities.get(&id) => {
            for (name, part) in entity.parts.iter() {
                let to = |what| {
                    [
                        field("parts"),
                        Step::Name(name.as_str().into()),
                        field(what),
                    ]
                };
                say(&to("body"), body(&part.body));
            }
            for (slot, material) in entity.materials.iter() {
                let to = [field("materials"), Step::Name(slot.as_str().into())];
                for (name, is) in &material.base {
                    let known = Property::named(name);
                    if let (Some(known), Value::Fixed(json)) = (known, is)
                        && !(known.sort == Sort::Color && is_newer(json))
                    {
                        let to = [&to[..], &[field("base"), field(known.name)]].concat();
                        say(&to, value(known, json));
                    }
                }
                for (name, map) in &material.maps {
                    let name = Step::Name(name.as_str().into());
                    say(&[&to[..], &[field("maps"), name]].concat(), picture(map));
                }
            }
        }
        Place::Scene(id) if let Some(scene) = project.scenes.get(&id) => {
            let json = scene.sky.color.as_ref().filter(|json| !is_newer(json));
            if json.is_some() {
                say(&[field("sky"), field("color")], sky(json));
            }
            if let Some(Value::Fixed(is)) = scene.exposure {
                say(&[field("exposure")], ev(is));
            }
            if let Some(Value::Fixed(is)) = scene.daylight {
                say(&[field("daylight")], daylight(is));
            }
            let sky = &scene.sky;
            let mut each = |to: &[Step], is: &Value<f64>, look: &dyn Fn(f64) -> Vec<Limit>| match is
            {
                Value::Fixed(is) => say(to, look(*is)),
                Value::Keys(is) => {
                    for (at, key) in is.keys.iter().enumerate() {
                        let to = [to, &[field("keys"), Step::At(at), field("v")]].concat();
                        say(&to, look(key.v));
                    }
                }
                _ => {}
            };
            each(&[field("sky"), field("time")], &sky.time, &hour);
            each(&[field("sky"), field("haze")], &sky.haze, &haze);
            if let Some(clouds) = &sky.clouds {
                let to = [field("sky"), field("clouds"), field("cover")];
                each(&to, &clouds.cover, &cover);
            }
            for (name, is) in scene.fog.iter().flat_map(Fog::values) {
                each(&[field("fog"), field(name)], is, &|is| fog(name, is));
            }
            for (name, is) in scene.corners.values() {
                each(&[field("corners"), field(name)], is, &|is| {
                    corners(name, is)
                });
            }
            if let Some(color) = scene.fog.as_ref().and_then(|fog| fog.color.as_ref()) {
                say(&[field("fog"), field("color")], self::sky(Some(color)));
            }
            say(&[field("sky"), field("date")], date(&sky.date));
            for (to, wrong) in sky.world.iter().flat_map(World::wrong) {
                let to = [&[field("sky"), field("world")][..], &to].concat();
                say(&to, vec![wrong]);
            }
            if let Some(photo) = &sky.photo {
                let to = |name| [field("sky"), field("photo"), field(name)];
                say(&to("turn"), sky_turn(photo.turn));
                say(&to("lux"), sky_lux(photo.lux));
                for (name, wrong) in photo.finds.wrong() {
                    let to = [&to("finds")[..], &[field(name)]].concat();
                    say(&to, vec![wrong]);
                }
            }
            for (name, wrong) in sky.plain.wrong() {
                say(&[field("sky"), field("plain"), field(name)], vec![wrong]);
            }
        }
        Place::Location(id) if let Some(location) = project.locations.get(&id) => {
            say(&[field("north")], north(location.north));
            if let Some(is) = location.latlong {
                say(&[field("latlong")], latlong(is));
            }
            if let Some(is) = location.zone {
                say(&[field("zone")], zone(is));
            }
        }
        Place::Film(id) if let Some(film) = project.films.get(&id) => {
            let is = &film.grade;
            let all = [is.bright, is.contrast, is.temperature, is.tint, is.middle];
            for (at, is) in all.into_iter().enumerate() {
                say(&[field("grade")], grade(at, is));
            }
            say(
                &[field("startTimecode")],
                timecode(&film.start_timecode, film.fps),
            );
        }
        Place::Row(_, id) if let Some((_, Row::Sound(is))) = project.rows.get(&id) => {
            if let Value::Fixed(gain) = is.gain {
                say(&[field("gain")], loud(gain));
            }
            say(&[], fade("fadeIn", is.fade_in));
            say(&[], fade("fadeOut", is.fade_out));
        }
        Place::Row(_, id) if let Some((_, Row::Marker(is))) = project.rows.get(&id) => {
            if is.color.is_some() {
                say(&[field("color")], sky(is.color.as_ref()));
            }
        }
        Place::Data(id) if let Some(data) = project.data.get(&id) => {
            say(&[], word(data.word));
            say(&[], item(&data.parts, data.item));
        }
        Place::Placement(..) | Place::Within(..) if let Some(is) = placed(project, at) => {
            say(&[field("clock")], clock(&is.clock));
        }
        _ if let Some(motion) = motion(project, at) => {
            for (take, to, layer) in super::layers(motion) {
                let along = layer.facing.as_ref().and_then(|is| is.along.as_ref());
                if let Some(along) = along {
                    say(&way(&to, "facing.along.reach", &[]), reach(along.reach));
                }
                if let Some(position) = &layer.position {
                    if let Some(is) = &position.follow {
                        say(&way(&to, "position.follow", &[]), follow(is));
                    }
                    for (n, span) in position.spans.iter().enumerate() {
                        if let Some(is) = &span.follow {
                            say(&way(&to, "position.spans.#.follow", &[n]), follow(is));
                        }
                    }
                }
                // What is added to something else can be anything, and so can what is only a part
                // of what is seen.
                let is_part = layer.mode == "add" || layer.weight != Value::Fixed(1.0);
                let own = placed(project, at).filter(|_| !is_part);
                let own = own.and_then(|is| Some((is.id, project.entities.get(&is.entity)?, is)));
                let Some((id, entity, placement)) = own else {
                    continue;
                };
                for (n, channel) in layer.channels.iter().enumerate() {
                    let known = Own::of(placement, entity).keyed(&channel.field);
                    let above = motion.takes[take].layers.iter().rev();
                    let above = above.take_while(|one| !std::ptr::eq(*one, layer));
                    let mut above = above.filter(|one| one.on).flat_map(|one| &one.channels);
                    let is_part = above.any(|one| one.field == channel.field);
                    if known.is_none() || !channel.is_about(id) || is_part {
                        continue;
                    }
                    for (i, one) in channel.keys.iter().enumerate() {
                        let all = key(&channel.field, &one.v);
                        if !all.is_empty() {
                            let to = way(&to, "channels.#.keys", &[n]);
                            say(&[&to[..], &[Step::At(i), field("v")]].concat(), all);
                        }
                    }
                }
            }
            for (to, points, _) in times::paths(motion) {
                for (i, point) in points.iter().enumerate() {
                    let all = [far(point), stay(point)].concat();
                    if !all.is_empty() {
                        say(&[&to[..], &[Step::At(i)]].concat(), all);
                    }
                }
            }
        }
        _ => {}
    }
}
