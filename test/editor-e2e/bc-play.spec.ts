import { covers, expect, film, onlyInNew, test } from "./bc-app.ts";

const RED = "#d01010";

test.describe("Going through a film", () => {
  onlyInNew();

  test("the buttons for one frame, the ends and the shots", async ({ editor }) => {
    await editor.goToFrame(100);
    await editor.cutHere();
    await editor.toStart();
    await editor.step(-1);
    expect(await editor.frame(), "nothing is before the first").toBe(0);
    await editor.step(1);
    expect(await editor.frame()).toBe(1);
    await editor.toShot("next");
    expect(await editor.frame()).toBe(100);
    await editor.step(-1);
    expect(await editor.frame()).toBe(99);
    await editor.toShot("previous");
    expect(await editor.frame()).toBe(0);
    await editor.toEnd();
    expect(await editor.frame()).toBe(239);
    await editor.step(1);
    expect(await editor.frame(), "nothing is behind the last").toBe(239);
    expect(await editor.canRedo(), "going is no step").toBe(false);
  });

  test("the keys do what the buttons do", async ({ editor }) => {
    covers("play.step", "play.toStart", "play.toEnd", "play.toShot", "play.toggle");
    await editor.goToFrame(100);
    await editor.cutHere();
    for (const [key, frame] of [
      ["Home", 0],
      ["ArrowRight", 1],
      ["Shift+ArrowRight", 11],
      ["ArrowLeft", 10],
      ["ArrowDown", 100],
      ["ArrowUp", 0],
      ["End", 239],
      ["Shift+ArrowLeft", 229],
    ] as const) {
      await editor.key(key);
      expect(await editor.frame(), key).toBe(frame);
    }
  });

  test("Space plays and stops, and it goes on from there", async ({ editor }) => {
    covers("play.toggle");
    await editor.key("Space");
    await expect.poll(() => editor.frame()).toBeGreaterThan(3);
    await editor.key("Space");
    const at = await editor.frame();
    expect(await editor.isPlaying()).toBe(false);
    await editor.key("Space");
    await expect.poll(() => editor.frame()).toBeGreaterThan(at);
    await editor.stop();
  });

  test("at the end it stops at the last frame, and Play begins again", async ({ editor }) => {
    await editor.goToFrame(225);
    await editor.play();
    await expect.poll(() => editor.isPlaying(), { timeout: 20_000 }).toBe(false);
    expect(await editor.frame()).toBe(239);
    await editor.play();
    await expect.poll(() => editor.frame()).toBeLessThan(200);
    await editor.stop();
  });

  test("backwards it comes to the first frame", async ({ editor }) => {
    await editor.goToFrame(30);
    await editor.playBackwards();
    await expect.poll(() => editor.frame(), { timeout: 20_000 }).toBe(0);
    await expect.poll(() => editor.isPlaying()).toBe(false);
  });

  test("J, K and L: back, stop, and faster with each press", async ({ editor }) => {
    covers("play.shuttle");
    const speed = async (keys: string[]) => {
      await editor.goToFrame(120);
      for (const key of keys) await editor.key(key);
      const from = Date.now();
      const first = await editor.frame();
      await new Promise((yes) => setTimeout(yes, 700));
      const way = ((await editor.frame()) - first) / ((Date.now() - from) / 1000);
      await editor.key("k");
      expect(await editor.isPlaying()).toBe(false);
      return way;
    };
    const usual = await speed(["l"]);
    expect(usual).toBeGreaterThan(8);
    expect(await speed(["l", "l"])).toBeGreaterThan(usual * 1.4);
    expect(await speed(["j"])).toBeLessThan(-8);
  });

  test("a part again and again stays in the part", async ({ editor }) => {
    await editor.goToFrame(20);
    await editor.partFromHere();
    await editor.goToFrame(30);
    await editor.partToHere();
    await editor.again(true);
    await editor.goToFrame(20);
    await editor.play();
    let [turns, last] = [0, 20];
    for (const from = Date.now(); Date.now() - from < 30_000 && turns < 2; ) {
      const now = await editor.frame();
      expect(now).toBeGreaterThanOrEqual(20);
      expect(now).toBeLessThanOrEqual(30);
      if (now < last) turns++;
      last = now;
    }
    expect(turns, "it begins again").toBe(2);
    await editor.stop();
    await editor.wholeFilm();
    await editor.goToFrame(28);
    await editor.play();
    await expect.poll(() => editor.frame()).toBeGreaterThan(34);
    await editor.stop();
  });

  test("I, O, Alt+X and Ctrl+L: the part by keys", async ({ editor }) => {
    covers("play.setRange", "play.loop");
    await editor.goToFrame(40);
    await editor.key("i");
    await editor.goToFrame(50);
    await editor.key("o");
    expect(await editor.part()).toEqual({ from: 40, to: 50 });
    await editor.key("Alt+x");
    expect(await editor.part()).toBeUndefined();
    expect(await editor.isAgain()).toBe(false);
    await editor.key("Control+l");
    expect(await editor.isAgain()).toBe(true);
    await editor.key("Control+l");
    expect(await editor.isAgain()).toBe(false);
  });

  test("a part behind the end of a film that got shorter begins again all the same", async ({
    editor,
  }) => {
    // #202, repaired
    await editor.goToFrame(100);
    await editor.partFromHere();
    await editor.goToFrame(200);
    await editor.partToHere();
    await editor.again(true);
    await editor.change(1, "length", "48f");
    await editor.toStart();
    await editor.play();
    let [again, last] = [false, 0];
    const from = Date.now();
    while (!again && Date.now() - from < 20_000) {
      const now = await editor.frame();
      again = now < last;
      last = now;
    }
    await editor.stop();
    expect(again, "it stopped at the end").toBe(true);
  });

  test("what is seen after it stopped is the picture of that frame", async ({ editor, look }) => {
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 60, [0.2, 0.8]);
    await editor.toStart();
    await editor.play();
    await expect.poll(() => editor.frame()).toBeGreaterThan(15);
    await editor.stop();
    const at = await editor.frame();
    const stopped = await look("as it stopped");
    await editor.toEnd();
    await editor.goToFrame(at);
    film.isSame(await look("the same frame again"), stopped);
  });

  test("the keys belong to a field while somebody types there", async ({ editor }) => {
    await editor.change(1, "length", "240f");
    const was = await editor.project();
    await editor.typeWithoutEnter(1, "name", "bdgcvfl123 jk");
    expect(await editor.frame()).toBe(0);
    expect(await editor.isPlaying()).toBe(false);
    expect((await editor.about(1)).name, "all of it is in the field").toBe("bdgcvfl123 jk");
    expect(await editor.shots()).toHaveLength(1);
    await editor.undo();
    expect(await editor.project(), "the name was all that changed").toBe(was);
  });
});

test.describe("The fields for the moment", () => {
  onlyInNew();

  for (const [text, is] of [
    ["12", 12],
    ["1e2", 100],
    ["2*8", 16],
    ["0", 0],
    ["239", 239],
  ] as const)
    test(`frame ${text} is ${is}`, async ({ editor }) => {
      // #187 and #188, repaired
      await editor.goToFrame(text);
      expect(await editor.frameField()).toBe(`${is}`);
      expect(await editor.time()).toBe(
        `00:00:0${Math.floor(is / 24)}:${`${is % 24}`.padStart(2, "0")}`,
      );
    });

  test("a frame that is not in the film is not shown as if it were", async ({ editor }) => {
    // #156, repaired
    await editor.goToFrame(50);
    for (const text of ["-5", "99999", "abc", ""]) {
      await editor.goToFrame(text);
      const field = await editor.frameField();
      expect(field, text).toMatch(/^\d+$/);
      expect(Number(field), text).toBeLessThan(240);
      const [, seconds = 0, frames = 0] =
        /(\d\d):(\d\d)$/.exec(await editor.time())?.map(Number) ?? [];
      expect(seconds * 24 + frames, `${text}: the time says the same`).toBe(Number(field));
    }
  });

  test("a timecode, seconds and a sum in the field of the time", async ({ editor }) => {
    for (const [text, is] of [
      ["00:00:02:03", 51],
      ["3s", 72],
      ["+10f", 82],
      ["-1s", 58],
    ] as const) {
      await editor.goToTime(text);
      expect(await editor.frame(), text).toBe(is);
    }
    await editor.goToTime("nothing");
    expect(await editor.message()).not.toBe("");
    expect(await editor.frame()).toBe(58);
  });
});

test.describe("Which film is shown", () => {
  onlyInNew();

  test("pressing a camera while it plays looks through that camera", async ({ editor, look }) => {
    // #192, repaired
    await editor.makeBox("Red", RED);
    await editor.enter("shoot");
    await editor.lookAround([300, 40]);
    await editor.addCamera();
    // In a smaller window the small picture of this room covers that button (#253).
    await editor.enter("place");
    await editor.press("Back to the film");
    await editor.enter("shoot");
    await editor.press("Hide");
    const first = await look("Camera A");
    await editor.play();
    await expect.poll(() => editor.frame()).toBeGreaterThan(2);
    await editor.pressCamera(2);
    film.isOther(await look("Camera B"), first);
  });

  test("the time slider of a scene goes as far as its shots", async ({ editor }) => {
    // #40, repaired
    await editor.change(1, "length", "30s");
    await editor.showScene("001 Scene 1");
    expect(await editor.isFilmShown()).toBe(false);
    await editor.slideTime(1);
    expect(await editor.time()).toMatch(/^00:00:(29:23|30:00)$/);
    await editor.showFilm();
    expect(await editor.isFilmShown()).toBe(true);
  });
});
