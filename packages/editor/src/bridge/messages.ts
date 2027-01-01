import type {
  Answers as All,
  Call,
  CommandName,
  DragName,
  HistoryName,
  Outline,
  PlayState,
  Point,
  Project,
  QuestionName,
  Refused,
  Sight,
  Turn,
  Views,
  Where,
} from "@kopfkino/api";
import type { JobAsk } from "./jobs.ts";
import type { Write } from "./keep/disk.ts";
import type { How } from "./media/codec.ts";
import type { Kind } from "./media/photos.ts";
import type { Wanted } from "./media/small.ts";

/** One file of a project. `path` is its place inside the folder, with `/` between the parts. */
export type ProjectFile = { path: string; bytes: Uint8Array };
/** The same for one that can be large. It does not have to be in the memory. */
export type Packed = { path: string; bytes: Uint8Array | Blob };
/** One that cannot be read. */
export type Unread = { path: string; why: string };
/** All files of a project that are no records. */
export type Assets = { all: Packed[]; lost: Unread[] };

export type {
  Args,
  Baked,
  Body,
  Changed,
  Color,
  Done,
  FilmFrames,
  Follow,
  Frame,
  Held,
  Left,
  Legs,
  Less,
  Name,
  Outline,
  Path,
  Picked,
  PlayState,
  Point,
  Project,
  Projects,
  QuestionName,
  Recount,
  Refused,
  RigLevel,
  RigSpan,
  Sight,
  Steps,
  SurfaceValue,
  Turn,
  ValueKey,
  ValueOverTime,
  Views,
  Where,
} from "@kopfkino/api";

/** What is in the open project, one list for every kind of record. */
export type Lists = Omit<
  Outline,
  "name" | "shotNumbers" | "notices" | "raised" | "raisedHere" | "readOnly"
>;

/** What to do with the project, by name: `entity.rename`, `history.undo`. */
export type Command = Call<CommandName | HistoryName | DragName> & {
  seenShot?: string | undefined;
  /** Which shots change with a camera that several are taken with. */
  scope?: "thisShot" | "all";
  /** All ids of a camera for this shot alone come from this. */
  seed?: string;
};

/**
 * From where something is seen. `q` is turned as a camera is, `lens` and `sensor` in millimeters.
 * With `across` it is a plan: so many meters from left to right, and nothing higher than `cut`.
 */
export type Eye = {
  p: Point;
  q: Turn;
  lens: number;
  sensor: [width: number, height: number];
  across?: number | null;
  cut?: number;
  brighter?: number | null;
};

/**
 * What has a line around it, and the layer whose paths are seen with it, if somebody chose one.
 * With `paths` those of everything else are seen too, and not only in a plan.
 */
export type Marked = {
  placements: string[];
  layer?: string | undefined;
  paths?: boolean | undefined;
  onion?: Onion | undefined;
};

/** So many moments before and after are seen too, and so many frames are from one to the next. */
export type Onion = { count: number; every: number };

/**
 * What to look at: a scene through one of its cameras, or from anywhere, and where these
 * placements are then.
 */
export type SceneView = {
  scene: string;
  /** Whose colors it has. Without one it is the first film. */
  film?: string | undefined;
  camera: string | undefined;
  eye?: Eye | undefined;
  flicks: number;
} & Marked;

/**
 * A point in a scene, which is in no picture that is given out: where it is, where its axes and
 * its front go, and its color in sRGB from 0 to 1.
 */
export type Mark = {
  placement: string;
  form: "cross" | "ball" | "arrow";
  p: Point;
  axes: [Point, Point, Point];
  front: Point;
  color: Point;
};

/**
 * What is not in the picture and why, or where the middle of the grey box is that stands there
 * instead, the points that are shown over it, from where it is seen when it shows something, and
 * for every placement that was asked for where it is.
 */
export type Look = {
  leftOut: { placement: string; say: string; box?: Point }[];
  overlays: Mark[];
  camera: Sight | null;
  where: Record<string, Where | Refused>;
};

/** What to look at: frame `n` of a film, and where these placements are then. */
export type FilmView = {
  film: string;
  n: number;
  /** Another camera of the scene, which it is seen by instead of the one of the shot. */
  camera?: string | undefined;
} & Marked;

/**
 * The frame is picture `k` of `shot`, at the moment `t` of its scene. `scene` is `null` when
 * there is only a color, and `nothing` says why there is only grey. `still` is whether the frame
 * before or after it shows the same moment.
 */
export type FilmLook = Look & {
  shot: string;
  k: number;
  t: number;
  still: boolean;
  scene: string | null;
  nothing: string | null;
};

/**
 * Said by itself while a film plays, whenever another frame is on screen, and when it stops.
 * `look` is `null` when nothing new is on screen, and `why` says what went wrong.
 */
export type Played = PlayState & { look: FilmLook | null; views?: Views; why?: string };

/** How many points a picture has. */
export type Size = [width: number, height: number];

/** What is filmed, the same scene from above, or one entity alone. */
/** `k` is which frame of the shot, and below 0 it is counted from its end: -1 is the last one. */
export type What = "filmed" | "above" | { entity: string } | { shot: string; k: number };

/**
 * One place on screen, in any window. All of them show the same moment. `from` is a camera of
 * the scene, or anywhere, and with `null` it depends on `what`. One that is `hidden` is not drawn.
 */
export type View = {
  id: string;
  what: What;
  from: string | Eye | null;
  size: Size;
  quality: Level;
  hidden: boolean;
  /** Whether there are stripes where all is white. */
  stripes: boolean;
};

/**
 * How much is done for a picture. With `points` of 0.5 it has half as many of them on every side.
 * The edges in each are looked at `samples` times, and it looks for dark corners along `ways`
 * lines that go `within` this part of the height. A sun has so many points for its `shadows` as
 * the picture has, times this, and their edges get at most as `soft` as so many of them. A lamp has
 * at most so many points. Without an end of its own its light ends where that is this `faint`.
 * What is out of focus is looked for at so many places for its `blur`, and half of a circle is at
 * most this part of the height, the `widest`. What moves while the shutter is open is looked for
 * at so many places for its `streaks`, and goes at most this part of the height, the `longest`.
 * While nothing moves it becomes the mean of so many `pictures`.
 */
export type Level = Draws & { points: number; pictures: number };
/**
 * The same for the frames of a file. Each is the mean of so many `pictures`, of which every one
 * shows another part of the time in which the shutter is open, through another place of the lens
 * and lit from another place of every lamp and sun.
 */
export type ForFiles = Draws & { pictures?: number };
/** The same for a picture that is not on screen. */
export type Draws = {
  samples: number;
  ways: number;
  // The engine has a usual one for each of these.
  within?: number;
  shadows?: number;
  soft?: number;
  lamps?: number;
  faint?: number;
  blur?: number;
  widest?: number;
  streaks?: number;
  longest?: number;
};

export type ViewChange = Partial<Omit<View, "id">>;

/** The asks for a picture. Each brings what is to be changed about the views by then. */
export type Picture = {
  views?: ({ id: string } & ViewChange)[];
  /** Whether it is the same moment once more, for what gets better while nothing moves. */
  better?: true;
} & (
  | ({ do: "look" } & SceneView)
  | ({ do: "lookFilm" } & FilmView)
  | { do: "show"; flicks: number }
  | { do: "showSample"; flicks: number }
);

/**
 * What a small picture is of: the middle frame of a shot, an entity alone, or what a camera sees
 * at a moment of its scene, in a shot or without any. With `n` it is that frame of the shot, larger,
 * and `calc` are the numbers of other ways to calculate it.
 */
export type SmallOf =
  | { shot: string }
  | { shot: string; n: number; calc?: Record<string, number> }
  | { entity: string }
  | { camera: string; t: number; shot?: string | undefined };

/** A small picture, with four bytes a point. As long as `print` is the same, so is the picture. */
export type SmallPicture = {
  print: string;
  width: number;
  height: number;
  points: Uint8Array<ArrayBuffer>;
};

/** A film, and what file to make of it: a video, or a zip with a PNG for every frame. */
export type Seen = PartOfFilm & {
  width: number;
  height: number;
  /**
   * A video, a zip with every picture, one picture as a `photo`, or only to `look` at. To
   * `measure` makes some frames and says how long all of them would take.
   */
  as: "video" | "pictures" | "photo" | "look" | "measure";
  /** What it measures. */
  of?: "video" | "pictures";
  /** How much is done for every picture. */
  draws: ForFiles;
  /** What kind of files the pictures are. Without it they are usual ones, as PNG. */
  kind?: Kind | undefined;
  /** Where pictures go instead of a zip: into a new folder in this one. */
  folder?: FileSystemDirectoryHandle | undefined;
  /** Without it a video is normal, and has the first codec that works. */
  how?: How;
};
/** Or all that is heard in it: a WAV or FLAC file, or a smaller WAV to `listen` to on the page. */
export type Sounded = PartOfFilm & { as: "sound" | "flac" | "listen" };
/**
 * A film, or only these shots of it, and nothing before or after two moments. The frame that is
 * seen at the last one is in it too. `called` is how the name of the file says that.
 */
export type PartOfFilm = {
  film: string;
  shots?: string[] | undefined;
  from?: number | undefined;
  to?: number | undefined;
  called?: string | undefined;
};
export type Export = Seen | Sounded;

/** How many seconds so many frames would take, and of how many whole ones that was measured. */
export type Found = { seconds: number; frames: number; measured: number };

/** Something that takes long. The first one that does not rest is done first. */
export type Job = {
  id: string;
  kind: "import" | "calc" | "small" | "export";
  title: string;
  /** How many pieces are done, and of how many. With 0 nobody knows yet. */
  done: number;
  total: number;
  state: "waiting" | "running" | "paused" | "done" | "failed";
  /** How many seconds are left, once that is known. */
  left?: number;
  /** Why it failed, or why it waits. */
  why?: string;
  /** What came out of it. */
  made?: string;
  /** Something is not in there that should be. */
  lacks?: boolean;
  /** What was found out, when that is what it was for. */
  found?: Found;
  canCancel: boolean;
};

/**
 * Said by itself: all jobs in their order, at once when something other than a number is new,
 * and one that ended only once. Then the file that a job made, just before it ends, and a small
 * picture, without one when it is the same as before. `again` is that the same moment does not
 * look or answer as before, because a file that is on something was read. With `needs` it waits
 * for a `Part`.
 */
export type News =
  | { jobs: Job[] }
  | { made: { id: string; file: Blob } }
  | { again: "pictures" }
  | { needs: "media" | "speaker" }
  /** All commands so far are in the files of the project. */
  | { written: true }
  | { small: { of: SmallOf; picture?: SmallPicture } }
  | { cardIs: CardIs }
  /** The same project as another tab made it, or without what was being dragged. */
  | { opened: Outline };

/**
 * How the graphics card is. While it is `gone` everything goes on but the pictures, and in so many
 * milliseconds it is asked for again. When it is back no old canvas shows anything any more.
 * `often` is that it went away several times within a minute.
 */
export type CardIs = { gone: string; wait: number } | { back: true; often: boolean };

/** What the editor asks of the engine. */
export type Ask =
  /**
   * `saver` leads to the one who saves. The engine holds `lock` for as long as it is there, and
   * says `held` when it does.
   */
  | { do: "start"; saver: MessagePort; lock: string; usual: Usual }
  | { do: "addView"; view: View; canvas: OffscreenCanvas }
  | { do: "dropView"; id: string }
  | { do: "openLast" }
  | { do: "create"; name: string; seed: string; commands: string; given: string }
  | { do: "setUsual"; usual: Usual }
  | { do: "files" }
  /** What it gave last is in a file of its own now. */
  | { do: "exported" }
  /**
   * `assets` are its other files, where they are still to be brought along. With `example` a copy
   * of it that nobody changed is opened again, when there is one.
   */
  | { do: "open"; files: ProjectFile[]; lose: boolean; assets?: Packed[]; example: boolean }
  /** Keeps a file with the project. `asset` is what it is called there. */
  | { do: "keep"; asset: string; path: string; bytes: Blob }
  | { do: "openEarlier"; project: string; lose: boolean }
  /** With `again` only when there still is a project. */
  | { do: "openToSave"; folder: FileSystemDirectoryHandle; lose: boolean; again: boolean }
  | { do: "keepInBrowser" }
  | { do: "run"; command: string }
  | { do: "ask"; question: string }
  /** The same for those questions for which something has to be drawn. */
  | { do: "askDrawn"; question: string }
  | { do: "play"; command: string }
  /** From here on these are wanted and no others. */
  | { do: "wantSmall"; all: Wanted[] }
  /** How much is done for them from now on. */
  | { do: "drawSmall"; draws: Draws }
  /** Puts a film as it is now into the row of jobs. */
  | ({ do: "addJob"; id: string; title: string } & Export)
  | { do: "job"; ask: JobAsk }
  | Picture;

/** Said to an engine when nobody saves any more. It is no ask and gets no answer. */
export type Alone = { do: "alone" };
/**
 * And this: what a sound device counts, in seconds, and when that is heard, in milliseconds since
 * 1970. `null` when none does. That is the clock of a film that plays.
 */
export type Heard = {
  do: "heard";
  device: number | null;
  at: number;
  /**
   * Which second it wants to have next. What is heard is always a little behind that. `null` as
   * long as nobody can give it anything.
   */
  next: number | null;
};
/** And this: the way to the sound device, for whoever mixes what plays. */
export type Speaks = { do: "speaks"; speaker: MessagePort };
/** The same for the part that reads pictures and writes videos: here it is, or why it is not. */
export type Part = { do: "part"; module?: WebAssembly.Module; why?: string };

/**
 * What the engine answers. Every ask gets exactly one answer, in the same order. `views`
 * comes with a picture and says what is on screen now. `sent` is how much the one who saves was
 * told so far. `card` is whether it failed because no graphics card was there.
 */
export type Answer =
  | { ok: true; value: string; views?: Views; sent?: number }
  | { ok: false; why: string; card?: boolean };

/** What stands in the way of another project: what was done to the open one is `unsaved`. */
export type InTheWay = "unsaved";

/** The project that was open last. `why` says why it is another one, `fresh` that none was. */
export type LastOne = { outline: Outline; why: string; browser: boolean; fresh: boolean };

/**
 * What the engine says without being asked: it broke down, and nothing it says after that can be
 * trusted.
 */
export type Lost = { broken: string };

/**
 * Who changes the project: this tab is `here`, another `tab` does, this one is `waiting` for its
 * turn, or another one has `taken` it while something was done here that is not saved.
 */
export type Editing = "here" | "tab" | "waiting" | "taken";

/** Without a `folder` the browser could not keep it, and somebody has to choose it again. */
export type LastFolder = { name: string; folder: FileSystemDirectoryHandle | undefined };

/** Whether everything that was done is saved, and where. Said whenever it changes. */
export type Saving = {
  editing: Editing;
  /** Why the other tab still has it although somebody wanted to go on here. */
  turnWhy: string;
  /** `none` when there is no place to save anything in. */
  state: "none" | "saving" | "saved" | "failed";
  /** Why it failed. */
  why: string;
  /** The name of the folder it is in, or nothing when that is inside the browser. */
  folder: string;
  /** Which one it is in the list of projects, or nothing when it is not in the browser. */
  project: string;
  /** When it was saved last, in milliseconds since 1970, or 0. */
  at: number;
  /** Whether there is not enough room in the browser, or nearly so. */
  full: boolean;
  /** Whether nothing was done since the project was given out as one file. */
  exported: boolean;
  /**
   * What does not open by itself the next time, because the project of another page was saved
   * later: `this` one, or the one that was open `before` in a page that is closed.
   */
  left: "" | "this" | "before";
  /** The folder that the last visit ended with, until one is open. */
  again: LastFolder | undefined;
  /** How much the engine had said when it was like this. */
  heard: number;
};

/** How many bytes the project has, and how many the browser uses for all of this page. */
export type Used = { project: number; browser: number | undefined };

/** All that is there of one project in the browser, also when that is not enough to open it. */
export type Raw = { name: string; files: Packed[] };

/** What the page asks of the one who saves. An answer with a number can come after later ones. */
export type SaverAsk =
  | { engine: MessagePort; lock: string }
  | { do: "used" | "assets" }
  | { do: "list"; n: number }
  | { do: "raw"; n: number; project: string }
  /** Comes back when this tab can go on with the project, or says why it cannot. */
  | { do: "editHere"; n: number }
  /** Gives up what was `taken`. */
  | { do: "followOther"; n: number };
/** What it says to the page. `raw` is nothing when there is no such project. */
export type SaverSays =
  | { saving: Saving }
  | { used: Used }
  | { assets: Assets }
  | { n: number; list: Project[] }
  | { n: number; raw: Raw | undefined }
  | { n: number; refused: Refused | undefined }
  | { n: number; why: string };

/** What an engine tells the one who saves. Only the first seven get an answer, in that order. */
export type Tell =
  /** For the project that is open there or was open last. Then it is the open one. */
  | { do: "last" }
  /** That one is open now, or what is there instead of it. */
  | { do: "opened" }
  /**
   * For what is in a folder, which can be used after that. The open project goes there when no
   * other is there, so all its files are brought there first. With `again` one has to be there.
   */
  | { do: "look"; folder: FileSystemDirectoryHandle; again: boolean }
  /**
   * Puts these into a new place in the browser, which is the next one that is used, and all of them
   * or none. With an empty list the place that was made for others is gone. `ours` are those of the
   * open project, as far as they can still be read.
   */
  | { do: "bring"; assets: Packed[] | "ours" }
  /** Comes back when all is written or cannot be. */
  | { do: "finish" }
  /** For a file in `assets/` or `.cache/`. */
  | { do: "file"; path: string }
  /** Puts one there, and comes back when it stays. */
  | { do: "put"; path: string; bytes: Blob }
  /** For a project in the browser, or a copy of this example that nobody changed. */
  | { do: "earlier"; project?: string; example?: string }
  /** That one is not opened after all. `why` is what the engine said about it. */
  | { do: "drop"; why?: string }
  /**
   * From here on everything goes to the folder, to the earlier project, to a new place in the
   * browser or nowhere. What is new can be a copy of an example. `turn` is the open project, when
   * it was the turn of this page to go on with it.
   */
  | {
      do: "use";
      place: "folder" | "earlier" | "turn" | "new" | "nowhere";
      writes: Write[];
      example?: string | undefined;
    }
  /** It could not open the project although it was its turn. */
  | { do: "comesNot"; why: string }
  /**
   * `run` is whether a command did this. Then the files follow the journal, and where one of these
   * was changed by somebody else none of them is written.
   */
  | { do: "write"; writes: Write[]; files: Write[]; run: boolean }
  /** It did what the one who saves told it. It is no answer, and gets none. */
  | { do: "turned" }
  /** All of it was given out as one file. */
  | { do: "exported" };

/** The files of the last project, where it is, and whether the browser can keep one at all. */
export type Kept = {
  files: ProjectFile[];
  folder: string;
  why: string;
  browser: boolean;
  editing: Editing;
};
/**
 * Told to the engine by itself. With `files` these are the project from now on, and when it is
 * edited `here` it was somebody else's before. `uses` is how often another project was opened by
 * then: what is about an earlier one is old.
 */
export type Turned = { editing: Editing; files?: ProjectFile[] | undefined; uses: number };
export type Told =
  | { files: ProjectFile[] }
  | { kept: Kept | undefined }
  | { failed: boolean }
  | { file: Blob | undefined }
  /** `editing` is who changes it. */
  | { earlier: Earlier; editing: Editing }
  | { why: string };
/** The files of an earlier project, or that it is open `here` already, or not there at all. */
export type Earlier = ProjectFile[] | "here" | "unknown";
/** The questions that can be asked by name, and what the answers are. */
export type Answers = Pick<All, QuestionName>;

/**
 * What commands take where they say nothing, how what is drawn over a picture looks, what skies can
 * be made of, how the program works, and how much is done for the pictures of files. As JSON.
 */
export type Usual = { usual: string; marks: string; worlds: string; work: string; files: string };
