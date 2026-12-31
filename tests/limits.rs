// How `limits.txt` is read, for the tests of every crate that looks at values that nothing can
// have. A line has one of three forms:
//
//   which limit | the command that keeps to it, and a value beyond it | the same with `value.set`
//   - | a command that writes no value that has a limit | why
//   @ a file of kino_commands | how often it says `outOfRange` by itself | why

pub const TABLE: &str = include_str!("limits.txt");

const NAMES: [(&str, &str); 23] = [
    ("$new_", "_00000000000000000000000077"),
    ("$sun", "en_01kdvdna12e008000000000012"),
    ("$box", "en_01kdvdna05e008000000000005"),
    ("$floor", "en_01kdvdna04e008000000000004"),
    ("$ball", "en_01kdvdna06e008000000000006"),
    ("$lens", "en_01kdvdna07e008000000000007"),
    ("$spot", "en_01kdvdna29e008000000000029"),
    ("$goal", "en_01kdvdna28e008000000000028"),
    ("$scene", "sc_01kdvdna02e008000000000002"),
    ("$place", "lo_01kdvdna03e008000000000003"),
    ("$film", "fi_01kdvdna01e008000000000001"),
    ("$moving", "pl_01kdvdna0ae00800000000000a"),
    ("$shining", "pl_01kdvdna13e008000000000013"),
    ("$looking", "pl_01kdvdna0ce00800000000000c"),
    ("$first", "pt_01kdvdna0he00800000000000h"),
    ("$middle", "pt_01kdvdna0ge00800000000000g"),
    ("$last", "pt_01kdvdna0me00800000000000m"),
    ("$data", "da_00000000000000000000000d01"),
    ("$sound", "au_00000000000000000000000001"),
    ("$marker", "mk_00000000000000000000000001"),
    ("$track", "tr_00000000000000000000000002"),
    ("$layer", r#""takes",0,"layers",0"#),
    (
        "$asset",
        "c52e6cf3be167d9581359ed1c852b487ccc55d5dbb3c0bf9d343c420d060e42d",
    ),
];

/// With the ids of the project `every-field`.
pub fn named(text: &str) -> String {
    let mut text = text.to_string();
    for kind in ["en", "pl", "sc", "da", "pt", "au", "mk"] {
        text = text.replace(&format!("$new_{kind}"), &format!("{kind}{}", NAMES[0].1));
    }
    let names = NAMES[1..].iter();
    names.fold(text, |text, (name, is)| text.replace(name, is))
}

/// Which limit, the command, its arguments, and those of `value.set`.
pub fn limits(table: &str) -> Vec<(&str, &str, String, String)> {
    let rows = table.lines().filter(|line| !line.starts_with(['-', '@']));
    let rows = rows.map(|line| {
        let [name, own, set] = line.split(" | ").collect::<Vec<_>>()[..] else {
            panic!("{line}")
        };
        let (command, args) = own.split_once(' ').unwrap();
        (name, command, named(args), named(set))
    });
    rows.collect()
}
