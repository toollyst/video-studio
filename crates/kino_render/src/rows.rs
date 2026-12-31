//! What the card knows of every thing, and in which order things are drawn.
//!
//! What stands still is prepared once, as it is in the world. Only the way to it from the camera
//! is another one in every picture, and that is three numbers for each zone in which something
//! stands. A thing keeps its row for as long as it stands still, so what changes there is all
//! that has to go to the card again.

use std::cmp::Ordering;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use kino_frame::{Camera, Maps, MeshKey, PaintKey, PictureKey, Place, Repeat, Slot, Thing};
use kino_gpu::{Gpu, wgpu};
use kino_math::{dot, length, sqrt, subtract};

use crate::meshes::Back;
use crate::paints::{Looks, Paints, Sides};
use crate::pictures::Pictures;
use crate::scene_pass::{Axes, seen_from};
use crate::shadows::Cast;
use crate::{Meshes, Skipped};

/// How long each side of a zone is, in meters. A number of 32 bits tells places in it apart that
/// are 0.002 mm from each other. With a kilometer that would be 0.03 mm, which a lens sees that
/// looks at something from as near as a hand is wide.
const ZONE: f64 = 64.0;

/// How many numbers a row has.
const NUMBERS: usize = 44;
pub(crate) type Row = [u32; NUMBERS];
/// How many bytes that is.
pub(crate) const ROW_BYTES: u64 = NUMBERS as u64 * 4;

/// The pictures on a thing.
type Used = [(PictureKey, Repeat)];

/// A thing that can be drawn.
#[derive(Clone)]
pub(crate) struct Ready {
    pub(crate) paint: PaintKey,
    maps: Option<Arc<Maps>>,
    pub(crate) mesh: MeshKey,
    pub(crate) number: u32,
    pub(crate) shadow: bool,
    pub(crate) place: Place,
    surface: [f32; 16],
    /// Whether nothing can be at some points of it.
    pub(crate) holes: bool,
    /// Whether left and right are exchanged. Then its faces go around the other way.
    mirrored: bool,
    /// All of it is within so far of its origin. That is anywhere when a paint pushes it.
    reach: f64,
    /// Which row of the card it has.
    pub(crate) row: u32,
    /// Where it is when the shutter opens and when it closes, when it moves by itself then.
    pub(crate) way: Option<[Place; 2]>,
}

impl Ready {
    pub(crate) fn pictures(&self) -> &Used {
        self.maps.as_ref().map_or(&[], |maps| &maps.pictures)
    }

    /// Whether a paint can move its surface to where nobody knows.
    pub(crate) fn is_pushed(&self) -> bool {
        self.reach == f64::INFINITY
    }

    fn around(&self) -> Around {
        let [x, y, z] = self.place.at;
        [x, y, z, self.reach]
    }

    /// How to draw where it is.
    pub(crate) fn looks(&self) -> Looks {
        Looks {
            paint: self.paint,
            holes: self.holes.then(|| self.pictures().to_vec()),
        }
    }

    /// Its origin and its axes as a camera there sees them.
    pub(crate) fn seen(&self, from: [f64; 3], axes: &Axes) -> [[f32; 3]; 4] {
        let at = seen_from(axes, subtract(self.place.at, from));
        let [x, y, z] = self.place.turn.columns();
        let [x, y, z] = [x, y, z].map(|column| seen_from(axes, column));
        [at, x, y, z]
    }

    /// Whether `eye` could look into the box from `ends[0]` to `ends[1]` that is around it.
    fn is_open_to(&self, ends: &[[f32; 3]; 2], eye: &Eye) -> bool {
        let columns = self.place.turn.columns();
        let [low, high] = ends.map(|end| end.map(f64::from));
        match *eye {
            Eye::At(from, near) => {
                let from = subtract(from, self.place.at);
                // Along each of its own axes, times how large it is as a whole.
                let away = self.place.turn.cofactors();
                let whole = dot(columns[0], away[0]);
                (0..3).all(|i| {
                    let (at, near) = (dot(from, away[i]), near * length(away[i]));
                    let (a, b) = (low[i] * whole, high[i] * whole);
                    at >= a.min(b) - near && at <= a.max(b) + near
                })
            }
            Eye::Flat(toward, first) => {
                let most = |i: usize| {
                    let along = dot(toward, columns[i]);
                    (along * low[i]).max(along * high[i])
                };
                dot(toward, self.place.at) + most(0) + most(1) + most(2) >= first
            }
        }
    }

    /// In which order things are drawn: those beside each other that are drawn in the same way,
    /// and then by their numbers. Of two surfaces at the same depth the first one stays, so this
    /// must depend on nothing else.
    fn order(&self, other: &Self) -> Ordering {
        let groups = (self.paint, self.holes).cmp(&(other.paint, other.holes));
        let groups = groups.then_with(|| self.pictures().cmp(other.pictures()));
        let mine = (self.mesh, self.mirrored, self.number);
        groups.then(mine.cmp(&(other.mesh, other.mirrored, other.number)))
    }

    fn is_drawn_like(&self, other: &Self) -> bool {
        (self.paint, self.holes, self.mesh, self.mirrored)
            == (other.paint, other.holes, other.mesh, other.mirrored)
            && self.pictures() == other.pictures()
    }

    /// What the card gets. It stands at `at` in a zone, `takes` are the first of what it takes out
    /// of pictures and how many, and then the same for what makes holes. `number` is what is drawn
    /// when it matters which one it is.
    fn numbers(&self, (zone, at): (u32, [f32; 3]), takes: [u32; 2], number: u32) -> Row {
        let turn = self.place.turn;
        let cofactors = turn.cofactors();
        let largest = largest(&cofactors);
        let normals = cofactors.map(|column| column.map(|x| (x / largest) as f32));
        let [x, y, z] = turn.columns().map(|column| column.map(|x| x as f32));
        let [nx, ny, nz] = normals;
        let all = [at, x, y, z, nx, ny, nz];
        let more = [zone, takes[0], takes[1], number, 0, 0, 0];
        let mut row = [0; NUMBERS];
        let mut to = row.iter_mut();
        for (three, last) in all.into_iter().zip(more) {
            let four = three.map(f32::to_bits).into_iter().chain([last]);
            four.zip(&mut to).for_each(|(x, to)| *to = x);
        }
        self.surface
            .into_iter()
            .zip(to)
            .for_each(|(x, to)| *to = x.to_bits());
        row
    }
}

/// The middle of something, and how far it reaches from there at most.
type Around = [f64; 4];

/// From where something is seen.
pub(crate) enum Eye {
    /// From here. What is as near as that is not in the picture.
    At([f64; 3], f64),
    /// In a flat picture from everywhere along this way, and from so far on it.
    Flat([f64; 3], f64),
}

impl Eye {
    pub(crate) fn of(camera: &Camera, aspect: f64) -> Self {
        if let Some(flat) = &camera.flat {
            return Self::Flat(flat.toward, flat.first);
        }
        let [x, y] = camera.scale(aspect).map(|s| 1.0 / (s * s));
        // Its corners are further away than its middle.
        Self::At(camera.place.at, camera.near * sqrt(1.0 + x + y))
    }

    /// Whether something in there can be so near that it is cut off.
    fn reaches(&self, [x, y, z, reach]: &Around) -> bool {
        match *self {
            Self::At(from, near) => {
                let (way, far) = (subtract(from, [*x, *y, *z]), reach + near);
                dot(way, way) <= far * far
            }
            Self::Flat(toward, first) => {
                dot(toward, [*x, *y, *z]) + reach * length(toward) >= first
            }
        }
    }
}

/// What a picture shows: all that is on the right side of each of these planes, where
/// `dot(xyz, place) + w` is not below 0. How long `xyz` is does not matter.
#[derive(Default)]
pub(crate) struct View(Vec<[f64; 4]>);

impl View {
    /// `lens` is as the shader has it, and `axes` are those of the camera.
    pub(crate) fn of(camera: &Camera, lens: [f32; 3], axes: &Axes, size: [u32; 2]) -> Self {
        // Several pictures of one moment lie up to a point beside each other.
        let more = |side: u32| 1.0 + 2.0 / f64::from(side.max(1));
        let [sx, sy, near] = lens.map(f64::from);
        let [sx, sy] = [sx / more(size[0]), sy / more(size[1])];
        let deep = if camera.flat.is_some() { 0.0 } else { 1.0 };
        let mut all = vec![
            [-sx, 0.0, -deep, 1.0 - deep],
            [sx, 0.0, -deep, 1.0 - deep],
            [0.0, -sy, -deep, 1.0 - deep],
            [0.0, sy, -deep, 1.0 - deep],
        ];
        if camera.flat.is_none() {
            all.push([0.0, 0.0, -1.0, -near]);
        }
        for plane in &mut all {
            let [x, y, z, w] = *plane;
            let way = [0, 1, 2].map(|i| axes[0][i] * x + axes[1][i] * y + axes[2][i] * z);
            let long = length(way).max(1e-300);
            let way = way.map(|x| x / long);
            *plane = [way[0], way[1], way[2], w / long - dot(way, camera.place.at)];
        }
        Self(all)
    }

    /// Whether some of that can be in the picture. The card counts with fewer digits, so what is
    /// only just beside it is taken for seen.
    fn shows(&self, [x, y, z, reach]: &Around) -> bool {
        let far = x.abs() + y.abs() + z.abs() + reach;
        self.0.iter().all(|[a, b, c, w]| {
            let from = a * x + b * y + c * z + w;
            // This is so as well when it reaches everywhere.
            from >= -reach - (far + w.abs()) * 1e-6
        })
    }
}

fn largest(cofactors: &[[f64; 3]; 3]) -> f64 {
    let all = cofactors.iter().flatten();
    all.fold(0.0, |largest: f64, x| largest.max(x.abs()))
}

/// Which count of [`Skipped`] goes up.
type Reason = fn(&mut Skipped) -> &mut u32;

/// Gets a thing ready. A place that is relative to a camera is as good as one in the world.
pub(crate) fn prepare(thing: &Thing, meshes: &Meshes, paints: &Paints) -> Result<Ready, Reason> {
    if !thing.seen {
        return Err(|skipped| &mut skipped.hidden);
    }
    let Place { at, turn } = thing.place;
    let surface = thing.surface.numbers();
    let mesh = meshes.get(thing.mesh);
    let columns = turn.columns();
    let ends = mesh.flatten().map_or([[0.0; 3]; 2], |mesh| mesh.ends);
    let far = ends.map(|end| [0, 1, 2].map(|i| columns[i].map(|x| x * f64::from(end[i]))));
    // Along each axis the further one of both ends.
    let most = |i: usize| length(far[0][i]).max(length(far[1][i]));
    let reach = most(0) + most(1) + most(2);
    let places = at.into_iter().chain(columns.into_iter().flatten());
    let places = places.chain(far.into_iter().flatten().flatten());
    // The card has to square them, and some take many seconds for what they cannot.
    let fits = |x: f64| x.abs() < 1e18;
    if !places.into_iter().all(fits) || !surface.iter().all(|x| x.is_finite()) {
        return Err(|skipped| &mut skipped.not_a_number);
    }
    // As flat as a photo it is seen, and as thin as a line it is not.
    if largest(&turn.cofactors()) == 0.0 || matches!(mesh, Some(None)) {
        return Err(|skipped| &mut skipped.no_size);
    }
    if mesh.is_none() {
        return Err(|skipped| &mut skipped.no_mesh);
    }
    let mut takes = thing.maps.iter().flat_map(|maps| &maps.takes);
    let [_, cuts] = paints.does(thing.paint);
    let holes = cuts || takes.any(|take| take.slot == Slot::Opacity);
    let [.., opacity] = surface;
    // It is one hole as a whole.
    if !holes && opacity < 0.5 {
        return Err(|skipped| &mut skipped.hidden);
    }
    let mirrored = dot(columns[0], turn.cofactors()[0]) < 0.0;
    let [pushes, _] = paints.does(thing.paint);
    Ok(Ready {
        mirrored,
        reach: if pushes { f64::INFINITY } else { reach },
        paint: thing.paint,
        maps: thing.maps.clone(),
        mesh: thing.mesh,
        number: thing.number,
        shadow: thing.shadow,
        place: thing.place,
        surface,
        holes,
        row: 0,
        way: None,
    })
}

/// Where every picture lies on what has it, and which one that is.
pub(crate) type Takes = Vec<[u32; 12]>;

/// Looks up where the pictures lie on this one. Gives what of `takes` it has, and what of that
/// can make holes, each as the first one and, in the lowest four bits, how many. `before` more are
/// in front of `takes`.
fn take(
    one: &Ready,
    takes: &mut Takes,
    before: usize,
    (meshes, pictures, paints): (&Meshes, &Pictures, &Paints),
) -> [u32; 2] {
    let Some(maps) = &one.maps else {
        return [0; 2];
    };
    let uvs = meshes.get(one.mesh).flatten().is_some_and(|mesh| mesh.uvs);
    let first = before + takes.len();
    let mut holes = [0; 2];
    for take in &maps.takes {
        let Some(row) = pictures.take(maps, take, uvs) else {
            continue;
        };
        if take.slot == Slot::Opacity {
            holes = [before + takes.len(), 1];
        }
        takes.push(row);
    }
    let all = [first, before + takes.len() - first];
    if paints.does(one.paint)[1] {
        holes = all;
    }
    [all, holes].map(|[first, count]| (first << 4 | count) as u32)
}

/// What can be on the card, each with a number that changes when something is put there.
type OnCard<'a> = (&'a Meshes, &'a Pictures, &'a Paints);

/// All that stands still at some place, as it is in the world.
pub(crate) struct Still {
    of: Arc<Vec<Thing>>,
    /// Those that can be drawn, in the order in which they are.
    things: Vec<Ready>,
    /// Where each of these is.
    around: Vec<Around>,
    rows: Vec<Row>,
    takes: Takes,
    /// Where the zones are.
    pub(crate) zones: Vec<[f64; 3]>,
    /// What each is for a light that looks at it.
    casts: Vec<Cast>,
    /// What cannot be drawn of it.
    pub(crate) skipped: Skipped,
    /// Whether there are pictures on some.
    has_maps: bool,
    /// What was put on the card when this was made: shapes, pictures and paints.
    made_with: [u64; 3],
}

impl Still {
    /// Whether it would be the same with what is on the card now.
    fn is_good(&self, now: [u64; 3]) -> bool {
        let [meshes, pictures, paints] = self.made_with;
        (meshes == now[0] || self.skipped.no_mesh == 0)
            && (pictures == now[1] || !self.has_maps)
            && paints == now[2]
    }

    /// `was` is what these were before. What is still there keeps its row.
    fn new(of: &Arc<Vec<Thing>>, was: Option<&Self>, on_card: OnCard<'_>) -> Self {
        let (meshes, _, paints) = on_card;
        let mut skipped = Skipped::default();
        let mut things = Vec::with_capacity(of.len());
        for thing in &**of {
            match prepare(thing, meshes, paints) {
                Ok(one) => things.push(one),
                Err(count) => *count(&mut skipped) += 1,
            }
        }
        let numbers = |a: &Ready, b: &Ready| a.number.cmp(&b.number);
        if !things.is_sorted_by(|a, b| a.number <= b.number) {
            kino_math::sort_by(&mut things, numbers);
        }
        give_rows(&mut things, was);

        // As long as most of them are used the zones stay as they are.
        let mut zones = was.map_or_else(Vec::new, |was| was.zones.clone());
        let mut is = Self::filled(&things, zones.clone(), on_card);
        if is.3 * 2 + 16 < is.2.len() {
            zones.clear();
            is = Self::filled(&things, zones, on_card);
        }
        let (rows, takes, zones, _) = is;
        kino_math::sort_by(&mut things, Ready::order);
        let cast = |one: &Ready| {
            let row = &rows[one.row as usize];
            Cast::of(one, print(one, row, (&takes, 0), on_card), meshes)
        };
        Self {
            casts: things.iter().map(cast).collect(),
            of: Arc::clone(of),
            has_maps: things.iter().any(|one| one.maps.is_some()),
            around: things.iter().map(Ready::around).collect(),
            things,
            rows,
            takes,
            zones,
            skipped,
            made_with: versions(on_card),
        }
    }

    /// The rows of things, what they take out of pictures, the zones they are in, and how many of
    /// these are used.
    fn filled(
        things: &[Ready],
        mut zones: Vec<[f64; 3]>,
        on_card: OnCard<'_>,
    ) -> (Vec<Row>, Takes, Vec<[f64; 3]>, usize) {
        let count = things.iter().map(|one| one.row + 1).max().unwrap_or(0);
        let (mut rows, mut takes) = (vec![[0; NUMBERS]; count as usize], Takes::new());
        let key = |zone: &[f64; 3]| zone.map(f64::to_bits);
        let all = (0_u32..).zip(&zones);
        let mut there = kino_math::map(all.map(|(at, zone)| (key(zone), at)));
        let mut used = kino_math::set([]);
        for one in things {
            // Its middle is the origin, so that both ends are as near.
            let zone = one.place.at.map(|x| (x / ZONE).round() * ZONE + 0.0);
            let at = subtract(one.place.at, zone).map(|x| x as f32);
            let number = *there.entry(key(&zone)).or_insert_with(|| {
                zones.push(zone);
                zones.len() as u32 - 1
            });
            used.insert(number);
            let takes = take(one, &mut takes, 0, on_card);
            // The first one is around the camera.
            rows[one.row as usize] = one.numbers((number + 1, at), takes, one.number + 1);
        }
        (rows, takes, zones, used.len())
    }

    /// How many of these things stood just so before.
    fn alike(&self, of: &[Thing]) -> usize {
        // Both are in the order of their numbers.
        let mut mine = self.of.iter().peekable();
        let is_there = |one: &&Thing| {
            while mine.next_if(|other| other.number < one.number).is_some() {}
            mine.next_if(|other| other.number == one.number)
                .is_some_and(|other| (other.mesh, other.place) == (one.mesh, one.place))
        };
        of.iter().filter(is_there).count()
    }
}

/// Gives each thing a row: the one it had before, or one that nobody has any more, or a new one.
/// They are in the order of their numbers.
fn give_rows(things: &mut [Ready], was: Option<&Still>) {
    let old = was.map_or(&[][..], |was| &was.things);
    let mut had: Vec<(u32, u32)> = old.iter().map(|one| (one.number, one.row)).collect();
    kino_math::sort_by(&mut had, Ord::cmp);
    let mut free = Vec::new();
    let mut had = had.into_iter().peekable();
    let mut without = Vec::new();
    for (at, one) in things.iter_mut().enumerate() {
        while let Some((_, row)) = had.next_if(|(number, _)| *number < one.number) {
            free.push(row);
        }
        match had.next_if(|(number, _)| *number == one.number) {
            Some((_, row)) => one.row = row,
            None => without.push(at),
        }
    }
    free.extend(had.map(|(_, row)| row));
    kino_math::sort_by(&mut free, |a, b| b.cmp(a));
    let mut next = old.iter().map(|one| one.row + 1).max().unwrap_or(0);
    for at in without {
        things[at].row = free.pop().unwrap_or_else(|| {
            next += 1;
            next - 1
        });
    }
}

/// A number that is another one when what a light sees of this does change. Where that is only
/// depends on its shape and its place, unless it has holes or something pushes it.
fn print(one: &Ready, row: &Row, (takes, before): (&Takes, usize), on_card: OnCard<'_>) -> u128 {
    let mut print = Print::default();
    print.add([one.mesh.0]);
    print.add(one.place.at.map(f64::to_bits));
    print.add(
        one.place
            .turn
            .0
            .as_flattened()
            .iter()
            .map(|x| u64::from(x.to_bits())),
    );
    if one.holes || on_card.2.does(one.paint)[0] {
        let [_, pictures, paints] = versions(on_card);
        print.add([one.paint.0, pictures, paints]);
        print.add(one.surface.map(|x| u64::from(x.to_bits())));
        for which in [row[7], row[11]] {
            let (first, count) = ((which >> 4) as usize, which as usize & 15);
            let all = (first..first + count).filter_map(|at| takes.get(at - before));
            print.add(all.flatten().map(|x| u64::from(*x)));
            print.add([count as u64]);
        }
    }
    print.0
}

/// Puts many numbers into one (Fowler, Noll and Vo, "FNV-1a").
pub(crate) struct Print(pub(crate) u128);

impl Default for Print {
    fn default() -> Self {
        Self(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d)
    }
}

impl Print {
    pub(crate) fn add(&mut self, all: impl IntoIterator<Item = u64>) {
        for x in all {
            for part in x.to_le_bytes() {
                let mixed =
                    (self.0 ^ u128::from(part)).wrapping_mul(0x0100_0000_0000_0000_0000_013b);
                self.0 = mixed;
            }
        }
    }
}

fn versions((meshes, pictures, paints): OnCard<'_>) -> [u64; 3] {
    [meshes.version(), pictures.version(), paints.version()]
}

/// What stands still in the scenes that were drawn last. All that draws has the same one.
#[derive(Default)]
pub(crate) struct Stills(Vec<Rc<Still>>);

/// So many are kept.
const SCENES: usize = 4;

impl Stills {
    pub(crate) fn of(&mut self, of: &Arc<Vec<Thing>>, on_card: OnCard<'_>) -> Rc<Still> {
        let now = versions(on_card);
        let same = self.0.iter().position(|one| Arc::ptr_eq(&one.of, of));
        let was = same.or_else(|| {
            let alike = self.0.iter().map(|one| one.alike(of)).enumerate();
            let best = alike.max_by_key(|(_, count)| *count);
            best.filter(|(_, count)| count * 2 >= of.len())
                .map(|(at, _)| at)
        });
        let was = was.map(|at| self.0.remove(at));
        let is = match was {
            Some(was) if same.is_some() && was.is_good(now) => was,
            was => Rc::new(Still::new(of, was.as_deref(), on_card)),
        };
        if self.0.len() == SCENES {
            self.0.remove(0);
        }
        self.0.push(Rc::clone(&is));
        is
    }
}

/// Things beside each other in the order that are drawn in the same way.
#[derive(Clone)]
pub(crate) struct Run {
    /// One of them.
    pub(crate) like: usize,
    pub(crate) all: Range<u32>,
}

/// All that can be drawn, in order, and what of it is in a picture.
#[derive(Default)]
pub(crate) struct List {
    still: Option<Rc<Still>>,
    /// Those that may move, in their order, and then what is only there faintly.
    moving: Vec<Ready>,
    /// How many of these are there faintly.
    ghosts: usize,
    /// Which one comes when. From [`MOVES`] on they are of `moving`.
    order: Vec<u32>,
    whole: Vec<Run>,
    /// What of that is drawn, because the picture shows it.
    shown: Vec<u32>,
    pub(crate) runs: Vec<Run>,
    /// Goes up when what is drawn does change.
    version: u64,
    /// What the card gets of those that may move.
    rows: Vec<Row>,
    takes: Takes,
    /// What each of these is for a light that looks at it.
    casts: Vec<Cast>,
    /// The rows of the card that are for what stands still, and how much of what they take.
    room: [u32; 2],
}

const MOVES: u32 = 1 << 31;

/// Things of one color that are only there faintly.
pub(crate) type Faint = (u32, Vec<Ready>);

impl List {
    /// How many are drawn, without those that are there faintly.
    pub(crate) fn len(&self) -> usize {
        self.shown.len() - self.ghosts
    }

    /// Which one is drawn as this one.
    pub(crate) fn get(&self, at: usize) -> &Ready {
        self.which(self.shown[at])
    }

    /// All that there are, also what the picture does not show. It can throw a shadow into it.
    /// Those that stand still come first.
    pub(crate) fn casts(&self) -> impl Iterator<Item = (u32, &Cast)> {
        let still = self.still.as_ref().map_or(&[][..], |still| &still.casts);
        let moving = self.casts.iter();
        (0..).zip(still).chain((MOVES..).zip(moving))
    }

    pub(crate) fn cast(&self, which: u32) -> &Cast {
        match (which.checked_sub(MOVES), &self.still) {
            (Some(at), _) => &self.casts[at as usize],
            (None, Some(still)) => &still.casts[which as usize],
            (None, None) => unreachable!("nothing stands still"),
        }
    }

    /// Those that the picture shows.
    pub(crate) fn shown(&self) -> &[u32] {
        &self.shown[..self.len()]
    }

    /// Whether this one may move.
    pub(crate) fn moves(which: u32) -> bool {
        which >= MOVES
    }

    /// Where the zones are in which something stands still, as [`Table::put`] counts them.
    pub(crate) fn zones(&self) -> &[[f64; 3]] {
        self.still.as_ref().map_or(&[][..], |still| &still.zones)
    }

    pub(crate) fn which(&self, which: u32) -> &Ready {
        match (which.checked_sub(MOVES), &self.still) {
            (Some(at), _) => &self.moving[at as usize],
            (None, Some(still)) => &still.things[which as usize],
            (None, None) => unreachable!("nothing stands still"),
        }
    }

    /// Those that are so near that `eye` could look into them, as they stand in the order. Nearly
    /// always there are none, however many things there are. The first ones come first.
    pub(crate) fn near(&self, eye: &Eye, meshes: &Meshes) -> Vec<u32> {
        let still = self.still.as_ref().map_or(&[][..], |still| &still.around);
        let moving = self.moving.iter().map(Ready::around);
        let all = (0..).zip(still.iter().copied());
        let all = all.chain((MOVES..).zip(moving));
        let near = all.filter(|(_, around)| eye.reaches(around));
        let open = near.map(|(which, _)| which).filter(|which| {
            let one = self.which(*which);
            let mesh = meshes.get(one.mesh).flatten();
            let mesh = mesh.filter(|mesh| mesh.back == Back::Inside);
            mesh.is_some_and(|mesh| one.is_open_to(&mesh.ends, eye))
        });
        open.collect()
    }

    /// Which faces of these can be seen, when those are `near`. From outside nobody sees one from
    /// behind. Where a face is thinner than a point of the picture, however, one from behind it
    /// can win there, and it would be as dark as the side that is turned away.
    pub(crate) fn sides(&self, run: &Run, near: &[u32], meshes: &Meshes, paints: &Paints) -> Sides {
        let like = self.get(run.like);
        let mesh = meshes.get(like.mesh).flatten();
        let [pushes, _] = paints.does(like.paint);
        let back = mesh.map_or(Back::Seen, |mesh| mesh.back);
        if like.holes || pushes || back == Back::Seen {
            return Sides::Both;
        }
        let Range { start, end } = run.all;
        let all = &self.shown[start as usize..end as usize];
        if !near.is_empty() && all.iter().any(|which| near.binary_search(which).is_ok()) {
            return Sides::Both;
        }
        match like.mirrored {
            true => Sides::Mirrored,
            false => Sides::Front,
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &Ready> {
        (0..self.len()).map(|at| self.get(at))
    }

    /// Those that are there faintly.
    pub(crate) fn faint(&self) -> Range<usize> {
        self.len()..self.shown.len()
    }

    /// How many can move, how many cannot, and how many of both the picture does not show.
    pub(crate) fn counts(&self) -> [usize; 3] {
        let moving = self.moving.len() - self.ghosts;
        let all = self.order.len();
        [moving, all - self.moving.len(), all - self.shown.len()]
    }

    /// Takes in what is drawn next. `from` is where the camera is, and `view` what it sees.
    pub(crate) fn fill(
        &mut self,
        still: Rc<Still>,
        mut moving: Vec<Ready>,
        ghosts: Vec<Faint>,
        (from, view): ([f64; 3], &View),
        on_card: OnCard<'_>,
    ) {
        let room = [still.rows.len(), still.takes.len()].map(|x| roomy(x as u64) as u32);
        kino_math::sort_by(&mut moving, Ready::order);
        let ends = moving.len();
        let mut colors = Vec::new();
        for (color, all) in ghosts {
            colors.resize(colors.len() + all.len(), color);
            moving.extend(all);
        }
        // Those that share a shape beside each other.
        let mut faint: Vec<_> = moving.drain(ends..).zip(colors).collect();
        kino_math::sort_by(&mut faint, |(a, _), (b, _)| {
            (a.paint, a.mesh).cmp(&(b.paint, b.mesh))
        });
        self.rows.clear();
        self.takes.clear();
        let numbers = moving.iter().map(|one| one.number + 1).collect::<Vec<_>>();
        let (faint, colors): (Vec<_>, Vec<_>) = faint.into_iter().unzip();
        let ghosts = faint.len();
        moving.extend(faint);
        for (n, (one, number)) in moving
            .iter_mut()
            .zip(numbers.into_iter().chain(colors))
            .enumerate()
        {
            one.row = room[0] + n as u32;
            let at = subtract(one.place.at, from).map(|x| x as f32);
            let takes = take(one, &mut self.takes, room[1] as usize, on_card);
            self.rows.push(one.numbers((0, at), takes, number));
        }

        self.casts.clear();
        let own = (&self.takes, room[1] as usize);
        for (one, row) in moving[..ends].iter().zip(&self.rows) {
            let print = print(one, row, own, on_card);
            self.casts.push(Cast::of(one, print, on_card.0));
        }

        let is_same = self.room == room
            && (self.still.as_ref()).is_some_and(|was| Rc::ptr_eq(was, &still))
            && (self.ghosts, self.moving.len()) == (ghosts, moving.len())
            && (self.moving.iter().zip(&moving))
                .all(|(a, b)| a.number == b.number && a.is_drawn_like(b));
        (self.moving, self.ghosts, self.room) = (moving, ghosts, room);
        self.still = Some(still);
        if !is_same {
            self.arrange();
        }
        self.look(view, !is_same);
    }

    /// Finds what the picture shows.
    fn look(&mut self, view: &View, is_new: bool) {
        let still = self.still.as_ref().map_or(&[][..], |still| &still.around);
        let ends = self.order.len() - self.ghosts;
        let mut shown = Vec::with_capacity(self.shown.len().max(FEW as usize));
        let mut runs = Vec::with_capacity(self.runs.len());
        for run in &self.whole {
            let first = shown.len();
            let all = &self.order[run.all.start as usize..run.all.end as usize];
            shown.extend(all.iter().filter(|which| match which.checked_sub(MOVES) {
                Some(at) => view.shows(&self.moving[at as usize].around()),
                None => view.shows(&still[**which as usize]),
            }));
            if shown.len() > first {
                runs.push(Run {
                    like: first,
                    all: first as u32..shown.len() as u32,
                });
            }
        }
        shown.extend(&self.order[ends..]);
        if is_new || self.shown != shown {
            self.version += 1;
            (self.shown, self.runs) = (shown, runs);
        }
    }

    /// Finds the order.
    fn arrange(&mut self) {
        let still = self.still.as_ref().map_or(&[][..], |still| &still.things);
        let ends = self.moving.len() - self.ghosts;
        let (moving, _) = self.moving.split_at(ends);
        let mut order = Vec::with_capacity(still.len() + self.moving.len());
        let mut next = moving.iter().zip(MOVES..).peekable();
        for (one, at) in still.iter().zip(0..) {
            while let Some((_, at)) = next.next_if(|(other, _)| other.order(one).is_lt()) {
                order.push(at);
            }
            order.push(at);
        }
        order.extend(next.map(|(_, at)| at));
        order.extend((ends..self.moving.len()).map(|at| MOVES + at as u32));
        self.order = order;
        let mut runs: Vec<Run> = Vec::new();
        for (at, which) in self.order[..self.order.len() - self.ghosts]
            .iter()
            .enumerate()
        {
            let one = self.which(*which);
            match runs.last_mut() {
                Some(run) if self.which(self.order[run.like]).is_drawn_like(one) => {
                    run.all.end += 1;
                }
                _ => runs.push(Run {
                    like: at,
                    all: at as u32..at as u32 + 1,
                }),
            }
        }
        self.whole = runs;
    }
}

/// What the shaders look up things in.
#[derive(Default)]
pub(crate) struct Table {
    /// The rows, what is taken out of pictures, where the zones are, and the order.
    buffers: Option<[wgpu::Buffer; 4]>,
    /// What stands still there.
    still: Option<Rc<Still>>,
    /// The version of the order that is there, and the rows in it.
    version: u64,
    order: Vec<u32>,
}

/// What each of the buffers has at least so many bytes of, and what it is for.
const EACH: [(&str, u64, wgpu::BufferUsages); 4] = [
    ("things", ROW_BYTES, wgpu::BufferUsages::STORAGE),
    ("takes", 48, wgpu::BufferUsages::STORAGE),
    ("zones", 16, wgpu::BufferUsages::STORAGE),
    ("order", 4, wgpu::BufferUsages::VERTEX),
];

impl Table {
    /// Where the rows, the takes and the zones are.
    pub(crate) fn looked_up(&self) -> Option<[&wgpu::Buffer; 3]> {
        let [rows, takes, zones, _] = self.buffers.as_ref()?;
        Some([rows, takes, zones])
    }

    /// How many bytes all of it has.
    pub(crate) fn bytes(&self) -> u64 {
        self.buffers.iter().flatten().map(wgpu::Buffer::size).sum()
    }

    pub(crate) fn order(&self) -> Option<&wgpu::Buffer> {
        self.buffers.as_ref().map(|[.., order]| order)
    }

    /// Gets all of this onto the card that is not there yet. `from` is where the camera is. Gives
    /// whether the buffers are others than before, and how many bytes went there.
    pub(crate) fn put(&mut self, gpu: &Gpu, list: &List, from: [f64; 3]) -> (bool, u64) {
        let Some(still) = list.still.as_ref().filter(|_| !list.order.is_empty()) else {
            return (false, 0);
        };
        let zones = still.zones.iter().map(|zone| {
            let [x, y, z] = subtract(*zone, from).map(|x| x as f32);
            [x, y, z, 0.0]
        });
        let zones: Vec<[f32; 4]> = std::iter::once([0.0; 4]).chain(zones).collect();
        let needed = [
            u64::from(list.room[0]) + list.rows.len() as u64,
            u64::from(list.room[1]) + list.takes.len() as u64,
            zones.len() as u64,
            list.order.len() as u64,
        ];
        let is_enough = |there: &[wgpu::Buffer; 4]| {
            let mut all = there.iter().zip(needed).zip(EACH);
            all.all(|((there, count), (_, each, _))| there.size() >= count * each)
        };
        let is_new = !self.buffers.as_ref().is_some_and(is_enough);
        if is_new {
            (self.still, self.version, self.order) = (None, 0, Vec::new());
            let mut of = needed.into_iter().zip(EACH);
            self.buffers = Some(std::array::from_fn(|_| {
                let (count, (label, each, usage)) = of.next().unwrap_or((1, EACH[0]));
                gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size: roomy(count + FEW) * each,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            }));
        }
        let Some([rows, takes, places, order]) = &self.buffers else {
            return (is_new, 0);
        };
        let mut sent = 0;
        let mut send = |to: &wgpu::Buffer, at: u64, bytes: &[u8]| {
            if !bytes.is_empty() {
                gpu.queue.write_buffer(to, at, bytes);
                sent += bytes.len() as u64;
            }
        };
        if !(self.still.as_ref()).is_some_and(|was| Rc::ptr_eq(was, still)) {
            let was = self.still.as_ref();
            let old = was.map_or(&[][..], |was| &was.rows);
            for part in different(old, &still.rows) {
                let at = part.start as u64 * ROW_BYTES;
                send(rows, at, &words(still.rows[part].as_flattened()));
            }
            let old = was.map_or(&[][..], |was| &was.takes);
            for part in different(old, &still.takes) {
                let at = part.start as u64 * 48;
                send(takes, at, &words(still.takes[part].as_flattened()));
            }
            self.still = Some(Rc::clone(still));
        }
        let moving = words(list.rows.as_flattened());
        send(rows, u64::from(list.room[0]) * ROW_BYTES, &moving);
        let taken = words(list.takes.as_flattened());
        send(takes, u64::from(list.room[1]) * 48, &taken);
        send(places, 0, &crate::scene_pass::bytes(zones.as_flattened()));
        if self.version != list.version {
            let all = 0..list.shown.len();
            let all: Vec<u32> = all.map(|at| list.get(at).row).collect();
            for part in different(&self.order, &all) {
                send(order, part.start as u64 * 4, &words(&all[part]));
            }
            (self.version, self.order) = (list.version, all);
        }
        (is_new, sent)
    }
}

/// So many more fit, or an eighth, before something larger is needed.
const FEW: u64 = 64;

fn roomy(count: u64) -> u64 {
    count.next_multiple_of((count.next_power_of_two() / 8).max(FEW))
}

pub(crate) fn words(all: &[u32]) -> Vec<u8> {
    all.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// Which parts of `now` are not in `was` at the same place. Two that are near each other are one,
/// and when there are very many all of it is.
fn different<T: PartialEq>(was: &[T], now: &[T]) -> Vec<Range<usize>> {
    const NEAR: usize = 4;
    const MANY: usize = 200;
    let mut parts: Vec<Range<usize>> = Vec::new();
    for (at, one) in now.iter().enumerate() {
        if was.get(at) == Some(one) {
            continue;
        }
        match parts.last_mut() {
            Some(last) if at <= last.end + NEAR => last.end = at + 1,
            _ => parts.push(at..at + 1),
        }
    }
    match (parts.first(), parts.last()) {
        (Some(Range { start, .. }), Some(Range { end, .. })) if parts.len() > MANY => {
            std::iter::once(*start..*end).collect()
        }
        _ => parts,
    }
}

/// Things as they are seen from there. It is for what is only in one picture.
pub(crate) fn faint(things: &[Thing], color: u32, meshes: &Meshes, paints: &Paints) -> Faint {
    let ready = things.iter();
    let ready = ready.filter_map(|thing| prepare(thing, meshes, paints).ok());
    (color, ready.collect())
}
