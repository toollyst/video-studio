import type { Editor, Spot, Way } from "./editor.ts";

/**
 * The timeline, playing, sound, files and windows, as somebody wants them. As in editor.ts there is
 * nothing here about where anything is on the page: that is only known to bc-today.ts.
 */
export type Shot = { number: string; camera: string; from: string; frames: number };
/** What can be said about a shot. A length and a speed are written as a person writes them. */
export type AboutShot = {
  length: string;
  speed: string;
  name: string;
  number: string;
  note: string;
  inFilm: boolean;
};
export type AboutSound = {
  name: string;
  track: string;
  begins: string;
  leftOut: string;
  length: string;
  gain: string;
  fadeIn: string;
  fadeOut: string;
};
export type AboutTrack = { on: boolean; alone: boolean; locked: boolean };
export type AboutThing = {
  size: string;
  turn: string;
  /** How much later it does all that it does. */
  later: string;
  /** How fast its own time goes. */
  tempo: string;
};
export type Place = { x: number; y: number; z: number };
export type FilmRoom = "make" | "place" | "move" | "shoot" | "join" | "sound" | "color";
export type Track = "Dialogue" | "Effects" | "Ambience" | "Music";
export type Part = "picture" | "timeline" | "library";
/** A file somebody has on the computer, or gets from the page. */
export type File = { name: string; bytes: Buffer };
export type Format = { width: string; height: string; ratio: string; rate: string; start: string };
export type Look = { brightness: string; contrast: string; temperature: string };

/** What stands in a second window. */
export interface Second {
  has(part: Part): Promise<boolean>;
  goToFrame(frame: number): Promise<void>;
  addShot(): Promise<void>;
  undo(): Promise<void>;
  press(name: string): Promise<void>;
  isOpen(): Promise<boolean>;
  close(): Promise<void>;
}

/** With a key held, or given up with Escape before the hand lets go. */
export type Pull = {
  held?: string[];
  escape?: boolean;
};

export interface FilmEditor extends Editor {
  enter(room: FilmRoom): Promise<void>;
  /** The last thing the page said about something it did not do, or nothing. */
  message(): Promise<string>;
  /** What a field, a list or a box to tick shows now, by the words on it. */
  shown(label: string): Promise<string>;
  /** What a list lets one choose, and what is chosen, by their words. */
  choices(list: string): Promise<string[]>;
  chosen(list: string): Promise<string>;
  isTicked(box: string): Promise<boolean>;
  isPressed(button: string): Promise<boolean>;
  canPress(button: string): Promise<boolean>;
  /** Pulls a number by its name, as somebody does who does not want to type. */
  pullNumber(label: string, right: number): Promise<void>;
  /** Pulls it and presses Escape before letting go. */
  pullNumberAndEscape(label: string, right: number): Promise<void>;
  /** Pulls a slider to a part of its length. */
  slide(label: string, to: number): Promise<void>;
  /** Opens a part of the page that can be folded, by its words. */
  unfold(words: string): Promise<void>;
  /** Whether these words stand somewhere on the page. */
  isSaid(words: string): Promise<boolean>;
  /** Pulls at a place of the picture, without a press before it. */
  dragFrom(at: Spot, way: Way): Promise<void>;
  openExample(): Promise<void>;
  /** Gives a photo of black and white stripes to something that asks for a picture. */
  addPhoto(button: string, name: string): Promise<void>;
  /** How many buttons there are whose words begin like this. */
  countOf(button: string): Promise<number>;
  /** Pulls the mark that a point of what is chosen has in the picture. */
  pullMark(point: number, way: Way): Promise<void>;
  /** Pulls the edge between the picture and a panel, so that the panel gets larger. */
  dragEdge(edge: "left" | "right" | "bottom", by: number): Promise<void>;

  /** The markers of the film that are somewhere in it, and when the first time is. */
  markers(): Promise<{ name: string; when: string }[]>;
  lostMarkers(): Promise<string[]>;
  /** Their flags in the timeline, from left to right. */
  flags(): Promise<string[]>;
  pressFlag(name: string): Promise<void>;
  pullFlag(name: string, frames: number, how?: Pull): Promise<void>;

  /** Lets what saves this tab hang for so long. */
  hangs(ms: number): Promise<void>;
  /** Asks how long a film takes, and gives the words of the answer. */
  howLong(): Promise<string>;

  // Layers and keys of what is chosen
  /** Their names, the uppermost first. */
  layers(): Promise<string[]>;
  layerMode(layer: string): Promise<string>;
  setLayerMode(layer: string, to: string): Promise<void>;
  /** Pulls a layer to where another one is. */
  dragLayer(layer: string, to: string): Promise<void>;
  /** Presses keys while the name of a layer is active. */
  layerKeys(layer: string, keys: string[]): Promise<void>;
  /** The moments that are marked for a thing in the timeline, in their order. */
  keysOf(thing: string): Promise<string[]>;
  chooseKey(thing: string, key: number): Promise<void>;
  dragKey(thing: string, key: number, right: number): Promise<void>;

  /** At which frames of the film its points and keys are. */
  framesOf(thing: string): Promise<number[]>;
  /** Pulls all that it does through the time, so many frames. */
  pullBar(thing: string, frames: number, how?: Pull): Promise<void>;
  /** Pulls its first or last moment, and the rest becomes longer or shorter with it. */
  pullEnd(thing: string, end: "start" | "end", frames: number, how?: Pull): Promise<void>;
  /** Pulls until when it stays at a point. */
  pullStay(thing: string, frames: number, how?: Pull): Promise<void>;
  /** Pulls a point to another moment. */
  pullPoint(thing: string, point: number, frames: number, how?: Pull): Promise<void>;
  /** Which rows of the timeline are chosen. */
  chosenRows(): Promise<string[]>;
  /** Presses the bar of a row, and with `more` it comes to what is chosen, or is taken away. */
  pressBar(thing: string, more?: boolean): Promise<void>;
  /** Draws a box over all rows, around these frames. */
  boxOverRows(from: number, to: number, atTheEdge?: boolean): Promise<void>;
  /** Presses the name of a row. */
  pressRow(thing: string, more?: boolean): Promise<void>;

  // The lines below an unfolded row
  /** What is said beside each of them. */
  lines(): Promise<string[]>;
  /** From where to where a line goes, as it says. */
  rangeOf(line: string): Promise<string>;
  /** The keys on a line in the order of time: what is said there and when. */
  keysIn(line: string): Promise<string[]>;
  chosenKeys(line: string): Promise<string[]>;
  /** Pulls a key so many frames to the side and pixels up, with a key of the keyboard held on the way. */
  pullKey(
    key: string,
    frames: number,
    up: number,
    how?: { during?: string; escape?: boolean },
  ): Promise<void>;
  pressKey(key: string, more?: boolean): Promise<void>;
  /** Pulls a handle of the chosen key, in pixels to the right and up. */
  pullHandle(side: "in" | "out", right: number, up: number): Promise<void>;
  /** Presses a key of the keyboard while the lines have it. */
  keyInLines(key: string): Promise<void>;
  /** Presses an empty place below the lines, as a hand does before a key of the keyboard. */
  focusLines(): Promise<void>;
  boxInLine(line: string, from: number, to: number): Promise<void>;
  /** From the top of the first line to the bottom of the last one. */
  boxOverLines(from: number, to: number): Promise<void>;
  /** So many steps of the wheel with Alt over a line, below 0 the other way. */
  wheelInLine(line: string, steps: number): Promise<void>;

  /** Draws the page as carefully as a file, so that both can be compared. */
  drawBest(): Promise<void>;

  // Things
  /** Makes a box of one color, and puts it into the scene. */
  makeBox(name: string, color: string): Promise<void>;
  chooseThing(name: string): Promise<void>;
  things(): Promise<string[]>;
  where(name: string): Promise<Place>;
  putAt(name: string, axis: "x" | "y" | "z", value: string): Promise<void>;
  /** From where it is at the first frame to another spot of the picture at a later one. */
  moveOver(name: string, frame: number, to: Spot): Promise<void>;
  addCamera(): Promise<void>;
  setOf(name: string, what: keyof AboutThing, to: string): Promise<void>;
  of(name: string, what: keyof AboutThing): Promise<string>;

  // The timeline
  shots(): Promise<Shot[]>;
  addShot(): Promise<void>;
  cutHere(): Promise<void>;
  /** Presses a shot with the tool that cuts, at a part of its length. */
  cutAt(shot: number, part: number): Promise<void>;
  /** Takes the cut after a shot away. */
  joinAfter(shot: number): Promise<void>;
  chooseShot(shot: number): Promise<void>;
  about(shot: number): Promise<AboutShot>;
  change<K extends keyof AboutShot>(shot: number, what: K, to: AboutShot[K]): Promise<void>;
  takeOut(shot: number): Promise<void>;
  double(shot: number): Promise<void>;
  /** Moves the hand by so many points of the screen. */
  dragShot(shot: number, right: number, alt?: boolean): Promise<void>;
  dragEnd(shot: number, right: number): Promise<void>;
  dragCut(after: number, right: number): Promise<void>;
  /** Presses the place between a shot and the next one. */
  chooseCut(after: number): Promise<void>;
  /** Below 0 wider, above 0 narrower, in steps of the wheel with Ctrl. */
  zoomTimeline(steps: number): Promise<void>;
  /** How many times as wide as the window the film is. */
  timelineWidth(): Promise<number>;
  /** Is the moment that is seen also seen in the timeline? */
  isHeadSeen(): Promise<boolean>;
  /** Presses the ruler at a part of the length of the film. */
  pressRuler(part: number): Promise<void>;
  lastShotGrows(is: boolean): Promise<void>;
  setFormat(is: Partial<Format>): Promise<void>;
  format(): Promise<Format>;
  films(): Promise<string[]>;
  newFilm(): Promise<void>;
  chooseFilm(name: string): Promise<void>;
  /** Does it show the film, and not a scene alone? */
  isFilmShown(): Promise<boolean>;
  /** Cuts to a camera from here on, with its button. */
  cutTo(camera: number): Promise<void>;

  /** Shows a scene alone, by its name, or the film again. */
  showScene(name: string): Promise<void>;
  showFilm(): Promise<void>;
  /** In the list of the cameras, from 1. */
  pressCamera(camera: number): Promise<void>;
  /** Types into a field of a shot and stays there, without Enter. */
  typeWithoutEnter(shot: number, what: "name" | "number", text: string): Promise<void>;

  // Playing
  /** Presses a key as it is written on the help, such as Shift+ArrowLeft, with no field active. */
  key(name: string): Promise<void>;
  canRedo(): Promise<boolean>;
  /** The first and the last frame of the part that plays, or nothing for the whole film. */
  part(): Promise<{ from: number; to: number } | undefined>;
  isAgain(): Promise<boolean>;
  /** Pulls the slider of the time to a part of its length. */
  slideTime(to: number): Promise<void>;
  goToFrame(frame: number | string): Promise<void>;
  /** Leaves the page and comes back, and does nothing else. */
  comeBack(): Promise<void>;
  /** What the field of the frame shows, whether it is a number or not. */
  frameField(): Promise<string>;
  goToTime(time: string): Promise<void>;
  time(): Promise<string>;
  step(by: 1 | -1): Promise<void>;
  toShot(to: "next" | "previous"): Promise<void>;
  toEnd(): Promise<void>;
  isPlaying(): Promise<boolean>;
  playFaster(): Promise<void>;
  playBackwards(): Promise<void>;
  partFromHere(): Promise<void>;
  partToHere(): Promise<void>;
  wholeFilm(): Promise<void>;
  again(is: boolean): Promise<void>;

  // Sound
  addSound(file: File, frame: number): Promise<void>;
  sounds(): Promise<string[]>;
  chooseSound(name: string): Promise<void>;
  aboutSound(name: string): Promise<AboutSound>;
  changeSound(name: string, what: keyof AboutSound, to: string): Promise<void>;
  dragSound(name: string, right: number): Promise<void>;
  dragSoundEnd(name: string, end: "start" | "end", right: number): Promise<void>;
  renameTrack(name: string, to: string): Promise<void>;
  deleteTrack(name: string): Promise<void>;
  deleteSound(name: string): Promise<void>;
  addTrack(track: Track): Promise<void>;
  tracks(): Promise<string[]>;
  changeTrack(name: string, what: keyof AboutTrack, to: boolean): Promise<void>;
  /** What is heard here, as the sound that plays then. */
  listen(): Promise<Buffer>;

  // The look of the film
  setLook(what: keyof Look, to: string): Promise<void>;
  lookOf(what: keyof Look): Promise<string>;

  // Files
  exportPictures(only?: { from: number; to: number }): Promise<File[]>;
  exportVideo(): Promise<File>;
  exportSound(): Promise<Buffer>;
  exportFlac(): Promise<File>;
  /** The pictures of the shots that are chosen. */
  exportChosen(): Promise<File[]>;
  /** Chooses the size whose name begins like this, for pictures and video. */
  exportSize(name: string): Promise<void>;
  /** Chooses one from a list of the export, by its place. */
  exportHow(list: string, choice: number): Promise<void>;
  exportChoices(list: string): Promise<{ name: string; off: boolean }[]>;
  exportChosenOf(list: string): Promise<string>;
  /** Asks for a part that cannot be, and gives what the page says. */
  refusedPart(from: string, to: string): Promise<string>;
  /** Begins an export and does not wait for it. */
  beginExport(what: "pictures" | "video" | "sound"): Promise<void>;
  /** What is in the row of jobs and has not ended, by name. */
  jobs(): Promise<string[]>;
  job(name: string, does: "Pause" | "Resume" | "Cancel" | "↑" | "↓"): Promise<void>;
  jobState(name: string): Promise<string>;
  jobDone(name: string): Promise<number>;
  /** Tries to leave the page and stays. */
  asksBeforeLeaving(): Promise<boolean>;
  /** Types into one of the numbers of the export, and says what the field shows then. */
  typeForExport(what: string, text: string): Promise<string>;
  /** Types without Enter, and lets go with Escape. */
  typeAndEscape(what: string, text: string): Promise<string>;
  /** What a part of a camera (Dolly, Arm, Head, Hand, Fix) does one after another. */
  spans(level: string): Promise<string[]>;
  /** Adds what it does from the moment on screen on, and how long it takes to come in. */
  addSpan(level: string, within: string): Promise<void>;
  chooseSpan(level: string, span: number): Promise<void>;
  deleteSpan(level: string): Promise<void>;
  /** Chooses in a list of one of these parts, where several have a list of the same name. */
  pickOf(level: string, list: string, choice: string): Promise<void>;
  /** The name of the file of a sound, as the project has it. */
  fileOfSound(name: string): Promise<string>;
  /** How wide a shot is in the timeline, in pixels. */
  wideShot(shot: number): Promise<number>;
  /** Presses once at a place of the picture. */
  clickAt(spot: Spot): Promise<void>;
  /** Cuts off the plan at a height in meters, or nowhere when it is empty. */
  cutPlan(height: string): Promise<void>;
  /** What the small picture can show. */
  smallPictures(): Promise<string[]>;
  /** Shows this one there, and says which one is chosen then. */
  showSmall(what: string): Promise<string>;
  /** Types into a field beside the picture or in the timeline, presses Escape, and says what it shows. */
  typeAndGiveUp(field: string, text: string): Promise<string>;
  exportNumber(what: string): Promise<string>;
  download(): Promise<File>;
  /** A folder with its files, each with its way in it. */
  openFolder(files: File[]): Promise<void>;
  name(): Promise<string>;
  newProject(): Promise<void>;
  projects(): Promise<string[]>;
  openEarlier(name: string): Promise<void>;
  /** A new project of photos and text, with one color behind them. */
  newPhotos(color: string): Promise<void>;
  waitUntilSaved(): Promise<void>;
  /** Whether the page has a way to open a file like this. */
  canOpen(file: File): Promise<boolean>;
  /** Whether the page says that something is wrong with what was opened. */
  isTrouble(): Promise<boolean>;
  isRoom(room: FilmRoom): Promise<boolean>;
  /** The steps in the list, the first one is the beginning. */
  history(): Promise<string[]>;
  goToStep(step: number): Promise<void>;
  canShowOlder(): Promise<boolean>;
  stopIfPlaying(): Promise<void>;

  // What goes wrong seldom, or needs a file system
  canRestart(): Promise<boolean>;
  /** Lets the part that calculates fail, as a crash of the computer's driver would. */
  crash(): Promise<void>;
  /** From now on the part that writes videos cannot be fetched, until the answer is called. */
  cutOffVideos(): Promise<() => Promise<void>>;
  openJobList(): Promise<void>;
  /** Presses something that gives a file. */
  saveBy(button: string, within?: number): Promise<File>;
  idInBrowser(): Promise<string>;
  /** Cuts the files of a project that is kept in the browser in half. */
  damage(id: string): Promise<void>;
  aboutProject(name: string): Promise<string>;
  problems(): Promise<string[]>;
  openProblem(problem: number): Promise<void>;
  /** A folder that stands for the one somebody chooses, or nobody chooses any. */
  standInFolder(name?: string): Promise<void>;
  takeFolderAway(name: string): Promise<void>;
  /** The folder it saves in, or nothing when that is the browser. */
  savedIn(): Promise<string>;
  /** Comes to the page without doing anything. */
  comeTo(): Promise<void>;
  /** Asks something by its name, or does it, and gives the answer as an object or as text. */
  command(name: string, args?: unknown): Promise<unknown>;
  second(part: Part): Promise<Second>;
}
