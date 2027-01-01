import { changes, expect, film, refuses, type Seen, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";

/** What somebody can do with one number: usual, the ends, what is refused, and pulling it. */
export type Field = {
  label: string;
  usual: string;
  /** How the usual one is shown then, when that is another way to write it. */
  shows?: string;
  /** The smallest and the largest that are taken. */
  ends?: string[];
  /** How the ends are shown. */
  endsShow?: string[];
  refused?: string[];
  /** Whether another picture is seen with the usual one. */
  seen?: boolean;
  /** How far to pull it, or 0 when a hand cannot pull it. */
  pull?: number;
  /** To be done before, such as switching something on. */
  first?: (editor: FilmEditor) => Promise<void>;
};

type Tools = { editor: FilmEditor; look: (name: string) => Promise<Seen> };

/** One test for each of them, each in a new project after `begin`. */
export function fieldTests(all: Field[], begin: (editor: FilmEditor) => Promise<void>) {
  for (const field of all)
    test(`${field.label}: ${field.usual}, the ends, what is refused, pulled`, async ({
      editor,
      look,
    }) => {
      test.setTimeout(240_000);
      await begin(editor);
      await field.first?.(editor);
      await tryField({ editor, look }, field);
    });
}

/** Frames are shown as a time of the film, which has 24 a second. */
const written = (value: string) => {
  const [, frames] = value.match(/^(\d+)f$/) ?? [];
  if (!frames) return value;
  const two = (n: number) => `${Math.floor(n)}`.padStart(2, "0");
  const n = Number(frames);
  return `00:${two(n / 24 / 60)}:${two((n / 24) % 60)}:${two(n % 24)}`;
};

async function tryField({ editor, look }: Tools, field: Field) {
  const {
    label,
    usual,
    shows = written(usual),
    ends = [],
    endsShow = ends.map(written),
    refused = [],
    pull = 40,
  } = field;
  const was = await editor.shown(label);
  const before = field.seen ? await look("before") : undefined;
  await changes(
    editor,
    `${label} ${usual}`,
    () => editor.type(label, usual),
    async () => {
      expect(await editor.shown(label), `${label} shows it`).toBe(shows);
      if (before) film.isOther(await look(`${label} ${usual}`), before, "the picture");
    },
  );
  expect(await editor.shown(label), "shown after undo").toBe(was);
  if (before) film.isSame(await look("after undo"), before, "the picture after undo");
  for (const [i, end] of ends.entries()) {
    await editor.type(label, end);
    expect(await editor.message(), `${label} ${end}`).toBe("");
    expect(await editor.shown(label), `${label} ${end}`).toBe(endsShow[i]);
    await editor.undo();
  }
  for (const no of refused) await refuses(editor, `${label} ${no}`, () => editor.type(label, no));
  expect(await editor.shown(label), "shown after what was refused").toBe(was);
  if (!pull) return;
  await changes(editor, `${label} pulled`, () => editor.pullNumber(label, pull));
  const still = await editor.project();
  await editor.pullNumberAndEscape(label, pull);
  expect((await editor.project()) === still, `${label}: Escape takes the hand back`).toBe(true);
}
