import { turnOf } from "./angles.ts";
import type { Body, Eye, Outline, Point, Turn } from "./bridge/messages.ts";
import { floorIn } from "./view/around.ts";

/**
 * Where something goes that is put into a scene: on the floor in the middle of what is seen
 * now, or at the origin. A camera goes to where one looks from, and a sun shines from the side.
 */
export function placeOf(entity: Outline["entities"][number], now: Eye | null) {
  const { kind, body } = entity;
  if (kind === "camera") return { p: now?.p, q: now?.q };
  if (kind === "light") return { p: [0, 0, 0] as Point, q: turnOf([-45, 40, 0]) as Turn };
  const [x, , z] = (now && floorIn(now)?.place) ?? [0, 0, 0];
  const round = (x: number) => Math.round(x * 100) / 100 + 0;
  return { p: [round(x), standing(body), round(z)] as Point };
}

/** How high the middle of something is that stands on the floor. */
function standing(body: Body | null): number {
  if (!body || !("shape" in body)) return 0;
  if (body.shape === "box") return (body.size?.[1] ?? 0) / 2;
  if (body.shape === "ball") return body.radius ?? 0;
  // At the very height of the floor, now this one would be seen and now the other. From far
  // away one millimeter is still too little for that.
  return body.shape === "plane" ? 0.01 : 0;
}
