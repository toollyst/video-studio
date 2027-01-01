import { mkdirSync, writeFileSync } from "node:fs";
import { test as base, expect, type Page } from "@playwright/test";
import type { Editor, Kind, Where } from "./editor.ts";
import { Today } from "./today.ts";

/** Where the notes go of what each test pressed, for coverage.ts. */
const PRESSED = "test-results/editor-e2e/pressed";

export type Options = { kind: Kind };
/** What is seen: how bright it is, how much the points differ, and a small copy to compare. */
export type Part = readonly [left: number, top: number, right: number, bottom: number];
export type Seen = { mean: number; spread: number; rgb: number[] };
/** Where the sun of the example is mirrored on the ground, from the first camera and from behind it. */
export const LIT_GROUND: Part = [0.1, 0.72, 0.6, 1];

/**
 * This is a known error with an issue. The test is expected to fail, and says so loudly when it
 * passes, because then the error is repaired: take this line away and confirm it on the issue.
 */
export const known = (issue: number, is = true) =>
  test.fail(is, `https://github.com/toollyst/video-studio/issues/${issue}`);

/** The picture as soon as it does not change any more. */
async function see(
  page: Page,
  editor: Editor,
  name: string,
  where: Where,
  part?: Part,
): Promise<Seen> {
  await page.waitForTimeout(700);
  let last = "";
  for (let i = 0; i < 20; i++) {
    const clip = await editor.shows(where);
    const now = (await page.screenshot({ clip })).toString("base64");
    if (now === last) break;
    last = now;
    await page.waitForTimeout(300);
  }
  return seen(page, name, last, part);
}

/** Keeps a picture in the report, and says what is seen in it or in a part of it, from 0 to 1. */
async function seen(
  page: Page,
  name: string,
  png: string,
  part: Part = [0, 0, 1, 1],
): Promise<Seen> {
  await test.info().attach(name, { body: Buffer.from(png, "base64"), contentType: "image/png" });
  return page.evaluate(
    async ([data, [left, top, right, bottom]]) => {
      const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
      const image = await createImageBitmap(new Blob([bytes]));
      const [w, h] = [160, 90];
      const paper = new OffscreenCanvas(w, h).getContext("2d");
      if (!paper) throw new Error("no canvas");
      const [iw, ih] = [image.width, image.height];
      paper.drawImage(
        image,
        left * iw,
        top * ih,
        (right - left) * iw,
        (bottom - top) * ih,
        0,
        0,
        w,
        h,
      );
      const rgb = [...paper.getImageData(0, 0, w, h).data].filter((_, i) => i % 4 < 3);
      const grey: number[] = [];
      for (let i = 0; i < rgb.length; i += 3)
        grey.push(0.3 * (rgb[i] ?? 0) + 0.59 * (rgb[i + 1] ?? 0) + 0.11 * (rgb[i + 2] ?? 0));
      const mean = grey.reduce((a, b) => a + b) / grey.length;
      const spread = Math.sqrt(grey.reduce((a, b) => a + (b - mean) ** 2, 0) / grey.length);
      return { mean, spread, rgb };
    },
    [png, part] as const,
  );
}

const apart = (a: Seen, b: Seen) =>
  a.rgb.reduce((sum, x, i) => sum + Math.abs(x - (b.rgb[i] ?? 0)), 0) / a.rgb.length;

/** What a person would say of a picture. */
export const picture = {
  /** There is something to see, and not one flat color. */
  hasContent: (is: Seen, least = 4) =>
    expect(is.spread, "one flat color, nothing can be seen").toBeGreaterThan(least),
  isNotBlack: (is: Seen, was: Seen) =>
    expect(is.mean, "nearly black").toBeGreaterThan(was.mean * 0.35),
  isAsBright: (is: Seen, was: Seen) =>
    expect(
      Math.abs(is.mean - was.mean),
      `brightness ${was.mean.toFixed()} became ${is.mean.toFixed()}`,
    ).toBeLessThan(Math.max(was.mean, 20) * 0.6),
  isAsBefore: (is: Seen, was: Seen) =>
    expect(apart(is, was), "the picture is not as it was").toBeLessThan(1.5),
  /** Somewhere in it is light that the rest does not have, as where the sun shines on the ground. */
  hasLight: (is: Seen) => {
    const red = is.rgb.filter((_, i) => i % 3 === 0);
    const middle = [...red].sort((a, b) => a - b)[Math.floor(red.length / 2)] ?? 0;
    expect(Math.max(...red) - middle, "no light of the sun on the ground").toBeGreaterThan(50);
  },
  /** The light under the sun runs straight down, and says by how much of this part it does not. */
  slantOfLight: (is: Seen) => {
    const middleOf = (row: number) => {
      const red = Array.from({ length: 160 }, (_, x) => is.rgb[(row * 160 + x) * 3] ?? 0);
      const bright = Math.max(...red) * 0.8;
      const lit = red.map((r) => (r > bright ? r : 0));
      return lit.reduce((sum, r, x) => sum + r * x, 0) / lit.reduce((a, b) => a + b, 1);
    };
    return Math.abs(middleOf(80) - middleOf(10)) / 160;
  },
  hasChanged: (is: Seen, was: Seen) =>
    expect(apart(is, was), "nothing happened").toBeGreaterThan(0.05),
};

/** Says that a test is about something that nobody presses, such as a key or an answer. */
export const covers = (...names: string[]) => {
  for (const name of names) test.info().annotations.push({ type: "covers", description: name });
};

export type Fixtures = {
  /** Notes by itself what is really pressed, typed and pulled on the page. */
  pressed: undefined;
  editor: Editor;
  /** Looks at the picture or the plan as soon as it rests, and keeps what was seen in the report. */
  look: (name: string, where?: Where, part?: Part) => Promise<Seen>;
  /** The frame on screen as the file will have it, with one of its qualities. */
  file: (quality: string, part?: Part) => Promise<Seen>;
};
export const test = base.extend<Options & Fixtures>({
  pressed: [
    async ({ context }, use, info) => {
      const all = new Set<string>();
      await context.exposeBinding("noteDone", (_, what: string) => void all.add(what));
      await context.addInitScript(() => {
        const note = ({ target, isTrusted, type }: Event) => {
          const at =
            // A choice in a list is made by Playwright and not by the mouse.
            (isTrusted || (type === "change" && target instanceof HTMLSelectElement)) &&
            target instanceof Element &&
            target.closest<HTMLElement>("[data-do]");
          if (!at || (at as HTMLButtonElement).disabled) return;
          const label =
            at.getAttribute("aria-label") ??
            (at as HTMLInputElement).labels?.[0]?.textContent ??
            at.textContent;
          const say = (window as unknown as { noteDone: (what: string) => void }).noteDone;
          say(
            JSON.stringify([
              at.dataset.do,
              type,
              (label ?? "").replace(/\s+/g, " ").trim().slice(0, 60),
            ]),
          );
        };
        for (const type of ["click", "change", "pointerdown", "wheel", "drop"])
          window.addEventListener(type, note, true);
      });
      await use(undefined);
      const said = info.annotations
        .filter(({ type }) => type === "covers")
        .map(({ description }) => [description, "said", ""]);
      mkdirSync(PRESSED, { recursive: true });
      // An error that is known does not count as less: it was tried.
      writeFileSync(
        `${PRESSED}/${info.testId}.json`,
        JSON.stringify({
          title: info.titlePath.join(" > "),
          status: info.status,
          expected: info.expectedStatus,
          all: [...[...all].map((x) => JSON.parse(x)), ...said],
        }),
      );
    },
    { auto: true },
  ],
  kind: ["example", { option: true }],
  editor: async ({ page, kind }, use) => {
    const errors: string[] = [];
    page.on("pageerror", ({ message }) => errors.push(message));
    page.on("console", (said) => said.type() === "error" && errors.push(said.text()));
    const editor = new Today(page);
    await editor.open(kind);
    await use(editor);
    expect(errors, "the console has errors").toEqual([]);
  },
  file: async ({ page, editor }, use) => {
    await use(async (quality, part) =>
      seen(page, `file, ${quality}`, await editor.frameOfFile(quality), part),
    );
  },
  look: async ({ page, editor }, use) => {
    await use((name, where = "picture", part) => see(page, editor, name, where, part));
  },
});
export { expect };
