use kino_document::{Clouds, Key, Keys, LocationId, Place, SceneId, Sky, Step, Value, range};
use kino_math::Time;

use super::motion::When;
use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::work::{Done, Work, there};

define! {
    /// Says which hour of which day it is in a scene, and how clear. From that follows where the
    /// sun stands, and how much light of which color comes from it and from the sky. Only what is
    /// given changes. The scene gets a sky at an hour if it has another one.
    Command "scene.setHour" => set_hour, Edit, Quick,
        ["씬의 시각 바꾸기", "Change the hour in a scene"],
    SetHour {
        /// The scene.
        scene: SceneId,
        /// In seconds after midnight, by the clocks of the place. After a day comes the next one.
        time: Option<f64> => ["64800"],
        /// The day, as year, month and day.
        date: Option<String> => ["\"2026-12-21\""],
        /// How much floats in the air: 1 is a clear day, 0 is nothing, and with 5 the light is
        /// milky.
        haze: Option<f64> => ["3"],
        /// How much of the sky is covered by clouds, up to 1.
        clouds: Option<f64> => ["0.5"],
        /// The moment of the scene at which `time`, `haze` and `clouds` are so. Between two such
        /// moments they go evenly from the one to the other. Said for the first time, it is where
        /// the shot on screen begins as it was. Without it they are the same all the time.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }

    /// Takes out what `scene.setHour` said for a moment. When nothing else is said about the sky
    /// it stays as it was then.
    Command "scene.deleteHour" => delete_hour, Edit, Quick,
        ["씬의 시각 하나 지우기", "Take out an hour of a scene"],
    DeleteHour {
        /// The scene.
        scene: SceneId,
        /// The moment of the scene.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }

    /// Says where on earth a location is. From that follows where the sun stands in its scenes.
    /// Only what is given changes.
    Command "location.setEarth" => set_earth, Edit, Quick,
        ["장소의 지구 위 자리 바꾸기", "Change where on earth a location is"] when ["scene"],
    SetEarth {
        /// The location.
        location: LocationId,
        /// In degrees to the north, and to the east. To the south and to the west is below 0.
        latlong: Option<[f64; 2]> => ["[37.57,126.98]"],
        /// How many degrees north is to the right of where a camera looks that is not turned.
        north: Option<f64> => ["90"],
        /// How many hours the clocks there are ahead of those in Greenwich. As long as nobody says
        /// it the sun is highest at about 12.
        zone: Option<f64> => ["9"],
    }
}

fn set_hour(work: &mut Work, args: SetHour) -> Done {
    let id = args.scene;
    let mut sky = work.scene(id)?.sky.clone();
    let all = [
        args.time.map(range::hour),
        args.haze.map(range::haze),
        args.clouds.map(range::cover),
        args.date.as_deref().map(range::date),
    ];
    for one in all.into_iter().flatten() {
        within(one)?;
    }
    let is_then = args.t.is_some() || args.film_t.is_some();
    if is_then && [args.time, args.haze, args.clouds] == [None; 3] {
        let why = "\"date\" is the same all the time";
        let fix = "say \"time\", \"haze\" or \"clouds\" for this moment, or leave out when";
        return Err(Refusal::bad(why).fix(fix));
    }
    let when = is_then.then(|| When::of(work, args.t, args.film_t));
    let when = when.transpose()?;
    if sky.kind.as_deref() != Some("hour") {
        sky.kind = Some("hour".into());
        sky.color = None;
    }
    if let Some(date) = args.date {
        sky.date = date;
    }
    if let Some(to) = args.time {
        put(&mut sky.time, when.as_ref(), to)?;
    }
    if let Some(to) = args.haze {
        put(&mut sky.haze, when.as_ref(), to)?;
    }
    if let Some(to) = args.clouds {
        let clouds = sky.clouds.get_or_insert_with(Clouds::default);
        put(&mut clouds.cover, when.as_ref(), to)?;
    }
    super::scene::put_sky(work, id, &sky)
}

/// Says what a value is, at one moment or all the time.
pub fn put(is: &mut Value<f64>, when: Option<&When>, to: f64) -> Done {
    let Some(when) = when else {
        *is = Value::Fixed(to);
        return Ok(());
    };
    let key = Key {
        t: when.t,
        v: to,
        shape: "line".into(),
        ..Key::default()
    };
    match is {
        Value::Fixed(was) => {
            let start = when.begins().map(|start| Key {
                t: start.t,
                v: *was,
                ..key.clone()
            });
            let keys = start.into_iter().chain([key]).collect();
            *is = Value::Keys(Keys {
                keys,
                ..Keys::default()
            });
        }
        Value::Keys(Keys { keys, .. }) => match keys.iter_mut().find(|key| when.is(key.t)) {
            Some(there) => there.v = to,
            None => {
                let at = keys.partition_point(|key| key.t < when.t);
                keys.insert(at, key);
            }
        },
        _ => {
            let why = "an expression or a rule says what this is";
            return Err(Refusal::bad(why).fix("leave out when, so that it is a number again"));
        }
    }
    Ok(())
}

fn delete_hour(work: &mut Work, args: DeleteHour) -> Done {
    let id = args.scene;
    let mut sky = work.scene(id)?.sky.clone();
    let when = When::of(work, args.t, args.film_t)?;
    if !take(&mut values(&mut sky), &when) {
        let why = "nothing is said about the sky at this moment";
        return Err(Refusal::unknown(why));
    }
    super::scene::put_sky(work, id, &sky)
}

/// Takes out what is said about these for one moment, and says whether there was something. The
/// last one of all stays as it was then.
pub fn take(all: &mut dyn Iterator<Item = &mut Value<f64>>, when: &When) -> bool {
    let mut found = false;
    for is in all {
        let Value::Keys(Keys { keys, .. }) = is else {
            continue;
        };
        let Some(at) = keys.iter().position(|key| when.is(key.t)) else {
            continue;
        };
        found = true;
        let was = keys.remove(at);
        if keys.is_empty() {
            *is = Value::Fixed(was.v);
        }
    }
    found
}

/// All of a sky that can change with time.
fn values(sky: &mut Sky) -> impl Iterator<Item = &mut Value<f64>> {
    let cover = sky.clouds.as_mut().map(|clouds| &mut clouds.cover);
    [&mut sky.time, &mut sky.haze].into_iter().chain(cover)
}

fn set_earth(work: &mut Work, args: SetEarth) -> Done {
    let id = args.location;
    there(work.project.locations.get(&id), "location", id)?;
    let all = [
        args.latlong.map(range::latlong),
        args.north.map(range::north),
        args.zone.map(range::zone),
    ];
    for one in all.into_iter().flatten() {
        within(one)?;
    }
    let at = Place::Location(id);
    if args.latlong.is_some() {
        work.set(at, &[Step::Field("latlong")], &args.latlong)?;
    }
    if let Some(north) = args.north {
        work.set(at, &[Step::Field("north")], &north)?;
    }
    if args.zone.is_some() {
        work.set(at, &[Step::Field("zone")], &args.zone)?;
    }
    Ok(())
}
