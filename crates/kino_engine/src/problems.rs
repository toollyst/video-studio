//! What is wrong in a project, for the page and for the command line.

use std::collections::{BTreeMap, BTreeSet};

use kino_assets::paths_of;
use kino_document::{
    Broken, Data, Field, Files, Hash, Held, Is, Json, Piece, Place, Project, Row, RowId, Rule,
    Step, lines_of, wrong_asset,
};
use kino_store::{Why, open_piece, sum};

use crate::engine::pictures::on;
use crate::outline::{object, text};
use crate::sounds::{sound_paths, sound_place};

/// Where everything stood that was broken when the project was opened.
#[derive(Default)]
pub struct Lines(Vec<(Place, Rule, Vec<Step>, u32)>);

impl Lines {
    pub fn of(project: &Project, files: &Files) -> Self {
        let lines = project
            .broken()
            .iter()
            .zip(lines_of(project.broken(), files));
        let lines = lines.map(|(one, line)| (one.at, one.rule, one.path.clone(), line));
        Self(lines.collect())
    }

    /// What is broken by now may be in no file yet, or in another line.
    fn line(&self, one: &Broken) -> Option<u32> {
        // They are in turn, as they are in the project.
        let key = (one.at, one.rule, &one.path);
        let at = self.0.partition_point(|is| (is.0, is.1, &is.2) < key);
        let is = self.0.get(at).filter(|is| (is.0, is.1, &is.2) == key);
        is.map(|is| is.3)
    }
}

/// How many there are.
pub fn count(project: &Project) -> usize {
    project.broken().len() + project.held.len()
}

/// How a record is called where a field in it is set.
pub fn id_of(at: Place) -> String {
    match at {
        Place::Motion(_, id) | Place::WithinMotion(_, id) => format!("{id}/motion"),
        _ => at.id(),
    }
}

fn fix_of(held: &Held) -> &'static str {
    match (held.twin, held.whole) {
        (true, _) => "give it an id of its own in this file, or take the line out",
        (_, true) => "correct this file and open the project again",
        _ => "correct this line in the file and open the project again",
    }
}

fn step(step: &Step) -> Json {
    match step {
        Step::At(at) => (*at as i64).write(),
        Step::Field(name) => text(name),
        Step::Name(name) => text(name),
    }
}

/// The answer to `project.problems`. `wrong` are the files of pictures that are not what they were.
pub fn problems(project: &Project, lines: &Lines, wrong: &[(String, Broken)]) -> Json {
    let held = project.held.iter().map(|one| {
        object([
            ("rule", text(Rule::Read.as_str())),
            ("of", Is::Nothing.into()),
            ("path", Is::List(Vec::new()).into()),
            ("say", text(&one.say)),
            ("fix", text(fix_of(one))),
            ("with", Is::List(Vec::new()).into()),
            ("file", text(&one.file)),
            ("line", one.line.write()),
            ("stops", true.write()),
            ("text", text(String::from_utf8_lossy(&one.bytes))),
        ])
    });
    let broken = project.broken().iter();
    let broken = broken.map(|one| (one.at.file(), lines.line(one), one));
    // Whoever chooses one says which by its number, so what comes later goes behind the others.
    let wrong = wrong.iter().map(|(file, one)| (file.clone(), Some(1), one));
    let broken = broken.chain(wrong).map(|(file, line, one)| {
        let with = one.with.iter().map(|at| text(id_of(*at)));
        object([
            ("rule", text(one.rule.as_str())),
            ("of", text(id_of(one.at))),
            ("path", Is::List(one.path.iter().map(step).collect()).into()),
            ("say", text(&one.say)),
            ("fix", text(&one.fix)),
            ("with", Is::List(with.collect()).into()),
            ("file", text(file)),
            ("line", line.write()),
            ("stops", one.stops.write()),
        ])
    });
    let all = Is::List(held.chain(broken).collect());
    object([("problems", all.into())])
}

/// Everything that is wrong in a project, and how many that are, for people:
///
/// ```text
/// scenes/sc_…/motion/pl_….json, line 14: V-04 the point "door" of "Robot" is at 1.200s, …
///   fix: give it a time of 1.501s or later, or take its time away
/// problems: 1
/// ```
///
/// The assets come one after another, each with its path in the project. They have to be all of
/// them, because a picture without its file is wrong too.
#[must_use]
pub fn check(
    project: &Project,
    files: &Files,
    assets: impl Iterator<Item = (String, Vec<u8>)>,
) -> (String, usize) {
    let one = |file: &str, line, rule: Rule, say: &str, fix: &str| {
        let rule = rule.as_str();
        let text = format!("{file}, line {line}: {rule} {say}\n  fix: {fix}\n");
        (file.to_string(), line, text)
    };
    let held = project.held.iter();
    let mut all: Vec<_> = held
        .map(|is| one(&is.file, is.line, Rule::Read, &is.say, fix_of(is)))
        .collect();
    // The pieces of data by their files, each with whose it is and which of them, from 1 on.
    let mut pieces: BTreeMap<String, Vec<(&Data, usize, &Piece)>> = BTreeMap::new();
    for data in project.data.values() {
        for (piece, at) in data.parts.iter().zip(1..) {
            let of = pieces.entry(piece.hash.path()).or_default();
            of.push((data, at, piece));
        }
    }
    let mut lines = BTreeMap::new();
    let mut look = |all_of: Vec<(&Data, usize, &Piece)>, bytes: Option<&[u8]>| {
        for (data, at, piece) in all_of {
            let Err(why) = open_piece(bytes, piece) else {
                continue;
            };
            let (path, name) = (Place::Data(data.id).file(), &data.name);
            let (say, fix) = match why.why {
                // Then the rules have said it already.
                Why::Length(_) if !piece.full.is_multiple_of(data.item) => continue,
                Why::Length(is) => {
                    let full = piece.full;
                    let to = is.map_or(String::new(), |is| format!(" to {is}"));
                    (
                        format!(
                            "piece {at} of \"{name}\" is whole, but not {full} bytes come out of it"
                        ),
                        format!("correct its \"full\"{to}"),
                    )
                }
                _ => (
                    format!("piece {at} of \"{name}\" cannot be read: {why}"),
                    "put the file back from a copy of the project".to_string(),
                ),
            };
            let text = files.get(&path).map_or(&[][..], Vec::as_slice);
            let lines = lines.entry(data.id).or_insert_with(|| hashes_of(text));
            let line = lines.get(&piece.hash).copied().unwrap_or(1);
            all.push(one(&path, line, Rule::Asset, &say, &fix));
        }
    };
    let mut wrong = Vec::new();
    let mut there = BTreeSet::new();
    for (path, bytes) in assets {
        // Whose piece it is has said what is wrong with it.
        if let Some(whose) = pieces.remove(&path) {
            look(whose, Some(&bytes));
        } else {
            wrong.extend(wrong_asset(&path, &sum(&bytes)).map(|is| (path.clone(), is)));
        }
        there.insert(path);
    }
    pieces.into_values().for_each(|missing| look(missing, None));
    let wrong = wrong.iter();
    all.extend(wrong.map(|(path, is)| one(path, 1, is.rule, &is.say, &is.fix)));
    let mut broken = project.broken().to_vec();
    let mut told = BTreeSet::new();
    for on in on(project) {
        let asset = &on.file.asset;
        if paths_of(asset).iter().any(|path| there.contains(path)) || !told.insert(asset.clone()) {
            continue;
        }
        let place = paths_of(asset)[0].replace(".png", ".*");
        let say = format!(
            "the picture \"{}\" is not there: {place} is missing",
            on.called()
        );
        let whose = on.whose();
        let fix = format!("put the file back, or take the picture out of the {whose}");
        let is = Broken::new(Rule::There, Place::Project, Vec::new(), say, &fix);
        broken.push(on.broken(is));
    }
    for (home, row) in project.rows.values() {
        let Row::Sound(sound) = row else { continue };
        let is_new = |asset: &&String| Hash::parse(asset).is_some() && !told.contains(*asset);
        let Some(asset) = sound.asset.as_ref().filter(is_new) else {
            continue;
        };
        if sound_paths(asset).iter().any(|path| there.contains(path)) {
            continue;
        }
        told.insert(asset.clone());
        let name = if sound.name.is_empty() {
            "a sound"
        } else {
            &sound.name
        };
        let place = sound_place(asset);
        let say = format!("the file of \"{name}\" is not there: {place} is missing");
        let (at, fix) = (
            Place::Row(*home, RowId::Sound(sound.id)),
            "put it back, or delete the sound",
        );
        broken.push(Broken::new(
            Rule::There,
            at,
            vec![Step::Field("asset")],
            say,
            fix,
        ));
    }
    let broken = broken.iter().zip(lines_of(&broken, files));
    all.extend(broken.map(|(is, line)| one(&is.at.file(), line, is.rule, &is.say, &is.fix)));
    kino_math::sort_by(&mut all, |a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    let count = all.len();
    let text: String = all.into_iter().map(|(.., text)| text).collect();
    (format!("{text}problems: {count}\n"), count)
}

/// The first line of a file on which every hash in it is.
fn hashes_of(text: &[u8]) -> BTreeMap<Hash, u32> {
    let mut all = BTreeMap::new();
    for (line, at) in text.split(|byte| *byte == b'\n').zip(1..) {
        let texts = line.split(|byte| *byte == b'"');
        for hash in texts.filter_map(|is| Hash::parse(str::from_utf8(is).ok()?)) {
            all.entry(hash).or_insert(at);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use kino_document::{PlacementId, SceneId};
    use kino_evaluate::{Through, evaluate_scene, evaluate_shot};
    use kino_math::{FrameRate, Time};
    use kino_store::{Folder, look};

    use super::*;

    mod broken {
        include!("../../../tests/broken.rs");
    }
    use broken::{TABLE, changed, changes};

    /// Where everything in a scene is, and what is not there as it should be.
    type Seen = (BTreeMap<PlacementId, String>, Vec<(PlacementId, String)>);

    fn seen(project: &Project, scene: SceneId) -> Seen {
        let at = |flicks: i64| Time::from_flicks(flicks);
        let mut all = BTreeMap::<_, String>::new();
        let mut left_out = Vec::new();
        for t in [0, 917_280_000, 1_905_120_000].map(at) {
            let is = evaluate_scene(project, scene, Through::Camera(None), t);
            for thing in is.moment.all() {
                let place = format!("{:?}", thing.place);
                assert!(!place.contains("NaN") && !place.contains("inf"), "{place}");
                *all.entry(is.numbers[thing.number as usize]).or_default() += &place;
            }
            left_out = is.left_out;
        }
        (all, left_out)
    }

    /// It is not drawn, or stands still, and says why. All others are where they were.
    #[test]
    fn only_what_is_broken_stops() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/projects/every-field");
        let fine = look(&Folder::new(&folder)).unwrap().project;
        let rate = FrameRate::new(24, 1).unwrap();
        let mut stopped = [0; 3];
        for line in TABLE.lines() {
            let mut project = fine.clone();
            for change in changes(&fine, &changed(line)) {
                project.apply(change).unwrap();
            }
            project.check();
            let stops = |at| project.stops(at).map(|one| one.say.clone());
            for scene in project.scenes.keys() {
                let (was, _) = seen(&fine, *scene);
                let (now, left_out) = seen(&project, *scene);
                for (id, (in_scene, placement)) in &project.placements {
                    if in_scene != scene {
                        continue;
                    }
                    let own = stops(Place::Placement(*scene, *id));
                    let motion = stops(Place::Motion(*scene, *id));
                    let why = own.as_ref().or(motion.as_ref());
                    // Whatever follows one that is not calculated goes where it would without.
                    let motion = project.motions.get(&(*scene, *id));
                    let layers = motion.into_iter().flat_map(|motion| motion.layers());
                    let follow =
                        layers.filter_map(|layer| layer.position.as_ref()?.follow.as_ref());
                    let mut targets = follow.filter_map(|follow| follow.target.placement);
                    let is_alone = targets.any(|id| {
                        stops(Place::Placement(*scene, id)).is_some()
                            || stops(Place::Motion(*scene, id)).is_some()
                    });
                    let same = project.placements[id] == fine.placements[id]
                        && project.entities.get(&placement.entity)
                            == fine.entities.get(&placement.entity);
                    match why {
                        Some(why) => {
                            assert!(
                                left_out.contains(&(*id, why.clone())),
                                "{line}: {left_out:?}"
                            );
                            assert!(own.is_none() || !now.contains_key(id), "{line}");
                            stopped[usize::from(own.is_none())] += 1;
                        }
                        None if same && !is_alone => assert_eq!(now.get(id), was.get(id), "{line}"),
                        None => {}
                    }
                }
            }
            for (id, (film, _)) in &project.shots {
                let shown = |of: &Project| evaluate_shot(of, *id, rate, 3, 0.0).unwrap();
                let nothing = shown(&project).nothing;
                if let Some(why) = stops(Place::Shot(*film, *id)) {
                    assert_eq!(nothing, Some(why), "{line}");
                    stopped[2] += 1;
                } else if project.shots[id] == fine.shots[id] && project.broken().len() < 2 {
                    assert_eq!(nothing, shown(&fine).nothing, "{line}");
                }
            }
        }
        assert!(stopped.iter().all(|count| *count > 5), "{stopped:?}");
    }

    /// Somebody left out a comma in the entity that thousands stand for, and others go along
    /// with each other. The rest can still be worked with: four times as many of all of them take
    /// about four times as long, and not sixteen times.
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn very_many_problems_do_not_make_it_slow() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/projects/two-shots");
        let fine = look(&Folder::new(&folder)).unwrap().files;
        let path = fine.keys().find(|path| path.ends_with("placements.jsonl"));
        let path = path.unwrap();
        let best = |many: usize| {
            let mut files = fine.clone();
            let bad = "entities/en_00000000000000000000000001.json";
            files.insert(bad.into(), b"{\"format\":\"entity/1\" \"id\":1}".to_vec());
            let id = |n: usize| format!("pl_{n:026}");
            let lines = files.get_mut(path).unwrap();
            for n in 0..3 * many {
                let parent = format!(r#","parent":{{"placement":"{}"}}"#, id(n ^ 1));
                let (entity, parent) = match n / many {
                    0 => ("en_00000000000000000000000001", ""),
                    1 => ("en_01kdvdna05e008000000000005", &*parent),
                    _ => ("en_01kdvdna05e008000000000005", ""),
                };
                let id = id(n);
                let line = format!(r#"{{"id":"{id}","entity":"{entity}","order":"a0"{parent}}}"#);
                lines.extend(line.bytes().chain(*b"\n"));
            }
            let mut project = Project::open(&files).unwrap().0;
            assert_eq!(
                (project.broken().len(), project.held.len()),
                (many + many / 2, 1)
            );
            let lines = Lines::of(&project, &files);
            let scene = project.placements.values().next().unwrap().0;
            let (mut history, mut drag) = (Default::default(), Default::default());
            let mut best = [std::time::Duration::MAX; 3];
            for n in 0..5 {
                let start = std::time::Instant::now();
                let mut took = |i: usize, start: std::time::Instant| {
                    best[i] = best[i].min(start.elapsed());
                    std::time::Instant::now()
                };
                let command = format!(
                    r#"{{"name":"placement.move","by":"pe_me","args":{{"placement":"{}","p":[{n},2,3]}}}}"#,
                    id(3 * many - 1)
                );
                let said = crate::answer::answer(&mut project, &mut history, &mut drag, &command);
                let start = took(0, start);
                let time = Time::from_flicks(0);
                let is = evaluate_scene(&project, scene, Through::Camera(None), time);
                let start = took(1, start);
                let all = problems(&project, &lines, &[]);
                took(2, start);
                assert!(said.starts_with(r#"{"changed""#), "{said:.300}");
                assert_eq!(is.left_out.len(), 2 * many);
                let Some(Is::List(all)) = all.get("problems").map(|all| &all.is) else {
                    panic!()
                };
                assert!(
                    all.iter()
                        .all(|one| one.get("line").unwrap().is != Is::Nothing)
                );
            }
            best
        };
        // Other programs only ever make it slower, and what takes longer is hardly ever left
        // alone by them. So the fastest counts, and there are more tries when it is too slow.
        let mut took = [[std::time::Duration::MAX; 3]; 2];
        let fast = (0..8).any(|_| {
            for (took, now) in took.iter_mut().zip([best(1_000), best(4_000)]) {
                *took = std::array::from_fn(|i| took[i].min(now[i]));
            }
            println!("{took:?}");
            (0..3).all(|i| took[1][i] < took[0][i] * 9)
        });
        assert!(fast, "{took:?}");
    }

    /// All pieces of large data are gone. Each is said with its own line, and four times as many
    /// take about four times as long, and not sixteen times.
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn very_many_missing_pieces_do_not_make_it_slow() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/projects/two-shots");
        let fine = look(&Folder::new(&folder)).unwrap().files;
        let took = |many: usize| {
            let id = "da_00000000000000000000000001";
            let piece = |n| format!(r#"{{"hash":"{n:064x}","bytes":2,"full":1}}"#);
            let parts: Vec<_> = (0..many).map(piece).collect();
            let parts = parts.join(",\n");
            let text = format!("{{\"format\":\"data/1\",\"id\":\"{id}\",\"parts\":[\n{parts}\n]}}");
            let mut files = fine.clone();
            files.insert(format!("data/{id}.json"), text.into_bytes());
            let project = Project::open(&files).unwrap().0;
            let start = std::time::Instant::now();
            let (text, count) = check(&project, &files, std::iter::empty());
            let took = start.elapsed();
            assert_eq!(count, many);
            for (line, at) in text.lines().step_by(2).zip(1..=many) {
                let begin = format!("data/{id}.json, line {}: V-09 piece {at} of ", at + 1);
                assert!(line.starts_with(&begin), "{line}");
            }
            took
        };
        // As above, the fastest counts.
        let mut best = [std::time::Duration::MAX; 2];
        let fast = (0..8).any(|_| {
            best = [best[0].min(took(4_000)), best[1].min(took(16_000))];
            println!("{best:?}");
            let half = std::time::Duration::from_millis(500);
            best[1] < best[0] * 8 && (cfg!(debug_assertions) || best[1] < half)
        });
        assert!(fast, "{best:?}");
    }
}
