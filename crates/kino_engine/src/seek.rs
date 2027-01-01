//! The answer to `project.find`, see `ask.rs`. All texts are looked through for every question,
//! so nothing that is kept beside the project can be wrong.

use std::ops::Range;

use kino_commands::Refusal;
use kino_commands::others::ProjectFind;
use kino_document::{Anchor, Field, FilmId, Home, Is, Json, Project, Row, RowId, SceneId};
use kino_evaluate::scene_of;

use crate::hangul::{Fits, Plain, Sought};
use crate::outline::{object, or_nothing, text};

/// The kinds in which something is, in the order of those that fit equally well: of what there
/// are few come before that of which there are many.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Film,
    Scene,
    Location,
    Entity,
    Marker,
    Track,
    Sound,
    Shot,
    Camera,
    Placement,
    Line,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Film => "film",
            Self::Scene => "scene",
            Self::Location => "location",
            Self::Entity => "entity",
            Self::Marker => "marker",
            Self::Track => "track",
            Self::Sound => "sound",
            Self::Shot => "shot",
            Self::Camera => "camera",
            Self::Placement => "placement",
            Self::Line => "line",
        }
    }
}

/// How well one fits: whether it is only in a note, how, whether by its words alone, and how long
/// the text is.
type Rank = (bool, Fits, bool, usize);

/// One that fits.
struct Found<'a> {
    rank: Rank,
    kind: Kind,
    id: String,
    name: &'a str,
    scene: Option<SceneId>,
    film: Option<FilmId>,
    field: &'static str,
    text: &'a str,
    at: Vec<Range<usize>>,
}

/// What is typed, as a whole and as its words.
struct Typed {
    whole: Sought,
    words: Vec<Sought>,
}

/// Where in the texts of one thing that is, if it is there.
type Hit<'a> = (Rank, &'static str, &'a str, Vec<Range<usize>>);

impl Typed {
    fn find<'a>(&self, plain: &mut Plain, all: &[(&'static str, &'a str)]) -> Option<Hit<'a>> {
        let mut best: Option<Hit> = None;
        let mut words: Vec<Option<Hit>> = self.words.iter().map(|_| None).collect();
        let put = |best: &mut Option<Hit<'a>>, hit: Hit<'a>| {
            if best.as_ref().is_none_or(|(is, ..)| hit.0 < *is) {
                *best = Some(hit);
            }
        };
        for (field, text) in all.iter().filter(|(_, text)| !text.is_empty()) {
            plain.set(text);
            let late = matches!(*field, "note");
            let rank = |how, parts| (late, how, parts, text.len());
            if let Some((how, at)) = self.whole.find(plain) {
                put(&mut best, (rank(how, false), field, text, vec![at]));
            }
            for (word, best) in self.words.iter().zip(&mut words) {
                if let Some((how, at)) = word.find(plain) {
                    put(best, (rank(how, true), field, text, vec![at]));
                }
            }
        }
        // Each word can be in another text, and the one that fits worst says how well all do.
        let words: Option<Vec<Hit>> = words.into_iter().collect();
        if let Some(words) = words.filter(|words| !words.is_empty()) {
            let worst = words.iter().map(|(rank, ..)| *rank).max()?;
            let (_, field, text, _) = words[0];
            let its = words.into_iter().filter(|(_, of, ..)| *of == field);
            let mut at: Vec<Range<usize>> = its.flat_map(|(.., at)| at).collect();
            kino_math::sort_by(&mut at, |a, b| a.start.cmp(&b.start));
            // Two words can be at the same place.
            at.dedup_by(|next, before| {
                let meets = next.start < before.end;
                if meets {
                    before.end = before.end.max(next.end);
                }
                meets
            });
            put(&mut best, (worst, field, text, at));
        }
        best
    }
}

/// The scene that something in the time of a film goes along with.
fn scene_at(anchor: &Anchor) -> Option<SceneId> {
    let of = anchor.of.as_deref().filter(|_| anchor.to == "scene")?;
    SceneId::parse(of)
}

/// Looks through everything that has a name.
fn look<'a>(project: &'a Project, typed: &Typed, args: &ProjectFind) -> Vec<Found<'a>> {
    let wants = |kind: Kind| {
        let kinds = args.kinds.as_ref();
        kinds.is_none_or(|kinds| kinds.iter().any(|is| is == kind.name()))
    };
    let mut plain = Plain::default();
    let mut all = Vec::new();
    type In = (Option<SceneId>, Option<FilmId>);
    let mut see = |kind: Kind, id: String, within: In, texts: &[(&'static str, &'a str)]| {
        let (scene, film) = within;
        if !wants(kind) || args.scene.is_some_and(|is| scene != Some(is)) {
            return;
        }
        let Some((rank, field, text, at)) = typed.find(&mut plain, texts) else {
            return;
        };
        all.push(Found {
            name: texts.first().map_or("", |(_, name)| name),
            rank,
            kind,
            id,
            scene,
            film,
            field,
            text,
            at,
        });
    };
    for (id, film) in project.films.iter() {
        let within = (None, Some(*id));
        see(Kind::Film, id.to_string(), within, &[("name", &film.name)]);
        for is in &film.audio.tracks {
            let its = [("name", is.name.as_str())];
            see(Kind::Track, is.id.to_string(), within, &its);
        }
    }
    for (id, is) in project.locations.iter() {
        let its = [("name", is.name.as_str())];
        see(Kind::Location, id.to_string(), (None, None), &its);
    }
    for (id, is) in project.entities.iter() {
        let its = [("name", is.name.as_str())];
        see(Kind::Entity, id.to_string(), (None, None), &its);
    }
    // What stands in a group is in a scene of that one, which is called nothing.
    let groups = project.entities.values().flat_map(|is| is.scenes());
    let groups: Vec<SceneId> = groups.map(|(_, scene)| scene).collect();
    for (id, is) in project.scenes.iter().filter(|(id, _)| !groups.contains(id)) {
        let photo = is.sky.photo.as_ref().map_or("", |photo| &photo.name);
        let its = [
            ("name", is.name.as_str()),
            ("number", &is.number),
            ("photo", photo),
        ];
        see(Kind::Scene, id.to_string(), (Some(*id), None), &its);
    }
    for (id, (film, is)) in project.shots.iter() {
        let within = (scene_of(project, is), Some(*film));
        let its = [
            ("name", is.name.as_str()),
            ("number", &is.number),
            ("note", &is.note),
        ];
        see(Kind::Shot, id.to_string(), within, &its);
    }
    for (id, (scene, is)) in project.placements.iter() {
        let entity = project.entities.get(&is.entity);
        let films = entity.is_some_and(|entity| entity.camera().is_some());
        let kind = if films { Kind::Camera } else { Kind::Placement };
        let its = entity.map_or("", |entity| &entity.name);
        let label = is.label.as_deref().unwrap_or(its);
        let texts = [
            ("name", label),
            ("entity", if label == its { "" } else { its }),
        ];
        see(kind, id.to_string(), (Some(*scene), None), &texts);
    }
    for (id, (home, row)) in project.rows.iter() {
        let film = match home {
            Home::Film(film) => Some(*film),
            _ => None,
        };
        match (id, row) {
            (RowId::Marker(id), Row::Marker(is)) => {
                let scene = project.marker_in_scene(*id).map(|(scene, _)| scene);
                let its = [("name", is.name.as_str()), ("note", &is.note)];
                see(Kind::Marker, id.to_string(), (scene, film), &its);
            }
            (RowId::Sound(id), Row::Sound(is)) => {
                let its = [("name", is.name.as_str())];
                see(
                    Kind::Sound,
                    id.to_string(),
                    (scene_at(&is.anchor), film),
                    &its,
                );
            }
            (RowId::Line(id), Row::Line(is)) => {
                let says = is.says.0.values().map(|is| ("text", is.text.as_str()));
                let its: Vec<_> = says.chain([("text", is.draft.as_str())]).collect();
                see(Kind::Line, id.to_string(), (None, film), &its);
            }
            _ => {}
        }
    }
    all
}

/// The answer to `project.find`.
pub fn answer_find(project: &Project, args: &ProjectFind) -> Result<Json, Refusal> {
    if let Some(scene) = args.scene
        && !project.scenes.contains_key(&scene)
    {
        return Err(Refusal::unknown(format!("there is no scene {scene}")));
    }
    let typed = Sought::of(&args.text).map(|whole| {
        let words = args.text.split_whitespace().filter_map(Sought::of);
        let words: Vec<Sought> = words.collect();
        let words = if words.len() > 1 { words } else { Vec::new() };
        Typed { whole, words }
    });
    let mut all = typed.map_or(Vec::new(), |typed| look(project, &typed, args));
    // Those that fit equally well stay as they came into the project.
    kino_math::sort_by(&mut all, |a, b| (a.rank, a.kind).cmp(&(b.rank, b.kind)));
    let count = all.len() as i64;
    let most = args.most.map_or(usize::MAX, |most| most as usize);
    let found = all.into_iter().take(most).map(|is| {
        let at = is.at.iter().map(|at| vec![at.start as i64, at.end as i64]);
        object([
            ("id", text(is.id)),
            ("kind", text(is.kind.name())),
            ("name", text(is.name)),
            ("scene", or_nothing(is.scene)),
            ("film", or_nothing(is.film)),
            ("field", text(is.field)),
            ("text", text(is.text)),
            ("at", at.collect::<Vec<_>>().write()),
        ])
    });
    Ok(object([
        ("count", count.write()),
        ("found", Is::List(found.collect()).into()),
    ]))
}
