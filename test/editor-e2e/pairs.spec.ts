import { mkdirSync, writeFileSync } from "node:fs";
import type { Page } from "@playwright/test";
import { actionsA } from "./a-actions.ts";
import { TodayA } from "./a-today.ts";
import { actions } from "./actions.ts";
import { expect, test } from "./app.ts";
import { filmActions } from "./bc-actions.ts";
import { TodayFilm } from "./bc-today.ts";
import { Today } from "./today.ts";

test.use({ viewport: { width: 1600, height: 1000 } });
test.describe.configure({ timeout: 3_600_000 });

type Any = { name: string; on?: string | undefined; run: (page: Page) => Promise<unknown> };
/** All actions of all areas, each with the editor that knows how to do it. */
const all: Any[] = [
  ...actions.map((x) => ({ name: x.name, on: x.on, run: (page: Page) => x.do(new Today(page)) })),
  ...actionsA.map((x) => ({ name: x.name, on: x.on, run: (page: Page) => x.do(new TodayA(page)) })),
  ...filmActions.map((x) => ({
    name: x.name,
    on: "Red",
    run: (page: Page) => x.do(new TodayFilm(page)),
  })),
].filter(({ name }, at, them) => them.findIndex((x) => x.name === name) === at);

/**
 * Every action after every other one. What must hold always: undo brings back every byte, redo does
 * the same again, and a reload changes nothing. What could not be done after another action is no
 * error by itself, so it is written down to be looked at, and only what was done is counted.
 */
test.describe("Pairs", () => {
  test.skip(({ kind }) => kind === "example", "the same in every project");
  for (const first of all)
    test(`${first.name}, then all others`, async ({ editor, page }) => {
      const rests = async (before: string) => {
        let is = await editor.project();
        for (let i = 0; i < 4; i++) {
          await page.waitForTimeout(is === before ? 300 : 120);
          const now = await editor.project();
          if (now === is && now !== before) break;
          is = now;
        }
        return is;
      };
      const does = async (action: Any, before: string) => {
        let why = "";
        try {
          // An action may leave the page in another view, such as a scene without its film.
          if (!(await page.getByRole("button", { name: "First frame", exact: true }).count())) {
            await page.keyboard.press("Escape");
            await page
              .locator('[data-panel=view] select[data-do="view.scene"]')
              .first()
              .selectOption({ index: 0 });
          }
          await editor.goTo("place");
          await editor.toStart();
          await editor.chooseNothing();
          if (action.on) await editor.chooseNamed(action.on);
          await action.run(page);
          await editor.answerForAllShots();
        } catch (error) {
          why = (error as Error).message.split("\n").slice(0, 3).join(" ");
        }
        const after = await rests(before);
        return { why, after, done: after !== before, says: await editor.says() };
      };
      const backTo = async (to: string) => {
        for (let steps = 0; steps <= 12; steps++) {
          if ((await editor.project()) === to) return steps;
          // The button is off for a moment after each step.
          for (let i = 0; i < 10 && !(await editor.canUndo()); i++) await page.waitForTimeout(200);
          if (!(await editor.canUndo())) return undefined;
          await editor.undo();
        }
        return undefined;
      };
      await editor.add("Box", "Blue");
      await editor.type("x", "-2");
      await editor.add("Box", "Red");
      editor.isQuick();
      page.setDefaultTimeout(4000);
      const begin = await editor.project();
      const one = await does(first, begin);
      const out: { second: string; done: boolean; why: string; says: string; bad?: string }[] = [];
      if (one.done)
        for (const second of all.slice(
          Number(process.env.KINO_FROM ?? 0),
          Number(process.env.KINO_TO ?? all.length),
        )) {
          const both = await does(second, one.after);
          const steps = await backTo(one.after);
          let bad = "";
          if (steps === undefined) bad = "undo does not bring back what was before";
          else if (steps) {
            for (let i = 0; i < steps; i++) await editor.redo();
            if ((await editor.project()) !== both.after) bad = "redo does something else";
            if ((await backTo(one.after)) === undefined) bad += " and undo does not go back again";
          }
          out.push({
            second: second.name,
            done: both.done,
            why: both.why,
            says: both.says,
            ...(bad && { bad }),
          });
          expect.soft(bad, `${first.name}, ${second.name}`).toBe("");
          if (steps === undefined) break;
        }
      // If most of it was not done, then something is wrong with this test and it proves nothing.
      const most = ["pin", "take out", "not seen"].includes(first.name) ? 0.8 : 0.25;
      expect
        .soft(out.filter(({ done }) => !done).length, "actions that were not possible")
        .toBeLessThan(out.length * most + 2);
      mkdirSync("test-results/editor-e2e/pairs", { recursive: true });
      writeFileSync(
        `test-results/editor-e2e/pairs/${first.name.replace(/\W+/g, "_")}.json`,
        JSON.stringify({ first: first.name, why: one.why, done: one.done, out }, null, 1),
      );
      expect(one.done, `${first.name} alone: ${one.why} ${one.says}`).toBe(true);
      await editor.reload();
      expect((await editor.project()) === one.after, "the same after a reload").toBe(true);
      expect(await backTo(begin), "undo after a reload").toBeDefined();
    });
});
