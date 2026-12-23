import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";

test("a film made by kino plays to its end", async ({ page }) => {
  const film = readFileSync("tests/videos/numbers.mp4").toString("base64");
  await page.goto("about:blank");
  const played = await page.evaluate(async (film) => {
    const video = document.createElement("video");
    video.muted = true;
    const blob = await (await fetch(`data:video/mp4;base64,${film}`)).blob();
    video.src = URL.createObjectURL(blob);
    const ended = new Promise((done) => {
      video.onended = done;
      video.onerror = done;
    });
    // When it cannot play, the error below says why.
    await video.play().catch(() => {});
    await ended;
    const { duration, videoWidth, ended: whole, error } = video;
    return { duration, videoWidth, whole, error: error?.message };
  }, film);
  expect(played.duration).toBeCloseTo(3, 3);
  expect(played).toMatchObject({ videoWidth: 320, whole: true, error: undefined });
});
