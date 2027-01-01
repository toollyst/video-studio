//! What stands in a scene, put into the words of the half that draws.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use kino_document::{
    Body, Entity, Field, Material, Names, Part, PlacementId, PlainDay, Project, SceneId, Value,
    View,
};
use kino_frame::{
    Camera, Exposure, Flat, Light, Maps, MeshKey, Moment, PaintKey, PictureKey, Place, Surface,
    Thing,
};
use kino_math::color::Space;
use kino_math::{Quat, Time, sqrt, subtract, unit};

use crate::few::Few;
use crate::frame::Frame;
use crate::kept::Kept;
use crate::layers::keys::value_at;
use crate::look::bodies::shapes_of;
use crate::look::color::{chosen_finish, grey, shown as shown_color};
use crate::look::corners::corners_at;
use crate::look::exposed::{Daylight, ev_under, exposed};
use crate::look::fog::fog_at;
use crate::look::lit::{Lit, lit};
use crate::look::shape::Shape;
use crate::look::surface::{Picture, Pictured, surface_of};
use crate::sky::{Hour, Own, PhotoSky, SunAt, hour_of};
use crate::stand::{Seen, Standing, Stands};
use crate::still::Stills;

/// A scene at one moment. Two are the same, and are written the same, when they show the same,
/// whatever of it stands still.
#[derive(Clone, Default)]
pub struct SceneMoment {
    /// What is to be drawn. Of the lights it has only the sun, when one stands in the scene.
    pub moment: Moment,
    /// The one color behind everything, as a screen shows it, when the scene has that instead of
    /// a sky.
    pub sky: Option<[f32; 3]>,
    /// The sky it has at this moment, when that depends on the hour.
    pub hour: Option<Hour>,
    /// The photo of everything around that it has instead of a sky.
    pub photo: Option<PhotoSky>,
    /// The light of the day that comes in, when it is not the usual one.
    pub daylight: Option<Daylight>,
    /// What a day without an hour is like in it, when that is not the usual one.
    pub plain: Option<PlainDay>,
    /// Whether the sun among its lights is only a moon.
    pub moon: bool,
    /// Which placement the number of a thing stands for: all of the scene, by id. As long as no
    /// other ones stand there it is the same `Arc`.
    pub numbers: Arc<Vec<PlacementId>>,
    /// The shapes behind the keys of the things that may be different at another moment.
    pub shapes: BTreeMap<MeshKey, Shape>,
    /// The pictures behind those.
    pub pictures: BTreeMap<PictureKey, Picture>,
    /// The same for those that stand still, see [`Moment::still`].
    pub still: Arc<StillNeeds>,
    /// From where it is seen. `None` when there is no such camera.
    pub camera: Option<View>,
    /// What is not in the moment as it should be, and why. A view that cannot be used has the
    /// id that is all zeros.
    pub left_out: Vec<(PlacementId, String)>,
    /// The middle of every grey box that stands for something of those.
    pub boxes: BTreeMap<PlacementId, [f64; 3]>,
    /// What only whoever makes the film sees, over the picture. It is nothing to those that
    /// draw, so it can never be in a picture. By their ids.
    pub overlays: Vec<(PlacementId, Overlay)>,
}

/// A point that stands in a scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overlay {
    /// One of [`Body::FORMS`].
    pub form: &'static str,
    /// Where it is, and how it is turned.
    pub place: Place,
    /// Which way its front looks, with length 1.
    pub facing: [f64; 3],
    /// How much light of a screen.
    pub color: [f32; 3],
}

/// The shapes and the pictures behind the keys of some things.
#[derive(Clone, Debug, Default, PartialEq)]
#[allow(missing_docs)]
pub struct StillNeeds {
    pub shapes: BTreeMap<MeshKey, Shape>,
    pub pictures: BTreeMap<PictureKey, Picture>,
}

impl SceneMoment {
    /// Notes which files the pictures are.
    pub(crate) fn need(&mut self, Pictured { maps, files, .. }: Pictured) -> Arc<Maps> {
        let files = files.into_iter().map(|file| (file.key(), file));
        self.pictures.extend(files);
        maps
    }

    /// The shape behind the key of a thing.
    #[must_use]
    pub fn shape(&self, key: MeshKey) -> Option<&Shape> {
        let here = self.shapes.get(&key);
        here.or_else(|| self.still.shapes.get(&key))
    }

    /// The shapes behind the keys of all things, each once.
    pub fn all_shapes(&self) -> impl Iterator<Item = (&MeshKey, &Shape)> {
        let still = self.still.shapes.iter();
        let more = still.filter(|(key, _)| !self.shapes.contains_key(key));
        self.shapes.iter().chain(more)
    }

    /// The pictures behind those, each once.
    pub fn all_pictures(&self) -> impl Iterator<Item = &Picture> {
        let still = self.still.pictures.iter();
        let more = still.filter(|(key, _)| !self.pictures.contains_key(key));
        self.pictures.iter().chain(more).map(|(_, file)| file)
    }
}

impl fmt::Debug for SceneMoment {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        // Whoever adds a field has to say here what it looks like.
        let Self {
            moment,
            sky,
            hour,
            photo,
            daylight,
            plain,
            moon,
            numbers,
            shapes: _,
            pictures: _,
            still: _,
            camera,
            left_out,
            boxes,
            // No picture is another one with them.
            overlays: _,
        } = self;
        let pictures = self.all_pictures().map(|file| (file.key(), file));
        f.debug_struct("SceneMoment")
            .field("moment", moment)
            .field("sky", sky)
            .field("hour", hour)
            .field("photo", photo)
            .field("daylight", daylight)
            .field("plain", plain)
            .field("moon", moon)
            .field("numbers", numbers)
            .field("shapes", &kino_math::map(self.all_shapes()))
            .field("pictures", &kino_math::map(pictures))
            .field("camera", camera)
            .field("left_out", left_out)
            .field("boxes", boxes)
            .finish()
    }
}

impl PartialEq for SceneMoment {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            moment,
            sky,
            hour,
            photo,
            daylight,
            plain,
            moon,
            numbers,
            shapes: _,
            pictures: _,
            still: _,
            camera,
            left_out,
            boxes,
            overlays,
        } = self;
        let pictures = |of: &Self| kino_math::set(of.all_pictures().map(Picture::key));
        *moment == other.moment
            && *sky == other.sky
            && *hour == other.hour
            && *photo == other.photo
            && *daylight == other.daylight
            && *plain == other.plain
            && *moon == other.moon
            && *numbers == other.numbers
            && kino_math::map(self.all_shapes()) == kino_math::map(other.all_shapes())
            && pictures(self) == pictures(other)
            && *camera == other.camera
            && *left_out == other.left_out
            && *boxes == other.boxes
            && *overlays == other.overlays
    }
}

/// What there is to see of one placement.
#[derive(Clone)]
pub(crate) struct Shown {
    /// What is not as it should be.
    say: Vec<String>,
    all: Few<Shows>,
}

#[derive(Clone)]
enum Shows {
    /// With what is behind its keys, and whether it only stands for something else. The number
    /// is not known yet.
    Thing(Thing, Shape, Vec<Picture>, bool),
    Camera(Camera, Option<View>),
    Light(Light),
    Overlay(Overlay),
}

/// What some placements give to a moment.
#[derive(Default)]
pub(crate) struct Given {
    pub things: Vec<Thing>,
    pub needs: StillNeeds,
    left_out: Vec<(PlacementId, String)>,
    boxes: BTreeMap<PlacementId, [f64; 3]>,
    lights: Vec<(PlacementId, Light)>,
    overlays: Vec<(PlacementId, Overlay)>,
}

impl Given {
    pub fn add(&mut self, number: usize, id: PlacementId, Shown { say, all }: Shown) {
        self.left_out.extend(say.into_iter().map(|why| (id, why)));
        for is in all {
            match is {
                Shows::Thing(thing, shape, files, stands_for) => {
                    if stands_for {
                        self.boxes.insert(id, thing.place.at);
                    }
                    self.needs.shapes.insert(thing.mesh, shape);
                    let files = files.into_iter().map(|file| (file.key(), file));
                    self.needs.pictures.extend(files);
                    let number = number as u32;
                    self.things.push(Thing { number, ..thing });
                }
                Shows::Light(light) => self.lights.push((id, light)),
                Shows::Overlay(is) => self.overlays.push((id, is)),
                Shows::Camera(..) => {}
            }
        }
    }

    /// What there was of those that still stand as they did. `now` gives the numbers of those.
    pub fn take_over(&mut self, was: &Stills, now: impl Fn(PlacementId) -> Option<usize>) {
        for thing in was.things.iter() {
            let Some(number) = now(was.numbers[thing.number as usize]) else {
                continue;
            };
            let shape = was.needs.shapes.get(&thing.mesh);
            let shape = shape.map(|shape| (thing.mesh, *shape));
            self.needs.shapes.extend(shape);
            let files = thing.maps.iter().flat_map(|maps| &maps.pictures);
            let files = files.filter_map(|(key, _)| was.needs.pictures.get_key_value(key));
            let files = files.map(|(key, file)| (*key, file.clone()));
            self.needs.pictures.extend(files);
            let (number, thing) = (number as u32, thing.clone());
            self.things.push(Thing { number, ..thing });
        }
        let stays = |id: PlacementId| now(id).is_some();
        let (said, boxes, lights) = (&was.seen.left_out, &was.seen.boxes, &was.seen.lights);
        let said = said.iter().filter(|(id, _)| stays(*id));
        self.left_out.extend(said.cloned());
        let boxes = boxes.iter().filter(|(id, _)| stays(**id));
        self.boxes.extend(boxes.map(|(id, at)| (*id, *at)));
        self.lights
            .extend(lights.iter().filter(|(id, _)| stays(*id)));
        let overlays = was.seen.overlays.iter().filter(|(id, _)| stays(*id));
        self.overlays.extend(overlays);
    }
}

/// What a scene is seen through.
#[derive(Clone, Debug, PartialEq)]
pub enum Through {
    /// One of its placements. Without one that can be used, it is the usual camera at the
    /// origin.
    Camera(Option<PlacementId>),
    /// Nothing that stands there.
    View(View),
}

impl From<View> for Through {
    fn from(view: View) -> Self {
        Self::View(view)
    }
}

impl From<Option<PlacementId>> for Through {
    fn from(camera: Option<PlacementId>) -> Self {
        Self::Camera(camera)
    }
}

/// Where one placement is at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whereabouts {
    /// In metres.
    pub p: [f64; 3],
    /// Where the middle of what is seen of it is.
    pub middle: [f64; 3],
    /// How high the box around that reaches.
    pub top: f64,
    /// Which way its front looks, with length 1.
    pub facing: [f64; 3],
    /// In metres per second, along its own path.
    pub speed: f64,
    /// What its own place is in, when it goes along with something.
    pub within: Option<Frame>,
}

/// Everything in `scene` at `time`, as seen through the placement or view `through`.
///
/// Whatever is made by chance here may follow from the scene and its time, and never from the
/// shot: a shot that is cut in two shows the same pictures.
#[must_use]
pub fn evaluate_scene(
    project: &Project,
    scene: SceneId,
    through: impl Into<Through>,
    time: Time,
) -> SceneMoment {
    Kept::default().evaluate_scene(project, scene, through, time)
}

impl Kept {
    /// See [`evaluate_scene`].
    pub fn evaluate_scene(
        &mut self,
        project: &Project,
        scene: SceneId,
        through: impl Into<Through>,
        time: Time,
    ) -> SceneMoment {
        let (this, project) = self.all_in(project);
        let through = this.meant(scene, through.into());
        let stills = this.stills(project, scene);
        let standing = Standing::with(this, project, scene, &stills, time);
        let mut all = seen_through(&standing, &stills, through, !this.no_light);
        this.as_one(project, &mut all);
        all
    }

    /// See [`whereabouts`].
    ///
    /// # Errors
    /// The same.
    pub fn whereabouts(
        &mut self,
        project: &Project,
        id: PlacementId,
        time: Time,
    ) -> Result<Whereabouts, String> {
        let (this, project) = self.all_in(project);
        this.stands(project, id, time).map(|is| is.whereabouts)
    }

    /// See [`camera_at`].
    ///
    /// # Errors
    /// The same.
    pub fn camera_at(
        &mut self,
        project: &Project,
        scene: SceneId,
        id: PlacementId,
        time: Time,
    ) -> Result<Camera, String> {
        let (this, project) = self.all_in(project);
        let id = this.places.as_ref().map_or(id, |is| is.meant(scene, id));
        let there = project.placements.get(&id).filter(|(at, _)| *at == scene);
        there.ok_or("this camera is not in the scene")?;
        let stands = this.stands(project, id, time)?;
        let found = stands.all.iter().find_map(seen_by);
        Ok(found.ok_or("it is not a camera")?.0)
    }

    /// The same as a view: from where it sees, how it is turned, and its lens.
    ///
    /// # Errors
    /// See [`camera_at`].
    pub fn view_at(
        &mut self,
        project: &Project,
        scene: SceneId,
        id: PlacementId,
        time: Time,
    ) -> Result<View, String> {
        let (this, project) = self.all_in(project);
        let id = this.places.as_ref().map_or(id, |is| is.meant(scene, id));
        let there = project.placements.get(&id).filter(|(at, _)| *at == scene);
        there.ok_or("this camera is not in the scene")?;
        let stands = this.stands(project, id, time)?;
        let found = stands.all.iter().find_map(seen_by);
        Ok(found.ok_or("it is not a camera")?.1)
    }
}

/// The last two steps, for one of those that a part calculates.
pub(crate) fn shown(standing: &Standing, at: usize) -> Shown {
    let mut stands = match standing.stands(at) {
        Ok(stands) => stands,
        Err(why) => {
            let (say, all) = (vec![why], Few::default());
            return Shown { say, all };
        }
    };
    let mut say = std::mem::take(&mut stands.say);
    let mut all = Few::default();
    for one in std::mem::take(&mut stands.all) {
        if let Some(is) = shows(&stands, one, &mut say) {
            all.push(is);
        }
    }
    Shown { say, all }
}

/// What there is to see of one part. `None` when that is nothing.
fn shows(stands: &Stands, one: Seen, say: &mut Vec<String>) -> Option<Shows> {
    if let Some((camera, view)) = seen_by(&one) {
        return Some(Shows::Camera(camera, Some(view)));
    }
    let (place, facing, seen) = (one.place, one.facing, stands.seen);
    match one.what {
        What::Shape(shape, surface, pictured, instead) => {
            if let Some(why) = no_picture(shape, &place) {
                // What keys make so small for a while is as somebody wants it.
                say.extend((seen && !stands.sized).then(|| why.into()));
                return None;
            }
            let instead = instead.filter(|(_, stands_for)| seen || !stands_for);
            let stands_for = instead.as_ref().is_some_and(|(_, stands_for)| *stands_for);
            say.extend(instead.map(|(why, _)| why));
            let (maps, files) = pictured.map(|is| (is.maps, is.files)).unzip();
            let thing = Thing {
                number: 0,
                mesh: shape.key(),
                place,
                surface,
                maps,
                paint: PaintKey::default(),
                seen,
                shadow: stands.shadow,
            };
            let files = files.unwrap_or_default();
            Some(Shows::Thing(thing, shape, files, stands_for))
        }
        // That was looked at before.
        What::Camera(_) => None,
        What::Light(lit, why) => {
            say.extend(why);
            // Whoever hides a light turns it off.
            seen.then(|| Shows::Light(lit.at(place.at, facing)))
        }
        What::Point(form, color, why) => {
            say.extend(why);
            seen.then_some(Shows::Overlay(Overlay {
                form,
                place,
                facing,
                color,
            }))
        }
    }
}

/// Everything that moves, put together with what stands still. Without `light` it is as bright as
/// on a sunny day, because to measure a sky takes long.
fn seen_through(
    standing: &Standing,
    stills: &Stills,
    through: Through,
    light: bool,
) -> SceneMoment {
    let (project, scene) = (standing.project, standing.scene);
    let (camera, view) = match through {
        Through::Camera(camera) => (camera, None),
        Through::View(view) => (None, Some(view)),
    };
    let of = project.scenes.get(&scene);
    let photo = of.and_then(|scene| PhotoSky::of(&scene.sky));
    let sky = of.map(|scene| &scene.sky);
    let sky = sky.filter(|sky| match &photo {
        Some(photo) => photo.seen.is_none(),
        None => sky.kind.as_deref() == Some("color"),
    });
    let mut all = SceneMoment {
        sky: sky.map(|sky| shown_color(sky.color.as_ref()).unwrap_or_else(|_| grey())),
        hour: of.and_then(|scene| hour_of(project, scene, standing.time())),
        daylight: of.map(Daylight::of).filter(|is| *is != Daylight::default()),
        plain: of
            .map(|scene| &scene.sky.plain)
            .filter(|is| **is != PlainDay::default())
            .cloned(),
        numbers: Arc::clone(&stills.outer.ids),
        still: Arc::clone(&stills.needs),
        ..SceneMoment::default()
    };
    // Whoever looks at a shot takes the one of its film instead.
    all.moment.finish = chosen_finish(project, None);
    all.moment.still = Arc::clone(&stills.seen_things);
    // A camera never counts as standing still.
    let mut seen_from = None;
    let mut seen = Given::default();
    for (at, (number, id)) in standing.ids().enumerate() {
        let shown = shown(standing, at);
        if camera == Some(id) {
            seen_from = shown.all.iter().find_map(|one| match one {
                Shows::Camera(camera, view) => Some((*camera, view.clone())),
                _ => None,
            });
        }
        seen.add(number, id, shown);
    }
    all.moment.things = stills.outer.seen(seen.things);
    (all.shapes, all.pictures) = (seen.needs.shapes, seen.needs.pictures);
    if let Some(photo) = &photo {
        let files = photo.seen.iter().chain([&photo.light]);
        let files = files.map(|file| (file.key(), file.clone()));
        all.pictures.extend(files);
    }
    all.photo = photo;
    (all.left_out, all.boxes) = (seen.left_out, seen.boxes);

    // By their ids, no matter which of them stand still.
    all.left_out.extend(stills.seen.left_out.iter().cloned());
    all.boxes
        .extend(stills.seen.boxes.iter().map(|(id, at)| (*id, *at)));
    all.overlays = seen.overlays;
    all.overlays.extend(&stills.seen.overlays);
    kino_math::sort_by(&mut all.overlays, |(a, _), (b, _)| a.cmp(b));
    // Every point adds them up, so their order must not depend on which of them stand still.
    let mut lights = seen.lights;
    lights.extend(&stills.seen.lights);
    kino_math::sort_by(&mut lights, |(a, _), (b, _)| a.cmp(b));
    // A sun that stands there says itself where it is. A moon does not.
    let moon = of.and_then(|scene| scene.sky.moon);
    let mut own = Own::default();
    let mut suns = Vec::new();
    for (id, light) in &lights {
        let Light::Sun {
            toward: way,
            lux,
            color,
            size,
            shadows,
        } = light
        else {
            continue;
        };
        let floor = f64::from(*lux) * f64::from(way[1]).max(0.0);
        if moon == Some(*id) {
            own.moon = Some(floor);
        } else {
            own.sun = Some(own.sun.unwrap_or(0.0) + floor);
            if let Some(toward) = unit(way.map(f64::from)) {
                let size = f64::from(*size);
                suns.push(SunAt {
                    toward,
                    light: Space::Linear
                        .from_acescg(color.map(f64::from))
                        .map(|x| x.max(0.0) * f64::from(*lux)),
                    radius: size / sqrt(1.0 + size * size),
                    shadows: *shadows,
                });
            }
        }
    }
    if let (Some(hour), false) = (&mut all.hour, suns.is_empty()) {
        hour.led_by(&suns);
    }
    // Only the brighter one of both shines.
    if let (Some(by_day), Some(by_night)) = (own.sun, own.moon) {
        let is_night = by_night > by_day;
        lights.retain(|(id, light)| {
            !matches!(light, Light::Sun { .. }) || (moon == Some(*id)) == is_night
        });
        all.moon = is_night;
    } else {
        all.moon = own.moon.is_some();
    }
    let lights = lights.into_iter().map(|(_, light)| light);
    all.moment.lights.extend(lights);
    all.moment.ev = of.filter(|_| light).map_or(Camera::SUNNY, |scene| {
        ev_under(project, scene, all.hour.as_ref(), own)
    });
    all.moment.camera.ev = all.moment.ev;
    all.moment.corners = corners_at(of, standing.time());
    all.moment.fog = of
        .and_then(|scene| fog_at(scene, standing.time()))
        .filter(|fog| fog.density > 0.0 && fog.max > 0.0);
    kino_math::sort_by(&mut all.left_out, |(a, _), (b, _)| a.cmp(b));

    if let Some((camera, view)) = seen_from {
        let camera = exposed(project, None, all.moment.ev, camera);
        (all.moment.camera, all.camera) = (camera, view);
    } else if let Some(id) = camera
        && !all.left_out.iter().any(|(left, _)| *left == id)
    {
        all.left_out
            .push((id, "it is not a camera in this scene".into()));
    }
    if view.is_some_and(|view| !all.see_from(project, view)) {
        let why = "this view has no direction, or no lens";
        all.left_out.push((PlacementId::default(), why.into()));
    }
    all.leave_out_what_is_far(stills.far);
    all
}

impl SceneMoment {
    /// None of the things that stand still is further than `far` from the origin along any axis.
    fn leave_out_what_is_far(&mut self, far: f64) {
        let from = self.moment.camera.place.at;
        let is_near = |thing: &Thing| subtract(thing.place.at, from).iter().all(|x| fits(*x));
        let mut away: Vec<u32> = Vec::new();
        self.moment.things.retain(|thing| {
            let near = is_near(thing);
            away.extend((!near).then_some(thing.number));
            near
        });
        // Not even looked at, because it is hardly ever so far.
        let most = from.iter().fold(far, |sum, x| sum + x.abs());
        if !fits(most * 2.0) && !self.moment.still.iter().all(is_near) {
            let still = self.moment.still.iter().cloned();
            let (near, others): (Vec<_>, Vec<_>) = still.partition(is_near);
            away.extend(others.iter().map(|thing| thing.number));
            self.moment.still = Arc::new(near);
        }
        kino_math::sort_by(&mut away, Ord::cmp);
        away.dedup();
        for number in away {
            let id = self.numbers[number as usize];
            self.boxes.remove(&id);
            self.left_out
                .push((id, "it is too far away to be drawn".into()));
        }
    }
}

/// A camera where it stands, and the same as a view. `None` when it is none.
fn seen_by(is: &Seen) -> Option<(Camera, View)> {
    let What::Camera(lens) = is.what else {
        return None;
    };
    let place = is.place;
    let view = View {
        p: place.at,
        q: is.q,
        lens: lens.focal_mm,
        sensor: lens.sensor_mm,
        ..View::default()
    };
    Some((Camera { place, ..lens }, view))
}

/// A camera of `scene` at `time`, without the rest of the scene.
///
/// # Errors
/// When it is not there, or not a camera, or cannot be calculated yet. The text says why.
pub fn camera_at(
    project: &Project,
    scene: SceneId,
    id: PlacementId,
    time: Time,
) -> Result<Camera, String> {
    Kept::default().camera_at(project, scene, id, time)
}

/// Whether the cameras of a project see all of the width of their sensors in any picture, as they
/// did before one was cut out of the middle of it.
#[must_use]
pub fn all_across(project: &Project) -> bool {
    project.settings.calc.way("lens") < 2
}

/// The camera that sees what this view does in a project. `None` when it has no direction or no
/// lens. A flat one still has to be told what there is, see [`SceneMoment::fit`].
#[must_use]
pub fn camera_of(project: &Project, view: &View) -> Option<Camera> {
    let place = Place {
        at: view.p,
        turn: Quat(view.q).to_mat3()?,
    };
    let mut camera = Camera {
        place,
        focal_mm: view.lens,
        sensor_mm: view.sensor,
        all_across: all_across(project),
        exposure: Exposure {
            brighter: view.brighter,
            ..Exposure::default()
        },
        ..Camera::default()
    };
    let [.., back] = camera.axes()?;
    camera.flat = view.across.map(|across| {
        // Seen from above it is cut at a height, also when it is seen from the side a bit.
        let is_above = back[1] > 0.01;
        Flat {
            across,
            toward: if is_above { [0.0, 1.0, 0.0] } else { back },
            first: view.cut.filter(|_| is_above).unwrap_or(1e8),
            last: -1e8,
        }
    });
    camera.axes().map(|_| camera)
}

/// Whether the card can still calculate with it. Its numbers end at 3.4e38, and it squares them.
fn fits(x: f64) -> bool {
    x.abs() < 1e18
}

/// Why nothing would be seen of a shape, though all of it can be calculated.
fn no_picture(shape: Shape, place: &Place) -> Option<&'static str> {
    let size = shape.size;
    let columns = place.turn.columns();
    let far = [0, 1, 2].map(|axis| columns[axis].map(|x| x * size[axis]));
    let all = [size, columns[0], columns[1], columns[2]];
    let mut all = all.iter().chain(&far).flatten();
    if !all.all(|x| fits(*x)) {
        return Some("it is too large to be drawn");
    }
    // As flat as a photo it can be seen, and as thin as a line it cannot.
    let none = |axis: &usize| size[*axis] as f32 <= 0.0 || columns[*axis] == [0.0; 3];
    let flat = (0..3).filter(none).count() > 1;
    flat.then_some("it has no size in two directions")
}

/// Where the placement `id` is at `time`.
///
/// # Errors
/// When there is none, or it cannot be calculated yet. The text says why.
pub fn whereabouts(project: &Project, id: PlacementId, time: Time) -> Result<Whereabouts, String> {
    Kept::default().whereabouts(project, id, time)
}

/// These kinds have no shape of their own, so a box would say something wrong.
const NOTHING_TO_SEE: [&str; 4] = ["camera", "light", "sound", "group"];

pub(crate) enum What {
    /// And what is not as it should be, with whether it only stands for something of which nobody
    /// knows yet how it looks.
    Shape(Shape, Surface, Option<Pictured>, Option<(String, bool)>),
    Camera(Camera),
    /// And what is not as it should be.
    Light(Lit, Option<String>),
    /// See [`Overlay`], and what is not as it should be.
    Point(&'static str, [f32; 3], Option<String>),
}

/// How much light of a screen a point is without a color, or with one that cannot be read.
const ORANGE: [f32; 3] = [1.0, 0.318_546_8, 0.0];

/// Whether the measures of all shapes, lenses and lights in it are written down as they are.
pub(crate) fn measured(entity: &Entity) -> bool {
    entity.bodies().all(|(_, part)| is_measured(&part.body))
}

/// The same for one of them.
pub(crate) fn is_measured(body: &Body) -> bool {
    let mut all = body.lengths().into_iter().flatten();
    let color = body.tone().is_none_or(|is| is.fixed().is_some());
    color && all.all(|(_, is)| is.fixed().is_some())
}

/// The keys of all shapes that the entities of a project have now.
#[must_use]
pub fn shapes_in(project: &Project) -> BTreeSet<MeshKey> {
    let all = project.entities.values().flat_map(shapes_of);
    kino_math::set(all.map(|(shape, _)| shape.key()))
}

/// What a part of an entity is at `time` with these materials.
pub(crate) fn what(part: &Part, materials: &Names<Material>, time: Time) -> Result<What, String> {
    if let Some(shape) = Shape::of(&part.body, time) {
        let (surface, is_read, pictured) = surface_of(materials, &part.material, time);
        let say = (!is_read).then(|| ("its color cannot be read, so it is grey".into(), false));
        return Ok(What::Shape(shape?, surface, pictured, say));
    }
    Ok(match &part.body {
        Body::Point(body) => {
            let form = Body::FORMS.into_iter().find(|form| *form == body.form);
            let color = body.color.as_ref();
            let color = color.and_then(|color| shown_color(Some(color)).ok());
            let say = || format!("\"{}\" is not known here, so it is a cross", body.form);
            let why = form.is_none().then(say);
            What::Point(form.unwrap_or("cross"), color.unwrap_or(ORANGE), why)
        }
        Body::Camera(body) => What::Camera(Camera {
            focal_mm: now(&body.lens, "lens", time)?,
            sensor_mm: body.sensor,
            exposure: exposure(&body.exposure, time)?,
            ..Camera::default()
        }),
        Body::Sun(_) | Body::Bulb(_) | Body::Spot(_) => lit(&part.body, time)?,
        _ => {
            let kind = &part.kind;
            if NOTHING_TO_SEE.contains(&kind.as_str()) {
                return Err(format!("a \"{kind}\" of this sort cannot be shown yet"));
            }
            let why = match Part::KINDS.contains(&kind.as_str()) {
                true => format!("a \"{kind}\" cannot be shown yet, so it is a grey box"),
                false => format!("\"{kind}\" is not known here, so it is a grey box"),
            };
            What::Shape(
                Shape::block([1.0; 3]),
                Surface::default(),
                None,
                Some((why, true)),
            )
        }
    })
}

/// What a camera is set to at `time`.
fn exposure(is: &kino_document::Exposure, time: Time) -> Result<Exposure, String> {
    Ok(Exposure {
        aperture: now(&is.aperture, "aperture", time)?,
        shutter: now(&is.shutter, "shutter", time)?,
        iso: now(&is.iso, "iso", time)?,
        filter: now(&is.filter, "filter", time)?,
        brighter: now(&is.brighter, "brighter", time)?,
        motion_blur: now(&is.motion_blur, "motionBlur", time)?,
        opens: now(&is.opens, "opens", time)?,
        keep: is.keep,
    })
}

pub(crate) fn fixed<'a, T>(value: &'a Value<T>, name: &str) -> Result<&'a T, String> {
    value.fixed().ok_or_else(|| not_yet(name))
}

pub(crate) fn now<T: Field + Default + Clone>(
    value: &Value<T>,
    name: &str,
    time: Time,
) -> Result<T, String> {
    value_at(value, time).ok_or_else(|| not_yet(name))
}

fn not_yet(name: &str) -> String {
    format!("its {name} changes with time or is calculated, which is not done yet")
}
