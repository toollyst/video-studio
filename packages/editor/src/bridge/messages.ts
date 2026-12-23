/** One file of a project. `path` is its place inside the folder, with `/` between the parts. */
export type ProjectFile = { path: string; bytes: Uint8Array };

/** What is in the open project, in the order people gave it. */
export type Outline = {
  name: string;
  entities: { id: string; name: string; kind: string; category: string }[];
  scenes: { id: string; name: string; number: string }[];
  /** `length` is in flicks. */
  films: {
    id: string;
    name: string;
    shots: { id: string; number: string; kind: string; length: number }[];
  }[];
  /** What was kept but cannot be used yet. */
  notices: { file: string; line: number; say: string }[];
};

/** What the editor asks of the engine. */
export type Ask =
  | { do: "start"; canvas: OffscreenCanvas }
  | { do: "open"; files: ProjectFile[] }
  | { do: "show"; flicks: number }
  | { do: "showSample"; flicks: number };

/** What the engine answers. Every ask gets exactly one answer, in the same order. */
export type Answer = { ok: true; value: string } | { ok: false; why: string };

/** What the engine says without being asked: the graphics card is gone, and with it the engine. */
export type Lost = { lost: string };
