import { expect, film, isAsLoud, onlyInNew, picture, test } from "./bc-app.ts";
import { hear, sizeOfPng, tone } from "./bc-files.ts";

/**
 * One short film from nothing, as a person makes it: things, a movement, two cameras, three shots,
 * a sound, a look and the files. Between that the hand also does far too much.
 */
test.describe("A short film from nothing", () => {
  onlyInNew();
  test.describe.configure({ timeout: 900_000 });

  for (const [width, height] of [
    [1600, 1000],
    [1280, 720],
  ] as const)
    test(`by hand in a window of ${width} x ${height}`, async ({
      editor,
      look,
      lookAtFile,
      lookAtVideo,
      lengthOfVideo,
      page,
    }) => {
      await page.setViewportSize({ width, height });

      await test.step("things", async () => {
        await editor.makeBox("Red", "#d01010");
        await editor.makeBox("Blue", "#1010d0");
        await editor.putAt("Blue", "x", "-1.6");
        await editor.putAt("Blue", "z", "-1");
        const seen = await look("two boxes");
        picture.hasContent(seen);
        film.redIsAt(seen);
      });

      await test.step("a movement, seen on its way", async () => {
        await editor.moveOver("Red", 72, [0.75, 0.75]);
        const all = [];
        for (const frame of [0, 36, 72]) {
          await editor.goToFrame(frame);
          all.push(film.redIsAt(await look(`frame ${frame}`)).x);
        }
        expect(all[0] as number, all.join()).toBeLessThan(all[1] as number);
        expect(all[1] as number, all.join()).toBeLessThan(all[2] as number);
      });

      await test.step("a second camera from the side", async () => {
        await editor.enter("shoot");
        await editor.goToFrame(36);
        // The plan lies over the picture, and shows the new camera too.
        await editor.press("Hide");
        const first = await look("Camera A");
        await editor.lookAround([180, 20]);
        const wanted = await look("where I look from now");
        film.isOther(wanted, first);
        await editor.addCamera();
        await editor.pressCamera(2);
        film.isSame(await look("Camera B"), wanted, "the picture of the new camera");
        await editor.pressCamera(1);
      });

      await test.step("three shots", async () => {
        await editor.enter("join");
        await editor.goToFrame(24);
        await editor.key("2");
        await editor.goToFrame(48);
        await editor.key("1");
        await editor.change(3, "length", "24f");
        await editor.enter("join");
        const all = await editor.shots();
        expect(all.map((shot) => shot.frames)).toEqual([24, 24, 24]);
        expect(all[0]?.camera).toBe(all[2]?.camera);
        expect(all[1]?.camera).not.toBe(all[0]?.camera);
      });

      await test.step("the timeline, normally and far too much", async () => {
        const [was, project] = [await editor.shots(), await editor.project()];
        await editor.goToFrame(30);
        const seen = await look("frame 30");
        for (const steps of [-1, -10, -40, 60]) await editor.zoomTimeline(steps);
        expect(await editor.isHeadSeen()).toBe(true);
        film.isSame(await look("frame 30 after all that"), seen);
        expect(await editor.project(), "looking changes nothing").toBe(project);
        await editor.dragCut(1, 4000);
        expect(await editor.shots(), "no shot is lost").toHaveLength(3);
        for (const shot of await editor.shots()) expect(shot.frames).toBeGreaterThan(0);
        while ((await editor.project()) !== project && (await editor.canUndo()))
          await editor.undo();
        expect(await editor.shots()).toEqual(was);
        await editor.dragCut(1, 40);
        expect((await editor.shots()).map((shot) => shot.frames)).not.toEqual([24, 24, 24]);
        await editor.undo();
        expect(await editor.shots()).toEqual(was);
      });

      await test.step("while it plays", async () => {
        await editor.toStart();
        await editor.again(true);
        await editor.play();
        await editor.zoomTimeline(-10);
        await editor.zoomTimeline(20);
        expect(await editor.isPlaying()).toBe(true);
        picture.hasContent(await look("while it plays"));
        await editor.stop();
        await editor.again(false);
      });

      await test.step("a sound under the second shot", async () => {
        await editor.addSound(tone("bell.wav", 1, 0.25, 660), 24);
        await editor.changeSound("bell", "gain", "-6");
        const is = hear(await editor.listen());
        isAsLoud(is.loud(0, 0.95), 0, "the first shot");
        isAsLoud(is.loud(1.05, 1.95), (0.25 / Math.SQRT2) * 0.501, "the second shot");
      });

      const seen = new Map();
      await test.step("a look", async () => {
        await editor.goToFrame(12);
        const plain = await look("without a look");
        await editor.setLook("contrast", "1.4");
        await editor.setLook("temperature", "4500");
        film.isOther(await look("with it"), plain);
        await editor.enter("join");
        await editor.drawBest();
        // A small picture has softer edges than the file, and then the edges are compared.
        await page.setViewportSize({ width: 1600, height: 1000 });
        for (const frame of [12, 36, 60]) {
          await editor.goToFrame(frame);
          seen.set(frame, await look(`frame ${frame} as it should be exported`));
        }
        film.isOther(seen.get(36), seen.get(12), "the other camera");
        await page.setViewportSize({ width, height });
      });

      await test.step("pictures and video are what was seen", async () => {
        await editor.exportSize("720p");
        const files = await editor.exportPictures();
        expect(files).toHaveLength(72);
        expect(sizeOfPng(files[0] as (typeof files)[number])).toEqual([1280, 720]);
        const video = await editor.exportVideo();
        expect((await lengthOfVideo(video)).seconds).toBeCloseTo(3, 1);
        for (const frame of [12, 36, 60]) {
          const file = files[frame] as (typeof files)[number];
          // A file has more pixels than the page has room for, so edges are not at the same ones.
          film.isNearly(await lookAtFile(file), seen.get(frame), `picture ${frame}`);
          film.isNearly(
            await lookAtVideo(video, (frame + 0.5) / 24),
            seen.get(frame),
            `video ${frame}`,
          );
        }
      });

      await test.step("it is all there on the next day", async () => {
        const was = await editor.project();
        await editor.comeBack();
        expect(await editor.project()).toBe(was);
        await page.setViewportSize({ width: 1600, height: 1000 });
        await editor.goToFrame(36);
        film.isSame(await look("frame 36 on the next day"), seen.get(36));
      });
    });
});
