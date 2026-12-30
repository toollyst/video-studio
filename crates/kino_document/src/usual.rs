//! What is taken where nobody says anything: how thick a new fog is, or how fast people walk. And
//! how what is drawn over a picture looks, such as the line around what is chosen.
//!
//! None of that is known here. It is in the files `new.json`, `marks.json` and `worlds.json` of
//! `defaults`, and whoever uses the engine can give it others. A project does not have these
//! numbers: what was made with them has its own.

use std::collections::BTreeMap;
use std::ops::Deref;
use std::sync::{Arc, LazyLock};

use kino_math::{FLICKS_PER_SECOND, Time};

use crate::field::{Field, Notes, Unknown, record};
use crate::json::{Is, Json};
use crate::records::Entity;
use crate::rules::{has_beyond, range};
#[cfg(doc)]
use crate::scene_records::RigPart;
use crate::scene_records::World;

record! {
    /// See the module. `eyes` is how high a camera is above the ground, and `ahead` how far one
    /// looks when there is nothing at all, in meters. `speeds` are in meters per second, by the
    /// category of an entity, and `others` is for all without one. `world` is the name of what a
    /// sky is made of.
    Usual {
        fog: UsualFog, follow: UsualFollow, rig: UsualRig, shake: UsualShake,
        last_shot as "lastShot": UsualEnd, eyes: f64, ahead: f64, light: UsualLight,
        speeds: BTreeMap<String, f64>, world: String,
    }
    /// How what is drawn over a picture looks. A color is red, green and blue in sRGB, how much
    /// something covers goes from 0 to 1, and how wide it is, is in points of the picture.
    Showing {
        around: Around, paths: Paths, ghosts: Ghosts, lamps: Lamps, hand: Hand,
        plan: Plan, empty: Empty,
    }
    /// An entity in which there is nothing yet: where it stands is a cross.
    Empty { color: [f64; 3], }
    /// The line around what is chosen, and how much of it is seen where something else is in
    /// front.
    Around { color: [f64; 3], wide: f64, behind: f64, }
    /// The ways that things go: how much a line covers in the shot that is seen, and before and
    /// after it. Every so many frames there is a mark, as few as there is room for when they are
    /// so many points apart. `wide` is a line, and `chosenLine` one that somebody changes.
    /// So many seconds of a scene are looked at when nothing says how `long` it is.
    Paths {
        chosen: [f64; 3], others: [f64; 3], now: f64, elsewhere: f64, every: Vec<i64>,
        apart: f64, chosen_wide as "chosenWide": f64, others_wide as "othersWide": f64,
        wide: f64, chosen_line as "chosenLine": f64, long: f64, shadow: Shadow,
    }
    /// The line on the floor below a way that comes higher than so many meters above it.
    Shadow { color: [f64; 3], cover: f64, wide: f64, above: f64, }
    /// How things stand before and after: how much the nearest ones and the last ones cover, and
    /// how many times as strong it is where one ends.
    Ghosts { before: [f64; 3], after: [f64; 3], nearest: f64, last: f64, edge: f64, }
    /// Where lamps are. How long their lines are is a part of what one sees there from the top to
    /// the bottom.
    Lamps { color: [f64; 3], cover: f64, wide: f64, star: f64, cone: f64, }
    /// How far from a hand what it takes can be, and half of how large a point is shown, in
    /// heights of the picture. What looks at least so many degrees to the side is a wall, and
    /// farther away than so many meters nobody means the ground.
    Hand { reach: f64, point: f64, wall: f64, far: f64, }
    /// Which color things have in a plan, by their category, and how small one has to be for a
    /// dot, as a part of the width of the plan.
    Plan { colors: BTreeMap<String, [f64; 3]>, dot: f64, }
    /// As in a scene.
    UsualFog { density: f64, falloff: f64, dims: f64, }
    /// How late it comes, and how long it takes to change over, in seconds.
    UsualFollow { soft: f64, blend: f64, }
    /// How long it takes to change over from one to the next, in seconds.
    UsualRig { blend: f64, }
    /// As a part of the width of a picture, in degrees, and as in a [`RigPart`].
    UsualShake { size: f64, roll: f64, waves: Vec<[f64; 2]>, }
    /// How a light is turned that is put somewhere, in degrees.
    UsualLight { down: f64, aside: f64, }
    /// How long the last shot goes on after everything stands still, in seconds.
    UsualEnd { after: f64, }
}

/// Those that somebody gave, or else what the app does. Every project has them at hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Given(Arc<(Usual, Showing, Worlds)>);

/// What skies can be made of, by what they are called.
type Worlds = BTreeMap<String, World>;

/// What the app gives.
static APP: LazyLock<Given> = LazyLock::new(|| {
    let [new, marks, worlds] = [
        include_str!("../../../defaults/new.json"),
        include_str!("../../../defaults/marks.json"),
        include_str!("../../../defaults/worlds.json"),
    ];
    Given::of(new, marks, worlds).unwrap_or_else(|_| Given(Arc::default()))
});

impl Default for Given {
    fn default() -> Self {
        APP.clone()
    }
}

impl Deref for Given {
    type Target = Usual;
    fn deref(&self) -> &Usual {
        &self.0.0
    }
}

impl Given {
    /// Those in these files, which look like `defaults/new.json`, `defaults/marks.json` and
    /// `defaults/worlds.json`.
    ///
    /// # Errors
    /// What is wrong with them.
    pub fn of(new: &str, marks: &str, worlds: &str) -> Result<Self, String> {
        let new = Usual::of(new).map_err(|why| format!("new: {why}"))?;
        let marks = Showing::of(marks).map_err(|why| format!("marks: {why}"))?;
        let worlds = Self::worlds_in(worlds).map_err(|why| format!("worlds: {why}"))?;
        if !worlds.contains_key(&new.world) {
            return Err(format!("new: there is no world \"{}\"", new.world));
        }
        Ok(Self(Arc::new((new, marks, worlds))))
    }

    /// Those in a file that looks like `defaults/worlds.json`, by what they are called there.
    ///
    /// # Errors
    /// What is wrong with it.
    pub fn worlds_in(text: &str) -> Result<BTreeMap<String, World>, String> {
        let json = Json::read(text, 1).map_err(|why| why.to_string())?;
        let Is::Object(all) = json.is else {
            return Err("each has its name, in one group in { }".into());
        };
        let one = |(name, json): (String, Json)| match World::listed(json) {
            Ok(is) => Ok((name, is)),
            Err(why) => Err(format!("{name}: {why}")),
        };
        all.into_iter().map(one).collect()
    }

    /// What a sky is made of where nobody says it.
    #[must_use]
    pub fn world(&self) -> Option<&World> {
        self.world_called(&self.world)
    }

    /// The one of this name.
    #[must_use]
    pub fn world_called(&self, name: &str) -> Option<&World> {
        self.0.2.get(name)
    }

    /// What all of them are called.
    pub fn worlds(&self) -> impl Iterator<Item = &str> {
        self.0.2.keys().map(String::as_str)
    }

    /// How what is drawn over a picture looks.
    #[must_use]
    pub fn marks(&self) -> &Showing {
        &self.0.1
    }
}

/// Reads all of a file. Nothing can be missing.
fn whole<T: Default + Field>(text: &str) -> Result<T, String> {
    let json = Json::read(text, 1).map_err(|problem| problem.to_string())?;
    if has_beyond(&json) {
        return Err("a number is larger than anything can be".into());
    }
    let (mut is, mut notes) = (T::default(), Notes::new());
    is.read(json, &mut notes).map_err(|why| why.to_string())?;
    match notes.first() {
        Some(note) => Err(format!("{note:?}")),
        None => Ok(is),
    }
}

/// Nothing can be there that is not known here.
fn all_known<'a>(unknown: impl IntoIterator<Item = &'a Unknown>) -> Result<(), String> {
    match unknown.into_iter().flatten().next() {
        Some((name, _)) => Err(format!("nothing here is called \"{name}\"")),
        None => Ok(()),
    }
}

impl Hand {
    /// How much of what looks away from a surface goes up, where a wall begins.
    #[must_use]
    pub fn steep(&self) -> f64 {
        kino_math::cos(self.wall.to_radians())
    }
}

impl Showing {
    fn of(text: &str) -> Result<Self, String> {
        let is: Self = whole(text)?;
        let (around, paths, ghosts, lamps, hand) =
            (&is.around, &is.paths, &is.ghosts, &is.lamps, &is.hand);
        all_known([
            &is.unknown,
            &around.unknown,
            &paths.unknown,
            &ghosts.unknown,
            &lamps.unknown,
            &hand.unknown,
            &paths.shadow.unknown,
            &is.plan.unknown,
            &is.empty.unknown,
        ])?;
        let colors = [
            around.color,
            paths.chosen,
            paths.others,
            ghosts.before,
            ghosts.after,
            lamps.color,
            paths.shadow.color,
            is.empty.color,
        ];
        let covers = [
            around.behind,
            paths.now,
            paths.elsewhere,
            ghosts.nearest,
            ghosts.last,
            lamps.cover,
            paths.shadow.cover,
        ];
        let colors = colors.iter().chain(is.plan.colors.values()).flatten();
        if !colors.chain(&covers).all(|x| (0.0..=1.0).contains(x)) {
            return Err("colors, and how much something covers, go from 0 to 1".into());
        }
        if !is.plan.colors.contains_key("others") {
            return Err("\"plan\" needs \"others\" among its colors".into());
        }
        // It is looked for around every point, so a wider one would take long.
        if !(0.0..=8.0).contains(&around.wide) {
            return Err("the line around something is up to 8 points wide".into());
        }
        let sizes = [
            paths.apart,
            paths.chosen_wide,
            paths.others_wide,
            paths.wide,
            paths.chosen_line,
            paths.long,
            paths.shadow.wide,
            paths.shadow.above,
            lamps.wide,
            is.plan.dot,
            ghosts.edge,
            lamps.star,
            lamps.cone,
            hand.reach,
            hand.point,
            hand.far,
        ];
        if !sizes.iter().all(|x| (0.0..=1e6).contains(x)) {
            return Err("how wide, long or far something is, is not below 0".into());
        }
        if !(0.0..=90.0).contains(&hand.wall) || paths.every.iter().any(|every| *every < 1) {
            return Err("\"wall\" goes from 0 to 90, and \"every\" has numbers from 1".into());
        }
        Ok(is)
    }
}

impl Usual {
    fn of(text: &str) -> Result<Self, String> {
        let is: Self = whole(text)?;
        all_known([
            &is.unknown,
            &is.fog.unknown,
            &is.follow.unknown,
            &is.rig.unknown,
            &is.shake.unknown,
            &is.last_shot.unknown,
            &is.light.unknown,
        ])?;
        let speeds = is.speeds.values();
        let more = [is.eyes, is.ahead].into_iter();
        let least = [
            is.follow.soft,
            is.follow.blend,
            is.rig.blend,
            is.last_shot.after,
        ];
        let fine = |x: &f64| x.is_finite() && *x > 0.0;
        if !is.speeds.contains_key("others") {
            return Err("\"speeds\" needs \"others\"".into());
        }
        let fog = [
            ("density", is.fog.density),
            ("falloff", is.fog.falloff),
            ("dims", is.fog.dims),
        ];
        if let Some(limit) = fog
            .iter()
            .flat_map(|(name, is)| range::fog(name, *is))
            .next()
        {
            return Err(format!("{}: {}", limit.say, limit.fix));
        }
        let numbers = [is.shake.size, is.shake.roll, is.light.down, is.light.aside];
        if !numbers.iter().all(|x| x.is_finite()) {
            return Err("every one of these is a number".into());
        }
        if is.shake.size < 0.0 {
            return Err("the \"size\" of a shake is not below 0".into());
        }
        if !more.chain(speeds.copied()).all(|x| fine(&x)) {
            return Err("\"eyes\", \"ahead\" and all \"speeds\" are more than 0".into());
        }
        let waves = &is.shake.waves;
        if waves.is_empty() || !waves.iter().flatten().all(fine) {
            return Err("\"waves\" are pairs of numbers above 0".into());
        }
        // A day is longer than anybody waits for this.
        if !least.iter().all(|x| (0.0..=86_400.0).contains(x)) {
            return Err("how long something takes goes from 0 to 86400 seconds".into());
        }
        Ok(is)
    }

    /// So many of these seconds.
    #[must_use]
    pub fn time(seconds: f64) -> Time {
        Time::from_flicks((seconds * FLICKS_PER_SECOND as f64).round() as i64)
    }

    /// How many meters something usually goes in a second: its `cruise`, or else as its category
    /// does. Nothing at all goes as fast as all others.
    #[must_use]
    pub fn speed(&self, of: Option<&Entity>) -> f64 {
        let own = of.and_then(|entity| entity.cruise).filter(|is| *is > 0.0);
        let its = of.and_then(|entity| self.speeds.get(&entity.category));
        let its = its.or_else(|| self.speeds.get("others"));
        own.or(its.copied()).unwrap_or(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_of_it_has_to_be_there_and_right() {
        let text = include_str!("../../../defaults/new.json");
        let marks = include_str!("../../../defaults/marks.json");
        let worlds = include_str!("../../../defaults/worlds.json");
        let is = Given::of(text, marks, worlds).unwrap();
        assert_eq!(Given::default(), is);
        assert_eq!(is.speed(None), is.speeds["others"]);
        let mut entity = Entity::default();
        assert_eq!(is.speed(Some(&entity)), is.speeds["others"]);
        entity.category = "person".into();
        assert_eq!(is.speed(Some(&entity)), is.speeds["person"]);
        entity.cruise = Some(7.0);
        assert_eq!(is.speed(Some(&entity)), 7.0);

        for (from, to, wanted) in [
            (r#""eyes": 1.6,"#, "", "eyes"),
            (r#""eyes": 1.6"#, r#""eyes": 0"#, "more than 0"),
            (r#""eyes": 1.6"#, r#""eyes": "high""#, "eyes"),
            (r#""eyes": 1.6"#, r#""eyes": 1.6, "ears": 2"#, "ears"),
            (r#""others": 1"#, r#""dog": 1"#, "others"),
            (r#""after": 3"#, r#""after": -3"#, "seconds"),
            (r#""density": 0.01"#, r#""density": 11"#, "10"),
            (r#""falloff": 20"#, r#""falloff": 0"#, "0.01"),
            (r#""size": 0.01"#, r#""size": -1"#, "below 0"),
            (r#""size": 0.01"#, r#""size": 1e300"#, "larger"),
            (r#""roll": 0.3"#, r#""roll": -1e17"#, "larger"),
            ("[0.4, 1]", "[0.4, 1e160]", "larger"),
            ("{", "", ""),
        ] {
            let said = Given::of(&text.replacen(from, to, 1), marks, worlds).unwrap_err();
            assert!(said.starts_with("new: ") && said.contains(wanted), "{said}");
        }
        for (from, to, wanted) in [
            (r#""wide": 2"#, r#""wide": 9"#, "8 points"),
            (r#""behind": 0.35"#, r#""behind": 1.5"#, "from 0 to 1"),
            (r#""others": [0.76"#, r#""all": [0.76"#, "needs \"others\""),
            (r#""others": [0.76"#, r#""others": [1.76"#, "from 0 to 1"),
            (r#""wall": 45"#, r#""wall": 91"#, "90"),
            (r#""reach": 0.012"#, r#""reach": -1"#, "below 0"),
            (r#""reach": 0.012"#, r#""reech": 0.012"#, "reach"),
        ] {
            assert!(marks.contains(from), "{from}");
            let said = Given::of(text, &marks.replacen(from, to, 1), worlds).unwrap_err();
            assert!(
                said.starts_with("marks: ") && said.contains(wanted),
                "{said}"
            );
        }
    }
}
