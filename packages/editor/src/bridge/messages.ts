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
  refused: { code: "unknownId" | "badValue" | "outOfRange"; say: string; fix?: string };
};

/** What the editor asks of the engine. */
export type Ask =
  | { do: "start"; canvas: OffscreenCanvas }
  | { do: "open"; files: ProjectFile[] }
  | { do: "run"; command: string }
  | { do: "show"; flicks: number }
  | { do: "showSample"; flicks: number };

/** What the engine answers. Every ask gets exactly one answer, in the same order. */
export type Answer = { ok: true; value: string } | { ok: false; why: string };

/** What the engine says without being asked: the graphics card is gone, and with it the engine. */
export type Lost = { lost: string };
