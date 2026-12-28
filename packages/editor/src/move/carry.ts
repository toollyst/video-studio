import type { Drag } from "../bridge/drag.ts";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Moment } from "./hand.ts";
import type { Spot } from "./plane.ts";

/** How much one is different from the next: degrees to either side, and a part of its size. */
export type Vary = { turn: number; size: number };

/** What is carried, and what it needs. All of it is asked anew whenever it is needed. */
export type Carried = {
  entity: string;
  engine: () => Engine | undefined;
  /** The scene into which it goes, when there is one on screen. */
  scene: () => string | undefined;
  /** What is on screen now in the picture of what is filmed, or in the plan. */
  moment: (isPlan: boolean) => Moment | undefined;
  vary: () => Vary;
  /** Begins to drag the command that puts it there, at the moment that is on screen. */
  start: (moment: Moment) => Drag;
  /** It stands there now. */
  put: (id: string) => void;
  /** Nothing is carried any more. */
  over: () => void;
};

/** Where a pointer is in one of the pictures. */
type At = { spot: Spot; aspect: number; isPlan: boolean };

/** Nearer than this many points of the screen it is a press, and nothing is carried yet. */
const PRESS = 4;

/** Which picture is there, whatever lies over it, and which point of that. */
export function pictureAt(page: Document, x: number, y: number): At | undefined {
  const canvas = page.elementFromPoint(x, y)?.closest(".canvas")?.querySelector("canvas");
  const what = canvas?.dataset.what;
  if (!canvas || (what !== "filmed" && what !== "above")) return undefined;
  const box = canvas.getBoundingClientRect();
  const spot: Spot = [(x - box.x) / box.width, (y - box.y) / box.height];
  if (!spot.every((x) => x >= 0 && x <= 1)) return undefined;
  return { spot, aspect: box.width / box.height, isPlan: what === "above" };
}

/**
 * Carries something from the library over the pictures. While it is over one of them it is seen
 * there as it will be. With `from` a button is down, and it stays where that is let go of.
 * Without it the next press puts it there. Gives back how to stop that.
 */
export function carry(page: Window, what: Carried, from?: PointerEvent): () => void {
  const { entity } = what;
  let id = newId("pl");
  let seed = Math.floor(Math.random() * 2 ** 31);
  /** What is on its way, and whether it stands anywhere already. */
  let held: { id: string; drag: Drag; lands: boolean } | undefined;
  let last: { x: number; y: number; air: boolean } | undefined;
  /** Whether a button is down that lets go of it, and whether it was only pressed until now. */
  let [isDown, isStill] = [from !== undefined, from !== undefined];
  const gone = new AbortController();

  const drop = () => {
    held?.drag.cancel();
    held = undefined;
  };
  const stop = () => {
    if (gone.signal.aborted) return;
    gone.abort();
    drop();
    what.over();
  };
  function follow() {
    const at = last && pictureAt(page.document, last.x, last.y);
    const [now, scene, engine] = [at && what.moment(at.isPlan), what.scene(), what.engine()];
    if (!at || !now || !scene || !engine) return drop();
    held ??= { id, drag: what.start(now), lands: false };
    const [is, { spot: point, aspect }] = [held, at];
    const ask = { ...now.ask, entity, point, aspect, air: last?.air, without: id, seed };
    const vary = what.vary();
    // Only the newest place is asked for, and only when the engine has time.
    is.drag.update(async () => {
      const to = await engine.ask("view.landing", { ...ask, ...vary });
      if (!("p" in to)) return undefined;
      is.lands = true;
      return { id: is.id, scene, entity, p: to.p, q: to.q, s: to.s };
    });
  }
  const see = ({ clientX: x, clientY: y, altKey: air }: PointerEvent) => {
    last = { x, y, air };
    follow();
  };
  async function letGo(more: boolean) {
    const is = held;
    if (!is) return more || stop();
    held = undefined;
    // The next one is there when the hand moves, or it would stand on this one at once.
    [id, seed, last, isDown] = [newId("pl"), seed + 1, undefined, false];
    if (!more) stop();
    await is.drag.commit();
    if (is.lands) what.put(is.id);
  }

  const on = <K extends keyof WindowEventMap>(name: K, hear: (event: WindowEventMap[K]) => void) =>
    page.addEventListener(name, hear, { capture: true, signal: gone.signal });
  const isOther = (event: PointerEvent) => isDown && from && event.pointerId !== from.pointerId;
  on("pointermove", (event) => {
    if (isOther(event)) return;
    if (isStill && from) {
      const far = Math.hypot(event.clientX - from.clientX, event.clientY - from.clientY);
      if (far <= PRESS) return;
      isStill = false;
    }
    see(event);
  });
  on("pointerdown", (event) => {
    if (isDown || event.button !== 0) return;
    // Whoever presses something else wants that.
    if (!pictureAt(page.document, event.clientX, event.clientY)) return stop();
    event.stopPropagation();
    isDown = true;
    see(event);
  });
  on("pointerup", (event) => {
    if (!isDown || isOther(event) || event.button !== 0) return;
    if (isStill) return stop();
    event.stopPropagation();
    see(event);
    letGo(event.shiftKey);
  });
  on("pointercancel", (event) => !isOther(event) && isDown && stop());
  const alt = (event: KeyboardEvent) => {
    if (event.key !== "Alt" || isStill) return;
    // Some browsers go to their menu with it.
    event.preventDefault();
    if (!last) return;
    last.air = event.type === "keydown";
    follow();
  };
  on("keydown", (event) => {
    if (event.key !== "Escape" || isStill) return alt(event);
    event.preventDefault();
    event.stopPropagation();
    stop();
  });
  on("keyup", alt);
  return stop;
}
