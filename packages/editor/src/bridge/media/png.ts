import { crc32 } from "../keep/zip.ts";

/** What to make a PNG of, with four bytes a point. */
export type ToPng = { points: Uint8Array<ArrayBuffer>; width: number; height: number };
export type FromPng = { bytes: Uint8Array<ArrayBuffer>; crc: number } | { why: string };

// Makes PNG files in a worker of its own, because a worker stands still while it makes one.
self.onmessage = async ({ data: { points, width, height } }: MessageEvent<ToPng>) => {
  try {
    const canvas = new OffscreenCanvas(width, height);
    // It is read back at once, and must not go away in between with the graphics card.
    const context = canvas.getContext("2d", { alpha: false, willReadFrequently: true });
    if (!context) throw new Error("this browser cannot make pictures");
    const all = new Uint8ClampedArray(points.buffer);
    context.putImageData(new ImageData(all, width, height), 0, 0);
    const png = await canvas.convertToBlob({ type: "image/png" });
    const bytes = new Uint8Array(await png.arrayBuffer());
    const made: FromPng = { bytes, crc: crc32(bytes) };
    self.postMessage(made, { transfer: [bytes.buffer] });
  } catch (error) {
    const why = error instanceof Error ? error.message : String(error);
    self.postMessage({ why } satisfies FromPng);
  }
};
