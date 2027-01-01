//! What everything that can be done answers. The types of the web side are made from this, and a
//! test of the engine holds the real answers against it.

use crate::shape::{FRACTION, PAIR, POINT as THREE, Shape, TURN as FOUR, group, named};
use Shape::{Any, Either, Group, List, Named, Number, OrNull, Row, Text, Whole, Word, Yes};

/// As somebody wrote it.
const COLOR: Shape = named!["Color":
    space: Word(&["srgb", "p3", "acescg", "linear"]),
    /// Red, green and blue.
    v: POINT,
    /// How bright 1 is on a screen, which is 100 when it is missing.
    nits: Number => maybe,
];
const POINT: Shape = Named("Point", &THREE);
const TURN: Shape = Named("Turn", &FOUR);

pub(crate) const REFUSED: Shape = named!["Refused":
    /// Why it was not done or not answered. Nothing has changed then.
    refused: Group(group![
        /// For programs.
        code: Word(&[
            "unknownId", "badValue", "outOfRange", "laterChange", "notContinuous", "notYours", "cycle", "pinned",
            "timeOrder", "noFirstTime", "badNumber", "notTheSun", "badShot", "locked", "numberTaken",
            "anchorCycle", "released", "wrongSlot", "readOnly", "sharedCamera", "noCard",
        ]),
        /// For people.
        say: Text,
        /// What to do instead.
        fix: Text => maybe,
        /// What is pinned and in the way.
        at: Text => maybe,
        /// Which shots would change together with the one on screen.
        shared: Group(group![
            /// The cameras that all of them are taken with.
            cameras: List(&Text),
            shots: List(&Text),
            /// Whether the shot on screen can have a camera of its own.
            own: Yes,
        ]) => maybe,
    ]),
];

pub(crate) const DONE: Shape = Either(&[
    named!["Done":
        /// The rows of the outline that are different now.
        changed: List(&CHANGED),
        /// Whether there is something to undo now.
        undo: Yes,
        /// Whether there is something to redo now.
        redo: Yes,
        /// How many there are now, see `project.problems`. Files of pictures do not count.
        problems: Whole,
        /// How many records are different that have no row there, such as sounds and data.
        /// Not there when it is none.
        others: Whole => maybe,
        /// Only after `film.setFormat`.
        frames: RECOUNT => maybe,
        /// Only after a command about when something is where on its path: what is slower now than
        /// somebody said, because it would have to go back or be there in no time.
        less: List(&LESS) => maybe,
        /// Only after a command about a moment that a shot shows: all shots of its film that show
        /// that too, when there are others.
        shownIn: List(&Text) => maybe,
        /// Only after `layer.mergeDown` and `layer.convert`: what became of each layer.
        baked: List(&BAKED) => maybe,
        /// Only after `placement.delete`: what looked at it. It looks where that was last.
        targetGone: List(&Text) => maybe,
        /// Only after `scene.applySet`: the formulas with which what moves in the set was made
        /// otherwise than what is in this project. It can move a little otherwise here.
        calcDiffers: List(&Text) => maybe,
        /// What the command left as it was, if there is anything.
        left: List(&LEFT) => maybe,
    ],
    REFUSED,
]);

const LEFT: Shape = named!["Left":
    /// Whose it is.
    placement: Text,
    what: Word(&["target", "value", "camera", "focus", "path", "parent", "ground", "turn", "keys", "marker", "clock", "motion", "place", "shot"]),
    /// For people.
    why: Text,
];

const LESS: Shape = named!["Less":
    /// The point that it comes to or leaves.
    point: Text,
    /// Which of its two sides it is.
    what: Word(&["arrive", "leave"]),
    /// In meters per second.
    asked: Number,
    /// What it is instead.
    is: Number,
];

pub(crate) const BAKED: Shape = named!["Baked":
    /// The one that is there now.
    layer: Text,
    /// Whether what was written went over as it was, and nothing had to be found anew.
    exact: Yes,
    /// How many points and keys it has.
    keys: Whole,
    /// How much anything is off at most at any picture: metres, degrees, and a part of how much a
    /// value changes.
    most: Group(group![m: Number, degrees: Number, value: Number]),
    /// What no longer follows what is below it or what it looked at.
    froze: List(&Text),
    /// What is gone: a layer that was not seen, the name of a point, or what moved only after the
    /// end of the scene.
    dropped: List(&Text),
];

const RECOUNT: Shape = named!["Recount":
    /// How many frames the film had.
    before: Whole,
    /// How many it has now.
    after: Whole,
    /// The shots that have another number of frames now.
    shots: List(&Group(group![shot: Text, before: Whole, after: Whole])),
    /// The shots that have no frame now.
    unseen: List(&Text),
];

macro_rules! changed {
    ($list:literal, $row:expr) => {
        Group(group![
            list: Word(&[$list]),
            id: Text,
            /// As it is now, or `null` when it is gone.
            row: $row,
        ])
    };
}
const CHANGED: Shape = Named(
    "Changed",
    &Either(&[
        changed!("entities", OrNull(&ENTITY)),
        changed!("locations", OrNull(&LOCATION)),
        changed!("scenes", OrNull(&SCENE)),
        changed!("films", OrNull(&FILM)),
        changed!("shots", OrNull(&SHOT)),
        changed!("placements", OrNull(&PLACEMENT)),
        changed!(
            "project",
            Named("Settings", &Group(group![name: Text, shotNumbers: Text]))
        ),
    ]),
);

pub(crate) const OUTLINE: Shape = named!["Outline":
    name: Text,
    /// How new shots are numbered: `tens` is 012-0030, `letters` is 12A.
    shotNumbers: Text,
    entities: List(&ENTITY),
    locations: List(&LOCATION),
    scenes: List(&SCENE),
    films: List(&FILM),
    shots: List(&SHOT),
    placements: List(&PLACEMENT),
    /// What was kept but cannot be used yet.
    notices: List(&Group(group![file: Text, line: Whole, say: Text])),
    /// How many places there are where something is wrong. `project.problems` says which, and also
    /// which files of pictures are, as far as they were read. Those do not count here.
    problems: Whole,
    /// The files with an older format, one entry for each.
    raised: List(&Group(group![from: Text, to: Text, files: Whole])),
    /// Whether they are where the project is saved. Then the next change saves them with the
    /// format there is now. Otherwise the project is a copy of them, and they stay as they are.
    raisedHere: Yes,
    /// Why nothing can be changed: a newer version wrote a part of it.
    readOnly: OrNull(&Text),
];

pub(crate) const CALC: Shape = named!["Calc":
    ways: List(&Group(group![
        name: Text,
        title: Text,
        /// The number the project is made with.
        is: Whole,
        newest: Whole,
        /// All that can be calculated here.
        known: List(&Whole),
        /// Whether it only changes what pictures look like. Then a shot can have its own.
        pictures: Yes,
        /// The shots that do.
        shots: List(&Group(group![shot: Text, is: Whole])),
    ])),
];

pub(crate) const COMPARED: Shape = named!["Compared":
    /// The number that the shot is made with now, and whether that is its own.
    is: Whole,
    own: Yes,
    /// How different the most different of its frames looks: 0 is the same, and 1 as much as there
    /// can be. It is the mean of FLIP over the picture.
    far: Number,
    frames: List(&Group(group![n: Whole, far: Number])),
    /// Whether photos that are seen in it have to be read first. Then there are no frames yet, and
    /// it has to be asked again a little later.
    waits: Yes,
];

const SOMEWHERE: Shape = Group(group![placement: Text, scene: Text, time: Whole]);

pub(crate) const DIFFERS: Shape = named!["Differs":
    /// How far something is from where it was, in metres.
    far: Number,
    /// What and when that is, or `null` when nothing is.
    at: OrNull(&SOMEWHERE),
    /// How much something is turned otherwise, in degrees.
    turn: Number,
    turnAt: OrNull(&SOMEWHERE),
    /// How many are somewhere else or turned otherwise at some moment.
    moved: Whole,
    /// How many were looked at: all in scenes in which something moves.
    of: Whole,
];

pub(crate) const PROBLEMS: Shape = named!["Problems":
    problems: List(&Group(group![
        /// `V-01` to `V-17`, or `read` for what cannot be read.
        rule: Text,
        /// The id of the record, that with `/motion`, or `project`. `null` when it cannot be read.
        of: OrNull(&Text),
        /// The way to the field in it.
        path: List(&Either(&[Text, Whole])),
        /// Why.
        say: Text,
        /// What to do about it.
        fix: Text,
        /// The others it is about. For a cycle these are on the way around, in turn.
        with: List(&Text),
        file: Text,
        /// Where that was when the project was opened, or `null` when it came later.
        line: OrNull(&Whole),
        /// Whether something is not calculated because of this.
        stops: Yes,
        /// What stands there, when it cannot be read.
        text: Text => maybe,
    ])),
];

const ENTITY: Shape = named!["EntityRow":
    id: Text,
    /// Where in its list a row stands. Equal ones stand by `id`.
    order: Text,
    name: Text,
    /// That of its first part, or `empty`.
    kind: Text,
    category: Text,
    /// How many meters it usually goes in a second. `null` when nobody said so, and then it is as
    /// fast as its category.
    cruise: OrNull(&Number),
    /// The same, whoever says it.
    speed: Number,
    /// That of its first shape. `null` when nobody gave it one.
    color: OrNull(&COLOR),
    /// The part that it films with: the first camera that is there.
    camera: OrNull(&Text),
    /// What is in it, `main` first.
    parts: List(&PART),
];

/// Angles in degrees around x, y and z, and in which order they turn it.
const DEGREES: Shape = Group(group![e: POINT, order: Text]);
const PART: Shape = named!["PartRow":
    /// What commands call it.
    part: Text,
    /// What it is called for people. Often nothing.
    name: Text,
    kind: Text,
    /// Whether it is there, with what goes along with it.
    on: Yes,
    /// The part that it goes along with.
    parent: OrNull(&Text),
    /// Where it is in that, or else in the entity.
    p: POINT,
    q: List(&Number),
    /// The same direction in degrees, as somebody gave it.
    turn: DEGREES,
    s: POINT,
    /// The name of the material that a shape looks like.
    material: Text,
    /// `null` when only a newer version knows it.
    body: OrNull(&BODY),
    /// `null` when nobody gave it one.
    color: OrNull(&COLOR),
];

/// The answer to `entity.bodies`.
pub(crate) const BODIES: Shape = Group(group![all: List(&BODY_THERE)]);

const BODY_THERE: Shape = named!["BodyThere":
    kind: Text,
    /// `null` for what has only one.
    shape: OrNull(&Text),
    /// By the way to them in the `body`.
    values: List(&Group(group![
        name: Text,
        is: Any,
        keys: Yes,
    ])),
];

const ORIGIN: Shape = Word(&["middle", "floor"]);

/// Lengths are in meters, and `null` when they change with time.
const BODY: Shape = Named(
    "Body",
    &Either(&[
        Group(group![
            shape: Word(&["box"]),
            size: OrNull(&POINT),
            round: OrNull(&Number),
            roundSteps: Whole,
            origin: ORIGIN,
        ]),
        Group(group![
            shape: Word(&["ball"]),
            radius: OrNull(&Number),
            around: Whole,
            up: Whole,
            origin: ORIGIN,
        ]),
        Group(group![
            shape: Word(&["cylinder", "cone"]),
            radius: OrNull(&Number),
            height: OrNull(&Number),
            around: Whole,
            origin: ORIGIN,
        ]),
        Group(group![
            shape: Word(&["plane"]),
            /// Along x and z.
            size: OrNull(&PAIR),
            origin: ORIGIN,
        ]),
        Group(group![
            shape: Word(&["capsule"]),
            radius: OrNull(&Number),
            /// Only the straight part between its two round ends.
            length: OrNull(&Number),
            around: Whole,
            up: Whole,
            origin: ORIGIN,
        ]),
        Group(group![
            shape: Word(&["stairs"]),
            size: OrNull(&POINT),
            steps: Whole,
            origin: ORIGIN,
        ]),
        Group(group![shape: Word(&["ramp"]), size: OrNull(&POINT), origin: ORIGIN]),
        // All that stands in this scene.
        Group(group![scene: Text]),
        Group(group![
            form: Text,
            /// `null` when nobody gave it one. Then it is orange.
            color: OrNull(&COLOR),
        ]),
        Group(group![
            shape: Word(&["sun"]),
            /// In lux.
            power: OrNull(&Number),
            /// In kelvins.
            temperature: OrNull(&Number),
            /// How much of the sky it takes up, in degrees.
            size: OrNull(&Number),
            /// What gets through something in front of it.
            color: OrNull(&COLOR),
            /// Whether things throw a shadow in it.
            shadows: Yes,
        ]),
        Group(group![
            shape: Word(&["point"]),
            /// In what `unit` says.
            power: OrNull(&Number),
            unit: Word(&["lumen", "candela"]),
            temperature: OrNull(&Number),
            color: OrNull(&COLOR),
            /// The radius of what shines, in meters.
            size: OrNull(&Number),
            /// Beyond this many meters it lights nothing. `null` when nobody said.
            reach: OrNull(&Number),
            shadows: Yes,
        ]),
        Group(group![
            shape: Word(&["spot"]),
            power: OrNull(&Number),
            unit: Word(&["lumen", "candela"]),
            temperature: OrNull(&Number),
            color: OrNull(&COLOR),
            size: OrNull(&Number),
            reach: OrNull(&Number),
            /// How many degrees wide it shines in all.
            cone: OrNull(&Number),
            /// Which part of that gets darker towards the edge.
            soft: OrNull(&Number),
            shadows: Yes,
        ]),
        Group(group![
            /// In millimeters.
            lens: OrNull(&Number),
            /// In millimeters.
            sensor: PAIR,
            aperture: OrNull(&Number),
            /// In degrees.
            shutter: OrNull(&Number),
            iso: OrNull(&Number),
            /// In stops.
            filter: OrNull(&Number),
            brighter: OrNull(&Number),
            motionBlur: OrNull(&Number),
            opens: OrNull(&Number),
            keep: Yes,
        ]),
    ]),
);

const LOCATION: Shape = named!["LocationRow":
    id: Text,
    order: Text,
    name: Text,
    /// Where on earth it is, in degrees to the north and to the east. `null` when nobody said it.
    latlong: OrNull(&PAIR),
    /// How many degrees north is to the right of where a camera looks that is not turned.
    north: Number,
    /// How many hours the clocks are ahead of those in Greenwich. `null` when nobody said it.
    zone: OrNull(&Number),
];

const SCENE: Shape = named!["SceneRow":
    id: Text,
    order: Text,
    name: Text,
    number: Text,
    location: Text,
    /// `null` when the scene does not say, or only a newer version knows it.
    sky: OrNull(&Word(&["day", "hour", "photo", "color"])),
    skyColor: OrNull(&COLOR),
    /// The photo that is its sky, or was. See `scene.setSkyPhoto`.
    skyPhoto: OrNull(&Group(group![
        asset: Text,
        name: Text,
        turn: Number,
        lux: Number,
        shown: Yes,
        sun: Yes,
        /// What of it is taken for a sun.
        finds: Group(group![
            glare: Number,
            beside: Number,
            brighter: Number,
            part: Number,
            size: Number,
        ]),
    ])),
    /// What a plain day is like in it. See `scene.setPlainDay`.
    skyPlain: Group(group![
        lux: Number,
        toward: THREE,
        size: Number,
        color: THREE,
        around: Number,
        aroundColor: THREE,
        behind: THREE,
    ]),
    /// With which exposure value its pictures are as bright as they should be, as somebody said.
    exposure: Number,
    /// Whether that follows the light of the sky instead. `scene.sky` says what it is then.
    exposureAuto: Yes,
    daylight: Number,
    /// Whether things throw shadows in the sun that it has as long as none stands there.
    sunShadows: Yes,
];

const FILM: Shape = named!["FilmRow":
    id: Text,
    order: Text,
    name: Text,
    /// How many points a picture has, across and down.
    size: PAIR,
    /// So many frames in so many seconds.
    fps: PAIR,
    startTimecode: Text,
    /// How light becomes colors.
    output: Group(group![transform: Text, version: Whole]),
    /// What is done to the light before that.
    grade: Group(group![
        /// In stops.
        bright: Number,
        contrast: Number,
        /// In kelvin.
        temperature: Number,
        tint: Number,
        /// The light that contrast leaves as it is.
        middle: Number,
        /// What is really done, also when the film does not say.
        compress: Yes,
    ]),
];

const SHOT: Shape = named!["ShotRow":
    id: Text,
    order: Text,
    film: Text,
    number: Text,
    kind: Text,
    scene: OrNull(&Text),
    camera: OrNull(&Text),
    /// In flicks.
    length: Whole,
    /// How fast its scene runs, or `null` when that changes.
    rate: OrNull(&PAIR),
    name: Text,
    note: Text,
    /// Whether it is left out of the film. It keeps its place.
    off: Yes,
];

const PLACEMENT: Shape = named!["PlacementRow":
    id: Text,
    order: Text,
    scene: Text,
    entity: Text,
    /// Its own name in the scene.
    label: OrNull(&Text),
    /// In meters. `null` when it changes with time or is calculated, like the next two.
    p: OrNull(&POINT),
    /// The direction as a quaternion.
    q: OrNull(&TURN),
    /// The same as angles in degrees, as somebody gave them, and the order in which they turn it.
    turn: OrNull(&DEGREES),
    /// Whether one of these angles has keys.
    turns: Yes,
    /// How many times bigger it is.
    s: OrNull(&POINT),
    /// How far it leans: along x with y, along x with z, and along y with z.
    k: POINT,
    /// What it goes along with, and whether the size of that stretches it too. All of the above
    /// is as seen from there.
    parent: OrNull(&Group(group![placement: Text, inheritScale: Yes])),
    /// Whether a path takes it from moment to moment, or something that it follows.
    moves: Yes,
    /// Whether it only follows something, without a path of its own.
    follows: Yes,
    /// Whether it says what a camera stands on.
    rig: Yes,
    pinned: Yes,
    /// Whether pictures have it. What it is made of can change that with time.
    shown: Yes,
    /// What of all that is in it is different only here, or `null`. See `placement.setInside`.
    only: OrNull(&List(&Group(group![inside: List(&Text), field: Text, value: Any]))),
];

pub(crate) const WHERE: Shape = named!["Where":
    /// In meters.
    p: POINT,
    /// Where the middle of what is seen of it is. That is also `p` when nothing is seen of it.
    middle: POINT,
    /// How high that reaches.
    top: Number,
    /// A direction of length 1.
    facing: POINT,
    /// In meters per second.
    speed: Number,
    /// What it goes along with. A place in that is at `p` and as many times each of its `axes`
    /// in the world.
    in: OrNull(&Named("Frame", &Group(group![p: POINT, axes: Row(3, &POINT)]))),
];

pub(crate) const FACING: Shape = named!["Facing":
    /// `stand` is as it was turned by hand, `along` where its path goes, and `at` at something.
    kind: Word(&["stand", "along", "at"]),
    along: OrNull(&Group(group![
        /// Over how many meters of the path it turns.
        reach: Number,
        backwards: Yes,
        /// Whether it looks up and down with the path.
        tilt: Yes,
        /// From when on, while its path has not begun: only when that begins, from the beginning,
        /// or from a moment on. `null` without a path that leads somewhere.
        early: OrNull(&Word(&["start", "always", "here"])),
        /// The moment of the scene for `here`.
        from: OrNull(&Whole),
    ])),
    at: OrNull(&Group(group![
        /// The id of what it looks at.
        target: OrNull(&Text),
        part: OrNull(&Text),
    ])),
    /// Whether that is not in the scene any more. Then it looks where it was last.
    targetGone: Yes,
    /// The layer that decides at that moment which way it looks. `null` when it looks as it was
    /// placed.
    decides: OrNull(&Text),
    /// The layer that covers what this one says about it at that moment.
    coveredBy: OrNull(&Text),
];

const FOLLOWS: Shape = named!["Follows":
    /// The moment at which it begins, in the own time of what follows. `null` when it always does.
    from: OrNull(&Whole),
    /// When it ends. Without it, when the next one begins.
    end: OrNull(&Whole),
    /// How long it takes to change over to it.
    blend: Whole,
    /// The id of what it follows. `null` is the world.
    target: OrNull(&Text),
    /// Whether that is not in the scene any more.
    targetGone: Yes,
    part: OrNull(&Text),
    /// `back`, `front`, `left`, `right`, or nothing.
    side: Text,
    /// In meters.
    distance: Number,
    offset: POINT,
    /// In seconds.
    soft: Number,
    /// `late`, `exact` or `early`.
    when: Text,
    /// How many meters it can be too late, as somebody said it.
    limit: OrNull(&Number),
    /// The one that counts.
    limitIs: Number,
];

pub(crate) const FOLLOW: Shape = named!["Follow":
    /// Which of the spans counts at this moment. -1 is `always`, and `null` nothing.
    now: OrNull(&Whole),
    always: OrNull(&FOLLOWS),
    /// Those that begin at a moment.
    spans: List(&Named("FollowSpan", &Group(group![
        /// Its number for `camera.follow`, from 0.
        span: Whole,
        is: FOLLOWS,
    ]))),
    /// How many meters it is from what it follows.
    away: OrNull(&Number),
    /// How many meters it is too late. Below 0 it is ahead.
    late: Number,
    /// Why that is not calculated.
    why: OrNull(&Text),
];

pub(crate) const RIG: Shape = named!["Rig":
    /// The camera.
    placement: Text,
    /// The moment of the scene.
    t: Whole,
    /// The layer whose levels these are. Without one the camera stands on nothing.
    layer: OrNull(&Text),
    /// The layer that counts at this moment. When it is another one, these levels are not seen.
    decides: OrNull(&Text),
    /// How long the lens is, in millimeters.
    lens: Number,
    /// How many meters from the camera all is sharp, when anybody says that.
    focus: OrNull(&Number),
    levels: List(&Named("RigLevel", &Group(group![
        /// `base`, `arm`, `head`, `hand` and `fix`, always in this order.
        level: Text,
        on: Yes,
        /// Whether it does something at this moment.
        counts: Yes,
        /// Why it does not.
        why: OrNull(&Text),
        /// Where the camera is in the world with this level and all below it.
        p: POINT,
        /// How it is turned then, in degrees: to the left, up, and around where it looks.
        pan: Number,
        tilt: Number,
        roll: Number,
        spans: List(&Named("RigSpan", &Group(group![
            /// Its number in the level.
            span: Whole,
            kind: Text,
            /// From when until when in its own time. `null` is always, and without an end the second is `null`.
            /// Where its time runs back the first is `null` for what does not end on screen.
            range: OrNull(&Row(2, &OrNull(&Number))),
            blend: Whole,
            /// How much of it counts at this moment, from 0 to 1.
            weight: Number,
            /// What it looks at.
            target: OrNull(&Text),
            p: OrNull(&POINT),
            /// What it says of its numbers.
            values: Any,
            seed: Whole,
            /// How a `shake` goes: how fast each movement in it is, and how much of it that is.
            waves: List(&Row(2, &Number)),
        ]))),
    ]))),
];

pub(crate) const CLOCK: Shape = named!["Clock":
    /// The moment of the scene at which its own time is 0.
    shift: Whole,
    /// How fast its time goes, as a fraction.
    rate: FRACTION,
    /// When it holds still, as it is written.
    hold: List(&Named("Hold", &Group(group![
        /// Where in its own time.
        at: Whole,
        /// The moment of the scene at which that begins. `null` when it never comes there.
        t: OrNull(&Whole),
        /// For how long, in the time of the scene.
        len: Whole,
    ]))),
    /// When it moves only every so many frames.
    step: List(&Named("Stepped", &Group(group![
        /// From when to when in the scene, or `null` for always.
        range: OrNull(&PAIR),
        /// How many frames it stays the same.
        every: Whole,
        /// How many frames a second has, as a fraction.
        fps: PAIR,
    ]))),
    /// Which moment of its own time it is.
    own: Whole,
];

pub(crate) const LAYERS: Shape = named!["Layers":
    all: List(&Named("LayerNow", &Group(group![
        id: Text,
        name: Text,
        /// `hand`, or who else made it.
        from: Text,
        /// `over` covers what is below, and `add` says how much more.
        mode: Text,
        /// How the angles of one that adds are added: as one `layer`, or by `axes`. Empty when
        /// they are not.
        addBy: Text,
        /// How much of it counts at this moment. `null` when that cannot be calculated.
        weight: OrNull(&Number),
        /// Whether that changes with time.
        weightKeys: Yes,
        on: Yes,
        solo: Yes,
        locked: Yes,
        /// What it is about, or all when it is empty.
        fields: List(&Text),
        /// What it says something about: `position`, `facing`, `rig` and the values with keys.
        has: List(&Text),
        /// Whether it is in the picture.
        counts: Yes,
        /// Why it is not, or not all of it.
        why: OrNull(&Text),
    ]))),
];

/// In the order in which they were asked for.
pub(crate) const PLACES: Shape = Group(group![all: List(&Either(&[WHERE, REFUSED]))]);

/// In the order in which they were asked for.
pub(crate) const PATHS: Shape = Either(&[
    Group(group![paths: List(&Either(&[PATH, REFUSED]))]),
    REFUSED,
]);

const PATH: Shape = named!["Path":
    points: List(&Group(group![
        id: Text,
        name: OrNull(&Text),
        p: POINT,
        /// Where the middle of what is seen of it is when it goes through the point.
        middle: POINT,
        /// The moment of the scene. Without one a point only bends the way.
        t: OrNull(&Whole),
        /// The same in its own time, which is how it is written.
        own: OrNull(&Whole),
        /// The marker that it goes along with.
        marker: OrNull(&Text),
        /// How the path goes through it: `auto` is smoothly, `corner` straight in and out, and
        /// `free` as its handles say.
        shape: Text,
        /// How far from the point its handle on the way in is, whoever made it. In meters.
        in: POINT,
        /// The same on the way out.
        out: POINT,
    ])),
    /// The way of that middle, in 16 pieces from each point to the next.
    line: List(&POINT),
];

const PACE: Shape = Either(&[Text, Number]);

pub(crate) const LEGS: Shape = named!["Legs":
    /// In the order of the path. There are none when nothing moves it.
    points: List(&Group(group![
        id: Text,
        name: OrNull(&Text),
        /// The moment of the scene at which it comes there. Without one a point only bends the way.
        t: OrNull(&Whole),
        /// The same in its own time, which is how it is written.
        own: OrNull(&Whole),
        /// When it passes one without a moment. `null` when it never does, or when `t` says so.
        passes: OrNull(&Whole),
        /// How long it stands there in its own time.
        stay: Whole,
        /// How fast it comes there, as somebody said: `auto`, `even`, `slow`, or in meters per
        /// second.
        arrive: PACE,
        /// The same for when it leaves.
        leave: PACE,
        /// How fast it really comes there, in meters per second. It never goes back, so it can be
        /// slower than somebody said.
        in: Number,
        /// The same for when it leaves.
        out: Number,
    ])),
    /// From each point with a moment to the next one.
    legs: List(&Group(group![
        from: Text,
        to: Text,
        /// How long the way is.
        meters: Number,
        /// From when it leaves the one until it comes to the other, in its own time.
        time: Whole,
        /// How fast that is on average, in meters per second.
        speed: Number,
        /// The same in kilometers per hour.
        kmh: Number,
    ])),
];

pub(crate) const PICKED: Shape = named!["Picked":
    /// The nearest first, with the place where the picture shows it.
    hits: List(&Group(group![
        placement: Text,
        at: POINT,
        /// The same place in the axes of the placement, when that was asked for and it is not flat.
        inside: OrNull(&POINT),
        /// Which way the surface looks there, on the side from which it is seen, with length 1.
        normal: POINT,
        /// How far that is from the camera, in meters.
        distance: Number,
        /// The number of the face. `null` for a point, which is drawn over the picture.
        face: OrNull(&Whole),
        /// Which side of the entity that is, seen from its front.
        side: OrNull(&Word(&["front", "back", "left", "right", "top", "bottom"])),
    ])),
    /// The moment of the scene.
    t: Whole,
    /// `null` when nothing is seen.
    camera: OrNull(&SIGHT),
    /// What a hand takes there of the paths that were asked about.
    path: OrNull(&HELD),
];

const HELD: Shape = Named(
    "Held",
    &Either(&[
        Group(group![
            /// A point, or its handle on the way in or out.
            is: Word(&["point", "in", "out"]),
            placement: Text,
            /// The point, and those at the same place right before and after it.
            points: List(&Text),
            /// Where that is.
            at: POINT,
        ]),
        Group(group![
            is: Word(&["line"]),
            placement: Text,
            /// The point right before it.
            after: Text,
            /// How far on the curve from there to the next point, from 0 to 1.
            u: Number,
            at: POINT,
        ]),
    ]),
);

/// A point (x, y) of the picture, from (0, 0) at the top left to (1, 1), lies in the direction
/// right · (2x − 1) + up · (1 − 2y) − back. With `across` the direction is always −back, and the
/// others say how far beside `p` it begins.
pub(crate) const SIGHT: Shape = named!["Sight":
    p: POINT,
    /// Turned as a camera is.
    q: TURN,
    /// In millimeters.
    lens: Number,
    /// In millimeters.
    sensor: PAIR,
    /// So many meters from left to right, when nothing gets smaller with the distance.
    across: OrNull(&Number),
    /// By how many stops it is brighter than its scene says. Nobody works that out where only
    /// places are asked for.
    brighter: OrNull(&Number),
    /// From the middle of the picture to its right edge.
    right: POINT,
    /// From the middle of the picture to its upper edge.
    up: POINT,
    /// Against the direction in which it looks.
    back: POINT,
];

pub(crate) const LANDING: Shape = named!["Landing":
    p: POINT,
    q: TURN,
    s: POINT,
    /// What it stands on or hangs from.
    on: OrNull(&Text),
    side: Word(&["floor", "wall", "ceiling", "air"]),
];

pub(crate) const STEP: Shape = named!["StepAnswer":
    /// As seen from what it goes along with. `motion.drawPath` goes there with this.
    p: POINT,
    /// The same in the world.
    at: POINT,
    /// What it stands on.
    on: OrNull(&Text),
    /// How far that is from where it comes from, straight.
    meters: Number,
    /// How long it takes when it goes as fast as it usually does.
    time: Shape::Time,
];

pub(crate) const SNAP: Shape = named!["SnapAnswer":
    /// Where the first of them is then, in the world.
    p: POINT,
    /// What it met, at most once in every direction.
    met: List(&Group(group![
        placement: Text,
        /// Whether the middles of both met there, and not two of their sides.
        middle: Yes,
        /// A line along which both are as far, from the middle of the other one to the middle of
        /// this.
        from: POINT,
        to: POINT,
    ])),
];

pub(crate) const IN_BOX: Shape = Group(group![placements: List(&Text)]);

pub(crate) const SHOT_SEEN: Shape = Group(group![
    placements: List(&Text),
    /// The first frame that it did not look at, or `null` when that was all of the shot.
    next: OrNull(&Whole),
    /// How many frames the shot has.
    frames: Whole,
]);

pub(crate) const UNDER: Shape = Either(&[Group(group![at: OrNull(&POINT)]), REFUSED]);

pub(crate) const FILM_FRAMES: Shape = named!["FilmFrames":
    /// So many frames in so many seconds.
    fps: PAIR,
    /// In flicks, like all times here.
    length: Whole,
    frames: Whole,
    shots: List(&Group(group![
        shot: Text,
        start: Whole,
        /// The number of its first frame.
        first: Whole,
        /// One that is too short has 0.
        frames: Whole,
        /// How many of its first frames are before its scene begins. Everything waits in them.
        before: Whole,
        /// How much later its scene goes on than the shot before it ended, when that shows the
        /// same one. Below 0 something is seen twice.
        jump: OrNull(&Whole),
    ])),
    /// How much longer the last shot has to be for all of its scene to have moved. `null` when
    /// it is long enough, or would never come there.
    goesOn: OrNull(&Whole),
    /// Whether that shot gets longer by itself.
    lastShotAuto: Yes,
];

pub(crate) const FILM_AT: Shape = named!["FilmAt":
    shot: Text,
    /// Which picture of the shot that is, from 0 on. Below that before it begins.
    k: Whole,
    /// `null` when the shot shows none.
    scene: OrNull(&Text),
    /// The moment of the scene.
    t: OrNull(&Whole),
];

pub(crate) const SCENE_END: Shape = named!["SceneEnds":
    /// 0 when nothing happens in it.
    t: Whole,
];

pub(crate) const TIME_EFFECT: Shape = named!["TimeEffects":
    /// How many shots get longer or shorter, or begin at another moment of the scene.
    shots: Whole,
    /// How many frames longer all films are together, or shorter when that is below 0.
    frames: Whole,
    /// The shots of which nothing would be left.
    gone: List(&Text),
];

pub(crate) const FILM_WHERE: Shape = named!["FilmWhere":
    /// One for each moment, in the same order.
    moments: List(&Group(group![
        /// Every time that the film shows it, from the beginning on.
        seen: List(&Group(group![
            shot: Text,
            /// The first moment of the film at which it is seen.
            from: Whole,
            /// The last one. That is the same, unless the scene stands still.
            to: Whole,
            /// The number of the frame that comes nearest to `from`.
            frame: Whole,
        ])),
        /// When it is never seen, the shot that comes nearest to it. `null` when none shows the
        /// scene.
        beside: OrNull(&Group(group![
            shot: Text,
            /// So much later than all that the shot shows, or earlier when it is below 0. 0 is
            /// somewhere that the shot jumps over.
            by: Whole,
            /// The moment of the film if that shot began earlier or went on. `null` when it would
            /// never come there.
            T: OrNull(&Whole),
        ])),
    ])),
];

/// What was set in a row of the timeline.
const MARKS: Shape = List(&Group(group![
    /// The moment of the film, or of the scene when that is seen alone.
    at: Whole,
    /// `null` when the scene is seen alone.
    shot: OrNull(&Text),
    placement: Text,
    /// The moment of the scene.
    t: Whole,
    /// The point of its path to which it comes there.
    point: OrNull(&Text),
    /// The how manieth of its path that is, from 1 on.
    n: OrNull(&Whole),
    /// Whether nobody said when it comes to that point, and it only passes it then.
    passes: Yes,
    /// When it leaves the point again, or when nobody sees it there any more. The same kind of
    /// moment as `at`. `null` when it does not stay there.
    until: OrNull(&Whole),
]));

pub(crate) const ROWS: Shape = named!["Rows":
    /// Those that move, in the order of the scenes in the film and then of the list of things.
    /// The cameras through which the film looks are not among them.
    rows: List(&Group(group![
        placement: Text,
        scene: Text,
        /// From when to when it moves. In a film these are several when it is seen again.
        bars: List(&PAIR),
        /// The first and the last moment of the scene at which somebody said something about it.
        ends: OrNull(&PAIR),
        /// Where somebody said something about it. Empty when there are too many of them.
        marks: MARKS,
        /// How many of them there are, each counted once.
        of: Whole,
    ])),
    /// What the camera of each shot does during that shot. `null` when none of them ever moves,
    /// and when a scene is seen alone, where cameras have rows like everything else.
    cameras: OrNull(&Group(group![bars: List(&PAIR), marks: MARKS, of: Whole])),
    /// The first of these rows is the how manieth of all, from 0 on.
    first: Whole,
    /// How many rows there are, with those that are left out.
    all: Whole,
    /// So many of them are not among these.
    more: Whole,
    /// Of those that `find` names, the how manieth of all each one is, from 0 on.
    found: List(&Group(group![placement: Text, at: Whole])),
    /// Which parts of the scene the film shows, when that is seen alone.
    used: List(&Group(group![shot: Text, from: Whole, to: Whole])),
];

/// The end of a line between two keys that a hand can take, as seen from its key.
const GRIP: Shape = OrNull(&Named(
    "Grip",
    &Group(group![
        /// How much later in its own time. On the way in it is below 0.
        t: Whole,
        v: List(&Number),
    ]),
));

pub(crate) const CURVES: Shape = named!["Curves":
    /// One below the other. There are none for what does not change.
    lanes: List(&Named("Lane", &Group(group![
        /// The way to the value, or `null` when it is how fast it goes.
        field: OrNull(&Text),
        kind: Word(&["speed", "number", "numbers", "color", "switch"]),
        /// The speed is in m/s.
        unit: Text,
        /// One for each shot that shows it.
        lines: List(&Group(group![
            placement: Text,
            shot: OrNull(&Text),
            from: Whole,
            to: Whole,
            /// How many numbers belong together. A color is red, green and blue, as a screen
            /// shows it from 0 to 1, and a switch is 0 or 1.
            each: Whole,
            /// What it is, at moments that are equally far apart from `from` to `to`.
            v: List(&Number),
        ])),
        /// Where somebody said what it is. Empty when there are too many of them.
        keys: List(&Named("LaneKey", &Group(group![
            placement: Text,
            shot: OrNull(&Text),
            /// When that is seen.
            at: Whole,
            /// The moment of the scene.
            t: Whole,
            /// The same in its own time, which is how it is written.
            own: Whole,
            /// The how manieth of all keys or points of it this is, from 0 on.
            n: Whole,
            /// How many of them there are, also where nobody sees them.
            among: Whole,
            v: List(&Number),
            /// How it goes on from here. Empty for a speed.
            shape: Text,
            in: GRIP,
            out: GRIP,
            /// So many times as long as in its own time something takes here. Below 0 it runs
            /// back, and 0 is when nobody can say.
            slow: Number,
            /// For a speed the point, which of its two sides it is, how fast somebody said it is,
            /// and how fast it can be.
            point: OrNull(&Text),
            side: OrNull(&Word(&["arrive", "leave"])),
            pace: OrNull(&PACE),
            most: OrNull(&Number),
            /// The marker that it goes along with.
            marker: OrNull(&Text),
        ]))),
        /// How many keys there are.
        of: Whole,
    ]))),
];

pub(crate) const FRAMES_AT: Shape = Group(group![
    /// Their numbers in the film, from the first one on.
    frames: List(&Whole),
]);

pub(crate) const FILM_SOUNDS: Shape = named!["FilmSounds":
    /// From the uppermost to the lowest.
    tracks: List(&Group(group![
        track: Text,
        name: Text,
        /// `dialogue`, `effects`, `ambience` or `music`.
        bus: OrNull(&Text),
        on: Yes,
        solo: Yes,
        locked: Yes,
        /// Not when it is off, or when somebody listens to others alone.
        heard: Yes,
    ])),
    sounds: List(&Group(group![
        sound: Text,
        track: Text,
        name: Text,
        kind: Text,
        asset: OrNull(&Text),
        /// The one that it goes along with. Without one it stays where it is in the film.
        shot: OrNull(&Text),
        /// The moment of the film. `null` when nobody can say it yet.
        start: OrNull(&Whole),
        /// `null` when that is where its file ends.
        end: OrNull(&Whole),
        /// Every time that it is heard: with a scene that is whenever its moment is seen. `late`
        /// is how much of it was over by then, and `shot` the one that is seen when it begins.
        times: List(&Group(group![
            start: Whole,
            end: OrNull(&Whole),
            late: Whole,
            shot: OrNull(&Text),
        ])),
        /// Where in its file it begins.
        from: Whole,
        /// `null` when it goes on to the end of its file.
        len: OrNull(&Whole),
        /// `film`, `shot`, `scene` or `marker`, or what it cannot go along with yet.
        to: Text,
        /// Which one that is.
        of: OrNull(&Text),
        /// How long after the beginning of that.
        at: Whole,
        /// In dB. `null` when it changes with time.
        gain: OrNull(&Number),
        fadeIn: Whole,
        fadeOut: Whole,
        /// How much of the first of them was over before it begins, and how much of the second
        /// one comes after its end. A sound that was cut there has the rest.
        faded: List(&Whole),
        /// `goOn`, `cut` or `next`.
        onShotEnd: Text,
        heard: Yes,
        /// What is not as it should be, for people.
        say: List(&Text),
    ])),
];

pub(crate) const FILM_MARKERS: Shape = named!["FilmMarkers":
    /// From the first one in the film on. Those that are not seen come last.
    markers: List(&Named("FilmMarker", &Group(group![
        marker: Text,
        /// The film that it is written in.
        film: Text,
        name: Text,
        /// `null` for the usual one.
        color: OrNull(&Any),
        note: Text,
        /// What it goes along with: `film`, `shot`, `scene` or `marker`, or something that it
        /// cannot go along with yet.
        to: Text,
        /// Which one that is.
        of: OrNull(&Text),
        /// How long after the beginning of that it is.
        after: Whole,
        /// The scene that it belongs to in the end, and at which moment of that it is.
        scene: OrNull(&Text),
        t: OrNull(&Whole),
        shot: OrNull(&Text),
        /// The moments of the film at which that is seen: none, one, or several.
        at: List(&Whole),
        /// Whether that with which it goes along is gone.
        lost: Yes,
        /// Why it is not seen in the film, for people.
        say: OrNull(&Text),
        /// How many points and keys go along with it.
        moves: Whole,
    ]))),
];

pub(crate) const STEPS: Shape = named!["Steps":
    /// The number of the last step that is done, or 0. Those after it were taken back.
    at: Whole,
    /// Whether there are older ones.
    more: Yes,
    steps: List(&Group(group![
        step: Whole,
        name: Text,
        by: Text,
        /// In milliseconds since 1970.
        when: Whole => maybe,
        done: Yes,
        /// The ids of what it changed, at most 8.
        records: List(&Text),
        /// The step that this one took back alone.
        takes: Whole => maybe,
        /// Who last took it back or did it again.
        turned: Group(group![name: Text, by: Text, when: Whole => maybe]) => maybe,
    ])),
];

pub(crate) const HISTORY_SIZE: Shape = Group(group![
    /// How many bytes the steps have.
    bytes: Whole,
    /// With more than this the oldest ones go.
    limit: Whole,
    steps: Whole,
    /// How many bytes of files are kept only because one of these steps has them.
    parts: Whole,
]);

pub(crate) const PLAY_STATE: Shape = named!["PlayState":
    /// The film that plays or was gone through last.
    film: OrNull(&Text),
    /// The number of the frame it is at.
    at: Whole,
    playing: Yes,
    /// How many frames were left out since it began to play.
    missed: Whole,
    /// How many times as fast it plays, below 0 backwards, and 0 when it does not.
    rate: Number,
    /// The part of the film that comes again and again, from its first moment to its last one.
    /// `null` is where the film begins or ends.
    from: OrNull(&Whole),
    to: OrNull(&Whole),
    /// Whether it begins again at its end.
    again: Yes,
];
pub(crate) const PLAYS: Shape = Either(&[PLAY_STATE, REFUSED]);

pub(crate) const MEASURED: Shape = Either(&[
    named!["Measured":
        /// How many seconds all of it takes, about.
        seconds: Number,
        /// How many frames that are.
        frames: Whole,
        /// Of how many of them this was measured. 0 when not even one was whole after half a minute.
        measured: Whole,
    ],
    REFUSED,
]);

pub(crate) const TIME_READ: Shape = Either(&[
    named!["TimeRead":
        /// The moment at which `frame` begins, or exactly what was typed when it is not one of the
        /// film. A start has neither.
        t: Whole => maybe,
        /// The frame nearest to what was typed, from 0.
        frame: Whole => maybe,
        /// It as a timecode.
        text: Text,
        /// Only when drop frame leaves out what was typed. Then it is the first one of its minute.
        fixed: Yes => maybe,
    ],
    REFUSED,
]);

pub(crate) const AMOUNT: Shape = Either(&[
    named!["AmountRead":
        /// In the unit that belongs to `as`.
        value: Number,
    ],
    REFUSED,
]);

pub(crate) const LENS: Shape = Either(&[
    named!["LensAngles":
        /// How long it is, in mm.
        lens: Number,
        /// How wide and how high the part of the sensor is that the picture is taken with, in mm.
        used: PAIR,
        /// How much is seen from left to right, from top to bottom, and from corner to corner, in
        /// degrees.
        angles: THREE,
    ],
    REFUSED,
]);

pub(crate) const EXPOSED: Shape = named!["Exposed":
    aperture: Number,
    /// In degrees.
    shutter: Number,
    iso: Number,
    /// How many times it halves the light. Below 0 so much light is missing, and no filter gives
    /// that. The picture is as bright as it should be all the same.
    filter: Number,
    /// In stops.
    brighter: Number,
    /// Over how much of its way what moves is spread while the shutter is open. 1 is all of it.
    motionBlur: Number,
    /// How much of that time before the moment of the picture it opens. -0.5 is half of it.
    opens: Number,
    keep: Yes,
    /// The exposure value at ISO 100 without the filter.
    ev100: Number,
    /// That of the scene.
    scene: Number,
    /// That of the picture, with everything.
    ev: Number,
];

pub(crate) const FOCUSED: Shape = named!["Focused":
    /// How far away it is sharp, in meters along the way that the camera looks. `null` when
    /// nobody says it, and then all is.
    distance: OrNull(&Number),
    /// From where on it looks sharp.
    near: OrNull(&Number),
    /// Until where. `null` when that never ends.
    far: OrNull(&Number),
    /// How wide a circle on the sensor may be that still looks like a point, in mm.
    limit: Number,
    /// Where it has to be sharp, and with which aperture, so that all between two distances is.
    both: OrNull(&Group(group![distance: Number, aperture: Number])),
    layer: OrNull(&Text),
    spans: List(&Group(group![
        span: Whole,
        /// In its own time.
        range: Row(2, &OrNull(&Number)),
        blend: Whole,
        /// How much of it counts at this moment, from 0 to 1.
        weight: Number,
        target: OrNull(&Text),
        p: OrNull(&THREE),
        /// `null` when a target or keys say it.
        distance: OrNull(&Number),
    ])),
];

pub(crate) const SKY_AT: Shape = named!["SkyNow":
    /// In seconds after midnight, by the clocks of the place.
    time: Number,
    date: Text,
    haze: Number,
    clouds: Number,
    /// Where the sun stands: how many degrees around from north to the east, and how high. `null`
    /// when the sky does not depend on the hour.
    sun: OrNull(&PAIR),
    /// Whether that is because a sun stands in the scene, which says itself where it is.
    own: Yes,
    /// With which exposure value the scene is as bright as it should be then.
    ev: Number,
    /// The photo that it is instead, when it is one.
    photo: OrNull(&Group(group![
        /// In points, and 0 until the file is read.
        width: Whole,
        height: Whole,
        state: Word(&["ready", "waiting", "wrong"]),
        /// Where the sun stands in it: how many degrees to the right of ahead, and how high.
        /// `null` when none was found.
        sun: OrNull(&PAIR),
        /// Why it cannot be used.
        why: Text => maybe,
    ])),
    /// The moments of the scene for which something is said, and what.
    keys: List(&Group(group![
        t: Whole,
        time: OrNull(&Number),
        haze: OrNull(&Number),
        clouds: OrNull(&Number),
    ])),
];

pub(crate) const WORLD_AT: Shape = named!["WorldNow":
    /// All of it, as `sky.setWorld` takes it.
    world: Any,
    /// Its suns, the first one first, as they are at this moment. There are none here as long as
    /// the sky does not depend on the hour.
    suns: List(&Group(group![
        /// The name of the sun.
        sun: Text,
        /// How many degrees around from north to the east it is, and how high.
        at: PAIR,
        /// How much of its light comes onto a level floor, in lux.
        lux: Number,
        /// When it comes up next, and when it goes down, in seconds after midnight of the date.
        /// `null` when it does not within one round.
        rises: OrNull(&Number),
        /// See `rises`.
        sets: OrNull(&Number),
        /// What of it can be another one at a moment, as it is now.
        power: Number,
        temperature: Number,
        size: Number,
        high: Number,
        around: Number,
        /// The moments of the scene for which something is said, and what.
        keys: List(&Group(group![
            t: Whole,
            power: OrNull(&Number),
            temperature: OrNull(&Number),
            size: OrNull(&Number),
            high: OrNull(&Number),
            around: OrNull(&Number),
        ])),
    ])),
];

pub(crate) const CORNERS_AT: Shape = named!["CornersNow":
    /// How many meters away something can be and still take light.
    reach: Number,
    /// How much of what is taken is missing.
    amount: Number,
    /// The moments of the scene for which something is said, and what.
    keys: List(&Group(group![t: Whole, reach: OrNull(&Number), amount: OrNull(&Number)])),
];

pub(crate) const FOG_AT: Shape = named!["FogNow":
    /// Whether there is one, however thin it is at this moment.
    is: Yes,
    density: Number,
    /// How many meters far one sees, and `null` when that has no end.
    sight: OrNull(&Number),
    height: Number,
    /// `null` when it is the same everywhere.
    falloff: OrNull(&Number),
    start: Number,
    sunGlow: Number,
    max: Number,
    dims: Number,
    ahead: Number,
    /// `null` when that comes from the sky and the sun.
    color: OrNull(&Any),
    /// The moments of the scene for which something is said, and what.
    keys: List(&Group(group![
        t: Whole,
        density: OrNull(&Number),
        height: OrNull(&Number),
        falloff: OrNull(&Number),
        start: OrNull(&Number),
        sunGlow: OrNull(&Number),
        max: OrNull(&Number),
        dims: OrNull(&Number),
        ahead: OrNull(&Number),
    ])),
];

pub(crate) const METER: Shape = named!["Metered":
    /// How much light comes on average from what is there, where 1 is white.
    average: OrNull(&Number),
    /// How many stops that is above middle grey, which is 0.18.
    stops: OrNull(&Number),
    /// Which part of the picture is white without anything to be seen in it.
    over: Number,
    /// Which part of the picture has light, and not only a color behind everything, or that of a
    /// fog in front of it. The average is that of this part.
    lit: Number,
];

pub(crate) const PROJECTS: Shape = Either(&[
    named!["Projects":
        /// The projects that are kept in this browser, the newest first.
        all: List(&named!["Project":
            /// It means nothing outside of this browser.
            id: Text,
            /// Empty when it cannot be read.
            name: Text,
            /// When it was changed last, in milliseconds since 1970, or 0 when nobody knows.
            at: Whole,
            /// How many bytes it has.
            size: Whole,
            /// Whether it is open here, or in another tab.
            open: Word(&["", "here", "elsewhere"]),
            /// Why it cannot be opened, or nothing.
            why: Text,
            /// Only when this is what stayed here of a project that went to a folder: which one,
            /// and when that was. All that was done since is there.
            moved: named!["Moved":
                folder: Text,
                /// In milliseconds since 1970.
                at: Whole,
            ] => maybe,
        ]),
    ],
    REFUSED,
]);

pub(crate) const CARD: Shape = Group(group![
    name: Text,
    /// How many points a picture can have on its longer side.
    side: Whole,
    /// Whether there is no real card, and the processor does all that one would do.
    software: Yes,
]);

pub(crate) const CONVERTED: Shape = Group(group![
    color: COLOR,
    /// Red, green and blue as sRGB has them, from 0 to 1.
    srgb: POINT,
]);

pub(crate) const DEFAULTS: Shape = named!["Defaults":
    /// As in the files of the folder `defaults`: a group for each of them.
    all: Any,
];

pub(crate) const PASSES: Shape = List(&named!["Pass":
    /// `"shadows"`, `"depth"`, `"corners"`, `"things"`, `"fog"`, `"finish"` or `"marks"`.
    name: Text,
    /// How often something was drawn in it.
    draws: Whole,
    /// How many milliseconds it took. Not every card says so.
    ms: OrNull(&Number),
]);

pub(crate) const VIEWS: Shape = named!["Views":
    /// How often pictures were shown. Every view that was drawn for the last time has it too.
    stamp: Whole,
    /// How often a moment of the project was worked out for that, however many views there are.
    evaluated: Whole,
    /// The shapes on the graphics card. All views share them.
    shapes: Group(group![count: Whole, bytes: Whole]),
    /// How many bytes everything has on the graphics card.
    card: Group(group![
        /// The points of shapes.
        shapes: Whole,
        /// The pictures on surfaces. Each is only as fine as it is needed.
        pictures: Whole,
        /// The pictures that lights see.
        shadows: Whole,
        /// What the views and other pictures are drawn into, and what they are drawn with.
        views: Whole,
        /// So much there can be in all. Pictures get coarser when that is not enough.
        limit: Whole,
    ]),
    /// The views whose place on screen is gone since this was said last.
    gone: List(&Text),
    views: List(&Group(group![
        id: Text,
        /// How many points it has.
        size: PAIR,
        /// The `stamp` of its last picture, or 0.
        stamp: Whole,
        /// How often it was drawn.
        drawn: Whole,
        /// What it took to draw it for the last time.
        cost: Group(group![
            /// How many bytes went to the graphics card.
            uploaded: Whole,
            /// How often something was drawn, however many times it stands there.
            draws: Whole,
            triangles: Whole,
            /// How many things may move, and how many stand still in the whole scene.
            moving: Whole,
            still: Whole,
            /// How many of both are not in the picture, so that they were not drawn.
            unseen: Whole,
            /// How many of those in the picture are hidden behind others, so that they were not
            /// drawn either. Nobody looks for them when there are few triangles. The card tells it
            /// a little later, and until then it is that of an earlier picture.
            hidden: Whole,
            /// How many of the pictures that lights see were drawn anew with what stands still.
            shadows: Whole,
        ]),
        /// Why it does not show what was wanted, or `null`.
        say: OrNull(&Text),
        /// What is written and drawn over it when it shows a plan.
        plan: OrNull(&named!["OverPlan":
            /// What has its name there, the most important first: the middle of it, and whether
            /// it needs a dot because hardly anything of it is seen.
            names: List(&Group(group![placement: Text, p: POINT, dot: Yes])),
            /// The cameras, and which ways the left and the right end of what they see are.
            cameras: List(&Group(group![placement: Text, p: POINT, ends: List(&POINT)])),
            /// In which direction the sun is.
            sun: OrNull(&POINT),
        ]),
    ])),
    /// How many surfaces are drawn in a simple way because their shaders are not ready. The same
    /// picture is another one a little later.
    waiting: Whole,
    /// How many more pictures of the same moment make those better that are on screen.
    better: Whole,
    /// The shaders of surfaces that cannot be used. What has them is grey squares.
    wrong: List(&Group(group![
        /// What the shader is called.
        name: Text,
        /// The line in its text, from 1.
        line: Whole,
        why: Text,
    ])),
    /// How many pictures on surfaces are not ready. Until then their surfaces are drawn without.
    pictures: Whole,
    /// Those that cannot be used, and why. Colors of them are grey squares.
    badPictures: List(&Group(group![name: Text, why: Text])),
];

pub(crate) const SURFACE: Shape = Either(&[
    named!["SurfaceValues":
        all: List(&Named("SurfaceValue", &Group(group![
            /// As OpenPBR Surface 1.1 calls it.
            name: Text,
            /// `switch` is 1 or 0, `factor` three numbers and `direction` a way in space.
            kind: Word(&["number", "color", "factor", "switch", "direction"]),
            /// The unit, or nothing.
            unit: Text,
            /// The usual value, or `null` when it comes from the shape.
            default: OrNull(&Any),
            /// The least it can be.
            min: Number => maybe,
            /// The most it can be.
            max: Number => maybe,
            /// As it is written, or the usual one.
            value: OrNull(&Any),
            /// Whether it is written.
            set: Yes,
            /// Whether it is seen in pictures yet.
            drawn: Yes,
            /// Why `value` is not one of this kind: it changes with time or is calculated, or it
            /// cannot be read. The usual one is drawn then.
            why: Word(&["changes", "badValue"]) => maybe,
            /// Whether a picture can say it.
            picture: Yes,
            /// The picture that says it instead, with what is written about it.
            map: Named("ValuePicture", &Group(group![
                /// What is written about it. What is missing is as usual.
                is: Any,
                /// What its numbers are taken for. Empty until the file is read.
                uses: Text,
                /// Whether nothing in the file says that.
                guessed: Yes,
                /// In points, and 0 until the file is read.
                width: Whole,
                height: Whole,
                state: Word(&["ready", "waiting", "wrong"]),
                /// Why it is not drawn, or not as it is written.
                why: Text => maybe,
            ])) => maybe,
        ]))),
    ],
    REFUSED,
]);

pub(crate) const NOT_DRAWN: Shape = Either(&[
    named!["NotDrawn":
        all: List(&Group(group![
            entity: Text,
            slot: Text,
            name: Text,
            /// It is only kept so far, it changes with time or is calculated, nobody knows this
            /// name, or it cannot be read. A picture stands there as `maps.` and the name of the
            /// value. It can also be one too many, or its file cannot be used.
            why: Word(&["notYet", "changes", "unknown", "badValue", "tooMany", "badPicture"]),
        ])),
    ],
    REFUSED,
]);

pub(crate) const MESH: Shape = Either(&[
    named!["MeshCounts":
        points: Whole,
        /// With any number of corners.
        faces: Whole,
        /// As many are drawn.
        triangles: Whole,
        parts: Whole,
        /// The ways in which it is laid flat for pictures.
        uvs: Whole,
        /// Width, height and depth in metres.
        size: POINT,
    ],
    REFUSED,
]);

pub(crate) const FIELDS: Shape = Either(&[
    named!["Fields":
        fields: List(&Group(group![
            /// The name of the field, or the number of an entry of a list.
            name: Text,
            /// What is written, or `null` when it is the usual value.
            is: OrNull(&Any),
            /// Whether it is the usual value, which is not written.
            usual: Yes,
            /// Whether nothing happens because of it yet.
            asleep: Yes,
        ])),
    ],
    REFUSED,
]);

/// Who can say what a value is, the one that counts first, and `usual` when nobody does.
const FROM: Shape = Named(
    "From",
    &Word(&[
        "moment",
        "shot",
        "time",
        "scene",
        "placement",
        "variant",
        "entity",
        "usual",
    ]),
);
const VALUE_KEY: Shape = named!["ValueKey":
    /// The moment of the scene.
    t: Whole,
    /// The same in its own time, which is how it is written.
    own: Whole,
    v: Any,
    /// How it goes on to the next one: `auto`, `line`, `step` or `free`.
    shape: Text,
    /// Where the handles are, counted from here.
    in: OrNull(&VALUE_HANDLE),
    out: OrNull(&VALUE_HANDLE),
];
const VALUE_HANDLE: Shape = named!["ValueHandle": t: Whole, v: Any];

pub(crate) const EXPLAINED: Shape = named!["Explained":
    value: Any,
    from: FROM,
    /// All that say something, the one that counts first.
    layers: List(&Group(group![layer: FROM, value: Any])),
    /// `null` when it does not change with time.
    keys: OrNull(&List(&VALUE_KEY)),
    /// Why this is not what is seen, or not all of it.
    say: OrNull(&Text),
];

pub(crate) const TURNING: Shape = named!["Turning":
    /// Where it is in the world: around that it turns.
    p: POINT,
    /// Where the axes for x, y and z point in the world. Each one turns it by its own angle.
    axes: Row(3, &POINT),
    /// Those three angles, in degrees.
    e: POINT,
    /// The outermost axis first.
    order: Text,
    /// Why turning it by hand does not show, because it looks somewhere. `null` when it does.
    why: OrNull(&Text),
];

pub(crate) const GIMBAL: Shape = named!["Overlap":
    /// The outermost axis first.
    order: Text,
    /// At this moment: 0 is not at all, and with 100 one axis does nothing new.
    now: Number,
    worst: Number,
    /// When it is that much first, or `null` when it does not turn over time.
    worstAt: OrNull(&Whole),
    /// By how many degrees another order would turn it otherwise at most.
    differs: Number,
];

pub(crate) const OVER_TIME: Shape = named!["ValuesOverTime":
    all: List(&Named("ValueOverTime", &Group(group![
        /// The way to it, as the commands about keys take it.
        field: Text,
        kind: Word(&["number", "numbers", "color", "switch"]),
        unit: Text,
        value: Any,
        from: FROM,
        /// `null` when it does not change with time.
        keys: OrNull(&List(&VALUE_KEY)),
        /// What it is when its keys go away now, or `null` when it has none.
        off: Any,
        /// Whether any layer that is on has keys for it.
        keyed: Yes,
        /// Why this is not what is seen, or not all of it.
        say: OrNull(&Text),
        /// What the keys of the layer that is meant say by themselves, or `null` without any.
        its: Any,
        /// The layer that covers these keys, so that nothing of them is seen.
        coveredBy: OrNull(&Text),
    ]))),
];

pub(crate) const FOUND_THINGS: Shape = named!["FoundThings":
    /// How many there are, also those that are not told.
    count: Whole,
    found: List(&Group(group![
        id: Text,
        /// A camera is no `placement`.
        kind: Word(&[
            "film", "scene", "location", "entity", "marker", "track", "sound", "shot", "camera", "placement",
            "line",
        ]),
        /// What it is called. It can be empty.
        name: Text,
        /// The scene that it is in, that it shows or that it goes along with.
        scene: OrNull(&Text),
        /// The film that it is in.
        film: OrNull(&Text),
        /// Where it was found: its `name` or `number`, the name of its `entity` or of the `photo`
        /// around it, its `note`, or a `text` that somebody says.
        field: Word(&["name", "number", "entity", "photo", "note", "text"]),
        /// All of that.
        text: Text,
        /// From which letter to which one, without the last, and for each word that was typed.
        at: List(&List(&Whole)),
    ])),
];

pub(crate) const SLEEPING: Shape = named!["Sleeping":
    all: List(&Group(group![
        /// The id of the record, or that with `/motion`.
        of: Text,
        /// The way to the field. It is empty when it is the whole record.
        path: List(&Either(&[Text, Whole])),
        /// The name of the field or of the record.
        name: Text,
        /// The film that it is in.
        film: OrNull(&Text),
    ])),
];

pub(crate) const MISSING: Shape = Either(&[
    named!["Missing":
        /// How many texts there are that are not empty in every language.
        all: Whole,
        /// How many of them are only there in another language.
        missing: Whole,
        /// How many do not say in which language they are.
        single: Whole,
        /// Those that are missing.
        where: List(&Group(group![
            /// The id of the record.
            of: Text,
            /// The way to the text.
            path: List(&Either(&[Text, Whole])),
        ])),
    ],
    REFUSED,
]);

/// There is nothing to say when it was done.
pub(crate) const NOTHING: Shape = Either(&[Group(&[]), REFUSED]);
