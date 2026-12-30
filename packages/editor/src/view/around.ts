import { anglesOf, forwardOf, turnOf } from "../angles.ts";
import type { Eye, Point } from "../bridge/messages.ts";
import { type Defaults, defaults } from "../defaults/defaults.ts";

/** A look from anywhere, around a point that stays where it is. */
export type Around = { eye: Eye; middle: Point; far: number };

const NEAREST = 0.05;
/** What is further away than this is not what somebody looks at. */
const FURTHEST = 100;

/** In whole micrometers, as the engine keeps them. A camera put here sees exactly the same. */
const tidy = (x: number) => Math.round(x * 1e6) / 1e6;

function at(middle: Point, far: number, [x = 0, y = 0]: number[], old: Eye): Around {
  const q = turnOf([x, y, 0]);
  const forward = forwardOf(q);
  const p = middle.map((m, i) => tidy(m - far * (forward[i] ?? 0))) as Point;
  return { eye: { ...old, p, q }, middle, far };
}

/** The place on the floor in the middle of the picture, when there is one near enough. */
export function floorIn({ p, q }: Eye): { place: Point; far: number } | undefined {
  const forward = forwardOf(q);
  const far = -p[1] / forward[1];
  if (!(far > 0 && far <= FURTHEST)) return undefined;
  return { place: [p[0] + far * forward[0], 0, p[2] + far * forward[2]], far };
}

/** Only what makes a view, and nothing that follows from it. */
export const eyeOf = ({ p, q, lens, sensor }: Eye) => ({ p, q, lens, sensor });

/** The same look from a place on the ground: level, and as high as somebody's eyes. */
export const standing = (eye: Eye, [x, y, z]: Point): Eye => {
  const q = turnOf([0, anglesOf(eye.q)[1], 0]);
  return { ...eye, p: [tidy(x), tidy(y + defaults.value.new.eyes), tidy(z)], q };
};

/** From here on it goes around what is in the middle now. */
export function around(eye: Eye): Around {
  const floor = floorIn(eye);
  const far = floor?.far ?? 5;
  const forward = forwardOf(eye.q);
  const ahead = eye.p.map((x, i) => x + far * (forward[i] ?? 0)) as Point;
  return { eye: eyeOf(eye), middle: floor?.place ?? ahead, far };
}

/** After the hand went so many points of the screen to the right and down. */
export function turned({ eye, middle, far }: Around, right: number, down: number): Around {
  const [x, y] = anglesOf(eye.q);
  const pixel = defaults.value.editor.hand.turn;
  const steep = Math.min(Math.max(x - down * pixel, -89), 89);
  return at(middle, far, [steep, y - right * pixel], eye);
}

/** After the wheel went so far. */
export function nearer({ eye, middle, far }: Around, wheel: number): Around {
  const next = Math.max(far * 1.001 ** wheel, NEAREST);
  const forward = forwardOf(eye.q);
  const p = middle.map((m, i) => tidy(m - next * (forward[i] ?? 0))) as Point;
  return { eye: { ...eye, p }, middle, far: next };
}

let begun: { of: Defaults["editor"]["start"]; eye: Eye } | undefined;

/** Where a scene without a camera is seen from. It is the same object until that changes. */
export function beginning(): Eye {
  const of = defaults.value.editor.start;
  if (begun?.of !== of) {
    const { middle, far, turn, lens, sensor } = of;
    const old: Eye = { p: [0, 0, 0], q: [0, 0, 0, 1], lens, sensor: sensor as [number, number] };
    begun = { of, eye: at(middle as Point, far, turn, old).eye };
  }
  return begun.eye;
}
