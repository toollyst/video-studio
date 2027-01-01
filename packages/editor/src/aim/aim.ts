import { anglesOf, forwardOf, turnOf } from "../angles.ts";
import type { Point, Sight, Turn } from "../bridge/messages.ts";
import { meets, type Spot } from "../move/plane.ts";

/** What a hand does with a camera when it drags the picture and holds no key. */
/** What moves a camera when a hand drags. */
export type Mover = "turn" | "shift" | "nearer" | "lean" | "dolly";
export type Tool = Mover | "focus";
export type Kind = Mover | "around" | "lens";

/** Where a camera is and how it looks: how far up, to the side and over it leans, in degrees. */
export type Aimed = { p: Point; e: Point; lens: number };

/** What a hand began with: the camera, and where what is under the hand is, if anything is. */
export type Start = {
  sight: Sight;
  is: Aimed;
  spot: Spot;
  hit: Point | undefined;
  /** Which way what is there looks. */
  normal?: Point | undefined;
};

/**
 * So near it comes to something and no nearer, in meters ahead. What is nearer than 0.1 cannot be
 * seen, and then the next turn of the wheel would go through it.
 */
export const STOPS = 0.11;
/** Where there is nothing it goes as if something were so far away. */
const NOTHING = 5;
/** The shortest and the longest lens a hand comes to, in millimeters. */
const LENSES = [8, 1000] as const;
/** How far one point of the screen turns it around something, and lets it lean, in degrees. */
const [AROUND, LEANS] = [0.3, 0.2];
/** So near to level it is level, in degrees. */
const LEVEL = 0.5;
const DEGREES = 180 / Math.PI;

const clamp = (x: number, least: number, most: number) => Math.min(Math.max(x, least), most);
/** In whole micrometers, as the engine keeps them. */
const tidy = (x: number) => Math.round(x * 1e6) / 1e6 + 0;
const ahead = ({ p }: Aimed, way: Point, far: number) =>
  p.map((x, i) => tidy(x + far * (way[i] ?? 0))) as Point;

/** What a camera sees through now. */
export const aimedOf = ({ p, q, lens }: Sight): Aimed => ({ p, e: anglesOf(q), lens });

/** Just how it is turned. */
export const turnOfAimed = ({ e }: Aimed): Turn => turnOf(e);

/** So far up or down something in the picture can be turned to without a leap, in degrees. */
const STEEPEST = 75;
const [LAST, STEEP] = [Math.sin(STEEPEST / DEGREES), Math.cos(STEEPEST / DEGREES)];

/** Turned by an angle, from the first number to the second. */
const wheel = (a: number, b: number, by: number): Spot => {
  const [c, s] = [Math.cos(by / DEGREES), Math.sin(by / DEGREES)];
  return [a * c - b * s, a * s + b * c];
};

/**
 * Turns the head. What was under the hand stays under it, so to the right means that the camera
 * looks further to the left. Straight up and down is the end, and nothing turns over.
 */
export function turned({ sight, is, spot }: Start, to: Spot): Aimed {
  const [up, side, lean] = is.e;
  const [wide, high] = [Math.hypot(...sight.right), Math.hypot(...sight.up)];
  /** Which way a place in the picture is, as if the camera only leant. */
  const way = ([x, y]: Spot): Point => {
    const [a, b] = wheel((2 * x - 1) * wide, (1 - 2 * y) * high, lean);
    const far = Math.hypot(a, b, 1);
    return [a / far, b / far, -1 / far];
  };
  const from = way(spot);
  const [above, back] = wheel(from[1], from[2], up);
  const [a, b, c] = way(to);
  if (Math.abs(up + Math.atan2(from[1], -from[2]) * DEGREES) > STEEPEST) {
    // Around what is nearly straight above or below, a bit to the side would be all around it.
    const [x, y] = [(to[0] - spot[0]) * 2 * wide, (to[1] - spot[1]) * 2 * high];
    const [across, down] = wheel(x, y, -lean);
    const steep = Math.max(Math.cos(up / DEGREES), 0.2);
    return {
      ...is,
      e: [clamp(up + down * DEGREES, -90, 90), side + (across * DEGREES) / steep, lean],
    };
  }
  // First as far up as it has to be to come to that height, and then to the side. Where that is
  // hardly possible any more a step of the hand would be a leap, so there it only comes near.
  const height = above / Math.hypot(b, c);
  const over = Math.max(Math.abs(height) - LAST, 0) / STEEP;
  const most = Math.min(Math.asin(Math.min(Math.abs(height), LAST)) + over, Math.PI / 2);
  const now = clamp((Math.sign(height) * most - Math.atan2(b, -c)) * DEGREES, -90, 90);
  const [, behind] = wheel(b, c, now);
  const turns = (Math.atan2(from[0], back) - Math.atan2(a, behind)) * DEGREES;
  return { ...is, e: [now, side + ((turns + 540) % 360) - 180, lean] };
}

/** Goes to the side and up and down, as far as what was under the hand is to go with it. */
export function shifted({ sight, is, spot, hit }: Start, to: Spot): Aimed {
  const through = hit ?? ahead(is, forwardOf(sight.q), NOTHING);
  const plane = { through, normal: sight.back };
  const [a, b] = [spot, to].map((at) => meets(sight, plane, at, Number.POSITIVE_INFINITY));
  if (!a || !b) return is;
  return { ...is, p: is.p.map((x, i) => tidy(x + (a[i] ?? 0) - (b[i] ?? 0))) as Point };
}

const dot = (a: Point, b: Point) => a.reduce((sum, x, i) => sum + x * (b[i] ?? 0), 0);

/**
 * How far before something flat it has to stop that is seen from the side, such as the ground.
 * Any nearer, and an edge of the picture would be behind it.
 */
function besideOf({ right, up, back }: Sight, way: Point, normal: Point): number {
  const toward = -dot(way, normal);
  const side = Math.sign(toward) || 1;
  const deep = side * dot(back, normal) + Math.abs(dot(right, normal)) + Math.abs(dot(up, normal));
  return (STOPS * Math.max(deep, 0)) / Math.max(Math.abs(toward), 0.001);
}

/**
 * Goes towards what is under the hand, or away from it, by a part of how far that is. `by` below
 * 0 is nearer, as with a wheel. It stops before it and above the `ground`, unless it may go
 * `through`.
 */
export function nearer(
  { sight, is, spot, hit, normal }: Start,
  by: number,
  through = false,
  ground?: number,
): Aimed {
  const plane = { through: ahead(is, forwardOf(sight.q), NOTHING), normal: sight.back };
  const to = hit ?? meets(sight, plane, spot, Number.POSITIVE_INFINITY);
  if (!to) return is;
  const way = to.map((x, i) => x - (is.p[i] ?? 0)) as Point;
  const far = Math.hypot(...way);
  if (!(far > 0)) return is;
  const unit = way.map((x) => x / far) as Point;
  // One that is nearer than that already stays where it is.
  const depth = -unit.reduce((sum, x, i) => sum + x * (sight.back[i] ?? 0), 0);
  const before = Math.max(STOPS / Math.max(depth, 0.1), normal ? besideOf(sight, unit, normal) : 0);
  const least = Math.min(far, before);
  const left = through ? far - (1 - Math.exp(by * 0.001)) * Math.max(far, 1) : far * 1.001 ** by;
  const goes = far - (through ? left : Math.max(left, least));
  // Away from something that is higher it comes down, and nobody sees the ground coming.
  const room = is.p[1] - (ground ?? Number.NEGATIVE_INFINITY) - STOPS;
  const down = -goes * (unit[1] ?? 0);
  const part = !through && room >= 0 && down > room ? room / down : 1;
  return { ...is, p: ahead(is, unit, goes * part) };
}

/** Goes around what is in the middle of the picture, and keeps looking at it. */
export function around({ is, sight, hit }: Start, right: number, down: number): Aimed {
  const forward = forwardOf(sight.q);
  const far = hit ? Math.hypot(...hit.map((x, i) => x - (is.p[i] ?? 0))) : NOTHING;
  const [up, side, lean] = is.e;
  const e: Point = [clamp(up - down * AROUND, -90, 90), side - right * AROUND, lean];
  const now = forwardOf(turnOf(e));
  const p = is.p.map((x, i) => tidy(x + far * ((forward[i] ?? 0) - (now[i] ?? 0)))) as Point;
  return { ...is, p, e };
}

/** Lets it lean to a side. Near to level it is level. */
export function leaned({ is }: Start, right: number): Aimed {
  const [up, side, was] = is.e;
  const lean = ((was + right * LEANS + 540) % 360) - 180;
  return { ...is, e: [up, side, Math.abs(lean) < LEVEL ? 0 : lean] };
}

/** Takes a longer lens, or a shorter one. `by` below 0 is longer, so that it looks nearer. */
export function zoomed({ is }: Start, by: number): Aimed {
  const [least, most] = [Math.min(LENSES[0], is.lens), Math.max(LENSES[1], is.lens)];
  const lens = clamp(is.lens * 1.001 ** -by, least, most);
  return { ...is, lens: Math.round(lens * 10) / 10 || is.lens };
}

/**
 * Takes a longer lens and goes back just as much, or the other way round. What is in the middle
 * stays as large, and everything behind it comes nearer. `by` below 0 is longer.
 */
export function dollied(start: Start, by: number): Aimed {
  const { is, sight, hit } = start;
  const forward = forwardOf(sight.q);
  const far = hit ? depthOf(sight, hit) : NOTHING;
  const to = zoomed(start, by).lens;
  // It cannot come nearer than it can see.
  const lens = Math.max(to, Math.min(is.lens, (is.lens * STOPS) / far));
  return { ...is, lens, p: ahead(is, forward, far * (1 - lens / is.lens)) };
}

/** One press of an arrow key, ten times as far with Shift. */
export function nudged(start: Start, tool: Mover, right: number, up: number, much = 1): Aimed {
  const { is, sight } = start;
  const [high, side, lean] = is.e;
  if (tool === "turn") {
    return { ...is, e: [clamp(high + up * much, -90, 90), side - right * much, lean] };
  }
  if (tool === "lean") return { ...is, e: [high, side, lean - (right || up) * much] };
  if (tool === "nearer") return nearer(start, -(up || right) * 100 * much);
  if (tool === "dolly") return dollied(start, -(up || right) * 100 * much);
  const step = 0.1 * much;
  const unit = (way: Point) => way.map((x) => x / Math.hypot(...way)) as Point;
  const [r, u] = [unit(sight.right), unit(sight.up)];
  const p = is.p.map((x, i) => tidy(x + step * (right * (r[i] ?? 0) + up * (u[i] ?? 0))));
  return { ...is, p: p as Point };
}

/** How far away a place is, along the way that it looks. */
export function depthOf({ p, q }: Sight, at: Point): number {
  const forward = forwardOf(q);
  return at.reduce((sum, x, i) => sum + (x - (p[i] ?? 0)) * (forward[i] ?? 0), 0);
}

const short = (x: number, places: number) => String(Number(x.toFixed(places)));

/** Where a camera is and how it looks, for people. `far` is how far what is in the middle is. */
export function saidOf({ p, e, lens }: Aimed, far?: number): string {
  const [up, , lean] = e.map((x) => Math.round(x)) as Point;
  const says = [`${short(p[1], 2)} m high`];
  says.push(up ? `${Math.abs(up)}° ${up > 0 ? "up" : "down"}` : "level ahead");
  if (far !== undefined) says.push(`${short(far, far < 10 ? 2 : 0)} m to the middle`);
  says.push(`${short(lens, 1)} mm`);
  if (Math.abs(e[2]) >= 0.05)
    says.push(`leans ${lean ? Math.abs(lean) : "a bit"}${lean ? "°" : ""}`);
  return says.join(" · ");
}
