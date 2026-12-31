//! What people type for a time or an amount, and what the first frame of a film is called.

use kino_document::{Field, FilmId, Is, Json, Project};

use crate::answer::line;
use crate::problems::{Lines, problems};
use crate::tests::here::{BOX, Dice, World};

/// The two shots, 24 frames a second.
fn world() -> (World, FilmId) {
    let world = World::new();
    let film = *world.project.films.keys().next().unwrap();
    (world, film)
}

impl World {
    /// `null` when it was done, and otherwise the kind of the refusal and why.
    fn format(&mut self, args: &str) -> Json {
        let film = self.project.films.keys().next().unwrap();
        let args = format!(r#"{{"film":"{film}",{args}}}"#);
        let said = self.run("film.setFormat", &args);
        said.get("refused").cloned().unwrap_or(Is::Nothing.into())
    }

    fn start(&self) -> (&str, [u32; 2]) {
        let film = self.project.films.values().next().unwrap();
        (&film.start_timecode, film.fps)
    }

    fn typed(&mut self, film: FilmId, what: &str, text: &str, more: &str) -> String {
        self.read("time.read", film, what, text, more)
    }

    fn read(&mut self, how: &str, film: FilmId, what: &str, text: &str, more: &str) -> String {
        let text = line(&text.to_string().write());
        let text = text.trim_end();
        let args = format!(r#"{{"text":{text},"as":"{what}","film":"{film}"{more}}}"#);
        line(&self.ask(how, &args)).trim_end().into()
    }
}

#[test]
fn a_time_is_read_from_the_first_timecode_on() {
    let (mut world, film) = world();
    let is = |frame: i64, name: &str| {
        let t = frame * 29_400_000;
        format!(r#"{{"t":{t},"frame":{frame},"text":"{name}"}}"#)
    };
    assert_eq!(world.typed(film, "film", "705", ""), is(173, "00:00:07:05"));
    let now = r#","now":2940000000"#;
    assert_eq!(
        world.typed(film, "film", "+12", now),
        is(112, "00:00:04:16")
    );
    world.format(r#""startTimecode":"01:00:00:00""#);
    assert_eq!(world.typed(film, "film", "705", ""), is(173, "01:00:07:05"));
    world.format(r#""fps":[30000,1001],"startTimecode":"01:00:00;00""#);
    for (what, text, said) in [
        (
            "film",
            "10000",
            r#"{"t":42378336000,"frame":1800,"text":"01:01:00;02","fixed":true}"#,
        ),
        ("start", "1000", r#"{"text":"00:00:10;00"}"#),
        (
            "start",
            "00:01:00;00",
            r#"{"text":"00:01:00;02","fixed":true}"#,
        ),
        (
            "film",
            "99999999999999999999999",
            r#"{"refused":{"code":"outOfRange""#,
        ),
        (
            "film",
            "abc",
            r#"{"refused":{"code":"badValue","say":"\"abc\" is no time","fix":"#,
        ),
        ("start", "+12", r#"{"refused":{"code":"badValue""#),
        ("speed", "705", r#"{"refused":{"code":"badValue""#),
    ] {
        let is = world.typed(film, what, text, "");
        assert!(is.starts_with(said), "{text}: {is}");
    }
    // A scene begins at 0 and is not on a frame by itself. Its frames are called as in the film.
    for (what, text, now, said) in [
        (
            "scene",
            "7.2s",
            0,
            r#"{"t":5080320000,"frame":216,"text":"00:00:07;06"}"#,
        ),
        (
            "scene",
            "+1s",
            705_600_000,
            r#"{"t":1411200000,"frame":60,"text":"00:00:02;00"}"#,
        ),
        (
            "length",
            "0.5s",
            5,
            r#"{"t":352800000,"frame":15,"text":"00:00:00;15"}"#,
        ),
        (
            "shift",
            "-0.25s",
            5,
            r#"{"t":-176400000,"frame":-7,"text":"-00:00:00;07"}"#,
        ),
        (
            "shift",
            "+1s",
            -352_800_000,
            r#"{"t":352800000,"frame":15,"text":"00:00:00;15"}"#,
        ),
    ] {
        let is = world.typed(film, what, text, &format!(r#","now":{now}"#));
        assert_eq!(is, said, "{what} {text}");
    }
    let without = world.ask("time.read", r#"{"text":"1:12","as":"length"}"#);
    let said = r#"{"t":1058400000,"frame":36,"text":"00:00:01:12"}"#;
    assert_eq!(line(&without).trim_end(), said);
    let gone = world.typed(FilmId::default(), "film", "705", "");
    assert!(gone.contains("unknownId"), "{gone}");
}

#[test]
fn a_start_goes_along_with_the_rate_and_comes_back() {
    let (mut world, _) = world();
    let nothing = Json::from(Is::Nothing);
    let drop = r#""fps":[30000,1001],"startTimecode":"01:00:00;28""#;
    assert_eq!(world.format(drop), nothing);
    assert_eq!(world.format(r#""fps":[24,1]"#), nothing);
    assert_eq!(world.start(), ("01:00:00:22", [24, 1]));
    world.run("history.undo", "{}");
    assert_eq!(world.start(), ("01:00:00;28", [30_000, 1001]));
    // Whoever says both is not corrected.
    let both = r#""fps":[24,1],"startTimecode":"01:00:00;28""#;
    assert_ne!(world.format(both), nothing);
    assert_eq!(world.start(), ("01:00:00;28", [30_000, 1001]));
}

#[test]
fn a_wrong_start_that_is_there_already_is_in_nobodys_way() {
    const WRONG: &str = "25:61:61:99";
    let (mut world, film) = world();
    let its = world.project.films.get_mut(&film).unwrap();
    its.start_timecode = WRONG.into();
    let files = world.project.to_files();
    world.project = Project::open(&files).unwrap().0;
    assert!(world.project.to_files() == files);
    let said = line(&problems(
        &world.project,
        &Lines::of(&world.project, &files),
        &[],
    ));
    assert_eq!(said.matches("minutes go to 59").count(), 1, "{said}");
    assert!(said.contains(r#""stops":false"#), "{said}");

    let typed = world.typed(film, "film", "705", "");
    assert!(typed.ends_with(r#""text":"00:00:07:05"}"#), "{typed}");
    let same = format!(r#""startTimecode":"{WRONG}""#);
    assert_ne!(world.format(&same), Is::Nothing.into());
    let steps = world.history.done().len();
    world.run("project.rename", r#"{"name":"Other"}"#);
    for fps in ["[25,1]", "[30000,1001]"] {
        assert_eq!(world.format(&format!(r#""fps":{fps}"#)), Is::Nothing.into());
    }
    assert_eq!(world.start(), (WRONG, [30_000, 1001]));
    assert_eq!(world.history.done().len(), steps + 3);
    for _ in 0..3 {
        world.run("history.undo", "{}");
    }
    assert!(world.project.to_files() == files);
}

#[test]
fn no_text_does_more_than_it_says() {
    const LETTERS: &str = "0123456789012345678901234567890123456789+-*/:;:;. sf초\"\\{}\u{0}é";
    let letters: Vec<char> = LETTERS.chars().collect();
    let (mut world, film) = world();
    let mut dice = Dice(45);
    let (mut read, mut changed) = (0, 0);
    for n in 0..10_000 {
        let mut letter = || letters[dice.below(letters.len())];
        let mut text: String = (0..n % 13).map(|_| letter()).collect();
        if n % 3 == 0 {
            let two = |below| format!("{:02}", dice.below(below));
            let all = [100, 62, 62, 62].map(two);
            text = all.join(":");
            if n % 2 == 0 {
                text.replace_range(8..9, ";");
            }
        }
        let steps = world.history.done().len();
        let before = world.project.to_files();
        for what in ["film", "start"] {
            let said = world.typed(film, what, &text, r#","now":2940000000"#);
            read += usize::from(!said.contains("refused"));
        }
        assert!(world.project.to_files() == before, "{text}");
        let fps = [
            "",
            r#""fps":[30000,1001],"#,
            r#""fps":[60000,1001],"#,
            r#""fps":[24,1],"#,
        ];
        let any = format!(r#""fps":[{},{}],"#, dice.below(200), dice.below(3));
        let fps = fps.get(dice.below(5)).copied().unwrap_or(&any);
        let start = line(&text.write());
        let said = world.format(&format!(r#"{fps}"startTimecode":{}"#, start.trim_end()));
        if said.is == Is::Nothing {
            changed += 1;
        } else {
            assert!(world.project.to_files() == before, "{text}");
            assert_eq!(world.history.done().len(), steps, "{text}");
        }
    }
    assert!(read > 1000 && changed > 500, "{read} {changed}");
}

#[test]
fn amounts_are_read_as_in_the_table() {
    const TABLE: &str = include_str!("../../../../tests/values/amounts.txt");
    let (mut world, film) = world();
    let (mut read, mut refused) = (0, 0);
    for row in TABLE.lines().filter(|row| !row.starts_with('#')) {
        let [of, now, text, is] = row.split(" | ").collect::<Vec<_>>()[..] else {
            panic!("{row}")
        };
        let now = format!(r#","now":{now}"#);
        let said = world.read("amount.read", film, of, text, &now);
        if is == "no" {
            let no = said.strip_prefix(r#"{"refused":{"code":""#).expect(row);
            assert!(no.starts_with("badValue") || no.starts_with("outOfRange"));
            for what in ["say", "fix"] {
                let nothing = no.contains(&format!(r#""{what}":"""#));
                assert!(no.contains(&format!(r#""{what}":""#)) && !nothing, "{said}");
            }
            refused += 1;
            continue;
        }
        let value = said.strip_prefix(r#"{"value":"#).expect(row);
        let value: f64 = value.trim_end_matches('}').parse().unwrap();
        let is: f64 = is.parse().unwrap();
        assert!((value - is).abs() < 1e-9, "{row}: {value}");
        read += 1;
    }
    assert!(read >= 120 && refused >= 40, "{read} {refused}");
    let args = r#"{"text":"12f","as":"duration"}"#;
    let alone = line(&world.ask("amount.read", args));
    assert!(alone.contains("depends on the film"), "{alone}");
}

#[test]
fn a_drag_with_sixty_updates_is_one_step() {
    let (mut world, _) = world();
    let (id, before) = (world.id(BOX), world.project.to_files());
    let steps = world.history.done().len();
    for (end, more) in [("drag.cancel", 0), ("drag.commit", 1)] {
        world.run("drag.begin", r#"{"name":"placement.move"}"#);
        for n in 1..=60 {
            let args = format!(r#"{{"args":{{"placement":"{id}","p":[{n},0,2]}}}}"#);
            assert!(world.run("drag.update", &args).get("refused").is_none());
        }
        world.run(end, "{}");
        assert_eq!(world.history.done().len(), steps + more);
        assert_eq!(world.project.to_files() == before, more == 0);
    }
    world.run("history.undo", "{}");
    assert!(world.project.to_files() == before);
}
