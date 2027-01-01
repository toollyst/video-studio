import { expect, picture, test } from "./app.ts";
import type { Kind, Spot } from "./editor.ts";

/** The traveller of the example, and the floor of a new project. */
const THING: Record<Kind, Spot> = { example: [0.755, 0.72], new: [0.5, 0.8] };

test.describe("Things in the picture", () => {
  test("a press chooses, and it can be let go", async ({ editor, look, kind }) => {
    const was = await look("before");
    await editor.choose(THING[kind]);
    picture.hasChanged(await look("chosen"), was);
    await editor.chooseNothing();
    picture.isAsBefore(await look("let go"), was);
  });
  for (const [name, right, down] of [
    ["to the side", -150, 0],
    ["into the sky", -60, -190],
  ] as const)
    test(`dragged ${name}, and undone in one step`, async ({ editor, look, kind }) => {
      const was = await look("before");
      await editor.drag(THING[kind], [right, down]);
      const is = await look("dragged");
      picture.hasContent(is);
      picture.isAsBright(is, was);
      expect(await editor.undoAll(), "steps for one drag").toBeLessThanOrEqual(1);
      await editor.chooseNothing();
      picture.isAsBefore(await look("undone"), was);
    });
});
