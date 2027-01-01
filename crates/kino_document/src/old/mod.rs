//! How a file of an older format becomes one of the format that is read now, one number at a time.
//!
//! A step that was ever released is never changed and never deleted, and what it got wrong is
//! put right by the next one. So it knows nothing that may change: no record, no table and no
//! constant, only `Json` and what is here. It never changes an `id`.

mod audio_1;
mod audio_2;
mod entity_1;
mod entity_10;
mod entity_11;
mod entity_2;
mod entity_3;
mod entity_4;
mod entity_5;
mod entity_6;
mod entity_7;
mod entity_8;
mod entity_9;
mod film_1;
mod film_2;
mod lights;
mod location_1;
mod location_2;
mod location_3;
mod location_4;
mod motion_1;
mod motion_10;
mod motion_11;
mod motion_12;
mod motion_2;
mod motion_3;
mod motion_4;
mod motion_5;
mod motion_6;
mod motion_7;
mod motion_8;
mod motion_9;
mod placements_1;
mod placements_2;
mod placements_3;
mod placements_4;
mod placements_5;
mod project_1;
mod project_2;
mod project_3;
mod project_4;
mod scene_1;
mod scene_10;
mod scene_11;
mod scene_2;
mod scene_3;
mod scene_4;
mod scene_5;
mod scene_6;
mod scene_7;
mod scene_8;
mod scene_9;
mod set_1;
mod set_10;
mod set_11;
mod set_12;
mod set_13;
mod set_14;
mod set_15;
mod set_16;
mod set_17;
mod set_18;
mod set_19;
mod set_2;
mod set_20;
mod set_21;
mod set_22;
mod set_23;
mod set_24;
mod set_25;
mod set_26;
mod set_27;
mod set_28;
mod set_29;
mod set_3;
mod set_30;
mod set_31;
mod set_4;
mod set_5;
mod set_6;
mod set_7;
mod set_8;
mod set_9;
mod shots_1;
mod shots_2;

use crate::field::object;
use crate::files::version_of;
use crate::json::{Is, Json, Problem};

type Change = fn(&mut Json) -> Result<(), Problem>;

/// From one number of a format to the next.
struct Raise {
    kind: &'static str,
    from: u32,
    /// For a file with one record, or for the first line of one with many.
    first: Change,
    /// For the record on every line.
    each: Change,
    /// Whether a change from before means the same after it. Then no field is somewhere else,
    /// and no record inside another one needs a field that it did not.
    fits: bool,
}

const ALL: [Raise; 84] = [
    project_1::RAISE,
    motion_1::RAISE,
    motion_2::RAISE,
    motion_3::RAISE,
    motion_4::RAISE,
    motion_5::RAISE,
    motion_6::RAISE,
    motion_7::RAISE,
    motion_8::RAISE,
    motion_9::RAISE,
    motion_10::RAISE,
    entity_1::RAISE,
    entity_2::RAISE,
    entity_3::RAISE,
    entity_4::RAISE,
    entity_5::RAISE,
    scene_1::RAISE,
    set_1::RAISE,
    set_2::RAISE,
    set_3::RAISE,
    set_4::RAISE,
    set_5::RAISE,
    set_6::RAISE,
    set_7::RAISE,
    set_8::RAISE,
    set_9::RAISE,
    set_10::RAISE,
    set_11::RAISE,
    set_12::RAISE,
    set_13::RAISE,
    set_14::RAISE,
    set_15::RAISE,
    set_16::RAISE,
    set_17::RAISE,
    set_18::RAISE,
    entity_6::RAISE,
    set_19::RAISE,
    set_20::RAISE,
    placements_1::RAISE,
    placements_2::RAISE,
    placements_3::RAISE,
    placements_4::RAISE,
    shots_1::RAISE,
    project_2::RAISE,
    audio_1::RAISE,
    audio_2::RAISE,
    entity_7::RAISE,
    film_1::RAISE,
    placements_5::RAISE,
    project_3::RAISE,
    scene_2::RAISE,
    scene_3::RAISE,
    location_1::RAISE,
    scene_4::RAISE,
    set_21::RAISE,
    location_2::RAISE,
    scene_5::RAISE,
    set_22::RAISE,
    scene_6::RAISE,
    scene_7::RAISE,
    scene_8::RAISE,
    motion_11::RAISE,
    set_23::RAISE,
    entity_8::RAISE,
    set_24::RAISE,
    entity_9::RAISE,
    scene_9::RAISE,
    location_3::RAISE,
    set_25::RAISE,
    scene_10::RAISE,
    set_26::RAISE,
    film_2::RAISE,
    scene_11::RAISE,
    set_27::RAISE,
    location_4::RAISE,
    motion_12::RAISE,
    set_28::RAISE,
    entity_10::RAISE,
    entity_11::RAISE,
    set_29::RAISE,
    project_4::RAISE,
    shots_2::RAISE,
    set_30::RAISE,
    set_31::RAISE,
];

fn steps(kind: &str, from: u32) -> impl Iterator<Item = Option<&'static Raise>> {
    let is = move |n| move |one: &&Raise| one.kind == kind && one.from == n;
    (from..version_of(kind)).map(move |n| ALL.iter().find(is(n)))
}

/// Whether changes that were written when the format had this number can be read now.
#[must_use]
pub fn fits(kind: &str, from: u32) -> bool {
    from <= version_of(kind) && steps(kind, from).all(|step| step.is_some_and(|step| step.fits))
}

/// Makes a record what it is now. `line` says that it is one of many in its file.
///
/// # Errors
/// When a step cannot be done with it. Then it is only half done.
pub fn raise(kind: &str, from: u32, line: bool, json: &mut Json) -> Result<(), Problem> {
    for (step, n) in steps(kind, from).zip(from..) {
        let at = json.line;
        let wrong = |why: &str| {
            let why = format!("could not go from {kind}/{n} to {kind}/{}: {why}", n + 1);
            Problem::new(at, why)
        };
        let step = step.ok_or_else(|| wrong("nobody knows how"))?;
        if (kind, n, line) == ("entity", 8, false) && from <= 6 {
            lights::go_on(json)?;
        }
        let change = if line { step.each } else { step.first };
        let mut now = json.clone();
        change(&mut now).map_err(|problem| wrong(&problem.to_string()))?;
        *json = now;
    }
    if kind == "scene" && !line {
        // A film that was finished looks as it did: nothing threw a shadow in it, and no corner
        // was dark.
        if from <= 2 {
            put(json, "sunShadows", Json::read("false", json.line)?)?;
        }
        if from <= 8 {
            put(json, "corners", Json::read(r#"{"amount":0}"#, json.line)?)?;
        }
    }
    Ok(())
}

/// Where a value is now that was here when the format had this number. The first names of the
/// way to it, instead of the first one.
#[must_use]
pub fn moved(kind: &str, from: u32, first: &str) -> Option<[&'static str; 3]> {
    match (kind, first) {
        ("entity", "body") if from <= 8 => Some(["parts", "main", "body"]),
        _ => None,
    }
}

/// Nothing is different.
fn same(_: &mut Json) -> Result<(), Problem> {
    Ok(())
}

/// Writes a field, whatever it was.
fn put(json: &mut Json, name: &str, value: Json) -> Result<(), Problem> {
    let mut fields = object(std::mem::take(json))?;
    fields.retain(|(is, _)| is != name);
    fields.push((name.into(), value));
    json.is = Is::Object(fields);
    Ok(())
}

#[test]
fn there_is_a_step_from_every_number_to_the_next() {
    for kind in crate::files::KINDS {
        assert!(steps(kind, 1).all(|step| step.is_some()), "{kind}");
    }
    for step in &ALL {
        assert!(step.from < version_of(step.kind), "{}", step.kind);
    }
}
