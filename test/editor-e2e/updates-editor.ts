import type { EditorA } from "./a-editor.ts";

/** What the page shows while another project is on its way, once for every picture of the screen. */
export type Opening = {
  /** What the top says: the name of the project, or that it is opening. */
  top: string;
  /** Whether it says that there is no scene. */
  noScene: boolean;
}[];

/** What a person does to see whether the newest changes of the editor are good. */
export interface UpdatesEditor extends EditorA {
  /** Presses these within one moment, as a hand that knows the way on a machine that is slow. */
  pressAtOnce(buttons: string[]): Promise<void>;
  /** Presses a button, and sees what the page shows until so long after the new name is there. */
  watchOpening(button: string, after: number): Promise<Opening>;
  /** How many shots the film has. */
  shotCount(): Promise<number>;
  /** Turns the wheel where the mouse is, and does not move it. */
  wheelHere(steps: number): Promise<void>;
  /** What can be chosen for the pictures of a file, and what is chosen. */
  fileQualities(): Promise<{ all: string[]; chosen: string }>;
}
