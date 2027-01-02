import { expect, test } from "./app.ts";
import { actions as actionsA } from "./a-actions.ts";
import { TodayA } from "./a-today.ts";

test("undo after a reload, all the way", async ({ editor, page, kind }) => {
  test.skip(kind === "example", "once is enough");
  test.setTimeout(240_000);
  const begin = await editor.project();
  const action = actionsA.find(({ name }) => name === "camera sharp everywhere again");
  await editor.goTo("place");
  await editor.toStart();
  await editor.chooseNamed("Camera A");
  await action?.do(new TodayA(page));
  await page.waitForTimeout(800);
  const after = await editor.project();
  expect(after === begin).toBe(false);
  await editor.reload();
  expect((await editor.project()) === after, "the same after a reload").toBe(true);
  const said: string[] = [];
  for (let step = 0; step < 14; step++) {
    if ((await editor.project()) === begin) return;
    let waited = 0;
    while (waited < 50 && !(await editor.canUndo())) {
      await page.waitForTimeout(200);
      waited++;
    }
    said.push(`${step}: off for ${waited * 200} ms, can ${await editor.canUndo()}, says ${await editor.says()}`);
    if (!(await editor.canUndo())) break;
    await editor.undo();
  }
  const is = JSON.stringify(await editor.project());
  throw new Error(`NOT BACK ${said.join(" | ")} begin ${begin.length} now ${is.length}`);
});
