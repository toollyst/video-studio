import type { Write } from "./disk.ts";

/** One file of a project. `path` is its place inside the folder, with `/` between the parts. */
export type ProjectFile = { path: string; bytes: Uint8Array };

/** Every row says where in its list it stands: by `order`, and equal ones by `id`. */
type Row = { id: string; order: string };
export type Point = [x: number, y: number, z: number];
export type Turn = [x: number, y: number, z: number, w: number];
/** Red, green and blue as sRGB has them, from 0 to 1. */
export type Color = [red: number, green: number, blue: number];

/** What something is made of, with all its measures in meters. */
export type Body =
  | { shape: "box"; size: Point | null }
  | { shape: "ball"; radius: number | null }
  | { shape: "plane"; size: [x: number, z: number] | null }
  | { shape: "sun"; power: number | null }
  /** In millimeters. */
  | { lens: number | null; sensor: [width: number, height: number] };

/** What is in the open project, one list for every kind of record. */
export type Lists = {
  /**
   * `body` is `null` when only a newer version knows it, and a measure in it when it changes
   * with time. `color` is `null` when nobody gave it one.
   */
  entities: (Row & {
    name: string;
    kind: string;
    category: string;
    body: Body | null;
    color: Color | null;
  })[];
  locations: (Row & { name: string })[];
  /** `sky` is `null` when the scene does not say, or only a newer version knows it. */
  scenes: (Row & {
    name: string;
    number: string;
    sky: "day" | "color" | null;
    skyColor: Color | null;
  })[];
  /** `size` is how many points a picture of the film has. */
  films: (Row & {
    name: string;
    size: [width: number, height: number];
    fps: [frames: number, seconds: number];
    startTimecode: string;
  })[];
  /** `length` is in flicks. One that is `off` is not in the film, but keeps its place. */
  shots: (Row & {
    film: string;
    number: string;
    kind: string;
    scene: string | null;
    camera: string | null;
    length: number;
    name: string;
    note: string;
    off: boolean;
  })[];
  /**
   * An entity in a scene. `label` is its own name there, when it has one. The position `p` is
   * in meters, `q` is the direction as a quaternion and `s` how many times bigger it is. They
   * are `null` when they change with time or are calculated. `moves` is whether it has a motion.
   */
  placements: (Row & {
    scene: string;
    entity: string;
    label: string | null;
    p: Point | null;
    q: Turn | null;
    s: Point | null;
    moves: boolean;
    pinned: boolean;
  })[];
};

/** `shotNumbers` is how new shots are called: `tens` is 012-0030 and `letters` is 12A. */
export type Settings = { name: string; shotNumbers: string };

export type Outline = Lists &
  Settings & {
    /** What was kept but cannot be used yet. */
    notices: { file: string; line: number; say: string }[];
  };

/** What to do with the project, by name: `entity.rename`, `history.undo`. */
export type Command = { name: string; args?: object; seenShot?: string };

/** A row as it is now, or `null` when it is gone. */
export type Changed =
  | {
      [List in keyof Lists]: { list: List; id: string; row: Lists[List][number] | null };
    }[keyof Lists]
  | { list: "project"; id: ""; row: Settings };

/** What a command did, and whether there is something to undo and redo now. */
export type Done = {
  changed: Changed[];
  undo: boolean;
  redo: boolean;
  frames?: Recount;
};

/**
 * How many frames a film and its shots had and have, after `film.setFormat`. `shots` are those
 * with another number, and `unseen` all that have none now.
 */
export type Recount = {
  before: number;
  after: number;
  shots: { shot: string; before: number; after: number }[];
  unseen: string[];
};

/** Why a command was not done. Nothing has changed then. */
export type Refused = {
  refused: {
    code: "unknownId" | "badValue" | "outOfRange" | "laterChange" | "notContinuous" | "notYours";
    say: string;
    fix?: string;
  };
};

/** What was done, the oldest step first. */
export type Steps = {
  /** The number of the last step that is done, or 0. Those after it were taken back. */
  at: number;
  /** Whether there are older ones. */
  more: boolean;
  steps: {
    step: number;
    name: string;
    by: string;
    /** In milliseconds since 1970. */
    when?: number;
    done: boolean;
    /** The ids of what it changed, at most 8. */
    records: string[];
    /** The step that this one took back alone. */
    takes?: number;
    /** Who last took it back or did it again. */
    turned?: { name: string; by: string; when?: number };
  }[];
};

/** Where something is at one moment: in meters, a direction of length 1, meters per second. */
export type Where = { p: Point; facing: Point; speed: number };

/** From where something is seen. `q` is turned as a camera is, `lens` and `sensor` in millimeters. */
export type Eye = { p: Point; q: Turn; lens: number; sensor: [width: number, height: number] };

/**
 * What to look at: a scene through one of its cameras, or from anywhere, and where these
 * placements are then.
 */
export type View = {
  scene: string;
  camera: string | undefined;
  eye?: Eye | undefined;
  flicks: number;
  placements: string[];
};

/**
 * What is not in the picture and why, from where it is seen when it shows something, and for
 * every placement that was asked for where it is.
 */
export type Look = {
  leftOut: { placement: string; say: string }[];
  camera: Eye | null;
  where: Record<string, Where | Refused>;
};

/**
 * How the frames of a film are spread over its shots, one after another. `first` is the number
 * of the first frame of a shot. One that is too short has 0 frames. Times are in flicks.
 */
export type FilmFrames = {
  fps: [frames: number, seconds: number];
  length: number;
  frames: number;
  shots: { shot: string; start: number; first: number; frames: number }[];
};

/** What to look at: frame `n` of a film, and where these placements are then. */
export type FilmView = { film: string; n: number; placements: string[] };

/**
 * The frame is picture `k` of `shot`, at the moment `t` of its scene. `scene` is `null` when
 * there is only a color, and `nothing` says why there is only grey.
 */
export type FilmLook = Look & {
  shot: string;
  k: number;
  t: number;
  scene: string | null;
  nothing: string | null;
};

/**
 * Which film plays or was gone through last, and the number of the frame it is at. `missed` is
 * how many frames had to be left out since it began to play.
 */
export type PlayState = { film: string | null; at: number; playing: boolean; missed: number };

/**
 * Said by itself while a film plays, whenever another frame is on screen, and when it stops.
 * `look` is `null` when nothing new is on screen, and `why` says what went wrong.
 */
export type Played = PlayState & { look: FilmLook | null; why?: string };

/** The questions that can be asked by name, and what the answers are. */
export type Answers = {
  "project.outline": Outline;
  "film.frames": FilmFrames | Refused;
  "play.state": PlayState;
  "history.list": Steps;
  /** `side` is how many points a picture can have on its longer side. */
  "engine.card": { name: string; side: number };
};

/** How many points the canvas has. */
export type Size = [width: number, height: number];

/** The asks for a picture. Each brings the size it should have by then. */
export type Picture = { size?: Size } & (
  | ({ do: "look" } & View)
  | ({ do: "lookFilm" } & FilmView)
  | { do: "show"; flicks: number }
  | { do: "showSample"; flicks: number }
);

/**
 * The middle frame of a shot, small: four bytes a point. As long as `print` is the same, so is
 * the picture.
 */
export type ShotPicture = {
  print: string;
  width: number;
  height: number;
  points: Uint8Array<ArrayBuffer>;
};

/** A film, and what file to make of it: a video, or a zip with a PNG for every frame. */
export type Export = { film: string; width: number; height: number; as: "video" | "pictures" };

/**
 * The answer to `export`: how many frames there will be, and which codec is used for a video.
 * When it was refused, nothing has begun.
 */
export type Exports = { frames: number; codec: "H.264" | "VP9" | "AV1" | null };

/** The file that was made of a film. A video is looked at again for the numbers. */
export type Exported = { file: Blob; frames: number; seconds: number };

/** Said by itself while a film is exported: how many frames are done, and how it ended. */
export type Exporting = {
  exporting: { id: number } & ({ done: number } | Exported | { failed: string });
};

/** What the editor asks of the engine. */
export type Ask =
  /** `saver` leads to the one who saves. The engine holds `lock` for as long as it is there. */
  | { do: "start"; canvas: OffscreenCanvas; saver: MessagePort; lock: string }
  | { do: "openLast" }
  | { do: "create"; project: string }
  | { do: "files" }
  | { do: "open"; files: ProjectFile[]; lose: boolean }
  | { do: "openToSave"; folder: FileSystemDirectoryHandle; lose: boolean }
  | { do: "run"; command: string }
  | { do: "ask"; question: string }
  | { do: "play"; command: string }
  | { do: "shotPicture"; shot: string; known: string | undefined }
  | ({ do: "export"; id: number } & Export)
  | { do: "stopExport"; id: number }
  | Picture;

/** Said to an engine when nobody saves any more. It is no ask and gets no answer. */
export type Alone = { do: "alone" };

/**
 * What the engine answers. Every ask gets exactly one answer, in the same order. `size` comes
 * with a picture for which it changed: the card may not be able to make as big a one as wanted.
 * `small` is the picture of a shot, when it is not the `known` one. `sent` is how much the one
 * who saves was told so far.
 */
export type Answer =
  | { ok: true; value: string; size?: Size; small?: ShotPicture; sent?: number }
  | { ok: false; why: string };

/**
 * What stands in the way of another project: what was done to the open one is `unsaved`, or it
 * `stays` in the browser, where nothing can open it again yet.
 */
export type InTheWay = "unsaved" | "stays";

/** The project that was open last. `why` says why it is another one. */
export type LastOne = { outline: Outline; why: string; browser: boolean };

/**
 * What the engine says without being asked: the graphics card is gone, or the engine broke down
 * and nothing it says after that can be trusted.
 */
export type Lost = { lost: string } | { broken: string };

/** Whether everything that was done is saved, and where. Said whenever it changes. */
export type Saving = {
  /** `none` when there is no place to save anything in. */
  state: "none" | "saving" | "saved" | "failed";
  /** Why it failed. */
  why: string;
  /** The name of the folder it is in, or nothing when that is inside the browser. */
  folder: string;
  /** When it was saved last, in milliseconds since 1970, or 0. */
  at: number;
  /** Whether there is not enough room in the browser, or nearly so. */
  full: boolean;
  /** Whether nothing was done since the project was given out as one file. */
  exported: boolean;
  /**
   * What nothing opens again, because the project of another page was saved later: `this` one,
   * or the one that was open `before` in a page that is closed.
   */
  left: "" | "this" | "before";
  /** How much the engine had said when it was like this. */
  heard: number;
};

/** How many bytes the project has, and how many the browser uses for all of this page. */
export type Used = { project: number; browser: number | undefined };

/** What the page asks of the one who saves. */
export type SaverAsk = { engine: MessagePort; lock: string } | { do: "used" };
/** What it says to the page. */
export type SaverSays = { saving: Saving } | { used: Used };

/** What an engine tells the one who saves. Only the first three get an answer, in that order. */
export type Tell =
  /** For the project that is open there or was open last. Then it is the open one. */
  | { do: "last" }
  /** For what is in a folder, which can be used after that. */
  | { do: "look"; folder: FileSystemDirectoryHandle }
  /** Comes back when all is written or cannot be. */
  | { do: "finish" }
  /** From here on everything goes to the folder, to a new place in the browser or nowhere. */
  | { do: "use"; place: "folder" | "new" | "nowhere"; writes: Write[] }
  /** `run` is whether a command did this. */
  | { do: "write"; writes: Write[]; run: boolean }
  /** All of it was given out as one file. */
  | { do: "exported" };

/** The files of the last project, where it is, and whether the browser can keep one at all. */
export type Kept = { files: ProjectFile[]; folder: string; why: string; browser: boolean };
export type Told =
  { files: ProjectFile[] } | { kept: Kept | undefined } | { failed: boolean } | { why: string };
