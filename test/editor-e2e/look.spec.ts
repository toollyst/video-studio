import { expect, type Fixtures, known, LIT_GROUND, type Part, picture, test } from "./app.ts";
import type { Editor, Kind } from "./editor.ts";

type Look = Fixtures["look"];

/** The look is above the ground of the example as long as the sun is seen on it. */
const light = (look: Look, part = LIT_GROUND) => look("the ground", "picture", part);
async function isAboveTheGround(look: Look, kind: Kind, issue?: number, part?: Part) {
  if (kind === "new") return;
  const is = await light(look, part);
  if (issue) known(issue);
  picture.hasLight(is);
}

test.beforeEach(async ({ editor, look, kind }) => {
  if (kind === "example") return picture.hasLight(await light(look));
  // There is only a floor at first.
  await editor.add("Box", "Red");
  await editor.chooseNothing();
});

test.describe("Looking around in the picture", () => {
  for (const steps of [-1, -40, 10, 40])
    test(`${Math.abs(steps)} steps ${steps < 0 ? "nearer" : "away"}: the scene is still seen, in its own light`, async ({
      editor,
      look,
      kind,
    }) => {
      const was = await look("before");
      await editor.lookNearer(steps);
      const is = await look("after");
      // Far away a new project is only the sky with a line of floor in it.
      picture.hasContent(is, kind === "new" && steps > 0 ? 1 : 4);
      picture.isAsBright(is, was);
      // #276, repaired
      await isAboveTheGround(look, kind);
    });

  test("as far away as it goes: the ground is still there", async ({ editor, look, kind }) => {
    test.skip(kind === "new", "its ground is a line there");
    await editor.lookNearer(60);
    await isAboveTheGround(look, kind, 296);
  });

  for (const button of ["right", "middle"] as const)
    test(`to the side with the ${button} button: the light stays`, async ({ editor, look }) => {
      const was = await look("before");
      await editor.lookAround([50, 0], button);
      const is = await look("after");
      picture.hasContent(is);
      picture.isAsBright(is, was);
    });

  for (const up of [80, 150])
    test(`${up} points up: it does not go through the floor`, async ({ editor, look, kind }) => {
      const was = await look("before");
      await editor.lookAround([0, -up]);
      const is = await look("after");
      // From the floor one sees the sky, and in a new project that is one color.
      picture.isNotBlack(is, was);
      // One looks up, so the ground is only at the lower edge.
      await isAboveTheGround(look, kind, undefined, [0, 0.95, 0.7, 1]);
    });

  test("150 points down: seen from above", async ({ editor, look, kind }) => {
    const was = await look("before");
    await editor.lookAround([0, 150]);
    const is = await look("after");
    // The example is dark from above, and nothing is wrong with that.
    if (kind === "new") picture.isNotBlack(is, was);
    picture.hasChanged(is, was);
  });

  test("down, with the mouse on the far floor: the scene is still seen", async ({
    editor,
    look,
    kind,
  }) => {
    test.skip(kind === "example", "the light and the hills are everywhere there");
    await editor.lookAround([0, 120], "right", [0.2, 0.6]);
    const is = await look("after");
    // #239, repaired
    picture.hasContent(is);
  });

  test("sideways without turning, there and back", async ({ editor, look }) => {
    const was = await look("before");
    await editor.lookSideways([150, 0]);
    picture.hasChanged(await look("there"), was);
    await editor.lookSideways([-150, 0]);
    picture.isAsBefore(await look("there and back"), was);
  });

  test("the light under the sun stays straight", async ({ editor, look, kind }) => {
    test.skip(kind === "new", "no sun is seen there");
    const slants: number[] = [];
    for (let i = 0; i < 9; i++) {
      if (i) await editor.lookSideways([6, 0]);
      const ground = await look(`${i} steps`, "picture", LIT_GROUND);
      picture.hasLight(ground);
      slants.push(picture.slantOfLight(ground));
    }
    // #248, repaired
    expect(Math.max(...slants), `slanted by ${slants.map((s) => s.toFixed(3))}`).toBeLessThan(0.03);
  });

  test("back to the camera, exactly", async ({ editor, look }) => {
    const was = await look("before");
    await editor.lookNearer(20);
    await editor.lookAround([100, 60]);
    await editor.lookThroughCamera();
    picture.isAsBefore(await look("after"), was);
  });

  test("all of the scene, from above the ground", async ({ editor, look, kind }) => {
    const was = await look("before");
    await editor.lookNearer(-1);
    await editor.lookAtAll();
    const is = await look("all");
    picture.hasChanged(is, was);
    // #237, repaired
    picture.hasContent(is);
    // The example is dark from above, and nothing is wrong with that.
    if (kind === "new") picture.isNotBlack(is, was);
    // The sun is behind the rings, and its light comes down the picture beside them.
    await isAboveTheGround(look, kind, undefined, [0, 0.1, 0.45, 0.9]);
  });
});

test.describe("The camera itself", () => {
  const ways: [string, number | undefined, (editor: Editor) => Promise<void>][] = [
    ["nearer to the ground", undefined, (editor) => editor.aimNearer(40, [0.5, 0.92])],
    // #276 and #277, repaired
    ["away", undefined, (editor) => editor.aimNearer(-80)],
    ["around what it looks at", 233, (editor) => editor.aimAround([0, -80])],
    ["down", 233, (editor) => editor.aimSideways([0, -80])],
  ];
  for (const [name, issue, go] of ways)
    test(`${name}: it stays above the ground`, async ({ editor, look, kind }) => {
      const was = await look("before");
      await go(editor);
      const is = await look("after");
      expect(is.rgb).not.toEqual(was.rgb);
      if (kind === "new") {
        if (name.startsWith("around")) known(233);
        picture.isNotBlack(is, was);
        // How far away a camera can go has no end, so the scene is a point in the sky then.
        if (name !== "away") picture.hasContent(is, 1);
      } else await isAboveTheGround(look, kind, issue);
    });
});
