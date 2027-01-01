import type { Page } from "@playwright/test";
import type { EditorA } from "./a-editor.ts";
import { TodayA } from "./a-today.ts";
import { test as base, expect, type Seen } from "./app.ts";
import type { Kind } from "./editor.ts";

export { covers, expect, known, picture } from "./app.ts";

type Fixtures = {
  /** The editor with all that the tests of things and scenes need, drawing fast. */
  a: EditorA;
};
export const test = base.extend<Fixtures>({
  editor: async ({ page, kind }, use) => {
    const errors: string[] = [];
    page.on("pageerror", ({ message }) => errors.push(message));
    page.on("console", (said) => said.type() === "error" && errors.push(said.text()));
    const a = new TodayA(page);
    await a.open(kind);
    await a.drawFast();
    await use(a);
    expect(errors, "the console has errors").toEqual([]);
  },
  a: ({ editor }, use) => use(editor as TodayA),
});
/** Most of this is the same in every project, so it is tried in a new one only. */
export const onlyIn = (is: Kind) =>
  test.skip(({ kind }) => kind !== is, `only in the project "${is}"`);

/** All of the project, but not what changes by itself. */
export async function same(a: EditorA, was: string, what = "the project is not as it was") {
  await expect.poll(() => a.project(), { message: what }).toBe(was);
}
/** Undone once it is as before, and done again it is as it was changed. */
export async function thereAndBack(a: EditorA, was: string) {
  const is = await a.project();
  expect(is, "nothing in the project changed").not.toBe(was);
  await a.undo();
  await same(a, was, "undo does not bring back what was there");
  await a.redo();
  await same(a, is, "redo does not bring back the change");
  await a.undo();
}
export type { Page, Seen };
