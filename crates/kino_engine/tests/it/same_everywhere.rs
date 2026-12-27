use kino_engine::{Files, run_file, same_everywhere};

use crate::maps::{all_in, small_pictures};
use crate::projects::two_shots;

const COMMANDS: &str = include_str!("../../../../tests/commands/two-shots.txt");
const KEYS: &str = include_str!("../../../../tests/commands/keys.txt");
const RIG: &str = include_str!("../../../../tests/commands/rig.txt");
const FOLLOW: &str = include_str!("../../../../tests/commands/follow.txt");
const AXES: &str = include_str!("../../../../tests/commands/axes.txt");
const SOUNDS: &str = include_str!("../../../../tests/commands/sounds.txt");

#[test]
fn this_system_calculates_like_every_other() {
    let expected = include_str!("../../../../tests/same-everywhere.txt").trim();
    let commands = [COMMANDS, KEYS, RIG, FOLLOW, AXES, SOUNDS].concat();
    let sounds = all_in("sounds");
    let number = same_everywhere(&two_shots(), &commands, &small_pictures(), &sounds);
    assert_eq!(number.unwrap(), expected);
}

#[test]
fn a_text_of_commands_makes_the_whole_project() {
    assert!(run_file(&Files::new(), COMMANDS).unwrap().files == two_shots());
}
