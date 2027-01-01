//! What is taken where nobody says anything: how thick a new fog is, or how fast people walk. And
//! how what is drawn over a picture looks, such as the line around what is chosen.
//!
//! None of that is known here. It is in the files `new.json`, `marks.json`, `worlds.json` and
//! `work.json` of `defaults`, and whoever uses the engine can give it others. A project does not have these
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
        fog: UsualFog, follow: UsualFollow, rig: UsualRig, focus: UsualFocus, shake: UsualShake,
        last_shot as "lastShot": UsualEnd, eyes: f64, ahead: f64, light: UsualLight,
        speeds: BTreeMap<String, f64>, world: String,
    }
    /// How what is drawn over a picture looks. A color is red, green and blue in sRGB, how much
    /// something covers goes from 0 to 1, and how wide it is, is in points of the picture.
    Showing {
        around: Around, paths: Paths, ghosts: Ghosts, lamps: Lamps, hand: Hand,
        plan: Plan, empty: Empty,
    }
    /// How this program works, whatever the project is. What is not louder than `quiet`, in dB
    /// below the loudest there is, counts as silent at the beginning of a sound.
    Working {
        undo: Undoing, save: Saving, play: Playing, timeline: Rows, small: Small, compare: Compared, photo: Photos,
        quiet: f64,
    }
    /// How many steps can be taken back: never more than `most`, and beyond the last `always` ones
    /// only as many as fit into so many `bytes`. So many of them are there again when a project
    /// is `reopened`.
    Undoing { always: i64, most: i64, bytes: i64, reopened: i64, }
    /// When the files of a project are written: `after` nothing was done for so many seconds, or
    /// when so many `commands` are not in them. In a project with more than four times as many
    /// records that is a quarter of these.
    Saving { after: f64, commands: i64, }
    /// How many times as fast a film can play at least and at most, and up to which speed its
    /// sounds are heard.
    Playing { slowest: f64, fastest: f64, heard: f64, }
    /// How many rows a timeline gets at once besides those that are chosen, and with how many
    /// marks in a row nobody could tell one from another.
    Rows { rows: i64, marks: i64, }
    /// How `wide` a small picture is in points, and with which camera that of one entity is made:
    /// `sensor` and `lens` in millimeters, so many degrees from `above` and from the side, and so
    /// far away that there is `around` times as much room as it needs.
    Small { wide: i64, sensor: [f64; 2], lens: f64, above: f64, aside: f64, around: f64, }
    /// How two ways of calculating are compared: in pictures so `wide` in points, of which an eye
    /// has so many in one `degree`. The `most` different ones are shown.
    Compared { wide: i64, degree: f64, most: i64, }
    /// How a photo is made: drawn in parts of so many points across and down, with at most so many
    /// `around` each and `drawn` at once, and written as a JPEG with this quality when nobody says
    /// one. What is blurred or moves further than that is the mean of `several` pictures, or more.
    /// Who works with the app can ask for one with up to so many points on a side as `most` says.
    /// `sizes` are what some are called, with how many points the longer side has.
    Photos { tile: i64, around: i64, drawn: i64, several: i64, most: i64, jpeg: i64, sizes: BTreeMap<String, i64>, }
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
    /// farther away than so many meters nobody means the ground. What is no farther above the
    /// ground than such a part of how high it is stands there.
    Hand { reach: f64, point: f64, wall: f64, far: f64,
        stands: f64, }
    /// Which color things have in a plan, by their category, and how small one has to be for a
    /// dot, as a part of the width of the plan.
    Plan { colors: BTreeMap<String, [f64; 3]>, dot: f64, }
    /// As in a scene.
    UsualFog { density: f64, falloff: f64, dims: f64, }
    /// How late it comes, and how long it takes to change over, in seconds.
    UsualFollow { soft: f64, blend: f64, }
    /// How long it takes to change over from one to the next, in seconds.
    UsualRig { blend: f64, }
    /// How long it takes to go over from what was sharp before, in seconds. A circle that is as
    /// small as the width of the sensor divided by `points` is seen as a point.
    UsualFocus { blend: f64, points: f64, }
    /// As a part of the width of a picture, in degrees, and as in a [`RigPart`].
    UsualShake { size: f64, roll: f64, waves: Vec<[f64; 2]>, }
    /// How a light is turned that is put somewhere, in degrees.
    UsualLight { down: f64, aside: f64, }
    /// How long the last shot goes on after everything stands still, in seconds.
    UsualEnd { after: f64, }
}

/// Those that somebody gave, or else what the app does. Every project has them at hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Given(Arc<All>);

#[derive(Debug, Default, PartialEq)]
struct All {
    new: Usual,
    marks: Showing,
    worlds: Worlds,
    work: Working,
}

/// What skies can be made of, by what they are called.
type Worlds = BTreeMap<String, World>;

/// What the app gives.
static APP: LazyLock<Given> = LazyLock::new(|| {
    let [new, marks, worlds, work] = [
        include_str!("../../../defaults/new.json"),
        include_str!("../../../defaults/marks.json"),
        include_str!("../../../defaults/worlds.json"),
        include_str!("../../../defaults/work.json"),
    ];
    Given::of(new, marks, worlds, work).unwrap_or_else(|_| Given(Arc::default()))
});

impl Default for Given {
    fn default() -> Self {
        APP.clone()
    }
}

impl Deref for Given {
    type Target = Usual;
    fn deref(&self) -> &Usual {
        &self.0.new
    }
}

impl Given {
    /// Those in these files, which look like `defaults/new.json`, `defaults/marks.json`,
    /// `defaults/worlds.json` and `defaults/work.json`.
    ///
    /// # Errors
    /// What is wrong with them.
    pub fn of(new: &str, marks: &str, worlds: &str, work: &str) -> Result<Self, String> {
        let new = Usual::of(new).map_err(|why| format!("new: {why}"))?;
        let marks = Showing::of(marks).map_err(|why| format!("marks: {why}"))?;
        let worlds = Self::worlds_in(worlds).map_err(|why| format!("worlds: {why}"))?;
        if !worlds.contains_key(&new.world) {
            return Err(format!("new: there is no world \"{}\"", new.world));
        }
        let work = Working::of(work).map_err(|why| format!("work: {why}"))?;
        Ok(Self(Arc::new(All {
            new,
            marks,
            worlds,
            work,
        })))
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
        self.0.worlds.get(name)
    }

    /// What all of them are called.
    pub fn worlds(&self) -> impl Iterator<Item = &str> {
        self.0.worlds.keys().map(String::as_str)
    }

    /// How what is drawn over a picture looks.
    #[must_use]
    pub fn marks(&self) -> &Showing {
        &self.0.marks
    }

    /// The same with this `defaults/work.json`.
    ///
    /// # Errors
    /// When something is missing there, unknown, or cannot be.
    pub fn with_work(&self, work: &str) -> Result<Self, String> {
        let work = Working::of(work).map_err(|why| format!("work: {why}"))?;
        let (new, marks, worlds) = (
            self.0.new.clone(),
            self.0.marks.clone(),
            self.0.worlds.clone(),
        );
        Ok(Self(Arc::new(All {
            new,
            marks,
            worlds,
            work,
        })))
    }

    /// How the program works.
    #[must_use]
    pub fn work(&self) -> &Working {
        &self.0.work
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
            hand.stands,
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

impl Working {
    fn of(text: &str) -> Result<Self, String> {
        let is: Self = whole(text)?;
        let (undo, save, play, small) = (&is.undo, &is.save, &is.play, &is.small);
        all_known([
            &is.unknown,
            &undo.unknown,
            &save.unknown,
            &play.unknown,
            &is.timeline.unknown,
            &small.unknown,
            &is.photo.unknown,
            &is.compare.unknown,
        ])?;
        if undo.most < 1 || undo.always < 0 || undo.bytes < 0 || undo.reopened < 0 {
            let say = "\"undo\": \"most\" is 1 or more, and the others are not below 0";
            return Err(say.into());
        }
        // Whoever does nothing for so long is gone.
        if !(0.0..=3600.0).contains(&save.after) || save.commands < 1 {
            let say = "\"save\": \"after\" goes from 0 to 3600 seconds, and \"commands\" from 1";
            return Err(say.into());
        }
        // A frame is found by its number, and so many of them can still be counted.
        if !(0.0..=1e6).contains(&play.heard) {
            let say = "\"play\": \"heard\" goes from 0 to 1000000";
            return Err(say.into());
        }
        if !(1e-6 <= play.slowest && play.slowest <= 1.0) || !(1.0..=1e6).contains(&play.fastest) {
            let say =
                "\"play\": \"slowest\" goes from 0.000001 to 1, and \"fastest\" from 1 to 1000000";
            return Err(say.into());
        }
        if is.timeline.rows < 0 || is.timeline.marks < 0 {
            return Err("\"timeline\": both numbers are not below 0".into());
        }
        if !(1..=4096).contains(&small.wide) {
            return Err("\"small\": \"wide\" goes from 1 to 4096 points".into());
        }
        let compare = &is.compare;
        if !(1..=4096).contains(&compare.wide)
            || !(1.0..=1000.0).contains(&compare.degree)
            || !(0..=1000).contains(&compare.most)
        {
            let say = "\"compare\": \"wide\" goes from 1 to 4096 points, \"degree\" from 1 to 1000, \
                and \"most\" from 0 to 1000";
            return Err(say.into());
        }
        let camera = small.sensor.into_iter().chain([small.lens]);
        if !camera.into_iter().all(range::is_of_camera) {
            return Err("\"small\": sensors and lenses go from 0.001 to 1000000 mm".into());
        }
        if !(-89.0..=89.0).contains(&small.above)
            || !(-360.0..=360.0).contains(&small.aside)
            || !(0.01..=100.0).contains(&small.around)
        {
            let say = "\"small\": \"above\" goes from -89 to 89 degrees, \"aside\" from -360 to 360, \
                       and \"around\" from 0.01 to 100";
            return Err(say.into());
        }
        let Photos {
            tile,
            around,
            drawn,
            several,
            most,
            jpeg,
            ref sizes,
            ..
        } = is.photo;
        // No card draws a larger picture, and no file has a larger one.
        let side = 64..=65_536;
        let sides = [tile, drawn, most];
        if !sides.iter().all(|x| side.contains(x)) || !(0..=65_536).contains(&around) {
            let say = "\"photo\": \"tile\", \"drawn\" and \"most\" go from 64 to 65536 points, and \
                       \"around\" from 0";
            return Err(say.into());
        }
        if !sizes.values().all(|size| (1..=most).contains(size)) {
            return Err("\"photo\": \"sizes\" go from 1 to \"most\"".into());
        }
        if !(1..=1024).contains(&several) {
            return Err("\"photo\": \"several\" goes from 1 to 1024 pictures".into());
        }
        if !(1..=100).contains(&jpeg) {
            return Err("\"photo\": \"jpeg\" goes from 1 to 100".into());
        }
        if !(-1000.0..=0.0).contains(&is.quiet) {
            return Err("\"quiet\" goes from -1000 to 0 dB".into());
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
            &is.focus.unknown,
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
            is.focus.blend,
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
        if !(1.0..=1e6).contains(&is.focus.points) {
            return Err("the \"points\" of a focus go from 1 to 1000000".into());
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
        let work = include_str!("../../../defaults/work.json");
        let is = Given::of(text, marks, worlds, work).unwrap();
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
            let said = Given::of(&text.replacen(from, to, 1), marks, worlds, work).unwrap_err();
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
            let said = Given::of(text, &marks.replacen(from, to, 1), worlds, work).unwrap_err();
            assert!(
                said.starts_with("marks: ") && said.contains(wanted),
                "{said}"
            );
        }
        for (from, to, wanted) in [
            (r#""most": 100000"#, r#""most": 0"#, "1 or more"),
            (r#""always": 200"#, r#""always": -1"#, "not below 0"),
            (r#""bytes": 67108864"#, r#""bytes": -1"#, "not below 0"),
            (r#""reopened": 200"#, r#""reopened": 1.5"#, "reopened"),
            (r#""after": 2"#, r#""after": -1"#, "3600 seconds"),
            (r#""commands": 200"#, r#""commands": 0"#, "from 1"),
            (r#""slowest": 0.1"#, r#""slowest": 0"#, "0.000001"),
            (r#""slowest": 0.1"#, r#""slowest": 2"#, "to 1"),
            (r#""fastest": 32"#, r#""fastest": 0.5"#, "from 1"),
            (r#""rows": 40"#, r#""rows": -1"#, "not below 0"),
            (r#""wide": 160"#, r#""wide": 0"#, "4096"),
            ("[36, 20.25]", "[36, 0]", "mm"),
            (r#""above": 20"#, r#""above": 90"#, "89"),
            (r#""tile": 2048"#, r#""tile": 0"#, "from 64"),
            (r#""drawn": 3200"#, r#""drawn": 63"#, "from 64"),
            (r#""most": 16384"#, r#""most": 1e6"#, "65536"),
            (r#""several": 4"#, r#""several": 0"#, "\"several\""),
            (r#""8K": 7680"#, r#""8K": 0"#, "sizes"),
            (r#""around": 512"#, r#""around": -1"#, "from 0"),
            (r#""jpeg": 90"#, r#""jpeg": 101"#, "100"),
            (r#""quiet": -60"#, r#""quiet": 1"#, "dB"),
            (r#""quiet": -60"#, r#""quiet": -60, "quite": 1"#, "quite"),
        ] {
            assert!(work.contains(from), "{from}");
            let said = is.with_work(&work.replacen(from, to, 1)).unwrap_err();
            assert!(
                said.starts_with("work: ") && said.contains(wanted),
                "{said}"
            );
        }
    }
}
