import { writeFileSync } from "node:fs";
import type { Page } from "@playwright/test";
import { test as app, covers, expect, known, picture, type Seen } from "./app.ts";
import type { File, FilmEditor } from "./bc-editor.ts";
import type { Heard } from "./bc-files.ts";
import { TodayFilm } from "./bc-today.ts";

/** In parts of the picture, from the left and from the top. */
export type Found = { x: number; y: number; size: number };

const [WIDE, HIGH, BLOCK] = [160, 90, 10];

/** The greatest difference of a small part of two pictures, so that nothing small is overlooked. */
export function worst(a: Seen, b: Seen) {
  let most = 0;
  for (let y = 0; y < HIGH; y += BLOCK)
    for (let x = 0; x < WIDE; x += BLOCK) {
      let sum = 0;
      for (let i = 0; i < BLOCK * BLOCK; i++) {
        const at = ((y + Math.floor(i / BLOCK)) * WIDE + x + (i % BLOCK)) * 3;
        for (let c = 0; c < 3; c++) sum += Math.abs((a.rgb[at + c] ?? 0) - (b.rgb[at + c] ?? 0));
      }
      most = Math.max(most, sum / (BLOCK * BLOCK * 3));
    }
  return most;
}

/** The same picture a little out of focus: where exactly an edge falls between two points is no change. */
function softly(seen: Seen): Seen {
  const rgb = seen.rgb.map((_, at) => {
    const [x, y, c] = [Math.floor(at / 3) % WIDE, Math.floor(at / 3 / WIDE), at % 3];
    let [sum, count] = [0, 0];
    for (let i = 0; i < 9; i++) {
      const [there, down] = [x + (i % 3) - 1, y + Math.floor(i / 3) - 1];
      if (there < 0 || there >= WIDE || down < 0 || down >= HIGH) continue;
      sum += seen.rgb[(down * WIDE + there) * 3 + c] ?? 0;
      count++;
    }
    return sum / count;
  });
  return { ...seen, rgb };
}

/** Where something red is, which is what the tests use for the thing they follow. */
export function red(seen: Seen): Found | undefined {
  let [x, y, count] = [0, 0, 0];
  for (let i = 0; i < WIDE * HIGH; i++) {
    const [r = 0, g = 0, b = 0] = seen.rgb.slice(i * 3, i * 3 + 3);
    if (r < 50 || r < 1.7 * g || r < 1.7 * b) continue;
    x += (i % WIDE) + 0.5;
    y += Math.floor(i / WIDE) + 0.5;
    count++;
  }
  if (count < 8) return undefined;
  return { x: x / count / WIDE, y: y / count / HIGH, size: count / (WIDE * HIGH) };
}

export const film = {
  /** Nothing of the picture is another one, not even a small part. */
  isSame: (is: Seen, was: Seen, what = "the picture") =>
    expect(worst(is, was), `${what} is not the same`).toBeLessThan(5),
  /** As above, for a video, which loses a little on the edges of things. */
  isNearly: (is: Seen, was: Seen, what = "the picture") =>
    expect(worst(softly(is), softly(was)), `${what} is not the same`).toBeLessThan(7),
  isOther: (is: Seen, was: Seen, what = "the picture") =>
    expect(worst(is, was), `${what} has not changed`).toBeGreaterThan(10),
  redIsAt: (seen: Seen) => {
    const is = red(seen);
    expect(is, "the red box is not in the picture").toBeDefined();
    return is as Found;
  },
};

/** Two loudnesses are the same, as far as anybody hears. */
export const isAsLoud = (is: number, was: number, what: string) =>
  expect(Math.abs(is - was), `${what}: ${was.toFixed(4)} became ${is.toFixed(4)}`).toBeLessThan(
    Math.max(was * 0.03, 0.001),
  );

/**
 * Does something to the project and proves it: it is another project after it, the same as before
 * with undo, and the same as after with redo. `check` looks at what it did.
 */
export async function changes(
  editor: FilmEditor,
  what: string,
  act: () => Promise<unknown>,
  check?: () => Promise<unknown>,
) {
  await test.step(what, async () => {
    const was = await editor.project();
    await act();
    const is = await editor.project();
    expect(is !== was, `${what} changes the project; it says "${await editor.message()}"`).toBe(
      true,
    );
    await check?.();
    let steps = 0;
    for (; steps < 4 && (await editor.project()) !== was; steps++) await editor.undo();
    expect(steps, `${what}: undo brings back what was before`).toBeLessThan(4);
    for (let i = 0; i < steps; i++) await editor.redo();
    expect((await editor.project()) === is, `${what}: redo does the same again`).toBe(true);
    for (let i = 0; i < steps; i++) await editor.undo();
  });
}

/** Tries something that has to be refused: it says why, and the project stays as it is. */
export async function refuses(editor: FilmEditor, what: string, act: () => Promise<unknown>) {
  await test.step(`${what} is refused`, async () => {
    const was = await editor.project();
    await act();
    await expect.poll(() => editor.message(), { message: `${what} says why` }).not.toBe("");
    expect((await editor.project()) === was, `${what} changes nothing`).toBe(true);
  });
}

async function small(page: Page, bytes: Buffer, type: string, at?: number): Promise<Seen> {
  return page.evaluate(
    async ([data, kind, second, w, h]) => {
      const raw = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
      const blob = new Blob([raw], { type: kind });
      const paper = new OffscreenCanvas(w, h).getContext("2d");
      if (!paper) throw new Error("no canvas");
      if (second === null) paper.drawImage(await createImageBitmap(blob), 0, 0, w, h);
      else {
        const video = document.createElement("video");
        video.muted = true;
        video.src = URL.createObjectURL(blob);
        await new Promise((yes, no) => {
          video.onloadeddata = yes;
          video.onerror = () =>
            no(new Error(`the video cannot be played: ${video.error?.message}`));
        });
        const there = new Promise((yes) => {
          video.onseeked = yes;
        });
        video.currentTime = second;
        await there;
        await new Promise((yes) => setTimeout(yes, 200));
        paper.drawImage(await createImageBitmap(video), 0, 0, w, h);
        URL.revokeObjectURL(video.src);
      }
      const rgb = [...paper.getImageData(0, 0, w, h).data].filter((_, i) => i % 4 < 3);
      const mean = rgb.reduce((a, b) => a + b) / rgb.length;
      const spread = Math.sqrt(rgb.reduce((a, b) => a + (b - mean) ** 2, 0) / rgb.length);
      return { mean, spread, rgb };
    },
    [bytes.toString("base64"), type, at ?? null, WIDE, HIGH] as const,
  );
}

type Fixtures = {
  /** Keeps what was seen as files too, so that somebody can look at all of it. */
  keptPictures: undefined;
  editor: FilmEditor;
  /** Looks at an exported picture as at the one on the page. */
  lookAtFile: (file: File) => Promise<Seen>;
  /** Looks at a moment of an exported video, in seconds. */
  lookAtVideo: (file: File, second: number) => Promise<Seen>;
  /** What is heard of a file that the browser can play. */
  hearVideo: (file: File) => Promise<Heard>;
  lengthOfVideo: (file: File) => Promise<{ seconds: number; width: number; height: number }>;
};

export const test = app.extend<Fixtures>({
  keptPictures: [
    // biome-ignore lint/correctness/noEmptyPattern: Playwright reads which fixtures it needs here
    async ({}, use, info) => {
      await use(undefined);
      for (const [i, { name, body, contentType }] of info.attachments.entries())
        if (body && contentType === "image/png")
          writeFileSync(info.outputPath(`${i} ${name.replace(/[^\w .,-]/g, "")}.png`), body);
    },
    { auto: true },
  ],
  editor: async ({ page, kind }, use) => {
    const errors: string[] = [];
    page.on("pageerror", ({ message }) => errors.push(message));
    page.on("console", (said) => said.type() === "error" && errors.push(said.text()));
    const editor = new TodayFilm(page);
    await editor.open(kind);
    await use(editor);
    expect(errors, "the console has errors").toEqual([]);
  },
  lookAtFile: async ({ page }, use) => {
    await use(async ({ name, bytes }) => {
      await test.info().attach(name, { body: bytes, contentType: "image/png" });
      return small(page, bytes, "image/png");
    });
  },
  lookAtVideo: async ({ page }, use) => {
    await use(({ bytes }, second) => small(page, bytes, "video/mp4", second));
  },
  hearVideo: async ({ page }, use) => {
    await use(async ({ bytes }) => {
      const got = await page.evaluate(async (data) => {
        const raw = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
        const heard = await new OfflineAudioContext(1, 1, 48_000).decodeAudioData(raw.buffer);
        // Loudness in hundredths of a second is enough, and small enough to be sent.
        const all = heard.getChannelData(0);
        const step = 480;
        const parts: number[] = [];
        for (let i = 0; i < all.length; i += step) {
          const part = all.subarray(i, i + step);
          parts.push(part.reduce((sum, x) => sum + x * x, 0) / part.length);
        }
        return { seconds: heard.duration, parts };
      }, bytes.toString("base64"));
      const loud = (from: number, to: number) => {
        const some = got.parts.slice(Math.round(from * 100), Math.round(to * 100));
        return Math.sqrt(some.reduce((a, b) => a + b, 0) / Math.max(1, some.length));
      };
      return { seconds: got.seconds, loud };
    });
  },
  lengthOfVideo: async ({ page }, use) => {
    await use(({ bytes }) =>
      page.evaluate(async (data) => {
        const raw = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
        const video = document.createElement("video");
        video.src = URL.createObjectURL(new Blob([raw], { type: "video/mp4" }));
        await new Promise((yes, no) => {
          video.onloadedmetadata = yes;
          video.onerror = () => no(new Error("the video cannot be played"));
        });
        return { seconds: video.duration, width: video.videoWidth, height: video.videoHeight };
      }, bytes.toString("base64")),
    );
  },
});

/** These tests make what they need in a new project. In the example they would say nothing more. */
export const onlyInNew = () => test.skip(({ kind }) => kind !== "new", "made in a new project");
export const onlyInExample = () => test.skip(({ kind }) => kind !== "example", "about the example");
export { covers, expect, known, picture, type Seen };
