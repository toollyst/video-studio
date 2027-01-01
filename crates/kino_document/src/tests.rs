use kino_math::{Time, color::Space};

use crate::field::{Field, Named, Plain, Record};
use crate::json::read;
use crate::*;

/// Makes anything a project can hold. The same start gives the same project.
pub struct Random {
    state: u64,
    /// Whether it also makes what this version does not know.
    unknown: bool,
}

impl Random {
    pub fn new(state: u64) -> Self {
        let unknown = false;
        Self { state, unknown }
    }
    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.state ^ self.state >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ z >> 31
    }
    pub fn below(&mut self, end: usize) -> usize {
        (self.next() % end as u64) as usize
    }
    pub fn any<T: Field + Default>(&mut self) -> T {
        let mut value = T::default();
        value.scramble(self);
        value
    }
    pub fn record(&mut self, record: &mut dyn Record) {
        let (fields, unknown) = record.fields_mut();
        for (_, needed, _, field) in fields {
            if needed || self.below(3) == 0 {
                field.scramble(self);
            }
        }
        if self.unknown && self.below(3) == 0 {
            unknown.insert(format!("new{}", self.below(9)), self.value(3));
        }
    }
    /// Tries values until one is of this type.
    pub fn plain<T: Plain>(&mut self) -> T {
        let wanted = T::wanted();
        let id = wanted
            .split_once("begins with \"")
            .map(|(_, kind)| &kind[..3]);
        let row = wanted
            .strip_prefix("a list of ")
            .map(|rest| rest.as_bytes()[0] - b'0');
        loop {
            let is = match (id, self.below(5)) {
                (Some(kind), _) => {
                    let number = u128::from(self.next()) << 64 | u128::from(self.next());
                    let new =
                        EntityId::new(self.next(), number.to_be_bytes()[..10].try_into().unwrap());
                    Is::Text(kind.to_string() + &new.to_string()[3..])
                }
                (_, 4) if wanted.contains("null for no end") => {
                    let mut all = [self.number(true).into(), Is::Nothing.into()];
                    all.rotate_left(self.below(2));
                    Is::List(all.into())
                }
                (_, kind) if row.is_some_and(|row| row < 9 && kind > 0) => {
                    let whole = kind == 1;
                    let row = 0..row.unwrap_or_default();
                    Is::List(row.map(|_| self.number(whole).into()).collect())
                }
                (_, 0) if wanted.contains("\"e\":") => {
                    let e = (0..3).map(|_| self.number(false).into()).collect();
                    let name = kino_math::AxisOrder::ALL[self.below(6)].0;
                    let order = ("order".into(), Is::Text(name.into()).into());
                    Is::Object(vec![("e".into(), Is::List(e).into()), order])
                }
                (_, 0) if wanted.starts_with("XYZ") => {
                    Is::Text(kino_math::AxisOrder::ALL[self.below(6)].0.into())
                }
                (_, 0) => Is::Bool(self.below(2) == 0),
                (_, 1) => Is::Text(self.text()),
                (_, 2) => Is::Text(["auto", "a0", "a1V", "Zz", "b00"][self.below(5)].into()),
                (_, 3) => self.number(self.state.is_multiple_of(2)),
                _ => {
                    let (count, whole) = (self.below(5), self.below(2) == 0);
                    let texts = wanted == "a list of texts";
                    let mut one = |_| match texts {
                        true => Is::Text(self.text()).into(),
                        false => self.number(whole).into(),
                    };
                    Is::List((0..count).map(&mut one).collect())
                }
            };
            if let Some(value) = T::of(&is) {
                return value;
            }
        }
    }
    fn number(&mut self, whole: bool) -> Is {
        let any = self.next();
        let text = match self.below(6) {
            0 if whole => [i64::MIN, i64::MAX, 0, -7][self.below(4)].to_string(),
            1 if whole => (any as i64).to_string(),
            _ if whole => (any as u32).to_string(),
            0 => ["0", "5e-324", "1.7976931348623157e308", "-1e21", "1e-7"][self.below(5)].into(),
            1 => format!("{:?}", f64::from_bits(any >> 2)),
            _ => format!("{:?}", (any % 100_000) as f64 / 1000.0 - 50.0),
        };
        Is::Number(text)
    }
    fn text(&mut self) -> String {
        let parts = [
            "a",
            "머릿속",
            "\"",
            "\\",
            "\n",
            "\r\t",
            "\u{0}\u{1f}",
            "🎬",
            "/",
            "\u{7f}",
        ];
        (0..self.below(5))
            .map(|_| parts[self.below(parts.len())])
            .collect()
    }
    pub fn json(&mut self) -> Json {
        let most = if self.unknown { 3 } else { 1 };
        let one = |i| (format!("k{i}{}", self.text()), self.value(2));
        Is::Object((0..most).map(one).collect()).into()
    }
    fn value(&mut self, deep: usize) -> Json {
        let numbers = [
            "1.0",
            "123456789012345678901234567890",
            "-0",
            "1E+400",
            "0.10",
        ];
        Json::from(match self.below(if deep == 0 { 4 } else { 6 }) {
            0 => Is::Nothing,
            1 => Is::Bool(true),
            2 => Is::Number(numbers[self.below(5)].into()),
            3 => Is::Text(self.text()),
            4 => Is::List((0..self.below(3)).map(|_| self.value(deep - 1)).collect()),
            _ => return self.json(),
        })
    }
}

fn some_project(seed: u64, unknown: bool) -> Project {
    let mut random = Random {
        state: seed,
        unknown,
    };
    let random = &mut random;
    let mut all = Project {
        settings: random.any(),
        ..Project::default()
    };
    for _ in 0..random.below(4) {
        let mut entity: Entity = random.any();
        for part in entity.parts.values_mut() {
            let (kind, shape) = match &mut part.body {
                Body::Box(body) => ("shape", Some((&mut body.shape, "box"))),
                Body::Ball(body) => ("shape", Some((&mut body.shape, "ball"))),
                Body::Plane(body) => ("shape", Some((&mut body.shape, "plane"))),
                Body::Cylinder(body) => ("shape", Some((&mut body.shape, "cylinder"))),
                Body::Cone(body) => ("shape", Some((&mut body.shape, "cone"))),
                Body::Capsule(body) => ("shape", Some((&mut body.shape, "capsule"))),
                Body::Stairs(body) => ("shape", Some((&mut body.shape, "stairs"))),
                Body::Ramp(body) => ("shape", Some((&mut body.shape, "ramp"))),
                Body::Point(_) => ("point", None),
                Body::Camera(_) => ("camera", None),
                Body::Group(_) => ("group", None),
                Body::Sun(body) => ("light", Some((&mut body.shape, "sun"))),
                Body::Bulb(body) => ("light", Some((&mut body.shape, "point"))),
                Body::Spot(body) => ("light", Some((&mut body.shape, "spot"))),
                Body::Drawing(_) => ("drawing", None),
                Body::Other(_) => (["shape", "smoke"][random.below(2)], None),
            };
            if let Some((shape, name)) = shape {
                *shape = name.into();
            }
            part.kind = kind.into();
        }
        for code in &entity.code {
            all.codes.insert((entity.id, code.id), random.text());
        }
        for _ in 0..random.below(6) / 4 {
            let placement: Placement = random.any();
            let motion = Motion {
                placement: placement.id,
                ..random.any()
            };
            all.within_motions.insert((entity.id, placement.id), motion);
            all.within.insert(placement.id, (entity.id, placement));
        }
        all.entities.insert(entity.id, entity);
        let location: Location = random.any();
        all.locations.insert(location.id, location);
        let data: Data = random.any();
        all.data.insert(data.id, data);
    }
    let mut lined = Vec::new();
    for _ in 0..1 + random.below(4) / 3 {
        let (scene, film): (Scene, Film) = (random.any(), random.any());
        for _ in 0..random.below(3) {
            let (placement, shot): (Placement, Shot) = (random.any(), random.any());
            let motion = Motion {
                placement: placement.id,
                ..random.any()
            };
            all.motions.insert((scene.id, placement.id), motion);
            all.placements.insert(placement.id, (scene.id, placement));
            all.shots.insert(shot.id, (film.id, shot));
        }
        for row in Row::some(random) {
            let home = match row.id().kind().home {
                "scenes" => Home::Scene(scene.id),
                "films" => Home::Film(film.id),
                _ => Home::Project,
            };
            all.rows.insert(row.id(), (home, row));
        }
        lined.push(format!("scenes/{}/placements.jsonl", scene.id));
        lined.push(format!("films/{}/shots.jsonl", film.id));
        all.scenes.insert(scene.id, scene);
        all.films.insert(film.id, film);
    }
    if unknown {
        let rows = all.rows.iter().filter(|(id, _)| !id.kind().alone());
        lined.extend(rows.map(|(id, (home, _))| Place::Row(*home, *id).file()));
        for (i, path) in lined.into_iter().enumerate() {
            let mut kept = crate::files::KeptLines::default();
            kept.first.insert("new".into(), random.json());
            kept.records.insert(
                format!("xy_{i}"),
                format!("{{ \"id\":\"xy_{i}\",  \"n\":1.0 }}"),
            );
            all.lines.insert(path, kept);
        }
        all.others
            .insert("assets/a b.bin".into(), random.next().to_le_bytes().into());
        all.others
            .insert("scenes/without a file/placements.jsonl".into(), b"{".into());
    }
    all
}

/// Every name a field has.
fn names() -> Vec<&'static str> {
    use crate::{data, entity_records, film_records, records, scene_records};
    let all = [records::NAMES, scene_records::NAMES, film_records::NAMES];
    let all = [&all.concat(), entity_records::NAMES, data::NAMES].concat();
    // Which piece is swapped is only in the journal, how wide a plan is only in questions, and
    // how a new way is bent only in a command.
    all.into_iter()
        .filter(|name| !["index", "across", "bend"].contains(name))
        .collect()
}

#[test]
fn saving_and_opening_changes_nothing() {
    let check = |seed| {
        let project = some_project(seed, true);
        let files = project.to_files();
        let (again, _) = Project::open_as_is(&files).unwrap_or_else(|e| panic!("{seed}: {e}"));
        assert!(again == project, "{seed}: another project came back");
        assert!(again.to_files() == files, "{seed}: other bytes came back");
        let kept = |path: &String| project.others.contains_key(path);
        assert!(files.keys().all(|path| Project::knows(path) != kept(path)));
        project.entities.len()
    };
    let entities: usize = std::thread::scope(|scope| {
        let part = |n: u64| move || (n * 1_700..(n + 1) * 1_700).map(check).sum::<usize>();
        let parts = [0, 1, 2, 3].map(|n| scope.spawn(part(n)));
        parts.into_iter().map(|part| part.join().unwrap()).sum()
    });
    assert!(entities > 10_000, "{entities}");
    // Every field is among them.
    let mut missing = names();
    for seed in 0..10_000 {
        if missing.is_empty() {
            break;
        }
        let files = some_project(seed, true).to_files();
        let text: String = files
            .values()
            .flat_map(|bytes| str::from_utf8(bytes))
            .collect();
        missing.retain(|name| !text.contains(&format!("\"{name}\":")));
    }
    assert!(missing.is_empty(), "{missing:?}");
}

type Edit<'a> = &'a mut dyn FnMut(&mut Vec<(String, Json)>);

/// Changes every group in every file and writes the files again.
fn change(files: &Files, change: Edit<'_>) -> Files {
    fn inside(json: &mut Json, change: Edit<'_>) {
        match &mut json.is {
            Is::List(all) => all.iter_mut().for_each(|one| inside(one, change)),
            Is::Object(all) => {
                all.iter_mut().for_each(|(_, one)| inside(one, change));
                change(all);
            }
            _ => {}
        }
    }
    let mut changed = Files::new();
    for (path, bytes) in files {
        if path.ends_with(".wgsl") {
            changed.insert(path.clone(), bytes.clone());
            continue;
        }
        let text = str::from_utf8(bytes).unwrap();
        let mut out = String::new();
        if path.ends_with(".jsonl") {
            for line in text.lines() {
                let mut json = read(line, 1).unwrap();
                inside(&mut json, change);
                json.write_line(&mut out);
            }
        } else {
            let mut json = read(text, 1).unwrap();
            inside(&mut json, change);
            json.write_file(&mut out);
        }
        changed.insert(path.clone(), out.into_bytes());
    }
    changed
}

#[test]
fn what_a_newer_version_wrote_is_kept_everywhere() {
    for seed in 0..1_000 {
        let mut planted = 0;
        let mut files = change(&some_project(seed, false).to_files(), &mut |fields| {
            // Here every name is one that somebody chose, or stands for a number. And angles are
            // one value: with anything else beside them nobody knows how something is turned.
            if fields
                .iter()
                .any(|(name, _)| ["n0", "evalOrder", "e"].contains(&&name[..]))
            {
                return;
            }
            planted += 1;
            let new = r#"{"b":1.0,"a":[123456789012345678901234567890,null]}"#;
            fields.push(("~new".into(), read(new, 1).unwrap()));
        });
        for (path, bytes) in &mut files {
            if path.ends_with(".jsonl") {
                bytes.extend(format!("{{\"id\":\"xy_{path}\", \"~new\" : 1.0}}\n").bytes());
                planted += 1;
            }
        }
        files.insert("contacts.jsonl".into(), vec![0xff, 0, b'\n']);
        let again = Project::open(&files).unwrap().0.to_files();
        assert!(again == files, "{seed}");
        let found = again
            .values()
            .map(|b| String::from_utf8_lossy(b).matches("~new").count());
        assert_eq!(found.sum::<usize>(), planted);
    }
}

/// An act that does something new, a new sort of layer, and a point that goes along with
/// something new.
#[test]
fn kinds_that_only_a_newer_version_knows_stay_as_they_are() {
    let text = |json: &Json| {
        let mut line = String::new();
        json.write_line(&mut line);
        line
    };
    for seed in 0..1_000 {
        let mut project = some_project(seed, false);
        let mut random = Random {
            state: seed,
            unknown: true,
        };
        let motion: Motion = random.any();
        let mut more = |begin: &str| format!("{begin},\"new\":{}}}", text(&random.value(3)));
        let new = [
            more(&format!(
                r#"{{"id":"ac_{seed:026}","verb":"fly{seed}","len":5"#
            )),
            more(r#"{"keys":[1.0]"#),
            more(&format!(r#"{{"to":"tide {seed}","of":"ti_1""#)),
        ];
        let new = new.map(|one| read(&one, 1).unwrap());
        let [act, smell, anchor] = new.each_ref().map(text);
        let layer = format!(
            r#"{{"id":"ly_{seed:026}","position":{{"path":{{"points":[{{"id":"pt_{seed:026}","p":[0,0,0],"anchor":{anchor}}}]}}}},"acts":[{act}],"smell":{smell}}}"#
        );
        let take = format!(r#"{{"id":"tk_{seed:026}","range":[0,1],"layers":[{layer}]}}"#);
        let take: Take = read(&take, 1).unwrap().to().unwrap();
        let at = Place::Motion(SceneId::default(), motion.placement);
        let takes = vec![take];
        project.motions.insert(
            (SceneId::default(), motion.placement),
            Motion { takes, ..motion },
        );
        let layer = r#"["takes",0,"layers",0"#;
        for (name, to) in [("weight", "0.5"), ("name", "\"Fly\"")] {
            let path = read(&format!("{layer},\"{name}\"]"), 1).unwrap();
            let to = read(to, 1).unwrap();
            let change = project.change_of(at, path.is.list().unwrap(), Some(to));
            project.apply(change.unwrap()).unwrap();
        }
        let (project, _) = Project::open(&project.to_files()).unwrap();
        let path = read(&format!("{layer}]"), 1).unwrap();
        let layer = project.inside(at, path.is.list().unwrap()).unwrap();
        let field = |name: &str| layer.iter().find(|one| one.name == name).unwrap();
        let is = |name: &str| field(name).is.clone().unwrap();
        assert!(text(&is("weight")) == "0.5\n" && text(&is("name")) == "\"Fly\"\n");
        assert!(field("smell").asleep && text(&is("smell")) == smell);
        assert_eq!(text(&is("acts")), format!("[{}]\n", act.trim_end()));
        assert!(text(&is("position")).contains(anchor.trim_end()), "{seed}");
    }
}

#[test]
fn the_same_content_gives_the_same_bytes() {
    for seed in 0..1_000 {
        let files = some_project(seed, false).to_files();
        let mut random = Random {
            state: seed,
            unknown: false,
        };
        let mut mixed = change(&files, &mut |fields| {
            for i in 1..fields.len() {
                fields.swap(i, random.below(i + 1));
            }
        });
        for (_, bytes) in mixed
            .iter_mut()
            .filter(|(path, _)| path.ends_with(".jsonl"))
        {
            let text = String::from_utf8(bytes.clone()).unwrap();
            let mut lines: Vec<&str> = text.lines().collect();
            lines[1..].reverse();
            *bytes = lines.join("\r\n\n").into_bytes();
        }
        assert!(
            Project::open(&mixed).unwrap().0.to_files() == files,
            "{seed}"
        );
    }
}

#[test]
fn a_damaged_file_is_named_with_its_line_and_never_crashes() {
    for seed in 0..10_000 {
        let mut random = Random {
            state: seed,
            unknown: false,
        };
        let mut files = if seed % 2 == 0 {
            full()
        } else {
            some_project(seed, true).to_files()
        };
        let paths: Vec<String> = files
            .keys()
            .filter(|path| path.contains(".json"))
            .cloned()
            .collect();
        let path = &paths[random.below(paths.len())];
        let bytes = files.get_mut(path).unwrap();
        let at = random.below(bytes.len());
        let end = bytes.iter().rposition(|byte| *byte == b'}').unwrap_or(0);
        let byte = [random.next() as u8, b"\"{}[],:-0\n\\"[random.below(11)]][random.below(2)];
        let cut = random.below(4);
        match cut {
            0 => bytes.truncate(at),
            1 => bytes[at] = byte,
            2 => _ = bytes.remove(at),
            _ => bytes.insert(at, byte),
        }
        let lines = 1 + bytes.iter().filter(|byte| **byte == b'\n').count() as u32;
        match Project::open(&files) {
            Err(e) => {
                assert_eq!(&e.file, path, "{seed}: {e}");
                assert!((1..=lines).contains(&e.line), "{seed}: {e}");
            }
            Ok((open, _)) => {
                for held in &open.held {
                    assert_eq!(&held.file, path, "{seed}");
                    assert!((1..=lines).contains(&held.line), "{seed}: {held:?}");
                }
                let whole = cut > 0 || at > end || path.ends_with(".jsonl");
                assert!(whole || !open.held.is_empty(), "{seed}: {path}");
            }
        }
    }
}

/// As many shots as a film of two hours has, with what most of them say.
#[test]
fn the_shots_of_a_long_film_are_a_small_file() {
    let random = &mut Random {
        state: 1,
        unknown: false,
    };
    let (mut project, film) = (Project::default(), FilmId::default());
    let mut order = None;
    for n in 0..1842 {
        order = Order::between(order.as_ref(), None);
        let half = n % 2;
        let grade = GradeStep {
            id: random.any(),
            kind: "basic".into(),
            set: read(r#"{"bright":0.3}"#, 1).unwrap(),
            ..GradeStep::default()
        };
        let origin = Origin {
            shot: random.any(),
            at: Some(Time::from_flicks(705_600_000)),
            ..Origin::default()
        };
        let shot = Shot {
            id: random.any(),
            order: order.clone().unwrap(),
            number: format!("{:03}-{:04}", n / 20, n % 20 * 10),
            origin: Some(origin),
            kind: "live".into(),
            scene: Some(random.any()),
            camera: Some(random.any()),
            length: Time::from_flicks(3_175_200_000),
            skip: Time::from_flicks(294_000_000),
            name: "문을 여는 손, 가까이".into(),
            note: "손이 문고리에 닿는 순간을 조금 더 길게 잡고, 문이 열리면 바로 다음."
                .repeat(half),
            stage: "acting".into(),
            status: "review".into(),
            lines: vec![random.any(), random.any()],
            grades: vec![grade; half],
            ..Shot::default()
        };
        project.shots.insert(shot.id, (film, shot));
    }
    let bytes = &project.to_files()[&format!("films/{film}/shots.jsonl")];
    assert_eq!(bytes.iter().filter(|byte| **byte == b'\n').count(), 1843);
    assert!(bytes.len() < 1_000_000, "{}", bytes.len());
}

/// A project in which every field stands somewhere, exactly as it is written.
fn full() -> Files {
    let text = include_str!("full.txt");
    let files = text
        .split("=== ")
        .skip(1)
        .map(|file| file.split_once('\n').unwrap());
    files
        .map(|(path, text)| (path.into(), text.into()))
        .collect()
}

#[test]
fn files_look_exactly_like_this() {
    let (project, notices) = Project::open(&full()).unwrap();
    let again = project.to_files();
    for (path, bytes) in full() {
        assert_eq!(
            str::from_utf8(&again[&path]),
            str::from_utf8(&bytes),
            "{path}"
        );
    }
    assert_eq!(again.len(), full().len());
    let placement = &project.placements.values().next_back().unwrap().1;
    assert_eq!(
        (placement.at.p.fixed(), placement.at.s.fixed()),
        (None, Some(&[2.0; 3]))
    );
    let said: Vec<_> = notices
        .iter()
        .map(|n| (&n.file[..9], n.line, n.say.as_str()))
        .collect();
    let not = ", which is not calculated yet";
    assert_eq!(
        said,
        [
            (
                "scenes/sc",
                3,
                format!("\"p\" is an expression{not}").as_str()
            ),
            ("scenes/sc", 3, &format!("\"q\" comes from a rule{not}")),
        ]
    );
}

/// `usual.txt` has every file twice: with all that is usual spelled out, and as it is written.
#[test]
fn what_is_usual_is_not_written() {
    let (mut spelled, mut short) = (Files::new(), Files::new());
    for file in include_str!("usual.txt").split("=== ").skip(1) {
        let (path, both) = file.split_once('\n').unwrap();
        let (long, written) = both.split_once("--->\n").unwrap();
        spelled.insert(path.into(), long.into());
        short.insert(path.into(), written.into());
    }
    let (project, _) = Project::open(&spelled).unwrap();
    let again = project.to_files();
    for (path, bytes) in &short {
        assert_eq!(
            str::from_utf8(&again[path]),
            str::from_utf8(bytes),
            "{path}"
        );
    }
    assert_eq!(again.len(), short.len());
    assert!(Project::open(&short).unwrap().0 == project);
    // Two origins and parents, two paths, one `along` with its `facing`, and the usual time
    // of a shot. Everything else that may be missing is missing.
    let some = |text: String| text.matches("Some(").count();
    let given = some(format!("{:?}", project.usual));
    assert_eq!(some(format!("{project:?}")) - given, 9);
}

/// The file, what is changed in it and to what, the line, and what is said.
const REFUSED: &str = r#"
scene.json       | "1",             | "1"              | 6 | expected `,` or `}`
scene.json       | "1"              | NaN              | 5 | expected value
scene.json       | scene/12          | film/1           | 2 | this should be "scene/12", not "film/1"
scene.json       | "format"         | "form"           | 1 | "format" is missing
scene.json       | "number"         | "name"           | 5 | "name" is there twice
scene.json       | "sc_000          | "sc_001          | 3 | the id in the file and the name of the file are different
scene.json       | : 5,             | : 2.5,           | 8 | "length" should be "auto" or a whole number of flicks
placements.jsonl | [2,2,2]          | [2,2]            | 3 | "s" should be a list of 3, each a number below 1.8e308
placements.jsonl | [2,2,2]          | [2,1e999,2]      | 3 | "s" should be a list of 3, each a number below 1.8e308
placements.jsonl | {"from":"rs_1"}  | [0,0,1]          | 3 | "q" should be a list of 4 numbers, or {"e":[x,y,z],"order":"YXZ"} in degrees
placements.jsonl | "ZYX"            | "ZYX","new":1    | 2 | "q" should be a list of 4 numbers, or {"e":[x,y,z],"order":"YXZ"} in degrees
placements.jsonl | "ZYX"            | "XXZ"            | 2 | "q" should be a list of 4 numbers, or {"e":[x,y,z],"order":"YXZ"} in degrees
placements.jsonl | "rs_1"           | "rs_1","f":"1"   | 3 | "q" should have only one of keys, f and from
placements.jsonl | "entity":        | "thing":         | 2 | "entity" is missing
placements.jsonl | "entity":"en_    | "entity":"sc_    | 2 | "entity" should be an id that begins with "en_"
placements.jsonl | "a0"             | "a0-"            | 2 | "order" should be a place in a row, such as "a0"
placements.jsonl | 0002","entity"   | 0001","entity"   | 3 | pl_00000000000000000000000001 is already used
placements.jsonl | [2,2,2]          | DEEP             | 3 | nested too deeply
project.json     | "path":1         | "path":0         | 5 | "calc.path" should be a whole number from 1
project.json     | Every            | \ud800           | 3 | unexpected end of hex escape
"#;

#[test]
fn a_file_that_cannot_be_read_says_why() {
    for row in REFUSED.trim().lines() {
        let row: Vec<&str> = row.split(" | ").map(str::trim).collect();
        let [name, from, to, line, why] = row[..] else {
            panic!("{row:?}")
        };
        let mut files = full();
        let path = files
            .keys()
            .find(|path| path.ends_with(name))
            .unwrap()
            .clone();
        let text = String::from_utf8(files[&path].clone()).unwrap();
        assert!(text.contains(from), "{from}");
        let deep = "[".repeat(200) + &"]".repeat(200);
        let text = text.replacen(from, &to.replace("DEEP", &deep), 1);
        files.insert(path.clone(), text.into_bytes());
        // Only what has the format of another file, or without which there is no project, stops all.
        let said = match Project::open(&files) {
            Err(e) => {
                assert!(name == "project.json" || to.ends_with("/1"), "{e}");
                e.to_string()
            }
            Ok((open, _)) => {
                let [held] = &open.held[..] else {
                    panic!("{row:?}: {:?}", open.held)
                };
                let now = &open.to_files()[&path];
                assert!(now.windows(held.bytes.len()).any(|part| part == held.bytes));
                assert_eq!(held.whole, !path.ends_with("l"));
                format!("{}, line {}: {}", held.file, held.line, held.say)
            }
        };
        assert_eq!(said, format!("{path}, line {line}: {why}"));
    }
    let open = |bytes: &[u8]| Project::open(&[("project.json".into(), bytes.into())].into());
    let said = open(b"{\n\xff").unwrap_err().to_string();
    assert_eq!(said, "project.json, line 2: this is not readable text");
    let (project, remarks) = open(br#"{"format":"project/1","name":"n"}"#).unwrap();
    assert_eq!((project.settings.name.as_str(), remarks), ("n", vec![]));
    let missing = "this file is missing, so the folder is not a project";
    let said = Project::open(&Files::new()).unwrap_err().say;
    assert_eq!(said, missing);
}

#[test]
fn an_id_is_a_time_and_chance() {
    // The example of RFC 9562.
    let random = 0xCC3_u128 << 62 | 0x18C4_DC0C_0C07_398F;
    let random: [u8; 10] = random.to_be_bytes()[6..].try_into().unwrap();
    let id = EntityId::new(0x017F_22E2_79B0, random);
    assert_eq!(id.to_string(), "en_01fwhe4ydgfk1shh6w1g60eecf");
    assert_eq!(EntityId::parse(&id.to_string()), Some(id));
    let id = PlacementId::new(1_767_225_600_001, [0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
    assert_eq!(id.to_string(), "pl_01kdvdna01e008000000000001");
    for wrong in [
        "pl_01KDVDNA01E008000000000001",
        "pl_01kdvdna01e00800000000000i",
        "pl_81kdvdna01e008000000000001",
        "pl_01kdvdna01e00800000000001",
        "pl_01kdvdna01e0080000000000001",
        "en_01kdvdna01e008000000000001",
    ] {
        assert_eq!(PlacementId::parse(wrong), None, "{wrong}");
        assert_eq!(is_id(wrong), wrong.starts_with("en"), "{wrong}");
    }
}

#[test]
fn many_ids_come_from_one() {
    let seed = SeedId::new(5, [0xff; 10]);
    let time = &seed.to_string()[3..13];
    let ids: Vec<String> = (0..1000).map(|n| seed.nth(n, "pl")).collect();
    assert_eq!(ids[0][3..], seed.to_string()[3..]);
    assert!(
        ids.iter()
            .all(|id| PlacementId::parse(id).is_some() && id[3..13] == *time)
    );
    let all: std::collections::BTreeSet<_> = ids.iter().collect();
    assert_eq!(
        (all.len(), seed.nth(7, "en")),
        (1000, format!("en{}", &ids[7][2..]))
    );
}

#[test]
fn a_color_is_read_in_every_space_there_is() {
    let is = |text: &str| Color::of(&read(text, 1).unwrap()).map(|is| (is.space, is.v, is.nits));
    for (name, space) in Space::ALL {
        let text = format!(r#"{{"v":[0.5,0,2],"space":"{name}","nits":5}}"#);
        assert_eq!(is(&text), Some((space, [0.5, 0.0, 2.0], Some(5.0))));
    }
    for wrong in [
        r#"{"v":[0,0,0]}"#,
        r#"{"space":"srgb"}"#,
        r#"{"space":"srgb","v":[0,0]}"#,
        "5",
    ] {
        assert_eq!(is(wrong), None, "{wrong}");
    }
    assert_eq!(is(r#"{"space":"lab","v":[0,0,0]}"#), None);
}

#[test]
fn numbers_are_as_short_as_they_can_be() {
    let text = |v: f64| {
        if let Is::Number(text) = v.to() {
            text
        } else {
            String::new()
        }
    };
    assert_eq!(
        [40.0, -0.0, 0.1, 1e21, 5e-324].map(text),
        ["40", "0", "0.1", "1e21", "5e-324"]
    );
    let mut random = Random {
        state: 1,
        unknown: false,
    };
    for v in (0..10_000)
        .map(|_| f64::from_bits(random.next()))
        .filter(|v| v.is_finite())
    {
        assert_eq!(read(&text(v), 1).unwrap().is, Is::Number(text(v)));
        assert_eq!(
            text(v).parse::<f64>().unwrap().to_bits(),
            (v + 0.0).to_bits()
        );
    }
    // Whole micrometers of any size, and the numbers right beside them.
    for _ in 0..100_000 {
        let whole = (random.next() >> random.below(64)).max(1) as f64 / 1e6;
        let v = f64::from_bits(whole.to_bits() + random.next() % 2);
        for v in [v, -v] {
            let usual = format!("{v:?}");
            assert_eq!(text(v), usual.strip_suffix(".0").unwrap_or(&usual));
        }
    }
    for wrong in ["01", "1.", ".5", "+1", "1e", "- 1", "0x1", "inf"] {
        assert!(read(wrong, 1).is_err(), "{wrong}");
    }
    // What was calculated can be none. All around it can still be read.
    let all = [1.5, f64::INFINITY, -f64::INFINITY, f64::NAN, -2.0].map(|v| v.write());
    let mut line = String::new();
    Json::from(Is::List(all.into())).write_line(&mut line);
    assert_eq!(line, "[1.5,null,null,null,-2]\n");
}

#[test]
fn there_is_always_room_between_two_orders() {
    let order = |text: &str| Order::parse(text).unwrap();
    let between = |a: Option<&Order>, b: Option<&Order>| {
        let new = Order::between(a, b).unwrap();
        assert!(
            a.is_none_or(|a| *a < new) && b.is_none_or(|b| new < *b),
            "{a:?} {new:?} {b:?}"
        );
        assert_eq!(Order::parse(new.as_str()).as_ref(), Some(&new));
        new
    };
    let mut random = Random {
        state: 1,
        unknown: false,
    };
    let mut all: Vec<Order> = Vec::new();
    for _ in 0..10_000 {
        let at = random.below(all.len() + 1);
        let new = between(at.checked_sub(1).map(|before| &all[before]), all.get(at));
        all.insert(at, new);
    }
    assert!(all.windows(2).all(|two| two[0] < two[1]));

    for (from, to) in [("a0", "a1"), ("Zz", "a-"), ("a0", "a0-1")] {
        for way in 0..3 {
            let (mut a, mut b) = (order(from), order(to));
            for i in 0..1_000 {
                let new = between(Some(&a), Some(&b));
                assert!(new.as_str().len() < 200);
                if way == 0 || way == 2 && i % 2 == 0 {
                    b = new
                } else {
                    a = new
                }
            }
        }
    }
    let (a, b) = (order("a0"), order("a1"));
    assert_eq!(Order::between(Some(&b), Some(&a)), None);
    assert_eq!(Order::between(Some(&a), Some(&a)), None);
    for wrong in ["", "a", "b0", "a0-", "0", "a0 ", "한"] {
        assert_eq!(Order::parse(wrong), None, "{wrong}");
    }
}

/// Some for pieces that are these now. One of a few cannot be done, and then none of them.
fn some_swaps(parts: &[Piece], random: &mut Random) -> Vec<Swap> {
    let mut parts = parts.to_vec();
    let mut all = Vec::new();
    for _ in 0..1 + random.below(4) {
        let index = random.below(parts.len() + 1);
        let from = parts.get(index).cloned();
        let last = index + 1 == parts.len();
        let to: Option<Piece> = (!last || random.below(2) == 0).then(|| random.any());
        match &to {
            Some(new) if index == parts.len() => parts.push(new.clone()),
            Some(new) => parts[index] = new.clone(),
            None => _ = parts.pop(),
        }
        let index = index as i64;
        all.push(Swap {
            index,
            from,
            to,
            ..Swap::default()
        });
    }
    if random.below(5) == 0 {
        let one = random.below(all.len());
        let wrong = &mut all[one];
        match random.below(3) {
            0 => wrong.index += 1,
            1 => wrong.from = Some(random.any()),
            _ => (wrong.from, wrong.to) = (None, None),
        }
    }
    all
}

/// Any change to any record of the project, most of them possible.
pub fn some_change(project: &Project, random: &mut Random) -> Change {
    let mut all = vec![Place::Project];
    all.extend(project.entities.keys().map(|id| Place::Entity(*id)));
    all.extend(project.locations.keys().map(|id| Place::Location(*id)));
    all.extend(project.pointing());
    // More often than the others, because they hold most of the lists.
    for _ in 0..6 {
        let motions = project.motions.keys();
        all.extend(motions.map(|(scene, id)| Place::Motion(*scene, *id)));
    }
    all.extend(project.films.keys().map(|id| Place::Film(*id)));
    all.extend(project.codes.keys().map(|(of, id)| Place::Code(*of, *id)));
    let within = project.within.iter();
    all.extend(within.map(|(id, (group, _))| Place::Within(*group, *id)));
    let motions = project.within_motions.keys();
    all.extend(motions.map(|(group, id)| Place::WithinMotion(*group, *id)));
    all.extend(project.data.keys().map(|id| Place::Data(*id)));
    let at = all[random.below(all.len())];
    if let Place::Data(id) = at
        && random.below(2) == 0
    {
        let swaps = some_swaps(&project.data[&id].parts, random);
        return Change::Parts { at, swaps };
    }

    // What is already in the record, so that numbers, texts and groups are of the right type.
    let (mut lists, mut values) = (Vec::new(), Vec::new());
    let mut open = vec![(Vec::new(), project.record(&at).unwrap())];
    while let Some((path, json)) = open.pop() {
        let steps: Vec<(Step, Json)> = match json.is.clone() {
            Is::List(all) => {
                if all.iter().any(|one| matches!(one.is, Is::Object(_))) {
                    lists.push((path.clone(), all.clone()));
                }
                (0..).map(Step::At).zip(all).collect()
            }
            Is::Object(all) => {
                let chosen = ["parts", "materials"].map(Step::Field);
                let chosen = path.len() == 1 && chosen.contains(&path[0]);
                let step = |name: String| match chosen {
                    true => Step::Name(name.into()),
                    false => Step::Field(name.leak()),
                };
                all.into_iter()
                    .map(|(name, one)| (step(name), one))
                    .collect()
            }
            _ => Vec::new(),
        };
        let inside = steps.into_iter().map(|(step, one)| {
            let path = path.iter().cloned().chain([step]);
            (path.collect(), one)
        });
        open.extend(inside);
        values.push((path, json));
    }
    let new: Location = random.any();
    let list = lists.get(random.below(lists.len().max(1))).cloned();
    match (random.below(12), list) {
        (0, _) => Change::Create {
            at: Place::Location(new.id),
            is: new.write(),
        },
        (1, _) if random.below(3) == 0 => Change::Delete { at },
        (kind @ 2..11, Some((path, all))) => {
            let (index, other) = (random.below(all.len()), random.below(all.len()));
            match kind % 3 {
                0 => Change::Remove { at, path, index },
                1 => Change::Insert {
                    at,
                    path,
                    index: random.below(all.len() + 2),
                    is: all[index].clone(),
                },
                _ => Change::Move {
                    at,
                    path,
                    from: index,
                    to: other,
                },
            }
        }
        _ => {
            let (mut path, _) = values[random.below(values.len())].clone();
            let (_, mut to) = values[random.below(values.len())].clone();
            if let Place::Placement(..) = at
                && random.below(2) == 0
            {
                path = vec![Step::Field("at"), Step::Field(["p", "s"][random.below(2)])];
                to = random.any::<[f64; 3]>().write();
            }
            // What is only kept has an order of its own, and a value put back goes to its end.
            // So no command takes one out of it: they all put the whole of it there again.
            let json = |step: &Step| match step {
                Step::At(at) => Is::Number(at.to_string()).into(),
                step => Is::Text(step.name().into()).into(),
            };
            let way: Vec<Json> = path.iter().map(json).collect();
            let kept = match project.change_of(at, &way, None) {
                Ok(Change::Set { path: known, .. }) => known.len() < path.len(),
                _ => false,
            };
            let to = (kept || random.below(4) > 0).then_some(to);
            Change::Set { at, path, to }
        }
    }
}

/// What stands in every file, in whatever order.
fn letters(files: Files) -> Vec<(String, Vec<u8>)> {
    let sorted = files.into_iter().map(|(path, mut bytes)| {
        bytes.sort_unstable();
        (path, bytes)
    });
    sorted.collect()
}

#[test]
fn every_change_can_be_taken_back() {
    let mut done = [0; 7];
    for seed in 0..170 {
        let mut project = some_project(seed, false);
        let mut random = Random {
            state: seed,
            unknown: false,
        };
        for round in 0..60 {
            let before = project.to_files();
            let change = some_change(&project, &mut random);
            let kind = match &change {
                Change::Create { .. } => 0,
                Change::Delete { .. } => 1,
                Change::Set { .. } => 2,
                Change::Insert { .. } => 3,
                Change::Remove { .. } => 4,
                Change::Move { .. } => 5,
                Change::Parts { .. } => 6,
            };
            let said = format!("{seed}: {change:?}");
            if let Ok(back) = project.apply(change) {
                let after = project.to_files();
                if round % 5 == 0 {
                    assert!(Project::open_as_is(&after).unwrap().0 == project, "{said}");
                }
                let again = project.apply(back).unwrap();
                // Names in what this program does not know can come back in another order.
                let is_back = project.to_files();
                assert!(
                    is_back == before || letters(is_back) == letters(before),
                    "{said}"
                );
                project.apply(again).unwrap();
                assert!(project.to_files() == after, "{said}");
                done[kind] += 1;
            } else {
                assert!(project.to_files() == before, "{said}");
            }
        }
    }
    assert!(done.iter().all(|count| *count > 100), "{done:?}");
}

#[test]
fn changes_that_are_easy_to_get_wrong() {
    fn check(project: &mut Project, change: Change, wanted: &str) {
        let back = project.apply(change).unwrap();
        let files = project.to_files();
        let has = |bytes: &Vec<u8>| str::from_utf8(bytes).unwrap().contains(wanted);
        assert!(files.values().any(has), "{wanted}");
        project.apply(back).unwrap();
        assert!(project.to_files() == full(), "{wanted}");
    }
    let (mut project, _) = Project::open(&full()).unwrap();
    let (scene, other) = (*project.scenes.keys().next().unwrap(), SceneId::default());
    let ids: Vec<PlacementId> = project.placements.keys().copied().collect();
    let moving = Place::Motion(scene, ids[0]);
    let field = Step::Field;
    let main = || Step::Name("main".into());
    let json = |text: &str| read(text, 1).unwrap();
    // Groups on the way that are not there.
    check(
        &mut project,
        Change::Set {
            at: Place::Placement(scene, ids[0]),
            path: vec![field("parent"), field("placement")],
            to: Some(ids[1].write()),
        },
        r#""parent":{"placement":"pl_00000000000000000000000002"},"at":"#,
    );
    // A list that is usually not empty, and is not in the file.
    let film = *project.films.keys().next().unwrap();
    let blank = *project.shots.keys().last().unwrap();
    check(
        &mut project,
        Change::Insert {
            at: Place::Shot(film, blank),
            path: vec![field("time")],
            index: 1,
            is: json(r#"{"u":7}"#),
        },
        r#""time":[{"u":0,"t":0},{"u":7}]"#,
    );

    // A shape nobody here knows is written back as it was.
    let id = *project.entities.keys().next().unwrap();
    let odd = r#"{"size":1.0,"shape":"torus"}"#;
    let set = |text: &str| Change::Set {
        at: Place::Entity(id),
        path: vec![field("parts"), main(), field("body")],
        to: Some(json(text)),
    };
    project.apply(set(odd)).unwrap();
    let beat = json(r#"{"id":"bt_00000000000000000000000001","order":"a0","text":"It rains"}"#);
    let card = RowId::parse("bt_00000000000000000000000001").unwrap();
    let (at, is) = (Place::Row(Home::Scene(scene), card), beat.clone());
    project.apply(Change::Create { at, is }).unwrap();
    let before = project.to_files();
    let back = project.apply(set(r#"{"shape":"ball"}"#)).unwrap();
    assert!(matches!(
        project.entities[&id].main().unwrap().body,
        Body::Ball(_)
    ));
    project.apply(back).unwrap();
    assert!(project.to_files() == before);

    // Refused, each for its own reason.
    let same = project.record(&Place::Placement(scene, ids[0])).unwrap();
    let motion = project.record(&moving).unwrap();
    let not = Json::from(Is::Number("NaN".into()));
    let at = Place::Entity(id);
    let film = Place::Film(film);
    let (path, index) = (vec![field("retiredNumbers")], 0);
    for (change, why) in [
        (
            Change::Create {
                at: Place::Placement(other, ids[0]),
                is: same.clone(),
            },
            "is already used",
        ),
        (
            Change::Create {
                at: Place::Row(Home::Scene(other), card),
                is: beat,
            },
            "is already used",
        ),
        (
            Change::Delete {
                at: Place::Placement(other, ids[0]),
            },
            "there is no",
        ),
        (
            Change::Create {
                at: Place::Placement(scene, PlacementId::default()),
                is: same,
            },
            "another id",
        ),
        (
            Change::Create {
                at: Place::Motion(scene, ids[1]),
                is: motion,
            },
            "another id",
        ),
        (
            Change::Set {
                at,
                path: vec![field("parts"), main(), field("kind")],
                to: Some(json("\"camera\"")),
            },
            "cannot change",
        ),
        (
            Change::Set {
                at,
                path: vec![field("parts"), main(), field("body"), field("shape")],
                to: None,
            },
            "as a whole",
        ),
        (
            Change::Set {
                at,
                path: vec![field("materials"), field("main")],
                to: Some(not),
            },
            "not a number",
        ),
        (
            Change::Remove {
                at: film,
                path,
                index,
            },
            "as a whole",
        ),
    ] {
        let said = project.apply(change).unwrap_err().to_string();
        assert!(said.contains(why), "{said}, not {why}");
        assert!(project.to_files() == before);
    }
}

#[test]
fn a_change_is_the_same_after_being_written() {
    let (mut kinds, mut emptied, known) = ([0; 7], [0; 2], names());
    let mut places = std::collections::BTreeSet::new();
    for seed in 0..200 {
        // Fields nobody knows are only inside the values.
        let project = some_project(seed, false);
        let mut random = Random {
            state: seed,
            unknown: true,
        };
        for _ in 0..50 {
            let mut change = some_change(&project, &mut random);
            match &mut change {
                Change::Create { is, .. } | Change::Insert { is, .. } => *is = random.value(3),
                Change::Set { to, .. } => match random.below(8) {
                    0 => *to = Some(Is::Nothing.into()),
                    1 => *to = Some(random.value(3)),
                    _ => {}
                },
                _ => {}
            }
            // Commands only go where this version knows the way.
            let mut names = change.path().into_iter().flatten();
            let known = |name| known.contains(name) || ["keys", "v"].contains(name);
            if !names.all(|step| !matches!(step, Step::Field(name) if !known(name))) {
                continue;
            }
            let mut line = String::new();
            change.write().write_line(&mut line);
            let again = Change::read(Json::read_wrapped(&line).unwrap());
            assert_eq!(again, Some(change.clone()), "{line}");
            match &change {
                Change::Set { to: None, .. } => emptied[0] += 1,
                Change::Set { to: Some(to), .. } if to.is == Is::Nothing => emptied[1] += 1,
                _ => {}
            }
            let kind = [
                "create", "delete", "set", "insert", "remove", "move", "parts",
            ];
            kinds[kind
                .iter()
                .position(|kind| line[2..].starts_with(kind))
                .unwrap()] += 1;
            let place = change.at().write();
            places.insert((place.matches('/').count(), place[..2].to_string()));
        }
    }
    let mut all = kinds.iter().chain(&emptied);
    assert!(
        all.all(|count| *count > 50) && places.len() == 21,
        "{places:?}"
    );

    // As deep as a file may be, and then in a journal.
    let deep = "[".repeat(127) + &"]".repeat(127);
    let is = read(&deep, 1).unwrap();
    let at = Place::Entity(EntityId::default());
    let mut line = String::new();
    let change = Change::Create { at, is };
    Json::from(Is::List(vec![change.write()])).write_line(&mut line);
    assert!(Json::read_wrapped(&format!("{{\"do\":{line}}}")).is_ok());

    for wrong in [
        "{}",
        "[]",
        r#"["set","project"]"#,
        r#"["set","project",["nobody knows"],1]"#,
        r#"["set","project",["name"],1,2]"#,
        r#"["delete","pl_00000000000000000000000000"]"#,
        r#"["delete","sc_00000000000000000000000000/tn_00000000000000000000000000"]"#,
        r#"["delete","fi_00000000000000000000000000/ct_00000000000000000000000000"]"#,
        r#"["delete","fi_00000000000000000000000000/nt_00000000000000000000000000"]"#,
        r#"["remove","project",["name"],-1]"#,
        r#"["paint","project"]"#,
        r#"["parts","da_00000000000000000000000000"]"#,
        r#"["parts","da_00000000000000000000000000",[[0,null]]]"#,
        r#"["parts","da_00000000000000000000000000",[[0,null,["00",1,1]]]]"#,
    ] {
        assert_eq!(Change::read(read(wrong, 1).unwrap()), None, "{wrong}");
    }
}

#[test]
fn the_short_way_to_a_change_ends_where_the_long_way_does() {
    let (mut short, mut long, mut refused, mut same) = (0, 0, 0, 0);
    for seed in 0..200 {
        let unknown = seed % 4 == 0;
        let mut project = some_project(seed, unknown);
        let mut random = Random {
            state: !seed,
            unknown,
        };
        for round in 0..100 {
            // Half of them are about something inside a list or behind a name.
            let inside = |change: &Change| {
                let mut path = change.path().into_iter().flatten();
                path.any(|step| !matches!(step, Step::Field(_)))
            };
            let mut change = some_change(&project, &mut random);
            for _ in 0..random.below(2) * 20 {
                if inside(&change) {
                    break;
                }
                change = some_change(&project, &mut random);
            }
            if let Change::Set { path, .. }
            | Change::Insert { path, .. }
            | Change::Remove { path, .. }
            | Change::Move { path, .. } = &mut change
                && random.below(8) == 0
            {
                let strange = [
                    Step::At(random.below(4)),
                    Step::Name("nobody".into()),
                    Step::Field("nothing"),
                    Step::Field("name"),
                ];
                let at = random.below(path.len() + 1);
                path.insert(at, strange[random.below(4)].clone());
            }
            let (at, mut other) = (change.at(), project.clone());
            let before = project.record(&at);
            let quick = project.quickly(&change);
            let slow = other.slowly(change.clone(), None);
            let differs = other.record(&at) != before;
            if quick.is_some() {
                short += 1;
                same += usize::from(!differs);
                let slow = slow.map(|back| (back, differs));
                assert_eq!(quick, slow.ok(), "{seed}: {change:?}");
            } else {
                assert!(project.record(&at) == before, "{seed}: {change:?}");
                let said = project.change(&change);
                refused += usize::from(said.is_err());
                long += usize::from(said.is_ok());
                let slow = slow.map(|back| (back, differs));
                assert_eq!(said, slow, "{seed}: {change:?}");
            }
            assert!(project == other, "{seed}: {change:?}");
            if round % 10 == 0 {
                assert!(project.to_files() == other.to_files(), "{seed}: {change:?}");
            }
        }
    }
    let all = [short, long, refused];
    assert!(all.iter().all(|count| *count > 1000), "{all:?}");
    assert!(same > 100, "{same}");
}

/// Ten thousand pieces are swapped, and more come and go at the end.
#[test]
fn swapped_pieces_come_back() {
    let mut random = Random::new(35);
    let mut project = Project::default();
    let data: Data = random.any();
    let at = Place::Data(data.id);
    project.data.insert(data.id, data);
    let begin = project.clone();
    let (mut backs, mut swapped, mut refused) = (Vec::new(), 0, 0);
    while swapped < 10_000 {
        let swaps = some_swaps(&project.data.values().next().unwrap().parts, &mut random);
        let (count, before) = (swaps.len(), project.clone());
        let change = Change::Parts { at, swaps };
        match project.change(&change) {
            Ok((back, differs)) => {
                assert_eq!(differs, project != before);
                assert!(back.meets(&change) && change.heap() > 0);
                backs.push(back);
                swapped += count;
            }
            Err(why) => {
                assert!(why.to_string().contains("not at") || why.to_string().contains(" now: "));
                assert!(project == before);
                refused += 1;
            }
        }
    }
    assert!(refused > 100, "{refused}");
    backs.into_iter().rev().for_each(|back| {
        project.apply(back).unwrap();
    });
    assert!(project == begin);
}

/// One change of pieces is about those pieces and no others, unless they move.
#[test]
fn only_changes_of_the_same_pieces_meet() {
    let mut random = Random::new(1);
    let at = Place::Data(DataId::default());
    let mut parts = |indices: &[i64], grows: bool| {
        let swap = |index: &i64| Swap {
            index: *index,
            from: (!grows).then(|| random.any()),
            to: Some(random.any()),
            ..Swap::default()
        };
        let swaps = indices.iter().map(swap).collect();
        Change::Parts { at, swaps }
    };
    let (a, b) = (parts(&[1, 4], false), parts(&[2, 3], false));
    let (both, longer) = (parts(&[3, 4], false), parts(&[9], true));
    let set = |name| Change::Set {
        at,
        path: vec![Step::Field(name)],
        to: None,
    };
    for (one, other, meet) in [
        (&a, &a, true),
        (&a, &b, false),
        (&a, &both, true),
        (&b, &both, true),
        (&a, &longer, true),
        (&a, &set("name"), false),
        (&a, &set("parts"), true),
        (&a, &Change::Delete { at }, true),
    ] {
        assert_eq!(one.meets(other), meet, "{one:?} {other:?}");
        assert_eq!(other.meets(one), meet, "{one:?} {other:?}");
    }
    let Change::Parts { swaps, .. } = a.clone() else {
        panic!()
    };
    let other = Place::Data(random.any());
    assert!(!a.meets(&Change::Parts { at: other, swaps }));
}

#[test]
fn the_end_of_a_row_is_known_whatever_is_done() {
    let mut random = Random {
        state: 7,
        unknown: false,
    };
    let mut project = some_project(7, false);
    let scene = SceneId::default();
    let mut backs = Vec::new();
    for round in 0..3000 {
        let entity = |random: &mut Random| Entity {
            id: random.any(),
            order: random.any(),
            ..Entity::default()
        };
        let mut ids: Vec<Place> = project
            .entities
            .keys()
            .copied()
            .map(Place::Entity)
            .collect();
        let here = project.placements.iter();
        ids.extend(here.map(|(id, (scene, _))| Place::Placement(*scene, *id)));
        let one = ids[random.below(ids.len())];
        let change = match random.below(6) {
            0 | 1 => {
                let new = entity(&mut random);
                let (at, is) = (Place::Entity(new.id), new.write());
                Change::Create { at, is }
            }
            2 => {
                let (id, order) = (random.any(), random.any());
                let new = Placement {
                    id,
                    order,
                    ..Placement::default()
                };
                let (at, is) = (Place::Placement(scene, id), new.write());
                Change::Create { at, is }
            }
            3 => Change::Delete { at: one },
            4 => Change::Set {
                at: one,
                path: vec![Step::Field("order")],
                to: Some(random.any::<Order>().write()),
            },
            _ => match backs.pop() {
                Some(back) => back,
                None => continue,
            },
        };
        // What was done since can have made it impossible.
        backs.extend(project.apply(change).ok());
        let last = project.entities.values().map(|is| is.order.clone()).max();
        assert_eq!(project.end(None).cloned(), last, "{round}");
        let here = project.placements.values().filter(|(is, _)| *is == scene);
        let last = here.map(|(_, is)| is.order.clone()).max();
        assert_eq!(project.end(Some(scene)).cloned(), last, "{round}");
        if ids.len() < 4 {
            backs.clear();
        }
    }
}

#[test]
fn what_was_worked_out_is_forgotten_as_soon_as_it_can_be_wrong() {
    let mut names: Names<Value<f64>> = Names::default();
    let count = |names: &Names<_>| names.remember(|| names.len(), usize::clone);
    assert_eq!(count(&names), 0);
    names.insert("a".into(), Value::Fixed(1.0));
    assert_eq!(count(&names), 1);
    // The second question is not worked out again, and another kind of answer always is.
    assert_eq!(names.remember(|| 7_usize, usize::clone), 1);
    assert_eq!(names.remember(|| 7_u8, u8::clone), 7);
    names.one("b");
    assert_eq!(count(&names), 2);
    names
        .read(Is::Object(Vec::new()).into(), &mut Vec::new())
        .unwrap();
    assert_eq!(count(&names), 0);
}

#[test]
fn a_step_that_cannot_be_done_says_which_one_it_was() {
    let mut json = Json::from(Is::List(vec![]));
    let said = crate::raise("project", 1, false, &mut json)
        .unwrap_err()
        .why;
    let wanted = "could not go from project/1 to project/2: should be a group in { }";
    assert_eq!(said, wanted);
}

#[test]
fn what_a_newer_version_wrote_can_only_be_read() {
    let mut seen = std::collections::BTreeSet::new();
    let some = (0..9).map(|seed| some_project(seed, false).to_files());
    for whole in std::iter::once(full()).chain(some) {
        for (path, bytes) in &whole {
            let kind = kind_at(path);
            if path.ends_with(".wgsl") || !seen.insert(kind.to_string()) {
                continue;
            }
            let now = format!("{kind}/{}", version_of(kind));
            let text = String::from_utf8(bytes.clone()).unwrap();
            assert!(text.contains(&now), "{path}");
            let why =
                format!("a newer version wrote {path} ({kind}/99, this one reads up to {now}). ");
            // As if only the number were new, and with fields that cannot be read here.
            let newer = text.replacen(&now, &format!("{kind}/99"), 1);
            let strange = newer
                .replace("\"id\"", "\"is\"")
                .replace("\"calc\"", "\"as\"");
            for text in [newer, strange] {
                let mut files = whole.clone();
                files.insert(path.clone(), text.into_bytes());
                let (project, _) = Project::open(&files).unwrap();
                let said = project.read_only().unwrap();
                assert!(said.starts_with(&why), "{said}");
                assert!(said.ends_with(". What you see may differ"), "{said}");
                assert!(
                    project.held.is_empty() && project.to_files() == files,
                    "{path}"
                );
                let one = project.files_at(&[path.clone()].into());
                assert_eq!(one[path].as_ref(), files.get(path));
                let name = &Project::open(&whole).unwrap().0.settings.name;
                assert_eq!(&project.settings.name, name);
            }
        }
    }
    let kinds: Vec<_> = formats().map(|(kind, _)| kind.to_string()).collect();
    assert_eq!(seen, kino_math::set(kinds));

    let mut project = Project::default();
    assert_eq!(project.read_only(), None);
    project.settings.calc = project.settings.calc.with("progress", 99);
    let calc = &project.settings.calc;
    assert_eq!((calc.is("progress"), calc.is("path")), (99, 1));
    assert_eq!(calc.way("progress"), WAYS[1].newest());
    assert_eq!(
        project.read_only().unwrap(),
        "it is made with \"progress\" 99, which is not known here, so positions may differ. \
         What you see may differ"
    );
    // Light moves nothing.
    project.settings.calc = Calc::default().with("light", 7);
    let why = project.read_only().unwrap();
    assert!(why.contains("so its pictures may look different"), "{why}");
}

/// Reads `right`, then `wrong` over it, which is only wrong at its end.
fn stays<T: Field + Default + PartialEq + std::fmt::Debug>(right: &str, wrong: &str, why: &str) {
    let json = |text| Json::read(text, 1).unwrap();
    let (mut is, mut was) = (T::default(), T::default());
    is.anew(json(right), &mut Notes::new()).unwrap();
    was.anew(json(right), &mut Notes::new()).unwrap();
    assert_ne!(is, T::default());
    let problem = is.anew(json(wrong), &mut Notes::new()).unwrap_err();
    assert_eq!((problem.why.as_str(), is), (why, was), "{wrong}");
}

#[test]
fn what_cannot_be_read_changes_nothing() {
    let missing = "is missing";
    let (key, short) = (r#"{"t":1,"v":2}"#, r#"{"t":3}"#);
    stays::<Vec<Key<f64>>>(&format!("[{key}]"), &format!("[{key},{short}]"), missing);
    stays::<Key<f64>>(key, short, missing);
    stays::<Option<Key<f64>>>(key, short, missing);
    let text = "should be a text";
    let (parts, wrong) = (
        r#"{"a":{"name":"A"}}"#,
        r#"{"b":{"name":"B"},"c":{"name":3}}"#,
    );
    stays::<Names<Part>>(parts, wrong, text);
    stays::<Kept<String, Part>>(parts, wrong, text);
    stays::<std::collections::BTreeMap<String, String>>(r#"{"a":"A"}"#, r#"{"b":"B","c":3}"#, text);
}

#[test]
fn of_two_with_one_name_the_last_one_counts() {
    let part = |text| ("a".into(), Json::read(text, 1).unwrap());
    // No text can say that.
    let all = [r#"{"name":"A","kind":"bone"}"#, r#"{"name":"B"}"#].map(part);
    let mut parts = Names::<Part>::default();
    let json = Is::Object(all.into()).into();
    parts.read(json, &mut Notes::new()).unwrap();
    assert_eq!(parts.len(), 1);
    let a = parts.get("a").unwrap();
    assert_eq!((&*a.name, &*a.kind), ("B", "part"));
}

#[test]
fn only_what_has_an_end_can_have_no_beginning() {
    let read = |text| Json::read(text, 1).unwrap().to::<During>();
    // Nobody reads two times `null`, so the last one keeps its number.
    for text in "[1,9] [9,null] [null,9] [-9223372036854775808,null]".split(' ') {
        let mut again = String::new();
        read(text).unwrap().write().write_line(&mut again);
        assert_eq!(again.trim(), text);
    }
    assert!(read("[null,9]").unwrap().never_begins() && read("[null,null]").is_err());
}

/// A project in which there is some of everything, as commands would leave it.
fn all_said(seed: u64) -> Project {
    let (mut project, _) = Project::open(&some_project(seed, false).to_files()).unwrap();
    let all = [Place::Project].into_iter().chain(project.pointing());
    let all: Vec<_> = all.collect();
    for at in &all {
        for name in ["has", "moves"] {
            let path = vec![Step::Field(name)];
            // The others have no such field.
            _ = project.change(&Change::Set {
                at: *at,
                path,
                to: None,
            });
        }
    }
    let all: Vec<_> = all.into_iter().map(|at| (at, true)).collect();
    for change in project.say_files(&all) {
        project.change(&change).unwrap();
    }
    assert_eq!(project.say_files(&all), []);
    project
}

#[test]
fn a_file_that_got_lost_is_missed() {
    let mut kinds = std::collections::BTreeSet::new();
    for seed in 0..30 {
        let files = all_said(seed).to_files();
        let said = |files: &Files| {
            let (project, _) = Project::open(files).unwrap();
            let all = project.broken().iter().map(|one| one.say.clone());
            all.filter(|say| say.contains("is not there: "))
                .collect::<Vec<_>>()
        };
        assert_eq!(said(&files), [""; 0]);
        for path in files.keys() {
            // Such a file is all there is of a record. Without it there is none, as after
            // somebody deleted it.
            let whole = path.ends_with(".json") && !path.contains("/motion/");
            // Of these the record is missing that would say it.
            let alone = path
                .split('/')
                .find(|part| part.contains('_'))
                .is_some_and(|id| {
                    let owner = path.split('/').next().unwrap();
                    let at = files.keys().any(|is| {
                        is.starts_with(&format!("{owner}/{id}"))
                            && is.ends_with(".json")
                            && !is.contains("/motion/")
                    });
                    !at
                });
            if whole || alone || path.ends_with(".wgsl") {
                continue;
            }
            let mut lost = files.clone();
            lost.remove(path);
            let now = said(&lost);
            assert!(
                now.len() == 1 && now[0].contains(path.as_str()),
                "{path}\n{now:?}"
            );
            kinds.insert(kind_at(path).to_string());
        }
    }
    assert!(kinds.len() > 12, "{kinds:?}");
}

/// Whoever reads why a number was refused finds the field by the name that is in it.
#[test]
fn what_is_wrong_with_a_plain_day_is_called_as_it_is_written() {
    let day = crate::PlainDay {
        lux: -1.0,
        toward: [0.0; 3],
        size: 0.0,
        color: [-1.0; 3],
        around: -1.0,
        around_color: [-1.0; 3],
        behind: [-1.0; 3],
        ..crate::PlainDay::default()
    };
    let all = day.wrong();
    assert_eq!(all.len(), 7);
    for (name, is) in all {
        assert!(
            is.say.contains(&format!("\"{name}\"")),
            "{name}: {}",
            is.say
        );
    }
}
