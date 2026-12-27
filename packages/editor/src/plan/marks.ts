import type { Point, Sight } from "../bridge/messages.ts";
import { pieceOf, type Spot } from "../move/plane.ts";
import type { Plan } from "./plan.ts";

/** The lines on the floor: how many meters from one to the next, and where each of them is seen. */
export type Grid = { step: number; lines: { is: [Spot, Spot]; strong: boolean }[] };

/** No more lines than this, in both directions together. */
export const LINES = 40;
/** From lower than so many degrees beside straight down the floor is only a stripe. */
const ASIDE = 84;

/** The floor of the scene is where the height is 0. Seen from the side it has no lines. */
export function gridOf({ tilt, middle }: Plan, sight: Sight): Grid | undefined {
  if (tilt > ASIDE) return undefined;
  const { right, up, back } = sight;
  const corners = [-1, 1].flatMap((x) =>
    [-1, 1].map((y): [number, number] => {
      const at = (i: 0 | 1 | 2) => middle[i] + x * right[i] + y * up[i];
      const far = -at(1) / back[1];
      return [at(0) + far * back[0], at(2) + far * back[2]];
    }),
  );
  const ends = ([0, 1] as const).map((i) => {
    const all = corners.map((corner) => corner[i]);
    return [Math.min(...all), Math.max(...all)] as const;
  });
  const [[left, east], [north, south]] = ends as [readonly [number, number], (typeof ends)[0]];
  const least = (east - left + south - north) / LINES;
  // Whatever is lost by counting in tens, there are never more lines than that.
  const step = 10 ** Math.ceil(Math.log10(least));
  const lines: Grid["lines"] = [];
  const all = (from: number, to: number, line: (at: number) => [Point, Point]) => {
    for (let n = Math.ceil(from / step); n * step <= to; n += 1) {
      const is = pieceOf(sight, ...line(n * step));
      if (is) lines.push({ is, strong: n % 10 === 0 });
    }
  };
  all(left, east, (x) => [
    [x, 0, north],
    [x, 0, south],
  ]);
  all(north, south, (z) => [
    [left, 0, z],
    [east, 0, z],
  ]);
  return { step, lines };
}

/** So long, in a unit that needs no point: 0.01 is 1 cm. */
export function longOf(meters: number): string {
  if (meters >= 1000) return `${Math.round(meters / 1000)} km`;
  if (meters >= 1) return `${Math.round(meters)} m`;
  if (meters >= 0.01) return `${Math.round(meters * 100)} cm`;
  return `${Math.round(meters * 1000)} mm`;
}

/** Something with a name, and where in the picture it is, in points of the screen. */
export type Name = { id: string; name: string; at: [number, number] };
/** Where the name begins, and the middle of its height. */
export type Label = Name & { x: number; y: number };

/** So far from the middle of a thing its name is, in points of the screen. */
const BESIDE = 6;

/**
 * Puts each name below what it belongs to, above it, or to its right or left, wherever none is
 * yet. The first ones come first, and one without a place is left out.
 */
export function labelsOf(
  names: Name[],
  wide: (name: string) => number,
  high: number,
  [width, height]: [number, number],
): Label[] {
  const boxes: [number, number, number, number][] = [];
  const isFree = (x: number, y: number, w: number) => {
    if (x < 0 || y < 0 || x + w > width || y + high > height) return false;
    return boxes.every(([a, b, c, d]) => x + w <= a || c <= x || y + high <= b || d <= y);
  };
  return names.flatMap((one) => {
    const [x, y] = one.at;
    const w = wide(one.name);
    const places = [
      [x - w / 2, y + BESIDE],
      [x - w / 2, y - BESIDE - high],
      [x + BESIDE, y - high / 2],
      [x - BESIDE - w, y - high / 2],
    ] as const;
    const place = places.find(([left, top]) => isFree(left, top, w));
    if (!place) return [];
    const [left, top] = place;
    boxes.push([left, top, left + w, top + high]);
    return [{ ...one, x: left, y: top + high / 2 }];
  });
}
