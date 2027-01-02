import type { Editor, Spot, Way } from "./editor.ts";

/** What the engine answers, which has as many shapes as there are questions. */
// biome-ignore lint/suspicious/noExplicitAny: nobody can list them here
export type Any = any;

/** What stands somewhere: its place in meters. */
export type Place = [x: number, y: number, z: number];
export type Axis = "x" | "y" | "z";
/** The handles around what is chosen. */
export type Handle = `move ${Axis | "xy" | "xz" | "yz"}` | `turn ${Axis}` | `size ${Axis}`;
export type Part = "make" | "things" | "about" | "light" | "surface";

/** Where something is written: on the whole page, or about one thing. */
export type Written = "page" | "chosen" | "scene" | "library" | "film";
/** Lists out of which a moment can be taken. */
export type Moments = "what it follows" | "the sun";
/** A file somebody has. */
export type GivenFile = { name: string; bytes: Buffer };

/** What else somebody wants to do when they make things and put them in a scene. */
export interface EditorA extends Editor {
  /** Fast drawing, for tests that are not about how something looks. */
  drawFast(): Promise<void>;
  /** The names of all that stands in the scene. */
  names(): Promise<string[]>;
  chosen(): Promise<string[]>;
  /** Chooses one more, beside what is chosen. */
  chooseAlso(name: string): Promise<void>;
  /** What can be made and what was made, in the library. */
  made(): Promise<string[]>;
  /** Chooses what was made, in the library and not in the scene. */
  chooseMade(name: string): Promise<void>;
  /** Puts what was made into the scene once more. */
  putIn(name: string): Promise<void>;
  /** Makes something without putting it anywhere. */
  make(kind: string, name: string): Promise<void>;

  /** What a field says, by its name. `nth` is for two with the same name. */
  read(field: string, nth?: number): Promise<string>;
  /** Types into a field letter by letter. Without `end` it is only typed. */
  write(field: string, text: string, end?: "Enter" | "Tab" | null, nth?: number): Promise<void>;
  isOn(box: string, nth?: number): Promise<boolean>;
  /** Presses a box, whatever it was before. */
  toggle(box: string, nth?: number): Promise<void>;
  hasField(field: string): Promise<boolean>;
  /** Whether there is a button with these words that can be pressed. */
  can(button: string, nth?: number): Promise<boolean>;
  pressNth(button: string, nth: number): Promise<void>;
  choices(list: string): Promise<string[]>;
  choice(list: string): Promise<string>;
  paint(field: string, color: string): Promise<void>;

  /** Where the chosen thing is at this moment, whatever moved it there. */
  where(): Promise<Place>;
  /** Pulls a handle of the chosen thing with the mouse. */
  grab(handle: Handle, way: Way): Promise<void>;
  hasHandle(handle: Handle): Promise<boolean>;
  /** Goes to a moment of the film. */
  toSecond(second: number): Promise<void>;
  /** Attaches one thing to another one, and it stays where it is. */
  attach(name: string, to: string): Promise<void>;
  /** Chooses the first, second, … shot of the film. */
  chooseShot(shot: number): Promise<void>;
  /** Pressed where the hand is, also in a field. */
  keyInField(keys: string): Promise<void>;
  /** Answers what the page asks before it does something. */
  answer(text: string): Promise<void>;
  /** What is in the project, as a program sees it. */
  outline(): Promise<Any>;
  /** The names of the last changes, the newest at the end. */
  steps(): Promise<string[]>;
  /** Asks what only a program asks, and nobody presses. */
  ask(name: string, about?: object): Promise<Any>;

  /** All the words that are written somewhere. */
  words(of: Written): Promise<string>;
  projectName(): Promise<string>;
  /** Whether a button that stays down is down. */
  isPressed(button: string): Promise<boolean>;
  /** What a button says about itself, and why it is off. */
  saysOf(button: string): Promise<string>;
  /** Presses these one after the other, as fast as a hand that knows the way. */
  pressFast(buttons: string[]): Promise<void>;
  /** Puts the hand into a field, and types nothing. */
  goInto(field: string): Promise<void>;

  /** Does something that asks for a file, and gives it this one. */
  giveFile(file: GivenFile, how: () => Promise<void>): Promise<void>;
  /** Takes what stands in a scene out of a file. */
  takeSetFrom(file: GivenFile): Promise<void>;
  /** What a button gives somebody as a file. */
  fileOf(button: string): Promise<Buffer>;

  /** Pulls what was made out of the library into the picture. */
  pullIntoPicture(name: string, at: Spot): Promise<void>;
  /** Pulls a new camera into the plan, and lets it go there or gives it up. */
  pullCameraIntoPlan(end: "let go" | "give up"): Promise<void>;
  /** Pulls something in the list of the scene to the place before another one. */
  pullBefore(name: string, other: string): Promise<void>;
  /** Begins to call something in the list of the scene differently. */
  startNaming(name: string, how: "two presses" | "F2"): Promise<void>;
  /** Hides what is seen, or shows what is hidden, in the list of the scene. */
  pressEye(name: string): Promise<void>;
  /** Where something is in the plan, in points of the screen. */
  inPlan(name: string): Promise<[x: number, y: number]>;

  /** Whether there is a camera to look through, by its name or its number. */
  hasCamera(camera: string | number): Promise<boolean>;
  lookThrough(camera: string | number): Promise<void>;
  looksThrough(camera: string | number): Promise<boolean>;
  /** From this moment on one of what carries a camera does something else. */
  addSpan(carrier: string, within: string): Promise<void>;
  /** What the page asks when several shots are taken with the camera that was changed. */
  askedAboutShots(): Promise<string>;

  /** What something does from which moment on, one line for each. */
  listed(what: Moments): Promise<string[]>;
  /** Takes one of these out. Below 0 it is counted from the end. */
  takeOut(what: Moments, nth: number): Promise<void>;
  /** Goes to how it was after a step. Below 0 it is counted from the last one. */
  goToStep(nth: number): Promise<void>;
  typeDate(month: number, day: number, year: number): Promise<void>;
  /** Goes to a moment on the ruler, from 0 at its beginning to 1 at its end. */
  pressRuler(at: number): Promise<void>;

  /** Opens or closes a part that is folded, by its first words. */
  fold(part: string): Promise<void>;
  isOpen(part: string): Promise<boolean>;
  /** What is seen in a part that is folded. Nothing while it is closed. */
  inside(part: string): Promise<string>;
  /** Chooses something in the list of all that is in the project. */
  chooseInProject(name: string): Promise<void>;
  /** What the page says about the texts that are not there in a language. */
  missingWords(language: string): Promise<string>;

  /** Swaps the two pictures with the button beside the small one. */
  swapWith(small: "plan" | "small picture"): Promise<void>;
  showsSmallPicture(): Promise<boolean>;

  /** Whether the list of all commands is open. */
  showsCommands(): Promise<boolean>;
  /** Chooses one of all commands, writes what it is about and does it. */
  doCommand(name: string, about: string): Promise<void>;

  /** Whether the page waits for what to find. */
  isFinding(): Promise<boolean>;
  /** Types what to find, and says what is offered for it. */
  offered(words: string): Promise<string[]>;
  /** Asks what a button is for. */
  askAbout(button: string): Promise<void>;
  /** What is explained now. */
  help(): Promise<string>;

  /** Opens the defaults, and in them the group with this path. */
  openDefaults(group: string): Promise<void>;
  setDefault(path: string, value: string): Promise<void>;
  /** What is wrong with the last default that was typed. */
  saysOfDefaults(): Promise<string>;
  /** One more in a group, with the values of one that is there. */
  addDefault(group: string, name: string, like: string): Promise<void>;
  deleteDefault(name: string): Promise<void>;
  /** Whether there is a default that is not as at first: this one, or any. */
  canResetDefaults(path?: string): Promise<boolean>;
  resetDefaults(path?: string): Promise<void>;

  /** Makes one thing of several, and says what it is called. */
  makeOne(names: string[]): Promise<string>;
  /** Makes single things again of one that was made of several. */
  takeApart(name: string): Promise<void>;
  /** Goes into something that is made of others, by the button or by two presses in the picture. */
  goInside(name: string, at?: Spot): Promise<void>;
  /** Goes out again by so many steps. */
  goOutside(steps?: number): Promise<void>;
  /** What one went into to be here, from the outermost on, and nothing when one is in none. */
  isInside(): Promise<string[]>;
  /** What this one is made of. */
  madeOf(name: string): Promise<string[]>;
  /** Everything the page says now: errors, notes below the buttons and lines at the picture. */
  notes(): Promise<string>;
}
