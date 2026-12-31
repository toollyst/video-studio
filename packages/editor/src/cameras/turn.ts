import type { Drag } from "../bridge/drag.ts";
import { newId } from "../bridge/id.ts";
import type { Point, Sight } from "../bridge/messages.ts";
import { pictureAt } from "../move/carry.ts";
import type { Moment } from "../move/hand.ts";
import { meets, type Spot } from "../move/plane.ts";

const UP: Point = [0, 1, 0];

type Held = { camera: string; at: Point; sight: Sight; picture: DOMRect; when: Moment["when"] };

/** Turns a camera around its upright axis with a hand that holds what it sees in the plan. */
export function turnCamera(page: Window, from: PointerEvent, held: Held, start: () => Drag) {
  const { camera, at, sight, picture, when } = held;
  const angle = ({ clientX, clientY }: PointerEvent) => {
    const spot: Spot = [
      (clientX - picture.x) / picture.width,
      (clientY - picture.y) / picture.height,
    ];
    const to = meets(sight, { through: at, normal: UP }, spot);
    return to && (Math.atan2(to[0] - at[0], to[2] - at[2]) * 180) / Math.PI;
  };
  let last = angle(from);
  if (last === undefined) return;
  const ids = { take: newId("tk"), layer: newId("ly"), point: newId("pt"), start: newId("pt") };
  const drag = start();
  let by = 0;
  const gone = new AbortController();
  const on = <K extends keyof WindowEventMap>(name: K, hear: (event: WindowEventMap[K]) => void) =>
    page.addEventListener(name, hear, { capture: true, signal: gone.signal });
  const is = (event: PointerEvent) => event.pointerId === from.pointerId;
  on("pointermove", (event) => {
    const now = is(event) ? angle(event) : undefined;
    if (now === undefined || last === undefined) return;
    // It can go around more than once.
    by += ((now - last + 540) % 360) - 180;
    last = now;
    const turned = Math.round(by * 100) / 100;
    drag.update({ placement: camera, by: turned, around: UP, ...when, ...ids });
  });
  on("pointerup", (event) => {
    if (!is(event)) return;
    gone.abort();
    drag.commit(() => Math.round(by * 100) !== 0);
  });
  const stop = () => {
    gone.abort();
    drag.cancel();
  };
  on("pointercancel", (event) => is(event) && stop());
  on("keydown", (event) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    stop();
  });
}

/**
 * Hears where in the plan a button is let go of that is down now. Elsewhere nothing happens, and
 * with Escape it is as if nobody had begun.
 */
export function intoPlan(
  page: Window,
  from: PointerEvent,
  put: (at: Spot, aspect: number) => void,
) {
  const gone = new AbortController();
  const how = { capture: true, signal: gone.signal };
  page.addEventListener("pointercancel", () => gone.abort(), how);
  page.addEventListener(
    "keydown",
    (event) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      gone.abort();
    },
    how,
  );
  page.addEventListener(
    "pointerup",
    (event) => {
      if (event.pointerId !== from.pointerId) return;
      gone.abort();
      const at = pictureAt(page.document, event.clientX, event.clientY);
      if (at?.isPlan) put(at.spot, at.aspect);
    },
    how,
  );
}
