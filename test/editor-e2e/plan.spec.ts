import { expect, known, picture, test } from "./app.ts";

test.describe("The plan", () => {
  test("near and far, and everything comes back", async ({ editor, look, kind }) => {
    const was = await look("before", "plan");
    await editor.zoomPlan(-40);
    picture.hasChanged(await look("40 nearer", "plan"), was);
    await editor.zoomPlan(80);
    picture.hasContent(await look("40 away", "plan"));
    await editor.showAllInPlan();
    const all = await look("all", "plan");
    if (kind === "example") known(245);
    picture.isAsBefore(all, was);
  });
  test("moves with the hand", async ({ editor, look }) => {
    const was = await look("before", "plan");
    await editor.movePlan([80, 30]);
    const is = await look("moved", "plan");
    picture.hasContent(is);
    picture.hasChanged(is, was);
  });
  test("tilted it does not go through the floor", async ({ editor, look }) => {
    const was = await look("before", "plan");
    await editor.tiltPlan([60, -150]);
    picture.isNotBlack(await look("tilted", "plan"), was);
  });
  test("swapped with the picture and back", async ({ editor, look }) => {
    const was = await look("before");
    await editor.swapPictures();
    picture.hasChanged(await look("swapped"), was);
    await editor.swapPictures();
    picture.isAsBefore(await look("back"), was);
  });
  test("every name is there once, also after it was moved", async ({ editor, kind }) => {
    await editor.zoomPlan(-5);
    await editor.movePlan([60, 10]);
    await editor.showAllInPlan();
    await expect.poll(async () => (await editor.namesInPlan()).length).toBeGreaterThan(0);
    const names = await editor.namesInPlan();
    if (kind === "example") known(245);
    expect(names.length, "names in the plan").toBe(new Set(names).size);
  });
});
