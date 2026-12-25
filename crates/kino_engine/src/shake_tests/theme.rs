//! What is done in one life of a project that is shaken.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use kino_commands::{About, Envelope, History, about, names};
use kino_document::Project;

use crate::here_tests::random::{Dice, envelope, some_args, some_command};

/// What a life keeps coming back to, because much only goes wrong between steps that are about the
/// same. A fifth of the lives does anything to everything.
pub struct Theme {
    pub commands: Vec<&'static About>,
    /// How many records of a kind there are for it.
    few: usize,
    salt: u64,
    /// How often one step is taken back alone, of 200 times.
    pub alone: usize,
    /// How often several things are done together, of 4 times.
    together: usize,
}

impl Theme {
    pub fn some(dice: &mut Dice) -> Self {
        // What a name begins with says what it is about.
        let word = |name: &'static str| name.split('.').next().unwrap();
        let words = kino_math::set(names().map(word).filter(|word| *word != "batch"));
        let words: Vec<&str> = words.into_iter().collect();
        let count = dice.below(5);
        let mut some = Vec::new();
        while some.len() < count {
            some.extend(dice.pick(&words).filter(|word| !some.contains(word)));
        }
        let is_one =
            |one: &&About| some.contains(&word(one.name)) && names().any(|name| name == one.name);
        let mut commands: Vec<_> = about().filter(is_one).collect();
        let most = 2 + dice.below(6);
        while commands.len() > most {
            commands.swap_remove(dice.below(commands.len()));
        }
        Self {
            commands,
            few: 1 + dice.below(3),
            salt: dice.next(),
            alone: 5 + dice.below(40),
            together: dice.below(5),
        }
    }

    pub fn command(&self, project: &Project, dice: &mut Dice) -> Option<(&'static str, String)> {
        if self.commands.is_empty() {
            return some_command(project, dice);
        }
        if dice.below(4) == 0 {
            return self.one(project, dice);
        }
        // Mostly what can be done, or hardly any two would be about the same. What is done
        // together is not done at all when one of them cannot be.
        let (mut project, mut history) = (project.clone(), History::default());
        let mut all = Vec::new();
        let is_one = dice.below(4) >= self.together;
        let count = if is_one { 1 } else { 2 + dice.below(3) };
        for _ in 0..count * 4 {
            let Some((name, args)) = self.one(&project, dice) else {
                continue;
            };
            let said = Envelope::read(&envelope(&project, name, &args));
            let run = || said.is_ok_and(|said| history.run(&mut project, said).is_ok());
            // What panics is done once more where it is looked at.
            if catch_unwind(AssertUnwindSafe(run)).unwrap_or(true) {
                all.push((name, args));
            }
            if all.len() == count {
                break;
            }
        }
        if is_one {
            return all.pop();
        }
        let all = all.iter();
        let all = all.map(|(name, args)| format!(r#"{{"name":"{name}","args":{args}}}"#));
        let all = all.collect::<Vec<_>>().join(",");
        Some(("batch", format!(r#"{{"name":"All","commands":[{all}]}}"#)))
    }

    fn one(&self, project: &Project, dice: &mut Dice) -> Option<(&'static str, String)> {
        let (project, one) = (&self.fewer(project), dice.pick(&self.commands)?);
        if one.name == "value.set" {
            let mut some = (0..200).filter_map(|_| some_command(project, dice));
            return some.find(|(name, _)| *name == one.name);
        }
        Some((one.name, some_args(one, project, dice, 0)?))
    }

    /// The project as if there were no other records. Nothing is done to it.
    fn fewer(&self, project: &Project) -> Project {
        let mut all = project.clone();
        self.keep(&mut all.entities);
        self.keep(&mut all.locations);
        self.keep(&mut all.scenes);
        self.keep(&mut all.placements);
        self.keep(&mut all.films);
        self.keep(&mut all.shots);
        self.keep(&mut all.rows);
        self.keep(&mut all.within);
        all.motions
            .retain(|(_, id), _| all.placements.contains_key(id));
        all.within_motions
            .retain(|(_, id), _| all.within.contains_key(id));
        all
    }

    fn keep<K: Copy + Ord + ToString, V>(&self, all: &mut BTreeMap<K, V>) {
        let sum = |sum: u64, letter| (sum ^ u64::from(letter)).wrapping_mul(0x0100_0000_01b3);
        let place = |id: &K| (id.to_string().bytes().fold(self.salt, sum), *id);
        let mut order: Vec<_> = all.keys().map(place).collect();
        kino_math::sort_by(&mut order, Ord::cmp);
        for (_, id) in order.iter().skip(self.few) {
            all.remove(id);
        }
    }
}
