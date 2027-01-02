//! `kino info`, `kino picture` and `kino pictures`.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use kino_media::read_png;

use crate::{files, fresh, root, run};

const EMPTY: &str = r#"{"format":"project/1","name":""}"#;
const CAMERA_B: &str = "pl_01kdvdna0de00800000000000d";
const FILM: &str = "films/fi_01kdvdna01e008000000000001/film.json";
pub const SHOTS: &str = "films/fi_01kdvdna01e008000000000001/shots.jsonl";
const PLACEMENTS: &str = "scenes/sc_01kdvdna02e008000000000002/placements.jsonl";
/// How the box stands, and the same with a direction that nobody calculates yet.
const STANDS: &str = r#""at":{"p":[-10,0.7,0]}"#;
const TURNS: &str = r#""at":{"p":[-10,0.7,0],"q":{"f":"t"}}"#;
/// What is said about that when it is read.
const READ: &str = "scenes/sc_01kdvdna02e008000000000002/placements.jsonl, line 3: \"q\" is an \
    expression, which is not calculated yet\n";
const MOTION: &str =
    "scenes/sc_01kdvdna02e008000000000002/motion/pl_01kdvdna0ae00800000000000a.json";

/// The program, called with these words: `{}` is the project with two shots, and `~` is a space
/// in a name. With a graphics card a frame is the mean of many pictures when nobody says anything,
/// and what is compared here has one everywhere.
pub fn kino(folder: &Path, words: &str) -> Command {
    let mut kino = Command::new(env!("CARGO_BIN_EXE_kino"));
    let project = root().join("tests/projects/two-shots");
    kino.current_dir(folder);
    for word in words.split_whitespace() {
        match word {
            "{}" => kino.arg(&project),
            _ => kino.arg(word.replace('~', " ")),
        };
        if ["picture", "pictures", "video"].contains(&word) && !words.contains("--look") {
            kino.args(["--look", "draft"]);
        }
    }
    kino
}

/// The number it ends with, what it answers, and what it says beside that.
pub fn said(kino: &mut Command) -> (i32, String, String) {
    let out = kino.output().unwrap();
    let [answer, beside] = [out.stdout, out.stderr].map(|text| String::from_utf8(text).unwrap());
    (out.status.code().unwrap(), answer, beside)
}

/// The answer to a call that has to go well and has nothing to say beside it.
pub fn answer(folder: &Path, words: &str) -> String {
    let (number, answer, beside) = said(&mut kino(folder, words));
    assert_eq!((number, beside.as_str()), (0, ""), "{words}");
    answer
}

/// The file that `kino picture` makes, and the number of the frame it says.
fn draw(folder: &Path, words: &str) -> (Vec<u8>, String) {
    let said = answer(folder, &format!("picture {{}} {words} -o a.PNG"));
    let n = said.strip_prefix("frame ").unwrap();
    let n = n.strip_suffix(") of 96: a.PNG\n").unwrap();
    let (n, name) = n.split_once(" (").unwrap();
    let number: usize = n.parse().unwrap();
    assert_eq!(name, format!("00:00:{:02}:{:02}", number / 24, number % 24));
    (fs::read(folder.join("a.PNG")).unwrap(), n.into())
}

/// Where only Linux looks for its graphics cards, so that there are none.
pub fn without_card(kino: &mut Command) -> &mut Command {
    kino.env("VK_DRIVER_FILES", "/nowhere")
        .env("VK_ICD_FILENAMES", "/nowhere")
}

/// Without a usable card the tests that draw are skipped, unless `KINO_GPU` is set.
pub fn has_card(folder: &Path) -> bool {
    let words = "picture {} --frame 0 --size 1x1 -o a.PNG";
    let (number, _, beside) = said(&mut kino(folder, words));
    let missing = beside.starts_with("there is no graphics card");
    if missing && std::env::var_os("KINO_GPU").is_none() {
        eprintln!("skipped, {beside}");
        return false;
    }
    assert_eq!((number, beside.as_str()), (0, ""));
    true
}

/// A copy of the project with two shots, in which these texts are replaced.
pub fn changed(to: &Path, changes: &[(&str, &str, &str)]) {
    for (name, bytes) in files(&root().join("tests/projects/two-shots")) {
        let path = to.join(&name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    for (name, old, new) in changes {
        let text = fs::read_to_string(to.join(name)).unwrap();
        assert!(text.contains(old), "{name} {old}");
        fs::write(to.join(name), text.replace(old, new)).unwrap();
    }
}

fn size(png: &[u8]) -> [u32; 2] {
    let (width, height, _) = read_png(Cursor::new(png)).unwrap();
    [width, height]
}

/// To see a layer alone is only for whoever works on it.
#[test]
fn a_film_has_all_layers_whichever_is_seen_alone() {
    let folder = fresh("alone");
    if !has_card(&folder) {
        return;
    }
    let below = r#""facing": {"along":{}}
        }"#;
    let above = |lower: &str, on: bool| {
        let points = r#"{"id":"pt_00000000000000000000000001","p":[0,0,0],"t":0},{"id":"pt_00000000000000000000000002","p":[0,3,0],"t":1411200000}"#;
        format!(
            r#""facing": {{"along":{{}}}}{lower}
        }},
        {{"id":"ly_00000000000000000000000001","mode":"add","on":{on},"position":{{"path":{{"points":[{points}]}}}}}}"#
        )
    };
    let all = [
        ("all", above("", true)),
        ("solo", above(r#","solo":true"#, true)),
        ("without", above("", false)),
    ];
    let made = all.map(|(name, layers)| {
        changed(&folder.join(name), &[(MOTION, below, &layers)]);
        let size = "--size 64x36";
        answer(
            &folder,
            &format!("picture {name} --frame 30 {size} -o {name}/a.png"),
        );
        answer(
            &folder,
            &format!("pictures {name} --from 30 --to 31 {size} -o {name}/all"),
        );
        answer(
            &folder,
            &format!("video {name} --from 30 --to 31 {size} -o {name}/a.mp4"),
        );
        [
            "a.png",
            "all/film-000030.png",
            "all/film-000031.png",
            "a.mp4",
        ]
        .map(|file| fs::read(folder.join(name).join(file)).unwrap())
    });
    let [all, solo, without] = &made;
    for (n, one) in all.iter().enumerate() {
        assert!(*one == solo[n], "{n}");
        assert!(*one != without[n], "{n}");
    }
}

#[test]
fn it_says_how_much_there_is() {
    let folder = fresh("info");
    let info = |words: &str| {
        let (number, answer, beside) = said(without_card(&mut kino(&folder, words)));
        assert_eq!((number, &*beside), (0, ""));
        answer
    };
    let text = "name: Two shots
format: project/5
calculated with: path 1, progress 1, facing 5, layers 1, evalOrder 1, expr 1, lens 2, color 1, light 1, shadow 1, sky 1
entities: 5
scenes: 1
placements: 5 (cameras: 2)
shots: 2
film \"Film\": 96 frames, 4.000 s, 24 fps, 1920x1080
";
    assert_eq!(info("info {}"), text);
    let json = r#"{"name":"Two shots","format":"project/5","entities":5,"scenes":1,"placements":5,"cameras":2,"shots":2,"calc":{"path":1,"progress":1,"facing":5,"layers":1,"evalOrder":1,"expr":1,"lens":2,"color":1,"light":1,"shadow":1,"sky":1},"raised":[],"readOnly":null,"films":[{"id":"fi_01kdvdna01e008000000000001","name":"Film","frames":96,"length":2822400000,"fps":[24,1],"size":[1920,1080]}]}"#;
    assert_eq!(info("info --json {}").trim_end(), json);
    // The page is checked against the same file.
    let eight = root().join("tests/projects/eight-placed");
    let is = said(kino(&folder, "info --json").arg(eight)).1;
    let expected = fs::read_to_string(root().join("tests/info/eight-placed.json"));
    assert_eq!(is, expected.unwrap());

    fs::create_dir_all(folder.join("empty")).unwrap();
    fs::write(folder.join("empty/project.json"), EMPTY).unwrap();
    let text = "entities: 0\nscenes: 0\nplacements: 0 (cameras: 0)\nshots: 0\n";
    assert!(info("info empty").ends_with(text));
    assert!(info("info empty --json").ends_with("\"films\":[]}\n"));

    let order = "\"order\": \"a0\"";
    let fps = format!("{order}, \"fps\": [30000,1001]");
    changed(&folder.join("ntsc"), &[(FILM, order, &fps)]);
    let text = "film \"Film\": 120 frames, 4.000 s, 30000/1001 fps, 1920x1080\n";
    assert!(info("info ntsc").ends_with(text));

    // A name can be anything, and none of it reaches a terminal as it is.
    let strange = "\u{1b}[31m\nfilm\t\r\u{7f}\u{9b}\u{61c}\u{200e}\u{202e}\u{2066}\u{2028}한 🎬";
    let mut quoted = String::new();
    kino_engine::Json::from(kino_engine::Is::Text(strange.into())).write_line(&mut quoted);
    let named = format!("\"name\": {}", quoted.trim_end());
    let project = ("project.json", "\"name\": \"Two shots\"", named.as_str());
    let film = (FILM, "\"name\": \"Film\"", named.as_str());
    changed(&folder.join("strange"), &[project, film]);
    let (text, json) = (info("info strange"), info("info strange --json"));
    let shown = r"\u{1b}[31m\nfilm\t\r\u{7f}\u{9b}\u{61c}\u{200e}\u{202e}\u{2066}\u{2028}한 🎬";
    assert!(text.starts_with(&format!("name: {shown}\n")), "{text}");
    assert!(text.contains(&format!("\nfilm \"{shown}\": 96 frames")));
    assert_eq!(text.lines().count(), 8);
    let is = kino_engine::Json::read(&json, 1).unwrap();
    assert_eq!(is.get("name").unwrap().is.text(), Some(strange));
    let hides = |c: char| c.is_control() || "\u{61c}\u{200e}\u{202e}\u{2066}\u{2028}".contains(c);
    for said in [text, json] {
        assert!(!said.lines().any(|line| line.contains(hides)), "{said}");
    }
}

#[test]
fn a_frame_is_named_by_its_number_or_a_moment() {
    let folder = fresh("moments");
    if !has_card(&folder) {
        return;
    }
    let draw = |words: &str| {
        draw(
            &folder,
            &format!("--size 32x18 --samples 1 --ways 0 {words}"),
        )
    };
    for (at, n) in [
        ("1764000000", "60"),
        ("2.499s", "59"),
        ("3.999s", "95"),
        ("00:00:02:12", "60"),
        ("2:12", "60"),
        ("60f", "60"),
        ("3.5s+2f", "86"),
    ] {
        assert_eq!(draw(&format!("--at {at}")).1, n);
    }
}

#[test]
fn one_frame_is_the_same_file_every_time_and_alone_or_in_a_row() {
    let folder = fresh("picture");
    if !has_card(&folder) {
        return;
    }
    let draw = |words: &str| draw(&folder, &format!("--size 320x180 {words}"));
    let first = draw("--frame 60");
    assert_eq!((size(&first.0), &*first.1), ([320, 180], "60"));
    assert!(draw("--frame 60") == first && draw("--at 2.5s") == first);
    let many = draw("--frame 60 --stack 3");
    assert!(many != first && draw("--at 2.5s --stack 3") == many);
    assert!(draw("--frame 60 --stack 1") == first);
    // A name stands for some of these numbers.
    assert!(draw("--frame 60 --look draft --stack 3") == many);
    assert!(draw("--frame 60 --look fast --samples 1") != first);

    let row = "pictures {} --from 36 --to 59 --size 320x180 -o row";
    assert_eq!(answer(&folder, row), "drawn: 24, already there: 0\n");
    let row = files(&folder.join("row"));
    let names = (36..60).map(|n| PathBuf::from(format!("film-{n:06}.png")));
    assert!(row.keys().cloned().eq(names));
    let row: Vec<_> = row.into_values().collect();
    for n in [47, 39, 58] {
        assert!(draw(&format!("--frame {n}")).0 == row[n - 36], "{n}");
    }
    assert!(row[0] != row[22]);
}

/// Cards cut edges differently, so a few points may be another color.
fn is_nearly(is: &Path, expected: &Path, size: (u32, u32)) {
    if std::env::var_os("KINO_ACCEPT").is_some() {
        fs::copy(is, expected).unwrap();
    }
    let read = |path: &Path| read_png(Cursor::new(fs::read(path).unwrap())).unwrap();
    let ((width, height, is), (_, _, expected)) = (read(is), read(expected));
    assert_eq!(((width, height), is.len()), (size, expected.len()));
    let far = |(a, b): &(&[u8], &[u8])| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 1);
    let points = is.chunks(4).zip(expected.chunks(4)).filter(far);
    // Where shadows begin on something round each card has its own points.
    let allowed = if cfg!(target_os = "macos") { 400 } else { 100 };
    let points = points.count();
    assert!(points <= allowed, "{points} points are different");
}

/// The films that the browser makes are checked against the same pictures.
#[test]
fn a_film_is_what_the_browser_exports() {
    let folder = fresh("export");
    if !has_card(&folder) {
        return;
    }
    let length = (SHOTS, "\"length\":1058400000", "\"length\":1764000000");
    // At its own height the horizon is in the middle of a row, where every card rounds differently.
    let lower = (PLACEMENTS, "[0,2.2,14]", "[0,2.18,14]");
    let ball = "entities/en_01kdvdna06e008000000000006.json";
    let old = r#""category": "prop","#;
    let red = r#"{"main":{"base":{"base_color":{"space":"srgb","v":[1,0,0]}}}}"#;
    let new = format!("{old}\"materials\":{red},");
    changed(&folder.join("film"), &[length, lower]);
    let red = [length, lower, (ball, old, &*new)];
    changed(&folder.join("red"), &red);
    let pictures = root().join("tests/images/export");
    for entry in fs::read_dir(pictures).unwrap() {
        let expected = entry.unwrap().path();
        let name = expected.file_stem().unwrap().to_str().unwrap();
        let (film, n) = if name == "red" {
            ("red", "0")
        } else {
            ("film", name)
        };
        let words = format!("picture {film} --frame {n} --size 1280x720 -o a.PNG");
        answer(&folder, &words);
        is_nearly(&folder.join("a.PNG"), &expected, (1280, 720));
    }
}

/// The browser is checked against the same picture.
#[test]
fn a_scene_made_by_hand_is_the_picture_it_was_there() {
    let folder = fresh("by-hand-picture");
    if !has_card(&folder) {
        return;
    }
    let project = root().join("tests/projects/by-hand");
    // The page draws it like that in its test.
    let words = "--frame 0 --size 960x540 --samples 1 --ways 0 -o a.PNG";
    let (number, _, beside) = said(kino(&folder, "picture").arg(project).args(words.split(' ')));
    assert_eq!((number, beside.as_str()), (0, ""));
    let expected = root().join("tests/images/by-hand.png");
    is_nearly(&folder.join("a.PNG"), &expected, (960, 540));
}

#[test]
fn a_film_that_was_only_cut_makes_the_same_files() {
    let folder = fresh("cut");
    let cuts = [7, 24, 70].map(|n| {
        let t = n * 29_400_000;
        format!("shot.split {{\"film\":\"fi_01kdvdna01e008000000000001\",\"t\":{t}}}\n")
    });
    fs::write(folder.join("cuts.txt"), cuts.concat()).unwrap();
    for name in ["whole", "cut"] {
        changed(&folder.join(name), &[]);
    }
    let done = run(&folder.join("cut"), &folder.join("cuts.txt"));
    assert_eq!(done, (0, String::new()));
    assert!(answer(&folder, "info cut").contains("shots: 5\n"));
    if !has_card(&folder) {
        return;
    }
    let [whole, cut] = ["whole", "cut"].map(|name| {
        let words = format!("pictures {name} --from 20 --to 29 --size 160x90 -o {name}-row");
        assert_eq!(answer(&folder, &words), "drawn: 10, already there: 0\n");
        answer(&folder, &format!("video {name} --size 64x36 -o {name}.mp4"));
        let film = fs::read(folder.join(name).with_extension("mp4")).unwrap();
        (files(&folder.join(format!("{name}-row"))), film)
    });
    let others = whole.0.iter().zip(&cut.0).filter(|(a, b)| a != b);
    let others: Vec<_> = others.map(|((name, _), _)| name).collect();
    assert!(others.is_empty(), "other pictures: {others:?}");
    assert!(
        whole == cut,
        "the pictures are the same, and the film is not"
    );
}

#[test]
fn another_camera_and_another_size_can_be_asked_for() {
    let folder = fresh("camera");
    if !has_card(&folder) {
        return;
    }
    let draw = |words: &str| draw(&folder, words).0;
    let small = |words: &str| draw(&format!("--size 320x180 {words}"));
    let by_name = small("--frame 0 --camera Camera~B");
    let by_id = small(&format!("--frame 0 --camera {CAMERA_B}"));
    assert!(by_name == by_id && by_name != small("--frame 0"));
    assert!(small("--frame 60") == small("--frame 60 --camera Camera~B"));

    assert_eq!(size(&draw("--frame 0")), [1920, 1080]);
    for [width, height] in [[960, 540], [1, 1], [333, 77]] {
        let words = format!("--frame 0 --size {width}x{height}");
        assert_eq!(size(&draw(&words)), [width, height]);
    }
}

/// The number it ends with, a word that has to be in what it says, and how it is called.
const WRONG: &str = "\
2 | --at | picture {} -o out/a.png
2 | --frame | picture {} --at 2s --frame 3 -o out/a.png
2 | 0x540 | picture {} --frame 0 --size 0x540 -o out/a.png
2 | 960 | picture {} --frame 0 --size 960 -o out/a.png
2 | 2x | picture {} --at 2x -o out/a.png
2 | -o | picture {} --frame 0
2 | --wide | picture {} --frame 0 --wide 1x1 -o out/a.png
2 | a.gif | picture {} --frame 0 -o out/a.gif
2 | transparent | picture {} --frame 0 --transparent -o out/a.jpg
2 | 8 bits | picture {} --frame 0 --bits 16 -o out/a.jpg
2 | --quality | picture {} --frame 0 --quality 80 -o out/a.png
2 | 100 | picture {} --frame 0 --quality 101 -o out/a.jpg
2 | 8 or 16 | picture {} --frame 0 --bits 10 -o out/a.png
2 | paper | picture {} --frame 0 --what plan --transparent -o out/a.png
2 | -1 | picture {} --frame -1 -o out/a.png
2 | --from | pictures {} --from 5 --to 3 -o out
2 | twice | picture {} --frame 0 --frame 1 -o out/a.png
2 | behind -o | picture {} --frame 0 -o
1 | film.json | picture damaged --frame 0 -o out/a.png
1 | project.json | picture nothing --frame 0 -o out/a.png
1 | Kamera | picture {} --frame 0 --camera Kamera -o out/a.png
1 | Box | picture {} --frame 0 --camera Box -o out/a.png
1 | 96 | picture {} --frame 96 -o out/a.png
1 | pl_01kdvdna0ce00800000000000c, pl_01kdvdna0de00800000000000d | picture same --frame 0 --camera Camera~A -o out/a.png
1 | 4s | picture {} --at 4s -o out/a.png
1 | 4:00 | picture {} --at 4:00 -o out/a.png
2 | seconds go to 59 | picture {} --at 1:61:00 -o out/a.png
1 | 96 | pictures {} --to 96 -o out
1 | film | picture no-film --frame 0 -o out/a.png
2 | nowhere | picture nowhere --frame 0 -o out/a.png
2 | file | picture {} --frame 0 -o file/a.png
2 | 99999x9 | picture {} --frame 0 --what plan --size 99999x9 -o out/a.png
2 | graphics card | picture {} --frame 0 -o out/a.png
2 | 1280x720 | video {} --size 1281x720 -o out/a.mp4
2 | 1280x719 | video {} --size 1280x719 -o out/a.mp4
2 | 16x16 | video {} --size 14x14 -o out/a.mp4
2 | a.mov | video {} -o out/a.mov
2 | -o | video {}
2 | nowhere | video {} -o nowhere/a.mp4
2 | --from | video {} --from 5 --to 3 -o out/a.mp4
1 | 1920x1081 | video odd -o out/a.mp4
1 | 96 | video {} --to 96 -o out/a.mp4
1 | 001-0010, 001-0020 | video {} --shots 001-0020,3 -o out/a.mp4
1 | nothing | pictures {} --shots 001-0010 --from 60 -o out
2 | small, normal, large | video {} --quality best -o out/a.mp4
2 | --sound flac | video {} --sound mp3 -o out/a.mp4
1 | film | video no-film -o out/a.mp4
2 | graphics card | video {} -o out/a.mp4
";

#[test]
fn it_says_what_is_wrong_why_and_what_to_do() {
    let folder = fresh("wrong-pictures");
    let place = |name: &str| folder.join(name);
    for name in ["out", "nothing", "no-film"] {
        fs::create_dir_all(place(name)).unwrap();
    }
    fs::write(place("file"), "").unwrap();
    fs::write(place("no-film/project.json"), EMPTY).unwrap();
    changed(&place("damaged"), &[(FILM, "}", "")]);
    let entity = "entities/en_01kdvdna08e008000000000008.json";
    changed(&place("same"), &[(entity, "Camera B", "Camera A")]);

    let size = "\"order\": \"a0\", \"size\": [1920,1081]";
    changed(&place("odd"), &[(FILM, "\"order\": \"a0\"", size)]);

    let has_card = has_card(&folder);
    for line in WRONG.lines() {
        let [expected, word, words] = line.split(" | ").collect::<Vec<_>>()[..] else {
            panic!("{line}");
        };
        let mut kino = kino(&folder, words);
        match word {
            "graphics card" if cfg!(target_os = "linux") => _ = without_card(&mut kino),
            "graphics card" => continue,
            "99999x9" if !has_card => continue,
            _ => {}
        }
        let (number, answer, beside) = said(&mut kino);
        assert_eq!((number.to_string(), &*answer), (expected.into(), ""));
        let lines: Vec<_> = beside.lines().collect();
        // What cannot be read is said before that.
        let unread = usize::from(words.contains(" damaged "));
        assert_eq!(lines.len(), 3 + unread, "{words}\n{beside}");
        let lines = &lines[unread..];
        assert!(lines[1].starts_with("  why: ") && lines[2].starts_with("  fix: "));
        assert!(beside.contains(word), "{words}\n{beside}");
    }
    assert!(files(&place("out")).is_empty());
}

#[test]
fn a_picture_that_is_there_is_not_drawn_again() {
    let folder = fresh("again");
    if !has_card(&folder) {
        return;
    }
    let row = folder.join("row");
    let words = "pictures {} --from 0 --to 4 --size 64x36 -o row";
    assert_eq!(answer(&folder, words), "drawn: 5, already there: 0\n");
    let first = files(&row);
    fs::remove_file(row.join("film-000002.png")).unwrap();
    fs::write(row.join("film-000001.png"), "mine").unwrap();
    let line = "drawn: 1, already there: 4 (--again draws them again)\n";
    assert_eq!(answer(&folder, words), line);
    assert_eq!(files(&row)[Path::new("film-000001.png")], b"mine");
    // With nothing to draw it needs no card.
    let words = format!("{words} --report");
    let (number, line, _) = said(without_card(&mut kino(&folder, &words)));
    let report = "{\"card\":null,\"drawn\":0,\"kept\":5,\"seconds\":0.000,\"last\":null}\n";
    assert!(number == 0 && line.starts_with("drawn: 0, ") && line.ends_with(report));

    let line = answer(&folder, &format!("{words} --again"));
    assert!(files(&row) == first);
    let report = line.strip_prefix("drawn: 5, already there: 0\n{\"card\":\"");
    let (card, rest) = report.unwrap().split_once("\",\"drawn\":5,").unwrap();
    let seconds = rest.strip_prefix("\"kept\":0,\"seconds\":").unwrap();
    let (seconds, last) = seconds.split_once(",\"last\":{\"uploaded\":").unwrap();
    let seconds: f64 = seconds.parse().unwrap();
    assert!(last.contains("\"still\":"), "{line}");
    assert!(!card.is_empty() && seconds > 0.0, "{line}");
}

#[test]
fn what_is_not_in_a_picture_is_said_once() {
    let folder = fresh("notes");
    if !has_card(&folder) {
        return;
    }
    let camera = format!("\"camera\":\"{CAMERA_B}\",");
    let changes = [(PLACEMENTS, STANDS, TURNS), (SHOTS, &*camera, "")];
    changed(&folder.join("project"), &changes);
    let words = "pictures project --from 58 --to 61 --size 64x36 -o row";
    let expected = "not as it should be: Box: its direction changes with time or is calculated, \
        which is not done yet\nnot as it should be: shot 001-0020: this shot has no camera\n";
    let expected = [READ, expected].concat();
    let (number, answer, beside) = said(&mut kino(&folder, words));
    assert_eq!((number, beside), (0, expected));
    assert_eq!(answer, "drawn: 4, already there: 0\n");
}

/// It is said without the words that it would not be there.
#[test]
fn what_looks_at_something_that_is_gone_is_still_in_the_picture() {
    let folder = fresh("gone");
    if !has_card(&folder) {
        return;
    }
    let to =
        r#""facing":{"at":{"target":{"placement":"pl_00000000000000000000000001","p":[0,0,0]}}}"#;
    let mut drawn = Vec::new();
    for (name, change, read, why) in [
        (
            "looks",
            (MOTION, r#""facing": {"along":{}}"#, to),
            "",
            "what it looks at is gone\n",
        ),
        (
            "away",
            (PLACEMENTS, STANDS, TURNS),
            READ,
            "its direction changes with time or is calculated",
        ),
    ] {
        changed(&folder.join(name), &[change]);
        let words = format!("picture {name} --frame 36 --size 96x54 -o {name}.png");
        let (number, _, beside) = said(&mut kino(&folder, &words));
        let beside = beside.strip_prefix(read).unwrap();
        let expected = format!("not as it should be: Box: {why}");
        assert!(number == 0 && beside.starts_with(&expected), "{beside}");
        assert_eq!(beside.lines().count(), 1, "{beside}");
        drawn.push(fs::read(folder.join(name).with_extension("png")).unwrap());
    }
    assert!(drawn[0] != drawn[1]);
}

#[test]
fn a_shot_that_is_off_is_in_no_list_and_no_picture() {
    let folder = fresh("off");
    let off = |number| format!(r#""number":"{number}","off":true"#);
    let first = (SHOTS, r#""number":"001-0010""#, &*off("001-0010"));
    changed(&folder.join("project"), &[first]);
    let table = answer(&folder, "frames project");
    assert_eq!(
        (table.lines().count(), table.contains("001-0010")),
        (37, false)
    );
    changed(
        &folder.join("project"),
        &[first, (SHOTS, r#""number":"001-0020""#, &*off("001-0020"))],
    );
    let (number, _, why) = said(&mut kino(&folder, "picture project --frame 0 -o a.png"));
    assert!(
        number == 1 && why.contains("turn a shot on"),
        "{number} {why}"
    );
}

#[test]
fn there_is_never_half_a_picture() {
    let folder = fresh("stopped");
    if !has_card(&folder) {
        return;
    }
    let row = folder.join("row");
    fs::create_dir_all(&row).unwrap();
    let is_new = |path: &PathBuf| path.extension().is_some_and(|end| end == "new");
    let (mut stopped, mut halves, mut dice) = (0, 0, 1_u64);
    for round in 0..12 {
        for path in files(&row).into_keys().filter(is_new) {
            fs::remove_file(row.join(path)).unwrap();
        }
        let mut kino = kino(&folder, "pictures {} --again --size 640x360 -o row");
        let mut kino = kino.stdout(Stdio::null()).spawn().unwrap();
        let mut begun = false;
        while !begun && kino.try_wait().unwrap().is_none() {
            let mut names = fs::read_dir(&row).unwrap().flatten();
            begun = names.any(|entry| is_new(&entry.path()));
        }
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        // Every second time it is still at the one that has begun.
        if round % 2 == 0 {
            std::thread::sleep(Duration::from_millis((dice >> 33) % 201));
        }
        kino.kill().unwrap();
        stopped += usize::from(!kino.wait().unwrap().success());
        let all = files(&row);
        halves += usize::from(all.keys().any(is_new));
        for (path, bytes) in all.iter().filter(|(path, _)| !is_new(path)) {
            let picture = read_png(Cursor::new(bytes));
            assert!(picture.is_ok(), "{path:?}");
        }
    }
    let counts = (stopped, halves);
    assert!(stopped > 9 && halves > 0, "{counts:?}");
}

/// The browser is checked against the same pictures.
#[test]
fn every_transform_makes_the_colors_it_makes_there() {
    let folder = fresh("colors");
    let commands = root().join("tests/commands/colors.txt");
    let expected = files(&root().join("tests/projects/colors"));
    for name in ["aces2", "agx", "plain"] {
        let project = folder.join(name);
        assert_eq!(run(&project, &commands), (0, String::new()));
        assert!(files(&project) == expected);
        let text = format!(
            "film.setGrade {{\"film\":\"fi_01kdvdna0fe00800000000000f\",\"transform\":\"{name}\"}}\n"
        );
        fs::write(folder.join("set.txt"), text).unwrap();
        assert_eq!(run(&project, &folder.join("set.txt")), (0, String::new()));
        if has_card(&folder) {
            answer(
                &folder,
                &format!("picture {name} --frame 0 --size 960x540 --ways 1 -o a.PNG"),
            );
            let expected = root().join(format!("tests/images/colors/{name}.png"));
            is_nearly(&folder.join("a.PNG"), &expected, (960, 540));
        }
    }
}

/// An editor shows them over the picture, and nothing of that is ever in a file.
#[test]
fn points_are_in_no_picture() {
    let folder = fresh("points");
    if !has_card(&folder) {
        return;
    }
    let all = fs::read_to_string(root().join("tests/commands/shapes.txt")).unwrap();
    let is_point = |line: &&str| line.contains("$goal");
    let without: Vec<_> = all.lines().filter(|line| !is_point(line)).collect();
    let mut with = without.join("\n");
    for (n, form) in ["cross", "arrow", "ball"]
        .iter()
        .cycle()
        .take(20)
        .enumerate()
    {
        with += &format!(
            "\npoint{n} = entity.create {{\"name\":\"{n}\",\"kind\":\"point\",\"body\":{{\"form\":\"{form}\"}}}}\n\
             placement.drop {{\"scene\":\"$set\",\"entity\":\"$point{n}\",\"p\":[{},0.5,2]}}",
            f64::from(n as u32) / 4.0 - 2.5
        );
    }
    let draw = |name: &str, commands: &str| {
        let file = folder.join(format!("{name}.txt"));
        fs::write(&file, commands).unwrap();
        assert_eq!(run(&folder.join(name), &file), (0, String::new()));
        let words = format!("picture {name} --frame 0 --size 320x180 -o {name}.png");
        answer(&folder, &words);
        fs::read(folder.join(format!("{name}.png"))).unwrap()
    };
    assert!(draw("without", &without.join("\n")) == draw("with", &with));
}

#[test]
fn pictures_are_kept_with_the_project_and_seen_on_its_things() {
    let folder = fresh("add");
    if !has_card(&folder) {
        return;
    }
    let project = folder.join("it");
    let commands = root().join("tests/commands/pictures.txt");
    assert_eq!(run(&project, &commands), (0, String::new()));
    let draw = |to: &str| {
        let words = format!("picture it --frame 0 --size 96x54 -o {to}");
        let (number, _, beside) = said(&mut kino(&folder, &words));
        assert_eq!(number, 0);
        (fs::read(folder.join(to)).unwrap(), beside)
    };
    let (without, beside) = draw("without.png");
    let missing = "not as it should be: bricks-color.png: its file is missing\n";
    assert_eq!(
        (beside.lines().count(), beside.contains(missing)),
        (6, true)
    );

    // One that is no picture does not keep the others away.
    fs::write(folder.join("no.png"), "no picture").unwrap();
    let mut add = kino(&folder, "add it no.png");
    let patterns = files(&root().join("tests/pictures"));
    let patterns = patterns
        .iter()
        .filter(|(path, _)| path.components().count() == 1);
    for (path, _) in patterns.clone() {
        add.arg(root().join("tests/pictures").join(path));
    }
    let (number, answers, beside) = said(&mut add);
    assert_eq!((number, answers.lines().count()), (1, 6), "{beside}");
    assert!(beside.contains("no.png: "), "{beside}");
    let kept = files(&project.join("assets"));
    assert_eq!(kept.len(), 6);
    assert!(
        patterns
            .clone()
            .all(|(_, bytes)| kept.values().any(|is| is == bytes))
    );
    // Nothing is wrong with them until one is not any more what its name says.
    assert_eq!(answer(&folder, "check it"), "problems: 0\n");
    let (path, bytes) = kept.first_key_value().unwrap();
    let one = project.join("assets").join(path);
    fs::write(&one, &bytes[1..]).unwrap();
    let (number, says, _) = said(&mut kino(&folder, "check it"));
    assert_eq!((number, says.contains(": V-09 ")), (1, true), "{says}");
    fs::write(&one, bytes).unwrap();

    // Whatever was made of them can be thrown away.
    let first = draw("first.png");
    assert_eq!((first.1.as_str(), first.0 != without), ("", true));
    assert_eq!(files(&project.join(".cache")).len(), 6);
    assert!(draw("again.png") == first);
    fs::remove_dir_all(project.join(".cache")).unwrap();
    assert!(draw("new.png") == first);
}
