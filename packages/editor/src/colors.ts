import type { Point } from "./bridge/messages.ts";

/** From how a page writes a color, `#rrggbb`. */
export function fromHex(hex: string): Point {
  const part = (at: number) => Number.parseInt(hex.slice(at, at + 2), 16) / 255;
  return [part(1), part(3), part(5)];
}

export function toHex(color: Point): string {
  const part = (x: number) => Math.round(Math.min(Math.max(x, 0), 1) * 255);
  return `#${color.map((x) => part(x).toString(16).padStart(2, "0")).join("")}`;
}
