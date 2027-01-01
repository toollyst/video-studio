import { filmActions } from "./bc-actions.ts";
import { expect, onlyInNew, test } from "./bc-app.ts";

test.use({ viewport: { width: 1600, height: 1000 } });

/** Without this the chains could be good only because nothing was done in them. */
test.describe("Every action of the chains works alone, back and forward", () => {
  onlyInNew();
  test.describe.configure({ timeout: 900_000 });
  const parts = 6;
  for (let part = 0; part < parts; part++) {
    const mine = filmActions.filter((_, at) => at % parts === part);
    test(`${mine.map(({ name }) => name).join(", ")}`.slice(0, 180), async ({ editor, page }) => {
      await editor.add("Box", "Blue");
      await editor.type("x", "-2");
      await editor.add("Box", "Red");
      // The machine may be slow, but what cannot be pressed should not take long.
      page.setDefaultTimeout(9000);
      const begin = await editor.project();
      for (const { name, do: act } of mine) {
        await editor.enter("place");
        await editor.toStart();
        await editor.chooseNothing();
        await editor.chooseNamed("Red");
        const why = await act(editor).then(
          () => "",
          (error: Error) => error.message.split("\n").slice(0, 4).join(" "),
        );
        const after = await editor.project();
        expect.soft(why, name).toBe("");
        expect
          .soft(
            after !== begin,
            `${name} changes the project; the page says "${await editor.message()}"`,
          )
          .toBe(true);
        let steps = 0;
        for (; steps < 8 && (await editor.project()) !== begin; steps++) await editor.undo();
        expect.soft(steps, `${name}: steps to undo`).toBeLessThan(8);
        for (let i = 0; i < steps; i++) await editor.redo();
        expect.soft((await editor.project()) === after, `${name}: redo`).toBe(true);
        for (let i = 0; i < steps; i++) await editor.undo();
        expect.soft((await editor.project()) === begin, `${name}: undo again`).toBe(true);
      }
    });
  }
});
