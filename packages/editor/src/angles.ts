import type { Point, Turn } from "./bridge/messages.ts";

const DEGREE = Math.PI / 180;

/** `a * b` turns by `b` first. */
function times([ax, ay, az, aw]: Turn, [bx, by, bz, bw]: Turn): Turn {
  return [
    aw * bx + ax * bw + ay * bz - az * by,
    aw * by - ax * bz + ay * bw + az * bx,
    aw * bz + ax * by - ay * bx + az * bw,
    aw * bw - ax * bx - ay * by - az * bz,
  ];
}

/**
 * The turn that three angles in degrees make: first around z, then x, then y. For a camera
 * these are how far it leans, looks up and looks to the side.
 */
export function turnOf([x, y, z]: number[]): Turn {
  const half = (degrees = 0) => [Math.sin, Math.cos].map((f) => f((degrees * DEGREE) / 2));
  const [[sx = 0, cx = 0], [sy = 0, cy = 0], [sz = 0, cz = 0]] = [half(x), half(y), half(z)];
  const [a, b, c, d] = times(times([0, sy, 0, cy], [sx, 0, 0, cx]), [0, 0, sz, cz]);
  const length = Math.hypot(a, b, c, d);
  return [a / length, b / length, c / length, d / length];
}

/** The three angles of a turn. Straight up or down there are many, and then `z` is 0. */
export function anglesOf([a, b, c, d]: Turn): Point {
  const length = Math.hypot(a, b, c, d);
  const [x, y, z, w] = [a / length, b / length, c / length, d / length];
  // How far its back points down, and its up as well.
  const down = 2 * (y * z - w * x);
  const level = Math.hypot(2 * (x * z + w * y), 1 - 2 * (x * x + y * y));
  const up = Math.atan2(-down, level) / DEGREE;
  if (Math.abs(up) > 90 - 0.001) {
    return [up, Math.atan2(-2 * (x * z - w * y), 1 - 2 * (y * y + z * z)) / DEGREE, 0];
  }
  return [
    up,
    Math.atan2(2 * (x * z + w * y), 1 - 2 * (x * x + y * y)) / DEGREE,
    Math.atan2(2 * (x * y + w * z), 1 - 2 * (x * x + z * z)) / DEGREE,
  ];
}

/** Where something goes that is turned like this, or back again. */
export function rotated([a, b, c, d]: Turn, [px, py, pz]: Point, back = false): Point {
  const length = Math.hypot(a, b, c, d) * (back ? -1 : 1);
  const [x, y, z, w] = [a / length, b / length, c / length, d / Math.abs(length)];
  const [tx, ty, tz] = [2 * (y * pz - z * py), 2 * (z * px - x * pz), 2 * (x * py - y * px)];
  return [
    px + w * tx + y * tz - z * ty,
    py + w * ty + z * tx - x * tz,
    pz + w * tz + x * ty - y * tx,
  ];
}

/** The way a camera looks that is turned like this, with length 1. */
export function forwardOf([a, b, c, d]: Turn): Point {
  const length = Math.hypot(a, b, c, d);
  const [x, y, z, w] = [a / length, b / length, c / length, d / length];
  return [-2 * (x * z + w * y), -2 * (y * z - w * x), -(1 - 2 * (x * x + y * y))];
}
