import { actions } from "./actions.ts";
import { expect, test } from "./app.ts";

test.use({ viewport: { width: 1600, height: 1000 } });
test.describe.configure({ timeout: 600_000 });

// Without this the chains could be good only because nothing was done in them.
test("every action of the chains works alone, in one step back and forward", async ({
  editor,
  kind,
  page,
}) => {
  test.skip(kind === "example", "the same in every project");
  await editor.add("Box", "Blue");
  await editor.type("x", "-2");
  await editor.add("Box", "Red");
  // The machine may be slow, but what cannot be pressed should not take long.
  page.setDefaultTimeout(7000);
  const begin = await editor.project();
  for (const action of actions) {
    await editor.chooseNothing();
    if (action.on) await editor.chooseNamed(action.on);
    const why = await action.do(editor).then(
      () => "",
      (error: Error) => error.message.split("\n").slice(0, 4).join(" "),
    );
    const after = await editor.project();
    expect.soft(why, action.name).toBe("");
    expect
      .soft(
        after !== begin,
        `${action.name} changes the project; the page says "${await editor.says()}"`,
      )
      .toBe(true);
    let steps = 0;
    for (; steps < 6 && (await editor.project()) !== begin; steps++) await editor.undo();
    expect.soft(steps, `${action.name}: steps to undo`).toBeLessThan(6);
    for (let i = 0; i < steps; i++) await editor.redo();
    expect.soft((await editor.project()) === after, `${action.name}: redo`).toBe(true);
    for (let i = 0; i < steps; i++) await editor.undo();
  }
});
