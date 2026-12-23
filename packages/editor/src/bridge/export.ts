import { bytesOf, COLORS, type Codec } from "./codec.ts";
import type { Exported } from "./messages.ts";
import { keyFrames, type Rate, timestampOf } from "./time.ts";
import { zip } from "./zip.ts";

/** A film that is made into a file. `cuts` are the first frames of its shots. */
export type Film = {
  frames: number;
  rate: Rate;
  cuts: number[];
  size: [width: number, height: number];
};

/** How the pictures get here, who hears how many there are, and whether they are still wanted. */
export type Way = {
  draw: (n: number) => Promise<Uint8Array<ArrayBuffer>>;
  done: (count: number) => void;
  signal: AbortSignal;
};

/** The part of the `Video` of the engine that is needed here. */
export type Mp4 = {
  piece(n: number, key: boolean, data: Uint8Array, about?: Uint8Array): Uint8Array | undefined;
  finish(): [
    head: Uint8Array<ArrayBuffer>,
    rest: Uint8Array<ArrayBuffer>,
    frames: number,
    seconds: number,
  ];
};

/** So many pictures may wait for the encoder. With more, the next one is not drawn yet. */
const WAITING = 4;

/** How many files and bytes a zip can hold. Its numbers are not longer. */
export const ZIP = { files: 0xffff, bytes: 0xffffffff };

/**
 * Makes a video, picture by picture. Nothing here waits for a screen, and no more than a few
 * pictures are in the memory at a time.
 */
export async function makeVideo(film: Film, { config }: Codec, mp4: Mp4, way: Way) {
  const { frames, rate, cuts, size } = film;
  const [codedWidth, codedHeight] = size;
  const { draw, done, signal } = way;
  const keys = keyFrames(frames, cuts, rate);
  /** Which pictures are in the encoder, by their time. They may come out in another order. */
  const inside = new Map<number, number>();
  const parts: Blob[] = [];
  let count = 0;
  let broken: unknown;

  function output(chunk: EncodedVideoChunk, about?: EncodedVideoChunkMetadata) {
    if (broken || signal.aborted) return;
    try {
      const n = inside.get(chunk.timestamp);
      if (n === undefined) throw new Error("the encoder gave back a picture that it never got");
      inside.delete(chunk.timestamp);
      const data = new Uint8Array(chunk.byteLength);
      chunk.copyTo(data);
      const { description } = about?.decoderConfig ?? {};
      const part = mp4.piece(n, chunk.type === "key", data, description && bytesOf(description));
      // The browser can put this on the disk.
      if (part) parts.push(new Blob([part as Uint8Array<ArrayBuffer>]));
      count++;
    } catch (error) {
      broken = error;
    }
  }
  const encoder = new VideoEncoder({
    output,
    error: (error) => {
      broken ??= error;
    },
  });
  const check = () => {
    signal.throwIfAborted();
    if (broken) throw broken;
  };
  try {
    encoder.configure(config);
    for (let n = 0; n < frames; n++) {
      while (encoder.encodeQueueSize > WAITING && !broken && !signal.aborted) await less(encoder);
      check();
      const points = await draw(n);
      check();
      const timestamp = timestampOf(n, rate);
      const duration = timestampOf(n + 1, rate) - timestamp;
      const about = { codedWidth, codedHeight, timestamp, duration, colorSpace: COLORS };
      const frame = new VideoFrame(points, { ...about, format: "I420" });
      inside.set(timestamp, n);
      try {
        encoder.encode(frame, { keyFrame: keys.has(n) });
      } finally {
        frame.close();
      }
      done(n + 1);
    }
    await encoder.flush();
    check();
    // A browser does not say so when it leaves a picture out.
    if (count !== frames) throw new Error(`the encoder made ${count} pictures of ${frames}`);
    const [head, rest, ...is] = mp4.finish();
    const file = new Blob([head, ...parts, rest], { type: "video/mp4" });
    return { file, frames: is[0], seconds: is[1] } satisfies Exported;
  } catch (error) {
    // An encoder that broke is closed, and what is said about that says nothing.
    throw broken ?? error;
  } finally {
    if (encoder.state !== "closed") encoder.close();
  }
}

/** Until fewer pictures wait. Not every browser tells every time, so it looks by itself too. */
function less(encoder: VideoEncoder): Promise<void> {
  return new Promise((resolve) => {
    const timer = setTimeout(go, 50);
    function go() {
      clearTimeout(timer);
      encoder.removeEventListener("dequeue", go);
      resolve();
    }
    encoder.addEventListener("dequeue", go);
  });
}

/** Makes a zip with every picture as a PNG, called as `kino pictures` calls them. */
export async function makePictures({ frames, rate, size }: Film, { draw, done, signal }: Way) {
  const canvas = new OffscreenCanvas(...size);
  const context = canvas.getContext("2d", { alpha: false });
  if (!context) throw new Error("this browser cannot make pictures");
  const files = [];
  let bytes = 22;
  for (let n = 0; n < frames; n++) {
    const points = await draw(n);
    context.putImageData(new ImageData(new Uint8ClampedArray(points.buffer), ...size), 0, 0);
    const png = await canvas.convertToBlob({ type: "image/png" });
    signal.throwIfAborted();
    const path = `film-${`${n}`.padStart(6, "0")}.png`;
    // Every file has two heads with its name.
    bytes += png.size + 2 * path.length + 76;
    if (bytes > ZIP.bytes) throw new Error("the pictures are more than 4 GB, too much for a zip");
    files.push({ path, bytes: new Uint8Array(await png.arrayBuffer()) });
    done(n + 1);
  }
  const file = new Blob(zip(files), { type: "application/zip" });
  return { file, frames, seconds: (frames * rate[1]) / rate[0] } satisfies Exported;
}
