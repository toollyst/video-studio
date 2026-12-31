//! Shakes whole projects: commands that anybody might give, in any order and with values that
//! nobody would choose, and in between they are taken back, done again, saved, killed and opened
//! again. After each of them, what always has to be so is looked at. A seed always does the same:
//!
//! ```text
//! KINO_SEEDS=7..8 KINO_COMMANDS=33400 \
//!   cargo test --release -p kino_engine --lib shaken_for_long -- --ignored --nocapture
//! ```

use std::cell::Cell;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use kino_document::{Files, Is, Json, Place, Project};
use kino_store::{Folder, look};

use self::theme::Theme;
use self::world::{Held, Rule, World, now};
use crate::tests::here::random::Dice;

mod theme;
mod world;

/// One thing that is done. No dice are left in it.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Say(String, String),
    Undo,
    Redo,
    /// To so many steps before the end of the list.
    GoTo(usize),
    UndoThis(String),
    /// Until the files are written.
    Rest,
    Reopen,
    /// How much of what was written since the last sync is still there, of 65,535 parts.
    Kill(u16),
}

/// Everything in a value that has nothing in it, by the way there.
fn leaves(json: &Json, way: &mut Vec<usize>, all: &mut Vec<Vec<usize>>) {
    let inside: Vec<&Json> = match &json.is {
        Is::List(all) => all.iter().collect(),
        Is::Object(all) => all.iter().map(|(_, one)| one).collect(),
        _ => Vec::new(),
    };
    if inside.is_empty() && !way.is_empty() {
        all.push(way.clone());
    }
    for (at, one) in inside.into_iter().enumerate() {
        way.push(at);
        leaves(one, way, all);
        way.pop();
    }
}

fn leaf<'a>(json: &'a mut Json, way: &[usize]) -> &'a mut Json {
    way.iter().fold(json, |json, at| match &mut json.is {
        Is::List(all) => &mut all[*at],
        Is::Object(all) => &mut all[*at].1,
        _ => unreachable!(),
    })
}

/// The same with one value that nobody would choose.
fn odd(args: &str, project: &Project, dice: &mut Dice) -> String {
    let mut json = Json::read(args, 1).unwrap();
    let mut all = Vec::new();
    leaves(&json, &mut Vec::new(), &mut all);
    if all.is_empty() {
        return args.into();
    }
    let ways = all.clone();
    let mut ids = ways.iter().filter_map(|way| {
        let text = leaf(&mut json, way).is.text()?.to_string();
        (text.len() == 29 && text.as_bytes()[2] == b'_').then_some(text)
    });
    let ids: Vec<String> = ids.by_ref().collect();
    let way = &all[dice.below(all.len())];
    if dice.below(6) == 0 {
        let (last, way) = way.split_last().unwrap();
        match &mut leaf(&mut json, way).is {
            Is::List(all) => _ = all.remove(*last),
            Is::Object(all) => _ = all.remove(*last),
            _ => unreachable!(),
        }
    } else {
        let is = &mut leaf(&mut json, way).is;
        *is = match &*is {
            _ if dice.below(8) == 0 => [Is::Nothing, Is::List(Vec::new())][dice.below(2)].clone(),
            Is::Number(_) => Is::Number(one_of(NUMBERS, dice).into()),
            Is::Text(text) if ids.contains(text) => Is::Text(match dice.below(3) {
                0 => dice.id(&text[..2]).trim_matches('"').into(),
                1 => ids[dice.below(ids.len())].clone(),
                _ => {
                    let all = project.pointing();
                    let some = (!all.is_empty()).then(|| all[dice.below(all.len())].id());
                    some.unwrap_or_default()
                }
            }),
            _ => Is::Text(match dice.below(7) {
                0 => String::new(),
                1 => "long ".repeat(2000),
                at => ["\0", "a\nb", "../x", "한글", "🎬"][at - 2].into(),
            }),
        };
    }
    let mut line = String::new();
    json.write_line(&mut line);
    line.trim_end().into()
}

fn one_of<'a>(all: &'a str, dice: &mut Dice) -> &'a str {
    let all: Vec<_> = all.split(' ').collect();
    dice.pick(&all).unwrap()
}

const NUMBERS: &str = "0 -0 1e308 -1e308 5e-324 9007199254740993 -9007199254740993 \
     9223372036854775807 -9223372036854775808 4294967295 1.5";

fn some_act(world: &World, last: Option<&Act>, dice: &mut Dice, theme: &Theme) -> Act {
    // Who took one step back often takes the one before it back as well.
    if let Some(Act::UndoThis(id)) = last
        && dice.below(3) > 0
    {
        return Act::UndoThis(id.clone());
    }
    match dice.below(200) {
        0..14 => Act::Undo,
        14..22 => Act::Redo,
        22..28 => Act::GoTo(dice.below(40)),
        at if (28..28 + theme.alone).contains(&at) => {
            // Any of them, no matter how often it was touched.
            let steps = world.history.done().rev().take(30);
            let touched = kino_math::set(steps.flat_map(|step| step.touched.iter().map(Place::id)));
            let touched: Vec<_> = touched.iter().collect();
            dice.pick(&touched)
                .map_or(Act::Undo, |id| Act::UndoThis(id.clone()))
        }
        189..195 => Act::Rest,
        195..197 => Act::Reopen,
        197..200 => Act::Kill(dice.below(1 << 16) as u16),
        _ => {
            let some = (0..5).find_map(|_| theme.command(&world.project, dice));
            let rename = || ("project.rename", format!(r#"{{"name":"{}"}}"#, dice.next()));
            let (name, args) = some.unwrap_or_else(rename);
            let args = match dice.below(6) {
                0 => odd(&args, &world.project, dice),
                _ => args,
            };
            Act::Say(name.into(), args)
        }
    }
}

const BEGINNINGS: &str = "nothing by-hand colors eight-placed every-field two-shots";

fn beginning(name: &str) -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/projects");
    look(&Folder::new(&root.join(name))).unwrap().files
}

/// What is being done, and since when. For whoever sees that it does not end.
type Doing = Arc<Mutex<(Instant, String)>>;

/// Does this, or what comes at the end. A panic is broken too.
fn guarded(world: &mut World, act: Option<&Act>, doing: &Doing) -> Held {
    *doing.lock().unwrap() = (now(), format!("{act:?}"));
    let done = AssertUnwindSafe(|| match act {
        Some(act) => world.act(act),
        None => world.end(),
    });
    catch_unwind(done).unwrap_or_else(|why| {
        let text = why.downcast_ref::<String>().cloned();
        let text = text.or_else(|| Some((*why.downcast_ref::<&str>()?).into()));
        Err((Rule::Alive, text.unwrap_or_default()))
    })
}

/// The same acts once more, up to the first one that breaks something.
fn replay(files: &Files, acts: &[Act], every: usize, doing: &Doing) -> (World, Held) {
    let mut world = World::new(files, every);
    let mut all = acts.iter().map(Some).chain([None]);
    let held = all.try_for_each(|act| guarded(&mut world, act, doing));
    (world, held)
}

/// Leaves out whatever can go while `fails` stays true, until every single one is needed or the
/// time is over.
fn least<T: Clone>(mut all: Vec<T>, until: Instant, fails: &mut dyn FnMut(&[T]) -> bool) -> Vec<T> {
    let mut size = all.len().div_ceil(2).max(1);
    loop {
        let (mut at, mut less) = (0, false);
        while at < all.len() {
            if now() > until {
                return all;
            }
            let end = (at + size).min(all.len());
            let without = [&all[..at], &all[end..]].concat();
            if fails(&without) {
                (all, less) = (without, true);
            } else {
                at = end;
            }
        }
        if size == 1 && !less {
            return all;
        }
        size = (size / 2).max(1);
    }
}

/// The fewest acts that break the same, and whether nothing more can go.
fn shrink(files: &Files, acts: Vec<Act>, rule: Rule, doing: &Doing) -> (Vec<Act>, bool) {
    let until = now() + Duration::from_secs(60);
    let breaks = |acts: &[Act]| {
        let (_, held) = replay(files, acts, 1, doing);
        held.is_err_and(|(is, _)| is == rule)
    };
    let mut acts = least(acts, until, &mut |acts| breaks(acts));
    for at in 0..acts.len() {
        let Act::Say(name, args) = &acts[at] else {
            continue;
        };
        let json = Json::read(args, 1).unwrap();
        let Some(Is::List(all)) = json.get("commands").map(|all| &all.is) else {
            continue;
        };
        let with = |all: &[Json]| {
            let mut line = String::new();
            Json::from(Is::List(all.into())).write_line(&mut line);
            let args = format!(r#"{{"name":"All","commands":{}}}"#, line.trim_end());
            let mut acts = acts.clone();
            acts[at] = Act::Say(name.clone(), args);
            acts
        };
        let fewer = least(all.clone(), until, &mut |all| breaks(&with(all)));
        if fewer.len() < all.len() {
            acts = with(&fewer);
        }
    }
    (acts, now() < until)
}

/// What was done with one seed.
#[derive(Clone, Debug, Default, PartialEq)]
struct Tally {
    commands: usize,
    refused: usize,
    back: usize,
    opened: usize,
    killed: usize,
    /// One number for all that came out of it.
    hash: u64,
    broken: Vec<String>,
}

/// A seed is one life after another until there were so many commands.
fn shake(seed: u64, commands: usize, doing: &Doing) -> Tally {
    let mut dice = Dice(seed);
    let mut all = Tally::default();
    for life in 0.. {
        if all.commands >= commands || all.broken.len() > 7 {
            break;
        }
        let theme = Theme::some(&mut dice);
        // Where nothing is, only few kinds of commands can do anything.
        let name = match one_of(BEGINNINGS, &mut dice) {
            "nothing" if !theme.commands.is_empty() => "two-shots",
            name => name,
        };
        let files = match name {
            "nothing" => Files::new(),
            _ => beginning(name),
        };
        let end = all.commands + 100 + dice.below(301);
        let (mut world, mut acts) = (World::new(&files, 10), Vec::new());
        let held = loop {
            if all.commands >= end {
                break guarded(&mut world, None, doing);
            }
            *doing.lock().unwrap() = (now(), format!("what is tried after {:?}", acts.last()));
            let act = some_act(&world, acts.last(), &mut dice, &theme);
            match &act {
                Act::Say(..) => all.commands += 1,
                Act::Undo | Act::Redo | Act::GoTo(_) | Act::UndoThis(_) => all.back += 1,
                Act::Kill(_) => all.killed += 1,
                Act::Rest | Act::Reopen => all.opened += 1,
            }
            acts.push(act);
            let held = guarded(&mut world, acts.last(), doing);
            if held.is_err() {
                break held;
            }
        };
        all.refused += world.refused;
        let bytes = world.is.files.values().flatten();
        all.hash = bytes.fold(all.hash ^ 0xcbf2_9ce4_8422_2325, |sum, byte| {
            (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        });
        match held {
            Err((rule, why)) => {
                let count = acts.len();
                let (acts, whole) = shrink(&files, acts, rule, doing);
                let (world, held) = replay(&files, &acts, 1, doing);
                let why = held.err().map_or(why, |(_, why)| why);
                let whole = if whole { "" } else { ", and more could go" };
                let mut text = format!(
                    "seed {seed}, life {life}, from {name}: {} ({} of {count} left{whole})\n  # {why}\n",
                    rule.broken(),
                    acts.len(),
                );
                let cut = |line: &String| line.chars().take(3000).collect::<String>();
                world
                    .said
                    .iter()
                    .for_each(|line| text += &format!("  {}\n", cut(line)));
                eprintln!("{text}");
                all.broken.push(text);
            }
            // The same life comes out the same.
            Ok(()) if life == 0 => {
                let (again, _) = replay(&files, &acts, 10, doing);
                assert!(again.is == world.is && again.list == world.list, "{seed}");
            }
            Ok(()) => {}
        }
    }
    all
}

/// Every seed after the other. One that does not end is not waited for.
fn shake_all(seeds: Range<u64>, commands: usize) -> Vec<Tally> {
    let one = |seed| {
        let doing = Arc::new(Mutex::new((now(), String::new())));
        let inside = Arc::clone(&doing);
        let thread = std::thread::spawn(move || shake(seed, commands, &inside));
        while !thread.is_finished() {
            let (since, act) = doing.lock().unwrap().clone();
            assert!(
                since.elapsed().as_secs() < 30,
                "seed {seed} does not end: {act}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        let all = thread.join().unwrap_or_else(|why| resume_unwind(why));
        eprintln!(
            "seed {seed}: {} commands ({} refused), {} times back or forth, {} rests and openings, \
             {} kills, {} broken, {:016x}",
            all.commands,
            all.refused,
            all.back,
            all.opened,
            all.killed,
            all.broken.len(),
            all.hash
        );
        all
    };
    seeds.map(one).collect()
}

#[test]
fn shaken_a_little() {
    let all = shake_all(0..4, 200);
    assert_eq!(all[0], shake_all(0..1, 200)[0]);
    let broken: Vec<_> = all.iter().flat_map(|one| &one.broken).collect();
    assert!(broken.is_empty(), "{} of them, see above", broken.len());
}

#[test]
#[ignore = "takes minutes: see the top of this file"]
fn shaken_for_long() {
    let set = |name, usual: &str| std::env::var(name).unwrap_or_else(|_| usual.into());
    let seeds = set("KINO_SEEDS", "0..30");
    let (from, to) = seeds.split_once("..").unwrap();
    let seeds = from.parse().unwrap()..to.parse().unwrap();
    let all = shake_all(seeds, set("KINO_COMMANDS", "33400").parse().unwrap());
    let broken: usize = all.iter().map(|one| one.broken.len()).sum();
    assert!(broken == 0, "{broken} of them, see above");
}

#[test]
fn only_what_is_needed_is_left() {
    let tries = Cell::new(0);
    let mut fails = |all: &[u32]| {
        tries.set(tries.get() + 1);
        [17, 18, 290].iter().all(|one| all.contains(one))
    };
    let until = now() + Duration::from_secs(5);
    assert_eq!(least((0..300).collect(), until, &mut fails), [17, 18, 290]);
    assert!(tries.get() < 200, "{}", tries.get());
}
