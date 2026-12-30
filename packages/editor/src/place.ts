import { turnOf } from "./angles.ts";
import type { Body, Eye, Outline, Point, Turn } from "./bridge/messages.ts";
import { floorIn } from "./view/around.ts";

/**
 * Where something goes that is put into a scene: on the floor in the middle of what is seen
 * now, or at the origin. A camera goes to where one looks from, and a sun shines from the side.
 * A lamp hangs above it, and a spotlight shines onto it from there.
 */
export function placeOf(entity: Outline["entities"][number], now: Eye | null) {
  // It is about the first thing that it is made of.
  const { kind, body = null } = entity.parts[0] ?? {};
  if (kind === "camera") return { p: now?.p, q: now?.q };
  const shape = body && "shape" in body ? body.shape : undefined;
  const isLamp = shape === "point" || shape === "spot";
  if (kind === "light" && !isLamp)
    return { p: [0, 0, 0] as Point, q: turnOf([-45, 40, 0]) as Turn };
  const [x, , z] = (now && floorIn(now)?.place) ?? [0, 0, 0];
  const round = (x: number) => Math.round(x * 100) / 100 + 0;
  if (shape === "point") return { p: [round(x), 2.5, round(z)] as Point };
  // It goes down as far as it goes back.
  if (shape === "spot")
    return { p: [round(x), 3, round(z + 3)] as Point, q: turnOf([-45, 0, 0]) as Turn };
  return { p: [round(x), standing(body), round(z)] as Point };
}

/** How high the middle of something is that stands on the floor. */
function standing(body: Body | null): number {
  if (!body || !("origin" in body)) return 0;
  // At the very height of the floor, now this one would be seen and now the other. From far
  // away one millimeter is still too little for that.
  if (body.shape === "plane") return 0.01;
  if (body.origin === "floor") return 0;
  if ("size" in body) return (body.size?.[1] ?? 0) / 2;
  const radius = body.radius ?? 0;
  if ("height" in body) return (body.height ?? 0) / 2;
  return radius + ("length" in body ? (body.length ?? 0) / 2 : 0);
}
