//! Questions about a project. They change nothing and leave no step to take back.

use std::cell::RefCell;

use kino_commands::others::{
    AmountRead, BodiesThere, ClockOf, Convert, CornersOf, Explain, ExplainRig, ExposureOf,
    FacingOf, FieldsOf, FilmAt, FilmWhere, FocusOf, FogOf, FollowOf, FramesAt, FramesOf, Gimbal,
    LandingOf, LayersOf, LegsOf, LensOf, MarkersOf, MaterialNotDrawn, MaterialValues, MeshOf,
    OverTime, PathOf, Pick, PlanOf, ProjectFind, SceneEnd, SkyOf, SnapOf, SoundsOf, StepOf,
    TimeEffect, TimeRead, TimelineCurves, TimelineRows, TryAs, TryCalc, TurningOf, Under, WhereIs,
    WordsMissing, WorldOf,
};
use kino_commands::{Args, History, Refusal, early_of, other_calc, tidy};
use kino_document::{
    Broken, Color, Field, Files, Home, Is, Json, LayerId, Place, Placement, PlacementId, Project,
    Remark, SceneId, ShotId, Value, WAYS,
};
use kino_evaluate::{
    Differs, Frame, Kept, Looks, Picture, SceneMoment, Through, Where, covered, differs, layer_of,
    layers_now, that_faces,
};
use kino_gpu::Pass;
use kino_math::{Time, color::Space};
use kino_session::Play;

use crate::answer::{line, refused};
use crate::clock::{answer_clock, clock_of, seen};
use crate::curves::answer_curves;
use crate::engine::pictures::State;
use crate::engine::play;
use crate::film;
use crate::follow::follow_of;
use crate::keys::{explain, gimbal, over_time};
use crate::landing::{answer_landing, answer_snap, answer_step};
use crate::legs::legs;
use crate::lens::{answer_exposure, answer_focus, answer_lens};
use crate::markers::{answer_markers, marker_of};
use crate::material::{answer_not_drawn, answer_values};
use crate::mesh::{answer_bodies, answer_mesh};
use crate::outline::{object, or_nothing, outline, text};
use crate::pick::{answer_pick, answer_plan, under};
use crate::problems::{Lines, id_of, problems};
use crate::rig::explain_rig;
use crate::rows;
use crate::seek::answer_find;
use crate::sky::{answer_corners, answer_fog, answer_sky, answer_world};
use crate::sounds::answer_sounds;

/// What is not in a picture because it could not be calculated, and why.
pub type LeftOut = Vec<(PlacementId, String)>;

/// What can be asked about besides the project itself.
pub struct Around<'a> {
    pub history: &'a History,
    /// What was found when the project was opened.
    pub remarks: &'a [Remark],
    /// Where that was which was broken then.
    pub lines: &'a Lines,
    /// The files that are not what they were, as far as somebody has read them.
    pub wrong: &'a dyn Fn(&Project) -> Vec<(String, Broken)>,
    /// The name of the graphics card and the longest side of a picture.
    pub card: &'a dyn Fn() -> (String, u32, bool),
    pub play: &'a Play,
    /// What is on screen, see `engine/views.rs`.
    pub views: &'a dyn Fn(&Project) -> Json,
    /// What the big picture is made of. The next one is measured then.
    pub passes: &'a dyn Fn() -> Vec<Pass>,
    /// How far a picture is, which is needed from then on.
    pub picture: &'a dyn Fn(&Picture) -> State,
    pub kept: &'a RefCell<Kept>,
}

/// Answers a question. Lengths are in metres, `facing` has length 1, `speed` is in metres per
/// second and `t` in flicks. `in` is what something goes along with: a place in that is at `p`
/// and as many times each of its `axes` in the world.
///
/// ```json
/// {"name":"where", "args":{"placement":"pl_…", "t":1411200000}}
/// {"p":[0,0.7,2], "facing":[0.98,0,-0.2], "speed":5.265, "in":null}
/// {"refused":{"code":"unknownId", "say":"there is no placement pl_…"}}
///
/// {"name":"where", "args":{"placements":["pl_…","pl_…"], "t":1411200000}}
/// {"all":[{"p":[0,0.7,2], "facing":[0.98,0,-0.2], "speed":5.265}, {"refused":{}}]}
///
/// {"name":"motion.path", "args":{"placements":["pl_…"]}}
/// {"paths":[{"points":[{"id":"pt_…", "name":"Crossing", "p":[0,0.7,2], "t":1411200000, "own":1411200000,
///                       "shape":"auto", "in":[-1,0,0], "out":[1,0,0.2]}],
///            "line":[[-10,0.7,0],[-9.4,0.7,0.1]]}]}
///
/// {"name":"motion.legs", "args":{"placement":"pl_…"}}
/// {"points":[{"id":"pt_…", "name":"Crossing", "t":1411200000, "own":1411200000, "passes":null, "stay":0,
///             "arrive":13.9, "leave":"auto", "in":13.9, "out":5.2}],
///  "legs":[{"from":"pt_…", "to":"pt_…", "meters":44, "time":2257920000, "speed":13.75, "kmh":49.5}]}
///
/// {"name":"clock.of", "args":{"placement":"pl_…", "t":1411200000}}
/// {"shift":0, "rate":[1,2], "hold":[{"at":0,"t":0,"len":29400000}],
///  "step":[{"range":null,"every":2,"fps":[24,1]}], "own":690900000}
///
/// {"name":"motion.facing", "args":{"placement":"pl_…"}}
/// {"name":"motion.gimbal", "args":{"placement":"pl_…", "t":0}}
/// {"kind":"at", "along":null, "at":{"target":"pl_…", "part":null}, "targetGone":false}
///
/// {"name":"motion.follow", "args":{"placement":"pl_…", "t":0}}
/// {"now":-1, "always":{"target":"pl_…", …}, "spans":[], "away":6.02, "late":0.3, "why":null}
///
/// {"name":"view.pick", "args":{"film":"fi_…", "n":77, "point":[0.41,0.63], "aspect":1.7778}}
/// {"hits":[{"placement":"pl_…", "at":[1.2,0.9,0.4], "normal":[0,1,0], "distance":3.2, "face":2,
///           "side":"top"}], "t":1411200000, "camera":{}, "path":null}
///
/// {"name":"view.pick", "args":{"film":"fi_…", "n":77, "point":[0.41,0.63], "aspect":1.7778,
///                              "paths":["pl_…"], "open":"pt_…"}}
/// {"hits":[], "t":1411200000, "camera":{},
///  "path":{"is":"line", "placement":"pl_…", "after":"pt_…", "u":0.43, "at":[1.4,0,0.5]}}
///
/// {"name":"view.inBox", "args":{"film":"fi_…", "n":77, "box":[0.2,0.2,0.6,0.5],
///                               "size":[960,540]}}
/// {"placements":["pl_…"]}
///
/// {"name":"under", "args":{"placement":"pl_…", "t":1411200000}}
/// {"at":[0,0,2]}
///
/// {"name":"film.sounds", "args":{"film":"fi_…"}}
///
/// {"name":"film.markers", "args":{"film":"fi_…"}}
/// {"markers":[]}
///
/// {"name":"film.frames", "args":{"film":"fi_…"}}
/// {"fps":[24,1], "length":1764000000, "frames":60,
///  "shots":[{"shot":"sh_…", "start":0, "first":0, "frames":60, "before":0, "jump":null}],
///  "goesOn":1058400000, "lastShotAuto":false}
///
/// {"name":"film.at", "args":{"film":"fi_…", "T":1764000000}}
/// {"shot":"sh_…", "k":0, "scene":"sc_…", "t":1764000000}
///
/// {"name":"film.where", "args":{"film":"fi_…", "scene":"sc_…", "moments":[0,2822400000]}}
/// {"moments":[{"seen":[{"shot":"sh_…", "from":0, "to":0, "frame":0}], "beside":null},
///             {"seen":[], "beside":{"shot":"sh_…", "by":1058400001, "T":3528000000}}]}
///
/// {"name":"scene.end", "args":{"scene":"sc_…"}}
/// {"t":2822400000}
///
/// {"name":"scene.timeEffect", "args":{"scene":"sc_…","t":705600000,"d":1411200000}}
/// {"shots":2, "frames":48, "gone":[]}
///
/// {"name":"timeline.rows", "args":{"film":"fi_…"}}
/// {"rows":[{"placement":"pl_…", "scene":"sc_…", "bars":[[0,1763999999]],
///           "marks":[{"at":0, "shot":"sh_…", "placement":"pl_…", "t":0, "point":"pt_…", "n":1,
///                     "passes":false}], "of":3}],
///  "cameras":null, "first":0, "all":1, "more":0, "used":[]}
///
/// {"name":"timeline.curves", "args":{"film":"fi_…","placement":"pl_…","from":0,"to":1764000000,"columns":2}}
/// {"lanes":[{"field":"at.s", "kind":"numbers", "unit":"",
///            "lines":[{"placement":"pl_…", "shot":"sh_…", "from":0, "to":1763999999, "each":3,
///                      "v":[1,1,1,1.5,1.5,1.5,2,2,2]}],
///            "keys":[{"placement":"pl_…", "shot":"sh_…", "at":0, "t":0, "own":0, "v":[1,1,1],
///                     "shape":"auto", "in":null, "out":{"t":588000000,"v":[0,0,0]}, "slow":1,
///                     "point":null, "side":null, "pace":null, "most":null}], "of":2}]}
///
/// {"name":"time.read", "args":{"text":"705", "as":"film", "film":"fi_…"}}
/// {"t":5086200000, "frame":173, "text":"00:00:07:05"}
///
/// {"name":"amount.read", "args":{"text":"3.2+50cm", "as":"length"}}
/// {"value":3.7}
///
/// {"name":"camera.lens", "args":{"sensor":[36,24], "aspect":1.7777777777777777, "lens":35}}
/// {"lens":35, "used":[36,20.25], "angles":[54.432, 32.269, 61.462]}
///
/// {"name":"camera.exposure", "args":{"camera":"pl_…", "t":0}}
/// {"aperture":2.8, "shutter":180, "iso":800, "filter":9.444, "brighter":0, "keep":true,
///  "ev100":5.556, "scene":15, "ev":15}
///
/// {"name":"scene.sky", "args":{"scene":"sc_…", "t":0}}
/// {"name":"scene.world", "args":{"scene":"sc_…", "t":0}}
/// {"time":64800, "date":"2026-06-21", "haze":1, "clouds":0, "sun":[277.4,17.1], "own":false,
///  "keys":[{"t":0, "time":64800, "haze":null, "clouds":null}]}
///
/// {"name":"view.meter", "args":{"film":"fi_…", "n":0, "size":[480,270]}}
/// {"average":0.171, "stops":-0.074, "over":0, "lit":0.62}
///
/// {"name":"value.fields", "args":{"of":"pl_…/motion", "path":["takes",0]}}
/// {"fields":[{"name":"stars", "is":null, "usual":true, "asleep":true}]}
///
/// {"name":"project.problems"}
/// {"problems":[{"rule":"V-04", "of":"pl_…/motion", "path":["takes",0], "say":"…", "fix":"…",
///               "with":[], "file":"scenes/…", "line":14, "stops":true}]}
///
/// {"name":"project.calc"}
/// {"ways":[{"name":"progress", "title":"…", "is":1, "newest":1, "known":[1], "pictures":false,
///           "shots":[]}]}
///
/// {"name":"project.tryCalc", "args":{"name":"progress", "to":1}}
/// {"far":1.284, "at":{"placement":"pl_…", "scene":"sc_…", "time":1411200000}, "turn":0,
///  "turnAt":null, "moved":4, "of":12}
///
/// {"name":"project.find", "args":{"text":"ㅈㄷㅊ", "scene":"sc_…", "most":20}}
/// {"count":1, "found":[{"id":"pl_…", "kind":"placement", "name":"빨간 자동차", "scene":"sc_…",
///                       "film":null, "field":"name", "text":"빨간 자동차", "at":[[3,6]]}]}
///
/// {"name":"project.sleeping"}
/// {"all":[{"of":"pl_…", "path":["states"], "name":"states", "film":null}]}
///
/// {"name":"entity.bodies", "args":{}}
/// {"name":"entity.mesh", "args":{"entity":"en_…"}}
/// {"points":8, "faces":6, "triangles":12, "parts":0, "uvs":1, "size":[1,1,1]}
///
/// {"name":"words.missing", "args":{"language":"en"}}
/// {"all":100, "missing":1, "single":0, "where":[{"of":"li_…", "path":["says"]}]}
///
/// {"name":"engine.card"}
/// {"name":"…", "side":8192, "software":false}
///
/// {"name":"color.convert", "args":{"color":{"space":"srgb","v":[1,0,0]}, "to":"p3"}}
/// {"color":{"space":"p3","v":[0.917488,0.200287,0.138561]}, "srgb":[1,0,0]}
/// ```
///
/// Several placements are answered in the order they came, and one that cannot be is
/// `refused` in its place. `line` is the way through the points, and a point without a `t` only
/// bends it. What is seen at a point of a picture comes the nearest first, with where the
/// picture shows it, the moment of the scene and the camera as in `film.rs`. Instead of a film
/// and `n`, `view.pick` takes `scene`, `t`, and `camera` or `view`. Of the `paths` it says what a
/// hand would take there: a handle of the point `open`, or a point, or the line. `view.inBox` is
/// answered by `Engine::ask_drawn`, as `shot.seen`, `view.meter` and `shot.compareCalc` are: of all that is `covered` it knows only when that is asked for.
/// `under` is about
/// the place on which something stands, and has `null` when it hangs in the air.
///
/// `side` is how many points a picture can have on its longer side. A color that does not fit
/// into the other space is cut off, and `srgb` is what the color looks like. With `linear` and
/// `acescg` it can be brighter than 1, but not when `surface` is true, because no thing sends
/// back more light than it gets. The answer to
/// `project.outline` is in `outline.rs`, those about surfaces are in `material.rs`, those about values that change with time in `keys.rs`, that to `play.state` in `engine/play.rs`, that to
/// `engine.views` in `engine/views.rs`, and `kino_commands::History::ask` has those about what
/// was done.
pub fn ask(project: &Project, around: &Around, question: &str) -> String {
    line(&answer(project, around, question).unwrap_or_else(refused))
}

fn answer(project: &Project, around: &Around, question: &str) -> Result<Json, Refusal> {
    let (name, args) = read(question)?;
    match name.as_str() {
        "where" => answer_where(project, around.kept, WhereIs::read(args)?),
        "motion.path" => {
            let PathOf { placements, into } = PathOf::read(args)?;
            let path = |id| path(project, &mut around.kept.borrow_mut(), id, into);
            let all = for_each(project, placements, path);
            Ok(object([("paths", all)]))
        }
        "motion.legs" => {
            let LegsOf {
                placement: id,
                into,
            } = LegsOf::read(args)?;
            there(project, id)?;
            legs(project, id, into).map_err(Refusal::bad)
        }
        "motion.facing" => {
            let FacingOf {
                placement: id,
                t,
                into,
            } = FacingOf::read(args)?;
            let clock = clock_of(project, id)?;
            Ok(facing(project, id, t.map(|t| clock.own(t)), into))
        }
        "motion.follow" => follow_of(project, around.kept, FollowOf::read(args)?),
        "motion.layers" => {
            let LayersOf { placement: id, t } = LayersOf::read(args)?;
            Ok(layers(project, id, clock_of(project, id)?.own(t)))
        }
        "clock.of" => answer_clock(project, ClockOf::read(args)?),
        "camera.explain" => explain_rig(project, around.kept, ExplainRig::read(args)?),
        "motion.gimbal" => gimbal(project, Gimbal::read(args)?),
        "placement.turning" => kino_commands::turning(project, TurningOf::read(args)?),
        "motion.tryAs" => kino_commands::try_as(project, TryAs::read(args)?),
        "value.explain" => explain(project, Explain::read(args)?),
        "value.overTime" => over_time(project, around, OverTime::read(args)?),
        "view.pick" => answer_pick(project, around.kept, Pick::read(args)?),
        "view.plan" => answer_plan(project, around.kept, PlanOf::read(args)?),
        "view.landing" => answer_landing(project, around.kept, LandingOf::read(args)?),
        "view.step" => answer_step(project, around.kept, StepOf::read(args)?),
        "view.snap" => answer_snap(project, around.kept, SnapOf::read(args)?),
        // They take pictures that have to be drawn first, see `Engine::ask_drawn`.
        "view.inBox" | "shot.seen" | "view.meter" | "shot.compareCalc" => {
            Err(Refusal::bad("the answer to that has to be waited for"))
        }
        "under" => {
            let Under { placement: id, t } = Under::read(args)?;
            there(project, id)?;
            let scene = project.placements[&id].0;
            let mut kept = around.kept.borrow_mut();
            let through = Through::Camera(None);
            let is = kept.unlit(|kept| kept.evaluate_scene(project, scene, through, t));
            let at = under(&mut kept, project, (scene, &is), id);
            Ok(object([("at", at.write())]))
        }
        "film.frames" => film::answer_frames(project, FramesOf::read(args)?.film),
        "film.at" => rows::answer_at(project, &FilmAt::read(args)?),
        "film.where" => rows::answer_where(project, &FilmWhere::read(args)?),
        "scene.end" => rows::answer_end(project, &SceneEnd::read(args)?),
        "scene.timeEffect" => kino_commands::time_effect(project, TimeEffect::read(args)?),
        "timeline.rows" => rows::answer_rows(project, TimelineRows::read(args)?),
        "timeline.curves" => answer_curves(project, &TimelineCurves::read(args)?),
        "film.framesAt" => film::answer_frames_at(project, &FramesAt::read(args)?),
        "film.sounds" => answer_sounds(project, SoundsOf::read(args)?.film),
        "film.markers" => answer_markers(project, MarkersOf::read(args)?.film),
        "time.read" => film::read_time(project, TimeRead::read(args)?),
        "amount.read" => film::read_amount(project, AmountRead::read(args)?),
        "camera.lens" => answer_lens(project, LensOf::read(args)?),
        "scene.sky" => answer_sky(project, around, &SkyOf::read(args)?),
        "scene.world" => answer_world(project, &WorldOf::read(args)?),
        "scene.corners" => answer_corners(project, &CornersOf::read(args)?),
        "scene.fog" => answer_fog(project, &FogOf::read(args)?),
        "camera.focus" => answer_focus(project, &FocusOf::read(args)?),
        "camera.exposure" => answer_exposure(project, &ExposureOf::read(args)?),
        "history.list" | "history.size" => around.history.ask(project, &name, args),
        "project.outline" => {
            args.end()?;
            Ok(outline(project, around.remarks))
        }
        "project.calc" => {
            args.end()?;
            let ways = WAYS.iter().map(|way| {
                let own = project.shots.values().filter_map(|(_, shot)| {
                    let mut all = shot.calc.all().into_iter();
                    let (_, is) = all.find(|(name, _)| *name == way.name)?;
                    Some(object([("shot", shot.id.write()), ("is", is?.write())]))
                });
                object([
                    ("name", text(way.name)),
                    ("title", text(way.title[1])),
                    ("is", project.settings.calc.is(way.name).write()),
                    ("newest", way.newest().write()),
                    ("known", way.knows.to_vec().write()),
                    ("pictures", way.pictures.write()),
                    ("shots", Is::List(own.collect()).into()),
                ])
            });
            Ok(object([("ways", Is::List(ways.collect()).into())]))
        }
        "project.tryCalc" => {
            let TryCalc { name, to } = TryCalc::read(args)?;
            let mut other = project.clone();
            other.settings.calc = other_calc(project, &name, to)?;
            Ok(how_different(&differs(project, &other)))
        }
        "value.fields" => {
            let FieldsOf { of, path } = FieldsOf::read(args)?;
            let place = project.place(&of);
            let place = place.ok_or_else(|| Refusal::unknown(format!("there is no {of}")))?;
            let all = project.inside(place, &path.unwrap_or_default())?;
            let all = all.into_iter().map(|one| {
                object([
                    ("name", text(one.name)),
                    ("is", one.is.write()),
                    ("usual", one.is.is_none().write()),
                    ("asleep", one.asleep.write()),
                ])
            });
            Ok(object([("fields", Is::List(all.collect()).into())]))
        }
        "project.problems" => {
            args.end()?;
            Ok(problems(project, around.lines, &(around.wrong)(project)))
        }
        "project.find" => answer_find(project, &ProjectFind::read(args)?),
        "project.sleeping" => {
            args.end()?;
            Ok(sleeping(project))
        }
        "words.missing" => {
            let language = WordsMissing::read(args)?.language;
            if language.trim().is_empty() {
                return Err(Refusal::bad("\"language\" is empty"));
            }
            let are = project.words(&language);
            let places = are.missing.iter();
            let places =
                places.map(|(at, path)| object([("of", text(at.id())), ("path", path.write())]));
            Ok(object([
                ("all", number(are.all)),
                ("missing", number(are.missing.len())),
                ("single", number(are.single)),
                ("where", Is::List(places.collect()).into()),
            ]))
        }
        "material.values" => answer_values(project, around, MaterialValues::read(args)?),
        "material.notDrawn" => answer_not_drawn(project, around, MaterialNotDrawn::read(args)?),
        "entity.bodies" => {
            BodiesThere::read(args)?;
            Ok(answer_bodies())
        }
        "entity.mesh" => {
            let MeshOf { entity, part } = MeshOf::read(args)?;
            answer_mesh(project, entity, part.as_deref())
        }
        "play.state" => {
            args.end()?;
            Ok(play::state(around.play, None))
        }
        "color.convert" => convert(Convert::read(args)?),
        "engine.card" => {
            args.end()?;
            let (name, side, software) = (around.card)();
            let software = ("software", software.write());
            Ok(object([
                ("name", text(name)),
                ("side", side.write()),
                software,
            ]))
        }
        "engine.views" => {
            args.end()?;
            Ok((around.views)(project))
        }
        "engine.passes" => {
            args.end()?;
            let all = (around.passes)().into_iter().map(|pass| {
                object([
                    ("name", text(pass.name)),
                    ("draws", (pass.draws as i64).write()),
                    ("ms", pass.ms.map_or(Is::Nothing.into(), |ms| ms.write())),
                ])
            });
            Ok(Is::List(all.collect()).into())
        }
        _ => {
            let there = "where, motion.path, motion.legs, motion.facing, motion.follow, motion.layers, motion.gimbal, placement.turning, motion.tryAs, clock.of, camera.explain, view.pick, view.inBox, view.meter, shot.seen, under, film.frames, film.at, film.where, scene.end, scene.timeEffect, timeline.rows, timeline.curves, film.framesAt, film.sounds, film.markers, time.read, amount.read, camera.lens, camera.exposure, scene.sky, scene.world, history.list, \
                         history.size, project.outline, project.calc, project.tryCalc, project.problems, project.find, project.sleeping, value.fields, value.explain, value.overTime, \
                         material.values, material.notDrawn, entity.bodies, entity.mesh, words.missing, play.state, engine.card, engine.views, engine.passes, color.convert";
            let why = format!("there is no question \"{name}\", only {there}");
            Err(Refusal::bad(why))
        }
    }
}

/// What decides which way this one looks.
fn facing(project: &Project, id: PlacementId, own: Option<Time>, into: Option<LayerId>) -> Json {
    let scene = project.placements[&id].0;
    let motion = project.motions.get(&(scene, id));
    let layer = motion.and_then(|motion| layer_of(motion, into));
    let decides = own.and_then(|own| that_faces(project, id, own));
    let covers = own.zip(layer);
    let covers =
        covers.and_then(|(own, layer)| covered(project, id, layer.id, "facing", own, true));
    let (mut along, mut at, mut gone) = (Is::Nothing.into(), Is::Nothing.into(), false);
    let kind = match layer.map_or(Looks::Still, Looks::of) {
        Looks::Still | Looks::Turned(_) => "stand",
        Looks::Along(is) => {
            let early = early_of(project, id, into);
            along = object([
                ("reach", is.reach.write()),
                ("backwards", is.backwards.write()),
                ("tilt", is.tilt.write()),
                ("early", or_nothing(early.map(|(word, _)| word))),
                ("from", early.and_then(|(_, from)| from).write()),
            ]);
            "along"
        }
        Looks::At(is) => {
            let target = is.target.placement;
            let stands_in = |id| project.placements.get(&id).map(|(scene, _)| *scene);
            gone = target.is_some_and(|id| stands_in(id) != Some(scene));
            at = object([
                ("target", or_nothing(target)),
                ("part", or_nothing(is.target.part.as_ref())),
            ]);
            "at"
        }
    };
    object([
        ("kind", text(kind)),
        ("along", along),
        ("at", at),
        ("targetGone", gone.write()),
        ("decides", or_nothing(decides.map(|layer| layer.id))),
        ("coveredBy", or_nothing(covers.map(|layer| layer.id))),
    ])
}

fn how_different(is: &Differs) -> Json {
    let place = |at: Option<Where>| {
        at.map_or(Is::Nothing.into(), |at| {
            object([
                ("placement", text(at.placement)),
                ("scene", text(at.scene)),
                ("time", at.time.write()),
            ])
        })
    };
    object([
        ("far", is.far.write()),
        ("at", place(is.at)),
        ("turn", is.turn.write()),
        ("turnAt", place(is.turn_at)),
        ("moved", number(is.moved)),
        ("of", number(is.of)),
    ])
}

fn sleeping(project: &Project) -> Json {
    let all = project.sleeping().into_iter().map(|(at, path)| {
        let mut names = path.iter().rev().filter_map(|step| step.is.text());
        let name = names.next().unwrap_or(match &at {
            Place::Row(_, id) => id.name(),
            Place::Code(..) => "code",
            Place::Within(..) => "in a group",
            Place::WithinMotion(..) => "motion in a group",
            _ => "",
        });
        let film = match at {
            Place::Film(id) | Place::Shot(id, _) | Place::Row(Home::Film(id), _) => {
                text(id.to_string())
            }
            _ => Is::Nothing.into(),
        };
        let (name, path) = (text(name), path.write());
        object([
            ("of", text(id_of(at))),
            ("path", path),
            ("name", name),
            ("film", film),
        ])
    });
    object([("all", Is::List(all.collect()).into())])
}

fn number(count: usize) -> Json {
    (count as i64).write()
}

/// The name in `{"name":"…", "args":{}}`, and what comes with it.
pub fn read(text: &str) -> Result<(String, Args), Refusal> {
    let mut all = Args::new(Json::read(text, 1)?)?;
    let name = all.take("name")?;
    let args = all.raw("args");
    let args = Args::new(args.unwrap_or_else(|| Is::Object(Vec::new()).into()))?;
    all.end()?;
    Ok((name, args))
}

fn convert(args: Convert) -> Result<Json, Refusal> {
    let (mut json, to) = (args.color, args.to);
    let surface = args.surface.unwrap_or(false);
    let color = Color::of(&json).ok_or_else(|| Refusal::bad("\"color\" cannot be read"))?;
    let space = Space::named(&to);
    let space = space.ok_or_else(|| Refusal::bad(format!("there is no color space \"{to}\"")))?;
    let light = color.space.to_acescg(color.v);
    let is = |space: Space, bright: f64| {
        let v = space.from_acescg(light.map(|x| x * bright));
        let light = space.is_light() && !surface;
        let most = if light { f64::MAX } else { 1.0 };
        v.map(|x| (x.clamp(0.0, most) * 1e6).round() / 1e6).write()
    };
    // Written again only when it has to be, and with all that it says besides.
    if let Is::Object(all) = &mut json.is
        && space != color.space
    {
        for (name, value) in all {
            match name.as_str() {
                "space" => *value = text(&to),
                "v" => *value = is(space, 1.0),
                _ => {}
            }
        }
    }
    let srgb = is(Space::Srgb, color.nits.unwrap_or(100.0) / 100.0);
    Ok(object([("color", json), ("srgb", srgb)]))
}

fn answer_where(project: &Project, kept: &RefCell<Kept>, args: WhereIs) -> Result<Json, Refusal> {
    let within = |is: Frame| object([("p", is.p.write()), ("axes", is.axes().to_vec().write())]);
    let where_one = |id| {
        let stands_in = |scene| {
            project
                .placements
                .get(&id)
                .is_none_or(|(is, _)| *is == scene)
        };
        shows(project, args.shot, stands_in).map_err(|why| why.say)?;
        let mut kept = kept.borrow_mut();
        let (kept, project) = kept.in_shot(project, args.shot);
        let is = kept.whereabouts(project, id, args.t)?;
        Ok(object([
            ("p", is.p.write()),
            ("middle", is.middle.write()),
            ("top", is.top.write()),
            ("facing", is.facing.write()),
            ("speed", is.speed.write()),
            ("in", is.within.map_or(Is::Nothing.into(), within)),
        ]))
    };
    match (args.placement, args.placements) {
        (Some(id), None) => there(project, id).and_then(|()| where_one(id).map_err(Refusal::bad)),
        (None, Some(all)) => Ok(object([("all", for_each(project, all, where_one))])),
        (None, None) => Err(Refusal::bad("\"placement\" is missing")),
        _ => Err(Refusal::bad(
            "either \"placement\" or \"placements\", not both",
        )),
    }
}

/// That there is this shot, if there is to be one, and that it shows the right scene.
pub fn shows(
    project: &Project,
    shot: Option<ShotId>,
    is_right: impl Fn(SceneId) -> bool,
) -> Result<(), Refusal> {
    let Some(id) = shot else {
        return Ok(());
    };
    let shot = project.shots.get(&id);
    let (_, shot) = shot.ok_or_else(|| Refusal::unknown(format!("there is no {id}")))?;
    match shot.scene.is_some_and(is_right) {
        true => Ok(()),
        false => Err(Refusal::bad("the shot shows another scene")),
    }
}

pub fn there(project: &Project, id: PlacementId) -> Result<(), Refusal> {
    let there = project.placements.contains_key(&id).then_some(());
    there.ok_or_else(|| Refusal::unknown(format!("there is no placement {id}")))
}

/// What lies on what at a moment of its own time, the lowest first.
fn layers(project: &Project, id: PlacementId, own: Time) -> Json {
    let all = layers_now(project, id, own).into_iter().map(|now| {
        let is = now.layer;
        object([
            ("id", text(is.id)),
            ("name", text(&is.name)),
            ("from", text(&is.from)),
            ("mode", text(&is.mode)),
            ("addBy", text(&is.add_by)),
            ("weight", now.weight.write()),
            ("weightKeys", matches!(is.weight, Value::Keys(_)).write()),
            ("on", is.on.write()),
            ("solo", is.solo.write()),
            ("locked", is.locked.write()),
            ("fields", is.fields.write()),
            (
                "has",
                now.has
                    .iter()
                    .map(|has| (*has).to_string())
                    .collect::<Vec<_>>()
                    .write(),
            ),
            ("counts", now.counts.write()),
            ("why", or_nothing(now.why)),
        ])
    });
    object([("all", Is::List(all.collect()).into())])
}

/// The answers for these placements in their order, or why there is none.
fn for_each(
    project: &Project,
    ids: Vec<PlacementId>,
    answer: impl Fn(PlacementId) -> Result<Json, String>,
) -> Json {
    let one = |id| there(project, id).and_then(|()| answer(id).map_err(Refusal::bad));
    let all = ids.into_iter().map(|id| one(id).unwrap_or_else(refused));
    Is::List(all.collect()).into()
}

fn path(
    project: &Project,
    kept: &mut Kept,
    id: PlacementId,
    into: Option<LayerId>,
) -> Result<Json, String> {
    let trace = kept.trace(project, id, into);
    let clock = clock_of(project, id).map_err(|refusal| refusal.say)?;
    let points = (0..).zip(trace.way.points.iter().zip(&trace.way.handles));
    let points = points.map(|(index, (point, [into, out]))| {
        object([
            ("id", text(point.id)),
            ("name", or_nothing(point.name.as_ref())),
            ("p", point.p.write()),
            ("middle", trace.point(index).write()),
            ("t", point.t.map(|t| seen(clock, t)).write()),
            ("own", point.t.write()),
            ("marker", marker_of(point.anchor.as_ref())),
            ("shape", text(&point.shape)),
            ("in", into.write()),
            ("out", out.write()),
        ])
    });
    // Nobody sees less than a micrometer, and it would be twice as long to read.
    let line: Vec<_> = trace.line.iter().map(|p| tidy(*p)).collect();
    Ok(object([
        ("points", Is::List(points.collect()).into()),
        ("line", line.write()),
    ]))
}

/// Where one placement of a project is at these moments, one line of JSON for each. `which` is
/// its id, its label, or the name of its entity. Needs no graphics card.
///
/// # Errors
/// When the project cannot be read, not exactly one placement is called that, or it cannot be
/// calculated.
pub fn where_is(files: &Files, which: &str, times: &[Time]) -> Result<String, String> {
    let project = Project::open(files).map_err(|remark| remark.to_string())?.0;
    let id = find(&project, which)?;
    let mut kept = Kept::default();
    let lines = times.iter().map(|time| {
        let is = kept.whereabouts(&project, id, *time)?;
        let (p, facing, speed) = (is.p.write(), is.facing.write(), is.speed.write());
        let t = time.write();
        let fields = [("t", t), ("p", p), ("facing", facing), ("speed", speed)];
        Ok(line(&object(fields)))
    });
    lines.collect()
}

fn find(project: &Project, which: &str) -> Result<PlacementId, String> {
    if let Some(id) = PlacementId::parse(which) {
        let there = project.placements.contains_key(&id);
        return there
            .then_some(id)
            .ok_or_else(|| format!("there is no placement {id}"));
    }
    let all = project.placements.iter();
    let all = all.filter(|(_, (_, placement))| is_called(project, placement, which));
    let all = all.map(|(id, _)| *id).collect();
    the_only(all, which, "nothing in a scene is called")
}

/// Whether this is its label, or the name of its entity.
pub fn is_called(project: &Project, placement: &Placement, which: &str) -> bool {
    let entity = project.entities.get(&placement.entity);
    placement.label.as_deref() == Some(which) || entity.is_some_and(|it| it.name == which)
}

/// The one that is called `which`. `none` begins what is said when there is none.
pub fn the_only<T: Copy + ToString>(all: Vec<T>, which: &str, none: &str) -> Result<T, String> {
    match all[..] {
        [] => Err(format!("{none} \"{which}\"")),
        [id] => Ok(id),
        _ => {
            let all: Vec<String> = all.iter().map(ToString::to_string).collect();
            let all = all.join(", ");
            Err(format!("several are called \"{which}\": {all}"))
        }
    }
}

/// `[{"placement":"pl_…", "say":"its lens …"}]`. When there is a grey box instead, `box` is
/// its middle.
pub fn left_out_rows(is: &SceneMoment) -> Json {
    let all = is.left_out.iter().map(|(id, say)| {
        let mut row = vec![("placement".into(), text(id)), ("say".into(), text(say))];
        let grey = is.boxes.get(id);
        row.extend(grey.map(|p| ("box".into(), p.write())));
        Is::Object(row).into()
    });
    Is::List(all.collect()).into()
}

#[cfg(test)]
mod tests {
    use kino_commands::run_file;
    use kino_document::{Motion, TakeId};
    use kino_session::Drag;

    use super::*;
    use crate::answer::answer;

    fn ask(project: &Project, history: &History, question: &str) -> String {
        let around = Around {
            history,
            remarks: &[],
            lines: &crate::problems::Lines::default(),
            wrong: &|_| Vec::new(),
            card: &|| ("card".into(), 8192, false),
            play: &Play::default(),
            views: &|_| Is::Nothing.into(),
            passes: &Vec::new,
            picture: &|_| crate::engine::pictures::State::default(),
            kept: &RefCell::default(),
        };
        super::ask(project, &around, question)
    }

    const TWO_SHOTS: &str = include_str!("../../../tests/commands/two-shots.txt");

    fn two_shots() -> Project {
        let files = run_file(&Files::new(), TWO_SHOTS).unwrap().files;
        Project::open(&files).unwrap().0
    }

    #[test]
    fn the_path_that_is_changed_is_the_one_that_is_seen() {
        let mut two_shots = two_shots();
        let moving = two_shots.motions.values_mut().next().unwrap();
        let id = moving.placement;
        // Two takes, with two layers made by hand in each and something calculated on top.
        let hand = moving.takes[0].layers[0].clone();
        let mut calculated = hand.clone();
        calculated.from = "rule".into();
        let mut upper = hand.clone();
        upper.id = LayerId::new(1, [3; 10]);
        moving.takes[0].layers = vec![hand, upper, calculated];
        let mut second = moving.takes[0].clone();
        second.id = TakeId::new(1, [1; 10]);
        moving.takes.push(second.clone());

        // The second take is the active one, none is, and one that is not there.
        let gone = TakeId::new(2, [2; 10]);
        for (active, number) in [(Some(second.id), 1), (None, 0), (Some(gone), 0)] {
            let mut project = two_shots.clone();
            let motion =
                |project: &Project| -> Motion { project.motions.values().next().unwrap().clone() };
            project.motions.values_mut().next().unwrap().active = active;
            project.check();
            let before = motion(&project);
            let command = format!(
                r#"{{"name":"motion.setPointAt","by":"pe_me","args":{{"placement":"{id}","t":705600000,"p":[3,4,5],"point":"pt_00000000000000000000000009"}}}}"#
            );
            let said = answer(
                &mut project,
                &mut History::default(),
                &mut Drag::default(),
                &command,
            );
            assert!(said.starts_with(r#"{"changed":[{"#), "{said}");
            let mut after = motion(&project);
            assert_ne!(
                after.takes[number].layers[1],
                before.takes[number].layers[1]
            );
            after.takes[number].layers[1] = before.takes[number].layers[1].clone();
            assert_eq!(after, before);

            let question =
                format!(r#"{{"name":"where","args":{{"placement":"{id}","t":705600000}}}}"#);
            let is = ask(&project, &History::default(), &question);
            // Without its take it stands still.
            let p = ["[3,4,5]", "[-10,0.7,0]"][usize::from(active == Some(gone))];
            let begin = format!(r#"{{"p":{p},"middle":{p},"top":"#);
            assert!(is.starts_with(&begin), "{is}");
        }
    }

    #[test]
    fn the_frames_of_a_film_can_be_asked_for() {
        let mut project = two_shots();
        let film = *project.films.keys().next().unwrap();
        let ask_for = |film| format!(r#"{{"name":"film.frames","args":{{"film":"{film}"}}}}"#);
        let expected = concat!(
            r#"{"fps":[24,1],"length":2822400000,"frames":96,"shots":["#,
            r#"{"shot":"sh_01kdvdna0pe00800000000000p","start":0,"first":0,"frames":60,"before":0,"jump":null},"#,
            r#"{"shot":"sh_01kdvdna0qe00800000000000q","start":1764000000,"first":60,"frames":36,"before":0,"jump":0}],"#,
            r#""goesOn":null,"lastShotAuto":false}"#,
        );
        assert_eq!(
            ask(&project, &History::default(), &ask_for(film)).trim_end(),
            expected
        );
        let said = ask(
            &project,
            &History::default(),
            &ask_for(kino_document::FilmId::default()),
        );
        assert!(
            said.contains(r#""unknownId","say":"there is no film fi_0"#),
            "{said}"
        );
        project.films.values_mut().next().unwrap().fps = [0, 1];
        let said = ask(&project, &History::default(), &ask_for(film));
        assert!(
            said.contains(r#""badValue","say":"a film cannot have 0 frames"#),
            "{said}"
        );
    }

    #[test]
    fn what_is_in_a_project_and_the_card_can_be_asked_for() {
        let project = two_shots();
        let ask = |question: &str| ask(&project, &History::default(), question);
        let outline = ask(r#"{"name":"project.outline"}"#);
        for part in [
            r#"{"name":"Two shots","shotNumbers":"tens","entities":[{"id":"en_01kdvdna04e008000000000004","order":"a0","name":"Floor","kind":"shape","category":"background","cruise":null,"speed":1,"color":null,"camera":null,"parts":[{"part":"main","name":"","kind":"shape","on":true,"parent":null,"p":[0,0,0],"q":[0,0,0,1],"turn":{"e":[0,0,0],"order":"YXZ"},"s":[1,1,1],"material":"main","body":{"shape":"plane","size":[40,40],"origin":"middle"},"color":null}]},"#,
            r#""category":"camera","cruise":null,"speed":1,"color":null,"camera":"main","parts":[{"part":"main","name":"","kind":"camera","on":true,"parent":null,"p":[0,0,0],"q":[0,0,0,1],"turn":{"e":[0,0,0],"order":"YXZ"},"s":[1,1,1],"material":"main","body":{"lens":50,"aperture":2.8,"shutter":180,"iso":800,"filter":0,"brighter":0,"motionBlur":0,"opens":-0.5,"sensor":[36,20.25],"keep":true},"color":null}]}],"#,
            r#""films":[{"id":"fi_01kdvdna01e008000000000001","order":"a0","name":"Film","size":[1920,1080],"fps":[24,1],"startTimecode":"00:00:00:00","output":{"transform":"plain","version":1},"grade":{"bright":0,"contrast":1,"temperature":6500,"tint":0,"middle":0.18,"compress":false}}]"#,
            r#""length":1058400000,"rate":[1,1],"name":"","note":"","off":false}],"placements":["#,
            r#""label":null,"p":[-10,0.7,0],"q":[0,0,0,1],"turn":{"e":[0,0,0],"order":"YXZ"},"turns":false,"s":[1,1,1],"k":[0,0,0],"parent":null,"moves":true,"follows":false,"rig":false,"pinned":false,"shown":true,"only":null},"#,
            r#""label":null,"p":[12,2,7],"q":[0,0.5,0,0.8660254037844386],"turn":{"e":[0,"#,
            r#""order":"YXZ"},"turns":false,"s":[1,1,1],"k":[0,0,0],"parent":null,"moves":false,"follows":false,"rig":false,"pinned":false,"shown":true,"only":null}],"notices":[],"problems":0,"raised":[],"raisedHere":false,"readOnly":null}"#,
        ] {
            assert!(outline.contains(part), "{part} {outline}");
        }
        for (args, expected) in [
            (
                r#""color":{"space":"srgb","v":[1,0,0]},"to":"p3""#,
                r#""color":{"space":"p3","v":[0.917488,0.200287,0.138561]},"srgb":[1,0,0]"#,
            ),
            (
                r#""color":{"v":[0.10,2,0],"space":"p3","nits":5},"to":"p3""#,
                r#""color":{"v":[0.10,2,0],"space":"p3","nits":5},"srgb":"#,
            ),
            // Brighter than white stays that bright, but only in what is not made of anything.
            (
                r#""color":{"space":"linear","v":[4,0.5,0.1]},"to":"acescg""#,
                r#""color":{"space":"acescg","v":[2.626889,0.740297,0.224229]},"srgb":[1,0.735357,0.34919]"#,
            ),
            (
                r#""color":{"space":"p3","v":[1,0,0]},"to":"linear""#,
                r#""color":{"space":"linear","v":[1.22494,0,0]},"srgb":[1,0,0]"#,
            ),
            (
                r#""color":{"space":"p3","v":[1,0,0]},"to":"linear","surface":true"#,
                r#""color":{"space":"linear","v":[1,0,0]},"srgb":[1,0,0]"#,
            ),
        ] {
            let said = ask(&format!(r#"{{"name":"color.convert","args":{{{args}}}}}"#));
            assert!(said.starts_with(&format!("{{{expected}")), "{said}");
        }
        let card = ask(r#"{"name":"engine.card"}"#);
        assert_eq!(
            card.trim_end(),
            r#"{"name":"card","side":8192,"software":false}"#
        );
        for name in ["project.outline", "engine.card"] {
            let said = ask(&format!(r#"{{"name":"{name}","args":{{"of":1}}}}"#));
            let expected = r#"{"refused":{"code":"badValue","say":"\"of\" is not known"#;
            assert!(said.starts_with(expected), "{said}");
        }
    }

    #[test]
    fn texts_that_miss_a_language_are_counted() {
        // A file, what begins its ids, what else has to stand there, and the way to the text. In
        // the order of the files.
        let film = format!("films/{}", kino_document::FilmId::default());
        let shot = r#""order":"a0","number":"","kind":"card","length":1"#;
        let title = r#""layer":"lr_00000000000000000000000000","anchor":{"to":"film"},"len":1"#;
        let kinds = [
            (format!("{film}/layers"), "cp", title, ["what", "text"]),
            (format!("{film}/shots"), "sh", shot, ["content", "text"]),
            ("story/lines".into(), "li", r#""draft":"""#, ["", "hint"]),
            ("story/lines".into(), "li", r#""draft":"""#, ["", "says"]),
        ];
        let (mut files, mut wanted) = (Files::new(), Vec::new());
        for n in 0..105 {
            let (path, kind, rest, [outer, inner]) = &kinds[n % 4];
            // What a line says has something for each language.
            let text = |text: &str| match *inner {
                "says" => format!(r#"{{"text":"{text}"}}"#),
                _ => format!("\"{text}\""),
            };
            let is = match n {
                0..93 => format!(r#"{{"ko":{},"en":{}}}"#, text("a"), text("b")),
                93..98 => format!(r#"{{"ko":{}}}"#, text("a")),
                98..100 => format!(r#"{{"ko":{},"en":{}}}"#, text("a"), text("")),
                100..103 => "\"a\"".into(),
                103 => format!(r#"{{"ko":{},"en":{}}}"#, text(""), text("")),
                _ => "\"\"".into(),
            };
            let (mut is, mut way) = (format!(r#""{inner}":{is}"#), format!(r#"["{inner}"]"#));
            if !outer.is_empty() {
                is = format!(r#""{outer}":{{{is}}}"#);
                way = format!(r#"["{outer}","{inner}"]"#);
            }
            let format = path.rsplit('/').next().unwrap();
            let first = || format!("{{\"format\":\"{format}/1\"}}\n").into_bytes();
            let file = files.entry(format!("{path}.jsonl")).or_insert_with(first);
            file.extend(format!("{{\"id\":\"{kind}_{n:026}\",{rest},{is}}}\n").bytes());
            if (93..100).contains(&n) {
                let place = format!(r#"{{"of":"{kind}_{n:026}","path":{way}}}"#);
                wanted.push((path, place));
            }
        }
        wanted.sort();
        let wanted: Vec<String> = wanted.into_iter().map(|(_, place)| place).collect();
        files.insert(
            "project.json".into(),
            br#"{"format":"project/1","name":""}"#.into(),
        );
        let project = Project::open(&files).unwrap().0;
        let ask = |language: &str| {
            let args = format!(r#"{{"name":"words.missing","args":{{"language":"{language}"}}}}"#);
            let said = ask(&project, &History::default(), &args);
            said.trim_end().to_string()
        };
        let said = ask("en");
        let begin = r#"{"all":103,"missing":7,"single":3,"where":["#;
        let places = said.strip_prefix(begin).expect(&said).strip_suffix("]}");
        assert_eq!(places, Some(&*wanted.join(",")));
        let none = r#"{"all":103,"missing":0,"single":3,"where":[]}"#;
        assert_eq!(ask("ko"), none);
        // Whoever types it does not look at large letters and spaces.
        assert_eq!(ask(" KO "), none);
        assert!(ask("en-US").contains(r#""missing":100"#));
        assert!(ask("").contains(r#""badValue""#));
    }

    #[test]
    fn a_question_that_cannot_be_answered_says_why() {
        let mut project = two_shots();
        let id = *project.placements.keys().nth(1).unwrap();
        let entity = project.placements[&id].1.entity;
        let where_ = |args: &str| format!(r#"{{"name":"where","args":{{{args}}}}}"#);
        let none = PlacementId::default();
        for (question, expected) in [
            ("where?".into(), r#"badValue","say":"expected value"#),
            (
                r#"{"name":"why"}"#.into(),
                r#"badValue","say":"there is no question \"why\""#,
            ),
            (
                where_(r#""t":0"#),
                r#"badValue","say":"\"placement\" is missing"#,
            ),
            (
                where_(&format!(r#""placement":"{id}""#)),
                r#"badValue","say":"\"t\" is missing"#,
            ),
            (
                where_(&format!(r#""placement":"{id}","t":0.5"#)),
                r#"badValue","say":"\"t\" should be"#,
            ),
            (
                where_(&format!(r#""placement":"{id}","t":0,"of":1"#)),
                r#"badValue","say":"\"of\" is not known"#,
            ),
            (
                where_(&format!(r#""placement":"{none}","t":0"#)),
                r#"unknownId","say":"there is no placement pl_"#,
            ),
        ] {
            let said = ask(&project, &History::default(), &question);
            let begin = r#"{"refused":{"code":""#.to_string() + expected;
            assert!(said.starts_with(&begin), "{said}");
        }
        project.entities.remove(&entity);
        let said = ask(
            &project,
            &History::default(),
            &where_(&format!(r#""placement":"{id}","t":0"#)),
        );
        let expected = r#"{"refused":{"code":"badValue","say":"its entity is not there"}}"#;
        assert_eq!(said.trim_end(), expected);
    }
}
