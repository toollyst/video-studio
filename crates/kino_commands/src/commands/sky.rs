//! What the sky at an hour is made of: suns, air, the ground, and what is seen at night.

use kino_document::{Is, Json, Names, Place, SceneId, Sky, Step, Value, World, WorldSun, of_sun};
use kino_math::Time;

use super::hour::{put, take};
use super::motion::When;
use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::shape::OrNull;
use crate::work::{Done, Work};

define! {
    /// Changes what the sky at an hour is made of: another world, or only some of it. Only what is
    /// given changes, also within a group. The suns have commands of their own. The scene gets a
    /// sky at an hour if it has another one.
    Command "sky.setWorld" => set_world, Edit, Quick,
        ["하늘의 세계 바꾸기", "Change what the sky is made of"] when ["scene"],
    SetWorld {
        /// The scene.
        scene: SceneId,
        /// One of those that are given, as `defaults/worlds.json` has them. All that was there
        /// before goes.
        given: Option<String> => ["\"two\""],
        /// Or all of one, as `scene.world` answers it.
        world: Option<Json> => [
            r#"{"suns":{"sun":{"power":90000,"way":{"kind":"still","high":30}}},"ground":{"radius":6360}}"#,
        ],
        /// What it is called.
        name: Option<String> => ["\"Home\""],
        /// The air, or `null` for none: how much `scatters` on a kilometer, for red, green and
        /// blue, `falloff`, the height at which there is half as much two thirds down, in
        /// kilometers, and `dust`.
        air: Option<OrNull<Json>> => [
            r#"{"height":100,"scatters":[0.0058,0.0136,0.0331],"falloff":8}"#,
        ],
        /// The ground: its `radius` in kilometers, how much of which `color` it gives back, and how
        /// many kilometers above it one stands.
        ground: Option<Json> => [r#"{"color":[0.4,0.2,0.1]}"#],
        /// What is seen everywhere, also when no sun is up: `lux` on a level floor, and its `color`.
        night: Option<Json> => [r#"{"lux":0.5}"#],
        /// How many times as bright as ours the stars are.
        stars: Option<f64> => ["3"],
        /// How far the world had turned at noon in Greenwich on 2000-01-01, and how far it turns
        /// in 24 hours, in degrees.
        spin: Option<[f64; 2]> => ["[0,216]"],
        /// Where on it a place is that does not say it, in degrees to the north and to the east.
        latlong: Option<[f64; 2]> => ["[37.5,0]"],
        /// How much of all light comes through clouds that cover everything, up to 1.
        through: Option<f64> => ["0.3"],
        /// With which exposure a picture is taken when that follows the sky: how much the `sky`
        /// counts beside the light on a floor, up to 1, and how many stops `darker` a picture is for
        /// so much light, as pairs of lux and stops, each with more lux than the one before.
        exposure: Option<Json> => [r#"{"sky":0.45,"darker":[[0.4,2.7],[16000,0]]}"#],
    }

    /// Puts one more sun into the sky at an hour. A moon is a sun with little light.
    Command "sky.addSun" => add_sun, Edit, Quick,
        ["하늘에 해 더하기", "Put a sun into the sky"] when ["scene"],
    AddSun {
        /// The scene.
        scene: SceneId,
        /// What it is called in there, in letters, digits, `-` and `_`. Without it `sun`, with a
        /// number when that is taken.
        sun: Option<String> => ["\"moon\""],
        /// What it is, as in `sky.setWorld`. Without it it stands still, half as high as it could.
        body: Option<Json> => [
            r#"{"name":"Red sun","power":20000,"temperature":3200,"size":1.5,"way":{"kind":"circle","every":144000}}"#,
        ],
    }

    /// Changes a sun of the sky at an hour: how bright and how large it is, and which way it goes.
    /// Only what is given changes.
    Command "sky.setSun" => set_sun, Edit, Quick,
        ["하늘의 해 바꾸기", "Change a sun of the sky"] when ["scene"],
    SetSun {
        /// The scene.
        scene: SceneId,
        /// The name of the sun. Without one the first.
        sun: Option<String> => ["\"sun\""],
        /// What it is called for people.
        name: Option<String> => ["\"Red sun\""],
        /// How much light it has where no air is before it, in lux. Ours has 122000.
        power: Option<f64> => ["40000"],
        /// The color of its light as the temperature of what glows so, in kelvins. 6500 is white.
        temperature: Option<f64> => ["3600"],
        /// The color that it has besides that: red, green and blue in sRGB.
        color: Option<[f64; 3]> => ["[1,0.6,0.5]"],
        /// How much of the sky it takes up from one side to the other, in degrees. Ours has 0.533.
        size: Option<f64> => ["2"],
        /// How high it is when it is `still`, or at most on its `circle`, in degrees.
        high: Option<f64> => ["30"],
        /// How far around from the north to the east it is, in degrees. For a `circle` that is where
        /// the pole is around which it goes.
        around: Option<f64> => ["120"],
        /// Which way it goes: it stands `still`, it goes around on a `circle`, or where a
        /// `calendar` has it.
        way: Option<String> where ["still", "circle", "calendar"],
        /// How many seconds it takes to go around once on a `circle`. Below 0 it goes the other
        /// way.
        every: Option<f64> => ["144000"],
        /// When it is highest on its `circle`, in seconds after midnight.
        highest: Option<f64> => ["43200"],
        /// How many degrees high the pole is around which it goes on its `circle`.
        pole: Option<f64> => ["35"],
        /// How the world goes around it, for the way of that name.
        calendar: Option<OrNull<Json>> => [r#"{"each":36525,"mean":[280.46646,36000.76983]}"#],
        /// How many times as strong it is each time that it comes up, one after another and then
        /// from the beginning.
        rounds: Option<Vec<f64>> => ["[1,0.35,0.7]"],
        /// Whether things throw shadows in its light.
        shadows: Option<bool>,
        /// The moment of the scene at which `power`, `temperature`, `size`, `high` and `around` are
        /// so. Between two such moments they go evenly from the one to the other. Said for the
        /// first time, it is where the shot on screen begins as it was. Without it they are the
        /// same all the time.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }

    /// Takes a sun out of the sky at an hour, or only what `sky.setSun` said about it for one
    /// moment. Of what nothing else is said then, it stays as it was at that moment.
    Command "sky.deleteSun" => delete_sun, Edit, Quick,
        ["하늘의 해 지우기", "Take a sun out of the sky"] when ["scene"],
    DeleteSun {
        /// The scene.
        scene: SceneId,
        /// The name of the sun.
        sun: String => ["\"sun\""],
        /// The moment of the scene of which what is said goes. Without it the sun goes.
        t: Option<Time>,
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }
}

/// What the sky of a scene is made of, or would be.
fn world_of(work: &Work, id: SceneId) -> Done<World> {
    let sky = &work.scene(id)?.sky;
    let world = sky.world.as_ref().or_else(|| work.project.usual.world());
    Ok(world.cloned().unwrap_or_default())
}

/// Gives a scene a sky at an hour that is made of this.
fn put_world(work: &mut Work, id: SceneId, world: World) -> Done {
    let old = work.scene(id)?.sky.clone();
    let is_hour = old.kind.as_deref() == Some("hour");
    super::scene::put_sky(
        work,
        id,
        &Sky {
            kind: Some("hour".into()),
            color: if is_hour { old.color.clone() } else { None },
            world: Some(world),
            ..old
        },
    )
}

/// `by` on top of `is`. What is `null` there goes.
fn merged(is: Json, by: Json) -> Json {
    let line = by.line;
    let (mut all, new) = match (is.is, by.is) {
        (Is::Object(all), Is::Object(new)) => (all, new),
        (_, Is::Object(new)) => (Vec::new(), new),
        (_, new) => return Json { is: new, line },
    };
    for (name, by) in new {
        let at = all.iter().position(|(is, _)| *is == name);
        let gone = matches!(by.is, Is::Nothing);
        match at {
            Some(at) if gone => drop(all.remove(at)),
            Some(at) => {
                let was = std::mem::replace(&mut all[at].1, Is::Nothing.into());
                all[at].1 = merged(was, by);
            }
            None if gone => {}
            None => all.push((name, merged(Is::Nothing.into(), by))),
        }
    }
    Json {
        is: Is::Object(all),
        line,
    }
}

/// One of which this version knows everything.
fn known(json: Json) -> Done<World> {
    World::known(json).map_err(|(why, fix)| {
        let no = Refusal::bad(why);
        match fix {
            Some(fix) => no.fix(fix),
            None => no,
        }
    })
}

fn set_world(work: &mut Work, args: SetWorld) -> Done {
    let id = args.scene;
    let mut world = match (&args.given, args.world) {
        (Some(_), Some(_)) => {
            return Err(Refusal::bad("either \"given\" or \"world\" says all of it"));
        }
        (Some(name), None) => {
            let usual = &work.project.usual;
            usual.world_called(name).cloned().ok_or_else(|| {
                let all: Vec<_> = usual.worlds().collect();
                let fix = format!("there are {}", all.join(", "));
                Refusal::unknown(format!("no world is called \"{name}\"")).fix(fix)
            })?
        }
        (None, Some(json)) => known(json)?,
        (None, None) => world_of(work, id)?,
    };
    let groups = [
        (
            "air",
            args.air
                .map(|OrNull(air)| air.unwrap_or(Is::Nothing.into())),
        ),
        ("ground", args.ground),
        ("night", args.night),
        ("exposure", args.exposure),
    ];
    for (name, by) in groups {
        if let Some(by) = by {
            let by = Json::from(Is::Object(vec![(name.into(), by)]));
            world = known(merged(kino_document::Field::write(&world), by))?;
        }
    }
    world.name = args.name.unwrap_or(world.name);
    world.stars = args.stars.unwrap_or(world.stars);
    world.spin = args.spin.unwrap_or(world.spin);
    world.latlong = args.latlong.unwrap_or(world.latlong);
    world.through = args.through.unwrap_or(world.through);
    if let Some((_, wrong)) = world.wrong().into_iter().next() {
        within(vec![wrong])?;
    }
    put_world(work, id, world)
}

/// The sun of this name, or the first.
fn sun_of(suns: &Names<WorldSun>, name: Option<&str>) -> Done<String> {
    let all: Vec<&str> = suns.keys().map(String::as_str).collect();
    match name {
        Some(name) if all.contains(&name) => Ok(name.into()),
        None if !all.is_empty() => Ok(all[0].into()),
        _ => {
            let why = match name {
                Some(name) => format!("this sky has no sun \"{name}\""),
                None => "this sky has no sun".into(),
            };
            let fix = match &all[..] {
                [] => "sky.addSun gives it one".into(),
                all => format!("there are {}", all.join(", ")),
            };
            Err(Refusal::unknown(why).fix(fix))
        }
    }
}

fn add_sun(work: &mut Work, args: AddSun) -> Done {
    let id = args.scene;
    let mut world = world_of(work, id)?;
    let name = match args.sun {
        Some(name) => {
            super::part::is_name(&name, "a sun")?;
            if world.suns.contains_key(&name) {
                let why = format!("this sky has a sun \"{name}\" already");
                return Err(Refusal::bad(why).fix("give the new one another name, or none"));
            }
            name
        }
        None => {
            let mut all = std::iter::once("sun".to_owned()).chain((2..).map(|n| format!("sun{n}")));
            let free = all.find(|name| !world.suns.contains_key(name));
            free.unwrap_or_default()
        }
    };
    let sun = args.body.unwrap_or(Is::Object(Vec::new()).into());
    world.suns.insert(name.clone(), WorldSun::default());
    put_sun(work, id, world, name, sun)
}

/// Gives a sky this sun, of which only what is new is said.
fn put_sun(work: &mut Work, id: SceneId, world: World, name: String, by: Json) -> Done {
    let one = |is: Json| Json::from(Is::Object(vec![(name, is)]));
    let suns = Json::from(Is::Object(vec![("suns".into(), one(by))]));
    let world = known(merged(kino_document::Field::write(&world), suns))?;
    put_world(work, id, world)
}

fn set_sun(work: &mut Work, args: SetSun) -> Done {
    let id = args.scene;
    let mut world = world_of(work, id)?;
    let name = sun_of(&world.suns, args.sun.as_deref())?;
    let is_then = args.t.is_some() || args.film_t.is_some();
    let numbers = [
        args.power,
        args.temperature,
        args.size,
        args.high,
        args.around,
    ];
    if is_then && numbers == [None; 5] {
        let why = "nothing is given that can be another one at a moment";
        let all = WorldSun::VALUES.join(", ");
        return Err(Refusal::bad(why).fix(format!("say one of {all}, or leave out when")));
    }
    let when = is_then.then(|| When::of(work, args.t, args.film_t));
    let when = when.transpose()?;
    let Some(sun) = world.suns.get_mut(&name) else {
        return Ok(());
    };
    for ((what, is), to) in sun.values_mut().zip(numbers) {
        if let Some(to) = to {
            within(of_sun(what, to))?;
            put(is, when.as_ref(), to)?;
        }
    }
    sun.name = args.name.unwrap_or(std::mem::take(&mut sun.name));
    sun.shadows = args.shadows.unwrap_or(sun.shadows);
    sun.rounds = args.rounds.unwrap_or(std::mem::take(&mut sun.rounds));
    let way = &mut sun.way;
    way.kind = args.way.unwrap_or(std::mem::take(&mut way.kind));
    way.every = args.every.unwrap_or(way.every);
    way.highest = args.highest.unwrap_or(way.highest);
    way.pole = args.pole.unwrap_or(way.pole);
    let mut more = Vec::new();
    if let Some([r, g, b]) = args.color {
        let color = format!(r#"{{"space":"srgb","v":[{r},{g},{b}]}}"#);
        more.push(("color".to_owned(), Json::read(&color, 1)?));
    }
    if let Some(OrNull(calendar)) = args.calendar {
        let calendar = calendar.unwrap_or(Is::Nothing.into());
        let way = Is::Object(vec![("calendar".into(), calendar)]);
        more.push(("way".into(), way.into()));
    }
    put_sun(work, id, world, name, Is::Object(more).into())
}

fn delete_sun(work: &mut Work, args: DeleteSun) -> Done {
    let id = args.scene;
    let mut world = world_of(work, id)?;
    let name = sun_of(&world.suns, Some(&args.sun))?;
    if args.t.is_some() || args.film_t.is_some() {
        let when = When::of(work, args.t, args.film_t)?;
        let sun = world.suns.get_mut(&name);
        let mut all = sun.into_iter().flat_map(|sun| sun.values_mut());
        if !take(
            &mut all.by_ref().map(|(_, is)| is as &mut Value<f64>),
            &when,
        ) {
            let why = "nothing is said about this sun at this moment";
            return Err(Refusal::unknown(why));
        }
        drop(all);
    } else {
        world.suns.remove(&name);
    }
    put_world(work, id, world)
}

/// Changes only what is different in a sky, so that a step back is small beside a whole world.
pub fn put_changed(work: &mut Work, id: SceneId, sky: &Sky) -> Done {
    let old = work.scene(id)?.sky.clone();
    let at = Place::Scene(id);
    let mut set = |path: &[&'static str], is: Option<&dyn kino_document::Field>| {
        let all = std::iter::once("sky").chain(path.iter().copied());
        let path: Vec<Step> = all.map(Step::Field).collect();
        match is {
            Some(is) => work.set(at, &path, is),
            None => work.clear_at(at, path),
        }
    };
    macro_rules! each {
        ($($name:ident)*) => {$(
            if sky.$name != old.$name {
                set(&[stringify!($name)], Some(&sky.$name))?;
            }
        )*};
    }
    macro_rules! perhaps {
        ($($name:ident)*) => {$(
            if sky.$name != old.$name {
                let is = sky.$name.as_ref();
                set(&[stringify!($name)], is.map(|is| is as &dyn kino_document::Field))?;
            }
        )*};
    }
    each!(time date haze plain);
    perhaps!(kind color clouds moon photo);
    let (Some(is), Some(was)) = (&sky.world, &old.world) else {
        perhaps!(world);
        return Ok(());
    };
    macro_rules! within {
        ($($name:ident)*) => {$(
            if is.$name != was.$name {
                set(&["world", stringify!($name)], Some(&is.$name))?;
            }
        )*};
    }
    within!(name ground stars spin latlong night through exposure);
    if is.air != was.air {
        let air = is.air.as_ref();
        set(
            &["world", "air"],
            air.map(|is| is as &dyn kino_document::Field),
        )?;
    }
    put_suns(work, at, (&is.suns, &was.suns))
}

/// The same for its suns. A new one comes after all others.
fn put_suns(work: &mut Work, at: Place, (is, was): (&Names<WorldSun>, &Names<WorldSun>)) -> Done {
    let way = ["sky", "world", "suns"].map(Step::Field);
    let stay = was.keys().filter(|name| is.contains_key(name));
    let new = is.keys().filter(|name| !was.contains_key(name));
    if !stay.chain(new).eq(is.keys()) {
        return work.set(at, &way, is);
    }
    let to = |name: &String| [&way[..], &[Step::Name(name.as_str().into())]].concat();
    for name in was.keys().filter(|name| !is.contains_key(name)) {
        work.clear_at(at, to(name))?;
    }
    for (name, sun) in is.iter().filter(|(name, sun)| was.get(name) != Some(sun)) {
        work.set(at, &to(name), sun)?;
    }
    Ok(())
}
