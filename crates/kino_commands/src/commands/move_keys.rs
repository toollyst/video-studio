//! Several keys at once: moving them, and saying the same again at another moment.

use kino_document::{
    ANGLES, Change, Field, Is, Json, Key, Keyed, KeysOf, Layer, LayerId, PLACES, PlacementId, Step,
    TakeId,
};
use kino_evaluate::numbers_of;
use kino_math::Time;

use super::keys::{Row, no_path, set_key};
use super::motion::{BRIEF, When, widen};
use super::pace::{MOMENT, endless};
use super::whole::from_to;
use crate::about::define;
use crate::args::missing;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Takes keys to another moment, all by as much, and those of one value also to another
    /// value. None of them goes past a key that stays.
    Command "motion.moveKeys" => move_keys, Edit, Quick,
        ["키 옮기기", "Move keys"] when ["placement", "moves"],
    MoveKeys {
        /// Whose values they are.
        of: PlacementId,
        /// The keys of each value. Without it all that are at `from`, whatever they are about.
        keys: Option<Vec<KeysOf>> => [r#"[{"field":"at.s","at":[705600000]}]"#],
        /// How much later in its own time. Below 0 it is earlier.
        by: Option<Time> => ["352800000"],
        /// A moment of the scene. Instead of `by`, `t` or `T` says when what is there comes from
        /// now on.
        from: Option<Time>,
        /// The moment of the scene to which that comes.
        t: Option<Time>,
        /// The same as a moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// How much more each of them says, for one value that is a number or several.
        add: Option<Json> => ["[0.5,0.5,0.5]"],
        /// Whether they go as far as they can when something is in the way, instead of not at all.
        nearest: Option<bool>,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Says once more what some keys say, so that the first of them is at this moment. It takes
    /// the place of what is said at the same moments. What the other one cannot change stays as
    /// it is, and the answer says so under `left`.
    Command "motion.copyKeys" => copy_keys, Edit, Quick,
        ["키 붙이기", "Paste keys"] when ["placement", "moves"],
    CopyKeys {
        /// Whose values they are.
        from: PlacementId,
        /// The keys of each value.
        keys: Vec<KeysOf> => [r#"[{"field":"at.s","at":[705600000]}]"#],
        /// Who does that too. It can be the same one.
        to: PlacementId,
        /// The moment of the scene.
        t: Option<Time> => ["1411200000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
    }
}

/// Some keys of one value, by their places among all.
pub(super) struct Few {
    row: Row,
    keys: Vec<usize>,
}

impl Few {
    pub fn of(work: &Work, id: PlacementId, keys: KeysOf, into: Option<LayerId>) -> Done<Self> {
        let KeysOf { field, at, unknown } = keys;
        if let Some(name) = unknown.keys().next() {
            return Err(Refusal::bad(format!("nobody knows \"{name}\" in \"keys\"")));
        }
        let row = Row::of(work, id, field, into)?;
        let find = |t: &Time| {
            let far = |key: &Key<Json>| key.t.flicks().abs_diff(t.flicks());
            let all = row.keys.iter().map(far).enumerate();
            let near = all.filter(|(_, far)| *far <= BRIEF.unsigned_abs());
            let near = near.min_by_key(|(_, far)| *far).map(|(at, _)| at);
            near.ok_or_else(|| {
                let why = format!("\"{}\" of {id} has no key at {}", row.field, t.flicks());
                Refusal::unknown(why).fix("value.overTime lists them with their \"own\"")
            })
        };
        let said = at.iter().map(find).collect::<Done<Vec<_>>>()?;
        // In their order, and each of them once.
        let all = 0..row.keys.len();
        let keys = all.filter(|key| said.contains(key)).collect();
        Ok(Self { row, keys })
    }

    /// Where each of them is written, and its own time.
    pub fn each(&self) -> impl Iterator<Item = (Vec<Step>, Time)> {
        self.keys.iter().map(|at| {
            let path = [self.row.way(), vec![Step::At(*at)]].concat();
            (path, self.row.keys[*at].t)
        })
    }

    /// How much earlier and later they can be, so that each is still between its neighbors.
    fn room(&self) -> [i64; 2] {
        let all = &self.row.keys;
        let goes = |at: usize| self.keys.binary_search(&at).is_ok();
        let t = |at: usize| all[at].t.flicks();
        let (mut low, mut high) = (i64::MIN, i64::MAX);
        for at in self.keys.iter().copied() {
            if at > 0 && !goes(at - 1) {
                low = low.max(t(at - 1).saturating_add(MOMENT).saturating_sub(t(at)));
            }
            if at + 1 < all.len() && !goes(at + 1) {
                high = high.min(t(at + 1).saturating_sub(MOMENT).saturating_sub(t(at)));
            }
        }
        // Nobody has to make room for what was already nearer.
        [low.min(0), high.max(0)]
    }

    /// What each of them says with so much more of `add`.
    fn more(&self, add: &[f64], part: f64) -> Done<Vec<Json>> {
        let new = |at: &usize| {
            let is = &self.row.keys[*at].v;
            let was = numbers_of(self.row.keyed, is, false).unwrap_or_default();
            let all = was.iter().zip(add).map(|(x, by)| short(x + by * part));
            let v = match self.row.keyed {
                Keyed::Number => all.sum::<f64>().write(),
                _ => Is::List(all.map(|x| x.write()).collect()).into(),
            };
            self.row.check(&v).map(|()| v)
        };
        self.keys.iter().map(new).collect()
    }
}

/// Without the last digits, which only come from adding.
fn short(x: f64) -> f64 {
    let near = (x * 1e6).round() / 1e6;
    if (near - x).abs() < 1e-9 { near } else { x }
}

/// Every value that has a key at this moment, and that key.
fn all_at(work: &Work, id: PlacementId, when: &When, into: Option<LayerId>) -> Done<Vec<Few>> {
    let layer = Row::of(work, id, PLACES[0].into(), into)?;
    let layer = layer.is(work);
    let mut fields: Vec<String> = Vec::new();
    for channel in layer.into_iter().flat_map(|layer| &layer.channels) {
        if channel.is_about(id) && !fields.contains(&channel.field) {
            fields.push(channel.field.clone());
        }
    }
    let axes = |has: Option<bool>, names: [&'static str; 3]| {
        let names = names.into_iter().filter(move |_| has == Some(true));
        names.map(String::from)
    };
    fields.extend(axes(layer.map(|is| is.going().is_some()), PLACES));
    fields.extend(axes(layer.map(|is| is.turning().is_some()), ANGLES));
    let mut all = Vec::new();
    for field in fields {
        // What an older version could change is nobody's key any more.
        let Ok(row) = Row::of(work, id, field, into) else {
            continue;
        };
        if let Some(key) = row.key(when) {
            all.push(Few {
                row,
                keys: vec![key],
            });
        }
    }
    Ok(all)
}

fn move_keys(work: &mut Work, args: MoveKeys) -> Done {
    let (id, into, nearest) = (args.of, args.into, args.nearest == Some(true));
    let is_moment = args.t.is_some() || args.film_t.is_some();
    let mut by = match (args.by, is_moment) {
        (Some(_), true) => {
            let why =
                "either \"by\" says how much later, or \"t\" or \"T\" where \"from\" comes to";
            return Err(Refusal::bad(why));
        }
        (Some(_), false) if args.keys.is_some() && args.from.is_some() => {
            let why = "\"keys\" says which ones and \"by\" how far, so \"from\" says nothing";
            return Err(Refusal::bad(why).fix("leave it out"));
        }
        (Some(by), false) => by.flicks(),
        (None, true) => {
            let to = from_to(work, id, args.from, [args.t, args.film_t])?;
            to.map_or(0, |[from, to]| to.saturating_sub(from))
        }
        (None, false) if args.add.is_some() => 0,
        (None, false) => return Err(missing("by")),
    };
    let all = match (args.keys, args.from) {
        (Some(keys), _) => keys
            .into_iter()
            .map(|keys| Few::of(work, id, keys, into))
            .collect::<Done<Vec<_>>>()?,
        (None, Some(from)) => {
            let when = When::own(work, id, Some(from), None)?.in_between();
            all_at(work, id, &when, into)?
        }
        (None, None) => return Err(missing("keys")),
    };
    if all.iter().all(|one| one.keys.is_empty()) {
        return Err(Refusal::unknown("there is no key at this moment")
            .fix("value.overTime lists all that there are"));
    }
    let mut room = [i64::MIN, i64::MAX];
    for [low, high] in all.iter().map(Few::room) {
        room = [room[0].max(low), room[1].min(high)];
    }
    if nearest {
        by = by.clamp(room[0], room[1]);
    } else if by < room[0] || by > room[1] {
        let why = "another key would be in the way, and none goes past one that stays";
        let fix = format!("\"by\" can be from {} to {}", room[0], room[1]);
        return Err(Refusal::range(why).fix(fix));
    }
    let values = match (&args.add, &all[..]) {
        (None, _) => Vec::new(),
        (Some(add), [one]) => added(one, add, nearest)?,
        _ => return Err(Refusal::bad("\"add\" is about the keys of one value")),
    };
    for one in &all {
        let at = one.row.at();
        for key in &one.keys {
            let t = one.row.keys[*key].t.flicks().checked_add(by);
            let t = Time::from_flicks(t.ok_or_else(|| endless(()))?);
            work.set(at, &one.row.to(*key, "t"), &t)?;
        }
    }
    if let [one] = &all[..] {
        for (key, v) in one.keys.iter().zip(&values) {
            work.set(one.row.at(), &one.row.to(*key, "v"), v)?;
        }
    }
    let one = &all[0].row;
    one.spot.map_or(Ok(()), |spot| widen(work, one.at(), spot))
}

/// What the keys say with `add`, or with as much of it as every one of them can have.
fn added(one: &Few, add: &Json, nearest: bool) -> Done<Vec<Json>> {
    let keyed = one.row.keyed;
    if !matches!(keyed, Keyed::Number | Keyed::Numbers(_)) {
        let why = format!("nothing can be added to \"{}\"", one.row.field);
        return Err(Refusal::bad(why).fix("motion.setValueKey says what it is"));
    }
    let add = numbers_of(keyed, add, true).ok_or_else(|| {
        let why = format!("\"add\" is as many numbers as \"{}\" has", one.row.field);
        Refusal::bad(why)
    })?;
    let all = one.more(&add, 1.0);
    if all.is_ok() || !nearest {
        return all;
    }
    let (mut low, mut high) = (0.0, 1.0);
    // More digits than anybody sees.
    for _ in 0..30 {
        let middle = (low + high) / 2.0;
        match one.more(&add, middle) {
            Ok(_) => low = middle,
            Err(_) => high = middle,
        }
    }
    one.more(&add, low)
}

fn copy_keys(work: &mut Work, args: CopyKeys) -> Done {
    let (from, to) = (args.from, args.to);
    let all = args.keys.into_iter();
    let all = all
        .map(|keys| Few::of(work, from, keys, None))
        .collect::<Done<Vec<_>>>()?;
    let keys = |one: &Few| -> Vec<Key<Json>> {
        let all = one.keys.iter().map(|at| one.row.keys[*at].clone());
        all.collect()
    };
    let first = all
        .iter()
        .flat_map(|one| keys(one).into_iter().map(|key| key.t));
    let first = first.min().ok_or_else(|| missing("keys"))?;
    let when = When::own(work, to, args.t, args.film_t)?;
    when.placed()?;
    let by = i128::from(when.in_between().t.flicks()) - i128::from(first.flicks());
    for one in &all {
        let field = &one.row.field;
        let mode = |layer: Option<&Layer>| layer.map_or("over".into(), |is| is.mode.clone());
        let row = Row::of(work, to, field.clone(), None);
        let row = row.and_then(|row| no_path(work, &row).map(|()| row));
        let mut row = match row {
            Ok(row) if row.keyed != one.row.keyed => {
                work.left(
                    to,
                    "keys",
                    format!("its \"{field}\" is another sort of value"),
                );
                continue;
            }
            Ok(row) if mode(row.is(work)) != mode(one.row.is(work)) => {
                let why = "one of the two layers adds and the other does not, so the same numbers \
                           would be something else";
                work.left(to, "keys", why);
                continue;
            }
            Ok(row) => row,
            Err(why) => {
                work.left(to, "keys", why.say);
                continue;
            }
        };
        for key in keys(one) {
            let t = i64::try_from(i128::from(key.t.flicks()) + by).map_err(endless)?;
            let key = Key {
                t: Time::from_flicks(t),
                // Only the ones that it was made from go along with a marker.
                anchor: None,
                ..key
            };
            if row.keys.is_empty() {
                let when = When::at(None, key.t);
                let v = Some(key.v.clone());
                set_key(work, &row, &when, v, (args.take, args.layer))?;
                row = Row::of(work, to, field.clone(), None)?;
            }
            put(work, &mut row, key)?;
        }
        row.spot
            .map_or(Ok(()), |spot| widen(work, row.at(), spot))?;
    }
    Ok(())
}

/// Puts a key among the others, in place of one that is at the same moment.
fn put(work: &mut Work, row: &mut Row, key: Key<Json>) -> Done {
    let same = |is: &Key<Json>| is.t.flicks().abs_diff(key.t.flicks()) <= BRIEF.unsigned_abs();
    if let Some(at) = row.keys.iter().position(same) {
        let path = [row.way(), vec![Step::At(at)]].concat();
        work.set(row.at(), &path, &key)?;
        row.keys[at] = key;
        return Ok(());
    }
    let index = row.keys.partition_point(|is| is.t < key.t);
    let (at, path, is) = (row.at(), row.way(), key.write());
    work.change(Change::Insert {
        at,
        path,
        index,
        is,
    })?;
    row.keys.insert(index, key);
    Ok(())
}
