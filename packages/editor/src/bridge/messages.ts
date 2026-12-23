/** What the editor asks of the engine. */
export type Ask =
  | { do: "start"; canvas: OffscreenCanvas }
  | { do: "open"; text: string }
  | { do: "show"; flicks: number };

/** What the engine answers. Every ask gets exactly one answer, in the same order. */
export type Answer = { ok: true; value: string } | { ok: false; why: string };

/** What the engine says without being asked: the graphics card is gone, and with it the engine. */
export type Lost = { lost: string };
