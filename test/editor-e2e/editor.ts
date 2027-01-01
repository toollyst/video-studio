/**
 * What somebody wants to do in the editor, and nothing about where that is on the page. The tests
 * only know this. Another editor needs another file like today.ts, and all of the tests stay.
 */
export type Kind = "example" | "new";
export type Where = "picture" | "plan";
export type Room = "make" | "move" | "shoot" | "join" | "sound" | "place" | "color";
/** From 0 to 1, from the left and from the top. */
export type Spot = [x: number, y: number];
/** In points of the screen. */
export type Way = [right: number, down: number];

export interface Editor {
  /** Opens a project and stands still at the first frame. */
  open(kind: Kind): Promise<void>;
  reload(): Promise<void>;
  /** The part of the page to look at. */
  shows(where: Where): Promise<{ x: number; y: number; width: number; height: number }>;

  /** Looks from somewhere else, without changing the project. */
  lookAround(way: Way, how?: "right" | "middle", at?: Spot): Promise<void>;
  /** Below 0 nearer, above 0 away, in steps of the wheel. */
  lookNearer(steps: number, at?: Spot): Promise<void>;
  /** Moves the look sideways without turning it. */
  lookSideways(way: Way): Promise<void>;
  /** Looks from where the whole scene is seen. */
  lookAtAll(): Promise<void>;
  /** Back to what the camera sees. */
  lookThroughCamera(): Promise<void>;

  /** Turns the camera itself, and the project changes. */
  aim(way: Way): Promise<void>;
  /** Moves the camera itself nearer. */
  aimNearer(steps: number, at?: Spot): Promise<void>;

  /** Turns the camera around what it looks at. */
  aimAround(way: Way): Promise<void>;
  /** Moves the camera to the side or up and down. */
  aimSideways(way: Way): Promise<void>;

  movePlan(way: Way): Promise<void>;
  zoomPlan(steps: number): Promise<void>;
  tiltPlan(way: Way): Promise<void>;
  showAllInPlan(): Promise<void>;
  /** The names in the plan, each as often as it is there. */
  namesInPlan(): Promise<string[]>;
  /** The plan becomes the large picture, and the other way round. */
  swapPictures(): Promise<void>;

  /** Makes something new of its own kind and puts it in the scene. */
  add(kind: string, name: string): Promise<void>;
  /** Chooses something by its name in the list of the scene. */
  chooseNamed(name: string): Promise<void>;
  /** From where it was before it goes to this place of the floor, and is there at this moment. */
  isThereAt(name: string, timecode: string, at: Spot): Promise<void>;
  choose(at: Spot): Promise<void>;
  chooseNothing(): Promise<void>;
  /** Moves what is at a place of the picture. */
  drag(at: Spot, way: Way): Promise<void>;
  /** Undoes the last step. */
  undo(): Promise<void>;
  /** Undoes everything, and says how many steps that were. */
  undoAll(): Promise<number>;

  /** Opens the example once more, and presses this button as soon as it is on its way. */
  openExampleAgain(meanwhile?: string): Promise<void>;
  isPlaying(): Promise<boolean>;
  play(): Promise<void>;
  stop(): Promise<void>;
  toStart(): Promise<void>;
  frame(): Promise<number>;
  /** Writes down from now on every frame that is shown, however short. Says them when it is asked. */
  watchFrames(): Promise<() => Promise<number[]>>;

  /** Shows when everything in the scene happens. */
  showMoments(): Promise<void>;
  /** When something does what, in frames, from the first to the last. */
  moments(name: string): Promise<number[]>;
  /** All that it does comes later, or earlier below 0, by so many points of the screen. */
  pullMoments(name: string, right: number): Promise<void>;
  /** Chooses all of them at once where their moments are. */
  chooseMoments(first: string, last: string): Promise<void>;
  /** Chooses them one after the other. */
  chooseSeveral(names: string[]): Promise<void>;
  /** The words of the page that are marked, as when one wants to copy them. */
  markedWords(): Promise<string>;
  /** From this moment on it looks where it goes. */
  looksAheadFrom(name: string, timecode: string): Promise<void>;

  /** The frame on screen as a file with this quality will have it, as PNG in base64. */
  frameOfFile(quality: string): Promise<string>;

  goTo(room: Room): Promise<void>;
  /** Draws with each quality after the other, and with the first one in the end. */
  eachQuality(look: (name: string) => Promise<void>): Promise<void>;
  /** Moves what is chosen, wherever it is in the picture. */
  dragChosen(way: Way): Promise<void>;
  /** Types a value into a field, as a person does, and presses Enter. */
  type(field: string, value: string): Promise<void>;
  /** Presses a button by the words on it. */
  press(name: string): Promise<void>;
  /** Presses the first button whose words begin like this. */
  pressBeginning(words: string): Promise<void>;
  /** A key, while nobody types. */
  key(name: string): Promise<void>;
  /** Does something by its name, without a button for it. */
  find(command: string): Promise<void>;
  tick(box: string): Promise<void>;
  pick(list: string, choice: string | number): Promise<void>;
  /** When several shots are taken with the camera that was changed: all of them change. */
  answerForAllShots(): Promise<void>;
  /** What cannot be done should fail soon from now on. */
  isQuick(): void;
  redo(): Promise<void>;
  canUndo(): Promise<boolean>;
  /** Everything that is in the project, as one text. The same text is the same project. */
  project(): Promise<string>;
  /** What the page says went wrong. */
  says(): Promise<string>;
}
