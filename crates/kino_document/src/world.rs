//! What the sky at an hour is made of. None of its numbers are known here: they are in the
//! project, and those of a new one in `defaults/worlds.json`.

use crate::change::Step;
use crate::field::{Field, Notes, Unknown};
use crate::json::{Is, Json};
use crate::rules::field;
use crate::rules::range::{Limit, between, color, is_newer, limit};
use crate::scene_records::{AirDust, Calendar, FoundSun, PlainDay, World, WorldAir, WorldSun};
use crate::value::Value;

/// Lengths in kilometers.
const FAR: [f64; 2] = [0.001, 1_000_000.0];
/// In lux, and how many times as much of something there is.
const LIGHT: [f64; 2] = [0.0, 1_000_000_000.0];
/// Around and around in degrees.
const ANGLE: [f64; 2] = [-1_000_000.0, 1_000_000.0];
/// What gets lost on a kilometer.
const TAKES: [f64; 2] = [0.0, 1000.0];
/// Seconds, days and what a calendar counts.
const LONG: f64 = 1e12;

/// What is wrong, and where.
type Wrong = Vec<(Vec<Step>, Limit)>;

/// What something of a sun can be: `power`, `temperature`, `size`, `high` or `around`.
#[must_use]
pub fn of_sun(name: &str, is: f64) -> Vec<Limit> {
    match name {
        "power" => between("world.light", "", "power", &[is], LIGHT),
        "temperature" => between("world.warm", "", "temperature", &[is], [1.0, 1_000_000.0]),
        "size" => between("world.size", "", "size", &[is], [0.001, 90.0]),
        "high" => between("world.angle", "", "high", &[is], ANGLE),
        _ => between("world.angle", "", "around", &[is], ANGLE),
    }
}

impl WorldSun {
    /// What of it can change with time.
    pub const VALUES: [&'static str; 5] = ["power", "temperature", "size", "high", "around"];

    /// All of those, with what they are called.
    pub fn values(&self) -> impl Iterator<Item = (&'static str, &Value<f64>)> {
        let all = [&self.power, &self.temperature, &self.size];
        let way = [&self.way.high, &self.way.around];
        Self::VALUES.into_iter().zip(all.into_iter().chain(way))
    }

    /// The same, to change them.
    pub fn values_mut(&mut self) -> impl Iterator<Item = (&'static str, &mut Value<f64>)> {
        let all = [&mut self.power, &mut self.temperature, &mut self.size];
        let way = [&mut self.way.high, &mut self.way.around];
        Self::VALUES.into_iter().zip(all.into_iter().chain(way))
    }

    /// The way to one of those, from the sun.
    #[must_use]
    pub fn way_to(name: &'static str) -> Vec<Step> {
        match name {
            "high" | "around" => vec![field("way"), field(name)],
            _ => vec![field(name)],
        }
    }

    fn wrong(&self) -> Wrong {
        let mut out = Wrong::new();
        let mut say =
            |to: Vec<Step>, all: Vec<Limit>| out.extend(all.into_iter().map(|is| (to.clone(), is)));
        for (name, is) in self.values() {
            let to = Self::way_to(name);
            match is {
                Value::Fixed(is) => say(to, of_sun(name, *is)),
                Value::Keys(is) => {
                    for (at, key) in is.keys.iter().enumerate() {
                        let key_at = [field("keys"), Step::At(at), field("v")];
                        say([&to[..], &key_at].concat(), of_sun(name, key.v));
                    }
                }
                _ => {}
            }
        }
        if let Value::Fixed(tone) = &self.color
            && !is_newer(&tone.0)
        {
            let names = ["sky.color", "sky.nits", "sky.least", "sky.most"];
            say(
                vec![field("color")],
                color(names, "color", Some(&tone.0), false),
            );
        }
        let way = &self.way;
        let to = |name| vec![field("way"), field(name)];
        say(
            to("pole"),
            between("world.angle", "", "pole", &[way.pole], ANGLE),
        );
        say(
            to("highest"),
            between("world.long", "", "highest", &[way.highest], [-LONG, LONG]),
        );
        if !(1.0..=LONG).contains(&way.every.abs()) {
            let why = "\"every\" is how many seconds it takes to go around, and at least 1";
            let fix = "write 86400 for 24 hours, or -86400 to go the other way";
            let bad = vec![way.every.to_string()];
            say(to("every"), limit("world.every", "", 0, bad, why, fix));
        }
        say(
            vec![field("rounds")],
            between("world.light", "", "rounds", &self.rounds, LIGHT),
        );
        if let Some(calendar) = &way.calendar {
            say(to("calendar"), calendar.wrong());
        }
        out
    }
}

impl PlainDay {
    /// What nothing can be, and which of its numbers that is.
    #[must_use]
    pub fn wrong(&self) -> Vec<(&'static str, Limit)> {
        let mut out = Vec::new();
        let mut say =
            |name, all: Vec<Limit>| out.extend(all.into_iter().map(|is: Limit| (name, is)));
        say("lux", between("world.light", "", "lux", &[self.lux], LIGHT));
        say("size", of_sun("size", self.size));
        say(
            "around",
            between("world.light", "", "around", &[self.around], LIGHT),
        );
        for (name, is) in [
            ("color", &self.color),
            ("aroundColor", &self.around_color),
            ("behind", &self.behind),
        ] {
            say(name, between("world.light", "", name, is, LIGHT));
        }
        let goes = self.toward.iter().all(|x| x.abs() <= 1e6);
        if !goes || !self.toward.iter().any(|x| x.abs() >= 1e-6) {
            let why = "\"toward\" is the way to the sun: how far to the right, up and back, none more \
                       than 1000000";
            let bad = self.toward.iter().map(f64::to_string).collect();
            let fix = "write three numbers that are not all 0, such as [0,1,0] for straight up";
            say("toward", limit("sky.toward", "", 0, bad, why, fix));
        }
        out
    }
}

impl FoundSun {
    /// The same.
    #[must_use]
    pub fn wrong(&self) -> Vec<(&'static str, Limit)> {
        let near = between("sky.finds", "", "glare", &[self.glare], [0.1, 90.0]);
        let least = self.glare.max(0.1);
        let beside = between("sky.finds", "", "beside", &[self.beside], [least, 180.0]);
        let brighter = between("sky.finds", "", "brighter", &[self.brighter], [1.0, 1e9]);
        let part = between("world.part", "", "part", &[self.part], [0.0, 1.0]);
        let all = [
            ("glare", near),
            ("beside", beside),
            ("brighter", brighter),
            ("part", part),
            ("size", of_sun("size", self.size)),
        ];
        let each = |(name, all): (_, Vec<_>)| all.into_iter().map(move |is| (name, is));
        all.into_iter().flat_map(each).collect()
    }
}

impl Calendar {
    fn wrong(&self) -> Vec<Limit> {
        let center = self.center.iter().flatten();
        let all = [&self.mean, &self.anomaly, &self.node, &self.tilt];
        let all = all.into_iter().flatten().chain(center).chain(&self.shift);
        let all: Vec<f64> = all
            .chain(self.bends.iter().flatten())
            .copied()
            .chain([self.sway])
            .collect();
        let mut wrong = between("world.angle", "", "calendar", &all, ANGLE);
        wrong.extend(between(
            "world.long",
            "",
            "each",
            &[self.each],
            [0.001, LONG],
        ));
        wrong
    }
}

impl WorldAir {
    fn wrong(&self) -> Vec<Limit> {
        let (dust, band) = (self.dust.as_ref(), self.band.as_ref());
        let far = [self.height, self.falloff].into_iter();
        let far = far.chain(dust.map(|is| is.falloff));
        let far: Vec<f64> = far
            .chain(band.iter().flat_map(|is| [is.middle, is.wide]))
            .collect();
        let dust_takes = dust.iter().flat_map(|is| [is.scatters, is.takes]);
        let takes = [self.scatters].into_iter().chain(dust_takes);
        let takes: Vec<f64> = takes.chain(band.map(|is| is.takes)).flatten().collect();
        let mut wrong = between("world.far", "", "air", &far, FAR);
        wrong.extend(between("world.takes", "", "air", &takes, TAKES));
        let AirDust { ahead, .. } = dust.cloned().unwrap_or_default();
        wrong.extend(between("world.ahead", "", "ahead", &ahead, [-0.99, 0.99]));
        wrong
    }
}

impl World {
    /// How many suns there can be. The card is told about all of them at once.
    pub const MOST: usize = 64;

    /// What nothing can be, and where in here that is.
    #[must_use]
    pub fn wrong(&self) -> Wrong {
        let mut out = Wrong::new();
        let mut say =
            |to: &[Step], all: Vec<Limit>| out.extend(all.into_iter().map(|is| (to.to_vec(), is)));
        if self.suns.len() > Self::MOST {
            let why = format!("a sky has at most {} suns", Self::MOST);
            let bad = vec![self.suns.len().to_string()];
            say(
                &[field("suns")],
                limit("world.suns", "", 0, bad, &why, "take some of them out"),
            );
        }
        for (name, sun) in self.suns.iter() {
            for (to, wrong) in sun.wrong() {
                let sun = [field("suns"), Step::Name(name.as_str().into())];
                say(&[&sun[..], &to].concat(), vec![wrong]);
            }
        }
        if let Some(air) = &self.air {
            say(&[field("air")], air.wrong());
        }
        let ground = |name| [field("ground"), field(name)];
        for (name, is) in [("radius", self.ground.radius), ("eyes", self.ground.eyes)] {
            say(&ground(name), between("world.far", "", name, &[is], FAR));
        }
        let color = &self.ground.color;
        say(
            &ground("color"),
            between("world.part", "", "color", color, [0.0, 1.0]),
        );
        say(
            &[field("through")],
            between("world.part", "", "through", &[self.through], [0.0, 1.0]),
        );
        say(
            &[field("stars")],
            between("world.light", "", "stars", &[self.stars], LIGHT),
        );
        say(
            &[field("spin")],
            between("world.angle", "", "spin", &self.spin, ANGLE),
        );
        let night = [field("night")];
        say(
            &night,
            between("world.light", "", "lux", &[self.night.lux], LIGHT),
        );
        say(
            &night,
            between("world.light", "", "color", &self.night.color, LIGHT),
        );
        let exposure = |name| [field("exposure"), field(name)];
        say(
            &exposure("sky"),
            between("world.part", "", "sky", &[self.exposure.sky], [0.0, 1.0]),
        );
        let darker = &self.exposure.darker;
        let follows = darker.windows(2).all(|two| two[0][0] < two[1][0]);
        let fine = |[lux, stops]: &[f64; 2]| *lux > 0.0 && lux.is_finite() && stops.abs() <= 60.0;
        if !follows || !darker.iter().all(fine) {
            let why =
                "\"darker\" has pairs of lux and stops, each with more lux than the one before";
            let bad = darker.iter().flatten().map(f64::to_string).collect();
            say(
                &exposure("darker"),
                limit("world.darker", "", 0, bad, why, "write them in this order"),
            );
        }
        out
    }

    /// The first name in it that this version does not know.
    fn stranger(&self) -> Option<&str> {
        let mut all: Vec<&Unknown> = vec![&self.unknown, &self.ground.unknown, &self.night.unknown];
        all.push(&self.exposure.unknown);
        for sun in self.suns.values() {
            all.extend([&sun.unknown, &sun.way.unknown]);
            all.extend(sun.way.calendar.iter().map(|is| &is.unknown));
        }
        if let Some(air) = &self.air {
            all.push(&air.unknown);
            all.extend(air.dust.iter().map(|is| &is.unknown));
            all.extend(air.band.iter().map(|is| &is.unknown));
        }
        let mut all = all.into_iter().flatten();
        all.next().map(|(name, _)| name.as_str())
    }

    /// Reads one of which this version knows everything.
    ///
    /// # Errors
    /// What is wrong with it, and what helps.
    pub fn known(json: Json) -> Result<Self, (String, Option<String>)> {
        let (mut is, mut notes) = (Self::default(), Notes::new());
        is.read(json, &mut notes)
            .map_err(|why| (why.to_string(), None))?;
        if let Some(name) = is.stranger() {
            return Err((format!("nothing in a world is called \"{name}\""), None));
        }
        let ways = ["still", "circle", "calendar"];
        for sun in is.suns.values() {
            let kind = sun.way.kind.as_str();
            if !ways.contains(&kind) {
                let fix = format!("the kinds are {}", ways.join(", "));
                return Err((format!("no sun goes \"{kind}\""), Some(fix)));
            }
            if kind == "calendar" && sun.way.calendar.is_none() {
                let fix = "write the \"calendar\", or let it go on a \"circle\"";
                return Err(("this sun has no calendar".into(), Some(fix.into())));
            }
        }
        match is.wrong().into_iter().next() {
            Some((_, wrong)) => Err((wrong.say, Some(wrong.fix))),
            None => Ok(is),
        }
    }

    /// One of those in a file like `defaults/worlds.json`, where each also has what people read:
    /// its `label` is what it is called, and `says` tells what it is.
    pub(crate) fn listed(mut json: Json) -> Result<Self, String> {
        let mut name = String::new();
        if let Is::Object(all) = &mut json.is {
            let label = all.iter().find(|(is, _)| is == "label");
            name = label
                .and_then(|(_, is)| is.is.text())
                .unwrap_or_default()
                .into();
            all.retain(|(is, _)| is != "label" && is != "says");
        }
        let is = Self::known(json).map_err(|(why, _)| why)?;
        Ok(Self { name, ..is })
    }
}
