import type { Editor, Way } from "./editor.ts";

/** What the engine answers, which has as many shapes as there are questions. */
// biome-ignore lint/suspicious/noExplicitAny: nobody can list them here
export type Any = any;

/** What stands somewhere: its place in meters. */
export type Place = [x: number, y: number, z: number];
export type Axis = "x" | "y" | "z";
/** The handles around what is chosen. */
export type Handle = `move ${Axis | "xy" | "xz" | "yz"}` | `turn ${Axis}` | `size ${Axis}`;
export type Part = "make" | "things" | "about" | "light" | "surface";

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
}
