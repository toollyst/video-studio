import { picture, test } from "./app.ts";

test.describe("The camera in the hand", () => {
  test("turned, and undone", async ({ editor, look }) => {
    const was = await look("before");
    await editor.aim([60, 0]);
    picture.isAsBright(await look("turned"), was);
    await editor.undoAll();
    picture.isAsBefore(await look("undone"), was);
  });
  test("nearer, and undone", async ({ editor, look }) => {
    const was = await look("before");
    await editor.aimNearer(20);
    picture.hasContent(await look("near"));
    await editor.undoAll();
    picture.isAsBefore(await look("undone"), was);
  });
});
