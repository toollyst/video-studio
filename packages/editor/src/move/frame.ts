import type { Frame, Path, Point } from "../bridge/messages.ts";

type Within = Frame | null | undefined;
type Three = Frame["axes"];

const by = ([a, b, c]: Three, [x, y, z]: Point): Point => [
  a[0] * x + b[0] * y + c[0] * z,
  a[1] * x + b[1] * y + c[1] * z,
  a[2] * x + b[2] * y + c[2] * z,
];
const cross = (a: Point, b: Point): Point => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const dot = (a: Point, b: Point) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const sum = (a: Point, b: Point): Point => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];

/** How far that is as seen from what something goes along with. Nothing when that is flat. */
export function wayInside(within: Within, way: Point | undefined): Point | undefined {
  if (!within || !way) return way;
  const [a, b, c] = within.axes;
  const rows = [cross(b, c), cross(c, a), cross(a, b)];
  const is = rows.map((row) => dot(row, way) / dot(a, cross(b, c)));
  return is.every(Number.isFinite) ? (is as Point) : undefined;
}

/** Where a place in the world is as seen from there. */
export function placeInside(within: Within, p: Point): Point | undefined {
  if (!within) return p;
  return wayInside(within, [p[0] - within.p[0], p[1] - within.p[1], p[2] - within.p[2]]);
}

/** A path as it is in the world. */
export function pathInWorld(within: Within, path: Path): Path {
  if (!within) return path;
  const { p, axes } = within;
  const place = (at: Point) => sum(p, by(axes, at));
  const points = path.points.map((is) => {
    return {
      ...is,
      p: place(is.p),
      middle: place(is.middle),
      in: by(axes, is.in),
      out: by(axes, is.out),
    };
  });
  return { points, line: path.line.map(place) };
}
