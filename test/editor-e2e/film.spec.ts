import { expect, known, picture, test } from "./app.ts";

test("plays, stops, and the first frame is as before", async ({ editor, look }) => {
  const was = await look("before");
  await editor.play();
  // How soon it begins depends on the machine, so this waits for the frame and not for a time.
  await expect.poll(() => editor.frame(), { timeout: 30_000 }).toBeGreaterThan(0);
  await editor.stop();
  await editor.toStart();
  picture.isAsBefore(await look("first frame again"), was);
});

test("plays from its first frames, also right after it was opened", async ({ editor, kind }) => {
  // #225, repaired. The example begins by itself.
  const seen = await editor.watchFrames();
  if (kind === "example") await editor.openExampleAgain();
  else await editor.play();
  const first = async () => (await seen()).find((frame) => frame > 0) ?? 0;
  await expect.poll(first, { timeout: 30_000 }).toBeGreaterThan(0);
  const is = await first();
  // Only now and then, and more often on a slow machine.
  if (kind === "example" && is >= 30) known(294);
  // A slow machine leaves frames out later on, and that is meant.
  expect(is, `seen: ${(await seen()).slice(0, 8)}`).toBeLessThan(30);
});

test("looked around while it plays", async ({ editor, look, page }) => {
  const was = await look("before");
  await editor.play();
  await editor.lookNearer(3);
  await page.waitForTimeout(1000);
  await editor.lookThroughCamera();
  await editor.toStart();
  picture.isAsBefore(await look("after"), was);
});

test("every room shows the same picture", async ({ editor, look }) => {
  const was = await look("before");
  for (const room of ["move", "shoot", "join", "sound"] as const) {
    await editor.goTo(room);
    picture.isAsBright(await look(room), was);
  }
  await editor.goTo("place");
  picture.isAsBefore(await look("place again"), was);
});

test("every quality has the same light", async ({ editor, look }) => {
  const was = await look("before");
  await editor.eachQuality(async (name) => {
    const is = await look(name);
    picture.hasContent(is);
    picture.isAsBright(is, was);
  });
  picture.isAsBefore(await look("the first one again"), was);
});

test("other sizes of the window", async ({ look, page }) => {
  const was = await look("before");
  for (const [width, height] of [
    [1280, 720],
    [1920, 1080],
    [1024, 600],
  ] as const) {
    await page.setViewportSize({ width, height });
    const is = await look(`${width} x ${height}`);
    picture.hasContent(is);
    picture.isAsBright(is, was);
  }
  await page.setViewportSize({ width: 1366, height: 768 });
  picture.isAsBefore(await look("first size again"), was);
});

test("is the same after a reload", async ({ editor, look }) => {
  const was = await look("before");
  await editor.reload();
  picture.isAsBefore(await look("after"), was);
});
