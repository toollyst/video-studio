/** One file of a project. `path` is its place inside the folder, with `/` between the parts. */
export type ProjectFile = { path: string; bytes: Uint8Array };

/** Every row says where in its list it stands: by `order`, and equal ones by `id`. */
type Row = { id: string; order: string };
type Point = [x: number, y: number, z: number];

/** What is in the open project, one list for every kind of record. */
export type Lists = {
  entities: (Row & { name: string; kind: string; category: string })[];
  locations: (Row & { name: string })[];
  scenes: (Row & { name: string; number: string })[];
  films: (Row & { name: string })[];
  /** `length` is in flicks. */
  shots: (Row & { film: string; number: string; kind: string; length: number })[];
  /**
   * An entity in a scene. `p` is in meters, and `null` when it changes with time or is
   * calculated. `moves` is whether it has a motion.
   */
  placements: (Row & { scene: string; entity: string; p: Point | null; moves: boolean })[];
};

export type Outline = Lists & {
  name: string;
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
  | { list: "project"; id: ""; row: { name: string } };

/** What a command did, and whether there is something to undo and redo now. */
export type Done = { changed: Changed[]; undo: boolean; redo: boolean };

/** Why a command was not done. Nothing has changed then. */
export type Refused = {
  refused: {
    code: "unknownId" | "badValue" | "outOfRange" | "laterChange" | "notYours";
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

/** What to look at: a scene through one of its cameras, and where these placements are then. */
export type View = {
  scene: string;
  camera: string | undefined;
  flicks: number;
  placements: string[];
};

/** What is not in the picture and why, and for every placement that was asked for where it is. */
export type Look = {
  leftOut: { placement: string; say: string }[];
  where: Record<string, Where | Refused>;
};

/** What the editor asks of the engine. */
export type Ask =
  | { do: "start"; canvas: OffscreenCanvas }
  | { do: "open"; files: ProjectFile[] }
  | { do: "run"; command: string }
  | { do: "ask"; question: string }
  | ({ do: "look" } & View)
  | { do: "show"; flicks: number }
  | { do: "showSample"; flicks: number };

/** What the engine answers. Every ask gets exactly one answer, in the same order. */
export type Answer = { ok: true; value: string } | { ok: false; why: string };

/** What the engine says without being asked: the graphics card is gone, and with it the engine. */
export type Lost = { lost: string };
