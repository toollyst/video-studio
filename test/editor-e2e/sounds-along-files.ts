import type { File } from "./bc-editor.ts";
import { hear, tone } from "./bc-files.ts";

/** What one part of the stairs is louder than the part before it, and how long each part is. */
const [STEP, PART] = [0.05, 0.25];
const PARTS = 8;

/**
 * Two seconds in eight parts, each louder than the one before, so that one hears which part of the
 * sound it is, and not only that there is something.
 */
export function stairs(name = "stairs.wav"): File {
  const file = tone(name, PARTS * PART, 0);
  const long = (file.bytes.length - 44) / PARTS;
  for (let i = 0; i < PARTS; i++)
    tone(name, PART, STEP * (i + 1), 440).bytes.copy(file.bytes, 44 + i * long, 44);
  return file;
}

/**
 * Which part of the stairs is heard in each quarter of a second of a WAV file, 0 for silence:
 * "0012345678" is half a second of nothing and then all of it.
 */
export function partsIn(bytes: Buffer): string {
  const is = hear(bytes);
  let all = "";
  for (let t = 0; t + PART <= is.seconds + 0.01; t += PART) {
    const part = Math.round((is.loud(t + 0.03, t + PART - 0.03) * Math.SQRT2) / STEP);
    all += part > 9 ? "+" : part;
  }
  return all;
}

/** How loud it is, 250 times a second: a click or a hole at a cut is another number there. */
export function closely(bytes: Buffer): number[] {
  const is = hear(bytes);
  const count = Math.floor(is.seconds * 250);
  return Array.from({ length: count }, (_, i) => is.loud(i / 250, (i + 1) / 250));
}
