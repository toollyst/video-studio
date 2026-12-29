//! What is on screen: any number of pictures, in one window or in several, which all show the
//! same moment. They are in no project.

use std::cell::RefCell;
use std::sync::Arc;

use kino_commands::{Args, Refusal};
use kino_document::{
    EntityId, Field, Is, Json, PlacementId, Project, SceneId, ShotId, View as Eye,
};
use kino_evaluate::{
    DOWN, Kept, Marks, SceneMoment, above, aspect_of, camera_of, evaluate_entity, exposed, unseen,
};
use kino_frame::{Camera, Moment};
use kino_gpu::{Gpu, GpuError, Screen, wgpu};
use kino_math::Time;
use kino_render::{Marked, Meshes, Needs, Pictures, Report, Skipped, TestCard, WrongPaint};

use super::room::{Ledger, Who};
use super::{Drawing, Engine, fitting, line_at};
use crate::outline::{object, or_nothing, text};

#[derive(Clone, Debug, Default, PartialEq)]
enum What {
    /// The moment as it is filmed.
    #[default]
    Filmed,
    /// The same scene as a plan: from above, and every kind of thing in one color.
    Above,
    /// This one alone.
    Entity(EntityId),
}

#[derive(Clone, Debug, Default, PartialEq)]
enum From {
    /// Where one looks from depends on what is shown.
    #[default]
    Usual,
    /// A camera of the scene that is shown.
    Camera(PlacementId),
    Eye(Eye),
}

/// What somebody wants to see in one place on screen.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    id: String,
    what: What,
    from: From,
    size: [u32; 2],
    quality: f64,
    hidden: bool,
    /// Whether there are stripes where all is white.
    stripes: bool,
}

impl View {
    fn read(text: &str) -> Result<Self, Refusal> {
        let mut args = Args::new(Json::read(text, 1)?)?;
        let mut view = Self {
            id: args.take("id")?,
            what: What::Filmed,
            from: From::Usual,
            size: args.take("size")?,
            quality: 1.0,
            hidden: false,
            stripes: false,
        };
        if !(1..=64).contains(&view.id.chars().count()) {
            return Err(Refusal::range("an \"id\" has 1 to 64 letters"));
        }
        view.change(args)?;
        Ok(view)
    }

    /// Only what is there becomes another one.
    fn change(&mut self, mut args: Args) -> Result<(), Refusal> {
        if let Some(what) = args.raw("what") {
            self.what = match what.is.text() {
                Some("filmed") => What::Filmed,
                Some("above") => What::Above,
                _ => {
                    let mut args = Args::new(what)?;
                    let id = args.take("entity")?;
                    args.end()?;
                    What::Entity(id)
                }
            };
        }
        if args.has("from") {
            self.from = match args.raw("from") {
                None => From::Usual,
                Some(id) if id.is.text().is_some() => From::Camera(id.to()?),
                Some(eye) => From::Eye(eye.to()?),
            };
        }
        self.size = args.maybe("size")?.unwrap_or(self.size);
        self.quality = args.maybe("quality")?.unwrap_or(self.quality);
        self.hidden = args.maybe("hidden")?.unwrap_or(self.hidden);
        self.stripes = args.maybe("stripes")?.unwrap_or(self.stripes);
        if !(self.quality > 0.0 && self.quality <= 1.0) {
            return Err(Refusal::range("\"quality\" goes from above 0 to 1"));
        }
        args.end()
    }

    /// How many points it really gets.
    fn points(&self, most: u32) -> [u32; 2] {
        let less = |side: u32| ((f64::from(side) * self.quality).round() as u32).max(1);
        fitting(self.size.map(less), most).unwrap_or([1, 1])
    }
}

/// A view, and where it is shown.
struct One<S> {
    view: View,
    on: S,
    stamp: i64,
    drawn: i64,
    say: Option<String>,
    /// What is written and drawn over it, when it shows a plan.
    marks: Option<(Marks, f64)>,
}

/// All views. What `S` is only matters to whoever draws.
pub struct Views<S> {
    all: Vec<One<S>>,
    /// Goes up by one whenever something is shown.
    stamp: i64,
    /// How often a moment of the project was worked out for that.
    pub evaluated: i64,
    /// Whether there are ways that nobody has looked for yet.
    looking: bool,
    /// Those whose place is gone, until somebody was told.
    gone: RefCell<Vec<String>>,
}

impl<S> Default for Views<S> {
    fn default() -> Self {
        Self {
            all: Vec::new(),
            stamp: 0,
            evaluated: 0,
            looking: false,
            gone: RefCell::default(),
        }
    }
}

impl<S> Views<S> {
    fn add(&mut self, view: View, on: S) {
        self.all.push(One {
            view,
            on,
            stamp: 0,
            drawn: 0,
            say: None,
            marks: None,
        });
    }

    /// A view that can be added.
    fn new_one(&self, text: &str) -> Result<View, Refusal> {
        let view = View::read(text)?;
        if self.at(&view.id).is_some() {
            let why = format!("there is a view \"{}\" already", view.id);
            return Err(Refusal::bad(why));
        }
        Ok(view)
    }

    fn at(&self, id: &str) -> Option<usize> {
        self.all.iter().position(|one| one.view.id == id)
    }

    fn take(&mut self, id: &str) -> Option<S> {
        Some(self.all.remove(self.at(id)?).on)
    }

    /// How all of them will be after these changes: `[{"id":"small", "what":"above"}]`.
    fn changed(&self, text: &str) -> Result<Vec<View>, Refusal> {
        let mut all: Vec<View> = self.all.iter().map(|one| one.view.clone()).collect();
        let Is::List(changes) = Json::read(text, 1)?.is else {
            return Err(Refusal::bad("the changes are a list in [ ]"));
        };
        for change in changes {
            let mut args = Args::new(change)?;
            let id: String = args.take("id")?;
            let at = self.at(&id);
            let at = at.ok_or_else(|| Refusal::unknown(format!("there is no view \"{id}\"")))?;
            all[at].change(args)?;
        }
        Ok(all)
    }

    /// Lets `draw` draw every one that is seen, one right after another. It says whether there
    /// was a picture. One whose place is gone goes, and the others stay.
    fn show(&mut self, mut draw: impl FnMut(&mut One<S>) -> Result<bool, GpuError>) {
        self.stamp += 1;
        self.all.retain_mut(|one| {
            if one.view.hidden {
                return true;
            }
            match draw(one) {
                Ok(true) => {
                    one.stamp = self.stamp;
                    one.drawn += 1;
                }
                Ok(false) => {}
                Err(_) => {
                    self.gone.get_mut().push(one.view.id.clone());
                    return false;
                }
            }
            true
        });
    }

    /// The answer to `engine.views`. `shapes` is how many there are and how many bytes they
    /// have.
    ///
    /// ```json
    /// {"stamp":41, "evaluated":41, "shapes":{"count":5,"bytes":91234}, "gone":[],
    ///  "views":[{"id":"main","size":[960,540],"stamp":41,"drawn":40,"say":null,
    ///            "cost":{"uploaded":244,"draws":5,"triangles":1200,"moving":1,"still":4}}],
    ///  "card":{"shapes":91234,"pictures":0,"shadows":0,"views":9331200,"limit":1500000000},
    ///  "waiting":0, "wrong":[{"name":"Rust","line":3,"why":"…"}], "pictures":0,
    ///  "badPictures":[{"name":"brick.jpg","why":"…"}]}
    /// ```
    pub fn answer(
        &self,
        is: fn(&S) -> ([u32; 2], &Skipped, Report),
        shapes: (usize, u64),
        ledger: Ledger,
        pictures: [(&'static str, Json); 2],
    ) -> Json {
        let views = self.all.iter().map(|one| {
            let (size, _, cost) = is(&one.on);
            object([
                ("id", text(&one.view.id)),
                ("size", size.write()),
                ("cost", costs(cost)),
                ("stamp", one.stamp.write()),
                ("drawn", one.drawn.write()),
                ("say", or_nothing(one.say.as_ref())),
                (
                    "plan",
                    one.marks
                        .as_ref()
                        .map(|(marks, film)| over_plan(marks, *film))
                        .write(),
                ),
            ])
        });
        let seen = self.all.iter().filter(|one| !one.view.hidden);
        let (mut waiting, mut wrong) = (u32::from(self.looking), Vec::<&WrongPaint>::new());
        for (_, skipped, _) in seen.map(|one| is(&one.on)) {
            waiting = waiting.max(skipped.waiting);
            wrong.extend(&skipped.wrong);
        }
        // The same in several views is one.
        let wrong = kino_math::set(wrong.into_iter().map(|one| (&one.name, one.line, &one.why)));
        let wrong = wrong.into_iter().map(|(name, line, why)| {
            let line = ("line", line.write());
            object([("name", text(name)), line, ("why", text(why))])
        });
        let [pictures, bad] = pictures;
        let (count, bytes) = (shapes.0 as i64, shapes.1 as i64);
        let shapes = object([("count", count.write()), ("bytes", bytes.write())]);
        object([
            ("stamp", self.stamp.write()),
            ("evaluated", self.evaluated.write()),
            ("shapes", shapes),
            ("card", ledger.write()),
            ("gone", self.gone.take().write()),
            ("views", Is::List(views.collect()).into()),
            ("waiting", waiting.write()),
            ("wrong", Is::List(wrong.collect()).into()),
            pictures,
            bad,
        ])
    }
}

/// A place on screen and what is needed to draw on it.
pub struct OnScreen {
    screen: Screen,
    /// Made when it is shown first. A film that begins to play would wait for it too.
    card: Option<TestCard>,
    drawing: Drawing,
    /// Of its last picture.
    skipped: Skipped,
}

impl OnScreen {
    pub fn size(&self) -> [u32; 2] {
        self.screen.size()
    }

    /// How big it is, what its last picture is not, and what that took.
    pub fn is(&self) -> ([u32; 2], &Skipped, Report) {
        (self.size(), &self.skipped, self.drawing.scene.report())
    }

    fn draw(
        &mut self,
        gpu: &Gpu,
        moment: (&Moment, Marked),
        meshes: &Meshes,
        pictures: &Pictures,
    ) -> Result<bool, GpuError> {
        let (screen, drawing) = (&mut self.screen, &mut self.drawing);
        screen.show(gpu, |to| {
            self.skipped = drawing.draw(gpu, to, moment, meshes, pictures);
        })
    }
}

impl Views<OnScreen> {
    /// What draws one of them.
    pub(super) fn any(&self) -> Option<&Drawing> {
        self.all.first().map(|one| &one.on.drawing)
    }

    /// How many bytes all of them have on the card, with the three pictures that a screen has.
    pub(super) fn bytes(&self) -> u64 {
        let of = |one: &One<OnScreen>| {
            let [width, height] = one.on.size().map(u64::from);
            one.on.drawing.bytes()[1] + width * height * 4 * 3
        };
        self.all.iter().map(of).sum()
    }

    /// Whether the same moment would give the same pictures a little later.
    pub(super) fn stays(&self) -> bool {
        !self.looking && self.all.iter().all(|one| one.on.skipped.waiting == 0)
    }

    /// The width of the moment as it is filmed divided by its height, on screen.
    pub fn aspect(&self) -> f64 {
        let mut all = self.all.iter();
        let filmed = all.find(|one| one.view.what == What::Filmed);
        let [width, height] = filmed.map_or([16, 9], |one| one.on.size()).map(f64::from);
        width / height
    }
}

/// What it took to draw a picture, as JSON.
pub(super) fn costs(is: Report) -> Json {
    let all = [
        ("uploaded", is.uploaded),
        ("draws", is.draws),
        ("triangles", is.triangles),
        ("moving", is.moving),
        ("still", is.still),
    ];
    object(all.map(|(name, count)| (name, (count as i64).write())))
}

/// What is written and drawn over a plan, as JSON. `film` is the ratio of what its cameras take.
fn over_plan(marks: &Marks, film: f64) -> Json {
    let names = marks.names.iter().map(|is| {
        object([
            ("placement", text(is.placement)),
            ("p", is.p.write()),
            ("dot", is.dot.write()),
        ])
    });
    let cameras = marks.unseen.iter().filter_map(|is| {
        // What it sees from left to right, a metre ahead.
        let [right, _, back] = is.camera?.sides(film)?;
        let ends = [-1.0, 1.0].map(|way| [0, 1, 2].map(|i| right[i] * way - back[i]));
        Some(object([
            ("placement", text(is.placement)),
            ("p", is.p.write()),
            (
                "ends",
                Is::List(ends.iter().map(Field::write).collect()).into(),
            ),
        ]))
    });
    object([
        ("names", Is::List(names.collect()).into()),
        ("cameras", Is::List(cameras.collect()).into()),
        ("sun", marks.sun.write()),
    ])
}

/// What one view shows of a moment.
enum Shows {
    AsItIs,
    Through(Box<Camera>),
    /// Everything in it is somewhere else on the card then, but not on the way there.
    Plan(Box<Moment>),
    /// Something of its own.
    Alone(Box<SceneMoment>),
}

/// What a view shows of `is`, and why that is not what was wanted. `scene` is which one, and when,
/// and `shot` the one that films it.
fn shows(
    kept: &mut Kept,
    project: &Project,
    is: &SceneMoment,
    view: &View,
    aspect: f64,
    scene: Option<(SceneId, Time)>,
    shot: Option<ShotId>,
) -> (Shows, Option<String>) {
    let mut say = None;
    let shows = match (&view.what, scene) {
        (What::Entity(id), _) => {
            let alone = evaluate_entity(project, *id, aspect);
            say = alone.left_out.first().map(|(_, why)| why.clone());
            Shows::Alone(Box::new(alone))
        }
        _ => Shows::AsItIs,
    };
    let from = match (&view.from, scene) {
        (From::Usual, Some((scene, _))) if view.what == What::Above => {
            let all = above(kept, project, scene, DOWN, aspect);
            camera_of(project, &all).ok_or("it is too large".into())
        }
        (From::Usual, _) => return (shows, say),
        (From::Camera(id), Some((scene, time))) => {
            let whole = project;
            let (kept, project) = kept.in_shot(project, shot);
            let camera = kept.camera_at(project, scene, *id, time);
            camera.map(|camera| exposed(whole, shot, is.moment.ev, camera))
        }
        (From::Camera(_), None) => Err("there is no scene now".into()),
        (From::Eye(eye), _) => {
            let camera = camera_of(project, eye).map(|camera| Camera {
                ev: is.moment.ev,
                ..camera
            });
            camera.ok_or("it has no direction, or no lens".into())
        }
    };
    match (from, shows) {
        (Err(why), shows) => (shows, Some(why)),
        (Ok(camera), Shows::Alone(mut alone)) => {
            alone.moment.camera = camera;
            (Shows::Alone(alone), say)
        }
        (Ok(mut camera), _) => {
            is.fit(&mut camera);
            let is_plan = view.what == What::Above && scene.is_some();
            let shows = match is_plan {
                true => Shows::Plan(Box::new(is.plain(project, camera))),
                false => Shows::Through(Box::new(camera)),
            };
            (shows, say)
        }
    }
}

impl Engine {
    /// Shows pictures in one more place from now on. `view` is JSON, and all but the first two
    /// can be left out:
    ///
    /// ```json
    /// {"id":"small", "size":[480,270], "what":"above", "from":null, "quality":1, "hidden":false}
    /// ```
    ///
    /// `what` is `"filmed"`, `"above"` or `{"entity":"en_…"}`, and `from` a camera of the scene
    /// or a view as in `film.rs`. The place is empty until something is shown.
    ///
    /// # Errors
    /// When something in it is wrong, there is one with this id, or the card cannot draw there.
    pub fn add_view(
        &mut self,
        view: &str,
        target: impl Into<wgpu::SurfaceTarget<'static>>,
    ) -> Result<(), Refusal> {
        let view = self.views.new_one(view)?;
        let size = view.points(self.gpu.largest_side());
        let screen = self.gpu.screen(target, size);
        let screen = screen.map_err(|error| Refusal::bad(error.to_string()))?;
        let on = OnScreen {
            screen,
            card: None,
            drawing: self.drawing(),
            skipped: Skipped::default(),
        };
        self.views.add(view, on);
        self.still = None;
        Ok(())
    }

    /// Waits until the card has finished what is on its way to the screen. In a browser that has
    /// to be so before a view gets another size or is dropped, and nothing may be shown in
    /// between. Otherwise the card can be lost.
    pub fn finished(&self) -> impl Future<Output = ()> + use<> {
        self.gpu.finished()
    }

    /// Changes some of what some views show: a list of the same, of which only the `id` has to
    /// be there. One that gets another size is empty until something is shown.
    ///
    /// # Errors
    /// When something in it is wrong, or there is no such view. All of them stay as they are.
    pub fn set_views(&mut self, changes: &str) -> Result<(), Refusal> {
        let changed = self.views.changed(changes)?;
        self.still = None;
        for (one, view) in self.views.all.iter_mut().zip(changed) {
            let size = view.points(self.gpu.largest_side());
            if size != one.on.size() {
                one.on.screen.resize(&self.gpu, size);
            }
            one.view = view;
        }
        Ok(())
    }

    /// Shows nothing there any more. Does nothing when there is no such view: a window can be
    /// closed before anybody says so.
    pub fn drop_view(&mut self, id: &str) {
        if let Some(on) = self.views.take(id) {
            on.screen.close(&self.gpu);
        }
    }

    /// How many pictures the card still works on, where it is furthest behind.
    pub(super) fn unfinished(&self) -> u32 {
        let all = self.views.all.iter();
        let all = all.map(|one| one.on.screen.unfinished(&self.gpu));
        all.max().unwrap_or(0)
    }

    /// Shows the test card at `time` in every view.
    pub fn show(&mut self, time: Time) {
        self.still = None;
        self.views.show(|One { on, .. }| {
            let OnScreen { screen, card, .. } = on;
            let card = card.get_or_insert_with(|| TestCard::new(&self.gpu, screen.format()));
            screen.show(&self.gpu, |to| card.draw(&self.gpu, to, line_at(time)))
        });
    }

    /// Shows `moment` as it is in every view.
    pub fn show_frame(&mut self, moment: &Moment) {
        self.still = None;
        let album = self.album.borrow();
        let (pictures, mut needs) = (&album.on_card, Needs::default());
        self.views.show(|one| {
            let bare = (moment, Marked::default());
            album.shows(&mut needs, moment, one.on.size(), &self.meshes);
            one.on.draw(&self.gpu, bare, &self.meshes, pictures)
        });
    }

    /// Shows a moment of the project, in every view what that one shows of it. `scene` is which
    /// one, and when, and `shot` the one that films it.
    pub(super) fn show_moment(
        &mut self,
        all: &mut SceneMoment,
        scene: Option<(SceneId, Time)>,
        shot: Option<ShotId>,
    ) {
        self.still = None;
        self.views.evaluated += 1;
        let is_seen = |one: &One<_>| !one.view.hidden && one.view.what == What::Above;
        let any_plan = self.views.all.iter().any(is_seen);
        let (numbers, paths) = self.marked(&all.numbers, scene, shot, self.all_paths || any_plan);
        self.views.looking = paths.trails.waiting > 0;
        let ghosts = scene.map(|scene| self.ghosts(all, scene, shot));
        let ghosts = ghosts.unwrap_or_default();
        let is = &*all;
        let (views, project) = (&self.views, Arc::make_mut(&mut self.project));
        let mut shown: Vec<_> = self.drag.look(project, |project, _| {
            let mut kept = self.kept.borrow_mut();
            let seen = views.all.iter().filter(|one| !one.view.hidden);
            let all = seen.map(|one| {
                let [width, height] = one.on.size().map(f64::from);
                let (view, aspect) = (&one.view, width / height);
                let (shows, why) = shows(&mut kept, project, is, view, aspect, scene, shot);
                let marks = match (&shows, scene) {
                    (Shows::Plan(plan), Some(when)) => {
                        let (kept, project) = kept.in_shot(project, shot);
                        let (unseen, seen) = (unseen(kept, project, when), &plan.camera);
                        let film = aspect_of(project, shot);
                        Some((is.marks(project, unseen, &numbers, (seen, aspect)), film))
                    }
                    _ => None,
                };
                (shows, why, marks)
            });
            all.collect()
        });
        let at = &mut all.moment;
        // Those who see what is filmed see only that.
        let around = |view: &View| matches!(view.from, From::Eye(_));
        let lights = at.lights.clone();
        for (shows, ..) in &mut shown {
            if let Shows::Alone(alone) = shows {
                self.ready_too(alone, true);
                alone.moment.finish = at.finish;
            }
        }
        let (usual, mut all) = (at.camera, shown.into_iter());
        let album = self.album.borrow();
        let (pictures, mut needs) = (&album.on_card, Needs::default());
        self.views.show(|one| {
            let (shows, why, marks) = all.next().unwrap_or((Shows::AsItIs, None, None));
            (one.say, one.marks) = (why, marks);
            at.camera = usual;
            at.finish.stripes = one.view.stripes;
            let moment = match &shows {
                Shows::AsItIs => &*at,
                Shows::Through(camera) => {
                    at.camera = **camera;
                    &*at
                }
                Shows::Plan(plan) => plan,
                Shows::Alone(alone) => {
                    let alone = (&alone.moment, Marked::default());
                    album.shows(&mut needs, alone.0, one.on.size(), &self.meshes);
                    return one.on.draw(&self.gpu, alone, &self.meshes, pictures);
                }
            };
            album.shows(&mut needs, moment, one.on.size(), &self.meshes);
            let all = self.all_paths || matches!(shows, Shows::Plan(_));
            let mut strokes = paths.over(&moment.camera, one.on.size(), all);
            if all || around(&one.view) {
                strokes.extend(super::lamps::over(&lights, &moment.camera));
            }
            let marked = Marked {
                numbers: numbers.clone(),
                strokes,
                ghosts: ghosts.clone(),
            };
            (one.on).draw(&self.gpu, (moment, marked), &self.meshes, pictures)
        });
        drop(album);
        at.camera = usual;
        at.finish.stripes = false;
        // What is not as fine as that comes later, and then all of this is shown again.
        let others = self.ledger().others();
        let album = self.album.get_mut();
        album.need(&self.gpu, &Who::Screen, needs, others);
    }
}

#[cfg(test)]
mod tests {
    use kino_evaluate::Unseen;
    use kino_frame::Place;
    use kino_math::{Quat, cross, dot, length, unit};

    use super::*;

    fn views(all: [&str; 2]) -> Views<()> {
        let mut views = Views::default();
        for id in all {
            let text = format!(r#"{{"id":"{id}","size":[480,270]}}"#);
            views.add(views.new_one(&text).unwrap(), ());
        }
        views
    }

    fn told(views: &Views<()>) -> (String, Vec<(String, String)>) {
        static NOTHING: Skipped = Skipped {
            hidden: 0,
            not_a_number: 0,
            no_size: 0,
            no_mesh: 0,
            lights: 0,
            camera: false,
            waiting: 0,
            wrong: Vec::new(),
        };
        let none = ["pictures", "badPictures"].map(|name| (name, 0_i64.write()));
        let is = views.answer(
            |()| ([1, 1], &NOTHING, Report::default()),
            (0, 0),
            Ledger::default(),
            none,
        );
        let Some(Is::List(all)) = is.get("views").map(|all| &all.is) else {
            panic!()
        };
        let field = |one: &Json, name| crate::answer::line(one.get(name).unwrap());
        let all = all
            .iter()
            .map(|one| (field(one, "id"), field(one, "stamp")));
        (field(&is, "gone"), all.collect())
    }

    /// The two ends of what a camera sees are as far from each other as its lens says.
    #[test]
    fn a_camera_opens_in_a_plan_as_wide_as_it_sees() {
        let turned = |axis, degrees: f64| Quat::about(axis, degrees.to_radians()).unwrap();
        for (focal_mm, degrees) in [(24.0, 73.7398), (35.0, 54.4322), (85.0, 23.9132)] {
            for turn in 0..12 {
                let turn = f64::from(turn) * 30.0;
                let turn = turned([0.0, 1.0, 0.0], turn) * turned([1.0, 0.0, 0.0], turn / 9.0);
                let camera = Camera {
                    place: Place {
                        at: [1.0, 2.0, 3.0],
                        turn: turn.to_mat3().unwrap(),
                    },
                    focal_mm,
                    ..Camera::default()
                };
                let one = Unseen {
                    placement: PlacementId::default(),
                    p: camera.place.at,
                    camera: Some(camera),
                };
                let marks = Marks {
                    unseen: vec![one],
                    ..Marks::default()
                };
                let is = crate::answer::line(&over_plan(&marks, 16.0 / 9.0));
                let ends = is.split("\"ends\":").nth(1).unwrap();
                let ends = ends.split(']').take(2).flat_map(|end| {
                    let numbers = end.trim_matches([',', '[']).split(',');
                    numbers.map(|x| x.parse::<f64>().unwrap())
                });
                let ends: Vec<_> = ends.collect();
                let [a, b] = [0, 3].map(|n| unit([ends[n], ends[n + 1], ends[n + 2]]).unwrap());
                let is = kino_math::atan2(length(cross(a, b)), dot(a, b)).to_degrees();
                assert!((is - degrees).abs() < 0.001, "{is} {degrees}");
            }
        }
    }

    #[test]
    fn when_one_place_is_gone_the_others_go_on() {
        let mut views = views(["main", "second"]);
        let mut drawn = Vec::new();
        views.show(|one| match one.view.id.as_str() {
            "main" => Err(GpuError::NoScreen("closed".into())),
            id => {
                drawn.push(id.to_owned());
                Ok(true)
            }
        });
        assert_eq!(drawn, ["second"]);
        let second = |stamp: &str| vec![("\"second\"\n".to_owned(), stamp.to_owned())];
        assert_eq!(told(&views), ("[\"main\"]\n".into(), second("1\n")));
        // That is said once. A picture that did not get there does not count.
        views.show(|_| Ok(false));
        assert_eq!(told(&views), ("[]\n".into(), second("1\n")));
        assert_eq!((views.stamp, views.all[0].drawn), (2, 1));
        assert!(views.take("main").is_none());
        let again = views
            .new_one(r#"{"id":"second","size":[1,1]}"#)
            .unwrap_err();
        assert!(again.say.contains("already"), "{again:?}");
        assert!(views.new_one(r#"{"id":"main","size":[1,1]}"#).is_ok());
    }

    #[test]
    fn a_change_is_done_as_a_whole_or_not_at_all() {
        let mut views = views(["main", "small"]);
        for wrong in [
            r#"[{"id":"small","quality":0.5},{"id":"main","quality":0}]"#,
            r#"[{"id":"gone","hidden":true}]"#,
            r#"[{"id":"main","what":"behind"}]"#,
            r#"[{"id":"main","from":"en_1"}]"#,
            r#"[{"id":"main","size":[-1,5]}]"#,
        ] {
            assert!(views.changed(wrong).is_err(), "{wrong}");
        }
        let small = r#"[{"id":"small","what":"above","quality":0.5,"size":[961,541],
            "from":{"p":[0,1,0],"q":[0,0,0,1],"lens":35,"sensor":[36,24]}}]"#;
        let changed = views.changed(small).unwrap();
        assert_eq!(changed[0], views.all[0].view);
        assert!(matches!(changed[1].from, From::Eye(_)));
        assert_eq!(changed[1].points(8192), [481, 271]);
        assert_eq!(changed[1].points(48), [48, 27]);
        views.all[1].view = changed[1].clone();
        let changed = views.changed(r#"[{"id":"small","from":null}]"#).unwrap();
        assert_eq!(
            (&changed[1].what, &changed[1].from),
            (&What::Above, &From::Usual)
        );
    }
}
