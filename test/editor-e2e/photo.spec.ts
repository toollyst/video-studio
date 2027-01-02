// A photo is the frame of the film on screen, in any size and kind.
import { covers, expect, film, known, onlyInNew, refuses, test } from "./bc-app.ts";
import type { File, FilmEditor } from "./bc-editor.ts";
import { sizeOfPng } from "./bc-files.ts";
import { TodayPhoto } from "./photo-today.ts";

const SIZE = "Size of the photo";
const KIND = "Kind of photo";
type Points = Awaited<ReturnType<TodayPhoto["points"]>>;

/** How many colors of two pictures differ by more than so much. */
function differ(a: Points, b: Points, by: number) {
  expect([a.width, a.height]).toEqual([b.width, b.height]);
  let count = 0;
  for (let i = 0; i < a.all.length; i++)
    if (i % 4 < 3 && Math.abs((a.all[i] ?? 0) - (b.all[i] ?? 0)) > by) count++;
  return count;
}
/** In how many columns of the picture something red becomes more and less. */
function streak({ all, width }: Points) {
  const red = Array.from({ length: width }, () => 0);
  for (let i = 0; i < all.length; i += 4) {
    const [r = 0, g = 0, b = 0] = all.subarray(i, i + 3);
    red[(i / 4) % width] = (red[(i / 4) % width] ?? 0) + Math.max(0, r - Math.max(g, b) - 10);
  }
  const most = Math.max(...red);
  return red.filter((is) => is > 0.1 * most && is < 0.9 * most).length;
}
const bitsOf = ({ bytes }: File) => bytes[24];
const isJpg = ({ bytes }: File) => bytes.readUInt16BE(0) === 0xffd8;

/** A small film, so that a picture of it is made at once, in which a red box goes to the right. */
async function begin(editor: FilmEditor, frames = 48) {
  await editor.setFormat({ width: "640", height: "360" });
  await editor.makeBox("Red", "#d01010");
  await editor.moveOver("Red", frames, [0.2, 0.8]);
  await editor.chooseNothing();
  await editor.goToFrame(frames / 2);
}

test.describe("Photo", () => {
  onlyInNew();
  test.describe.configure({ timeout: 400_000 });

  test("it is the frame on screen, and the one of the pictures", async ({
    editor,
    page,
    look,
    lookAtFile,
  }) => {
    covers("picture.save");
    const photo = new TodayPhoto(page);
    await begin(editor);
    for (const frame of [24, 40]) {
      await editor.goToFrame(frame);
      await photo.open();
      const is = await photo.save();
      expect(is.name).toMatch(new RegExp(`frame ${frame}\\.png$`));
      expect(sizeOfPng(is)).toEqual([640, 360]);
      film.isNearly(await lookAtFile(is), await look(`frame ${frame}`));
      const [of] = await editor.exportPictures({ from: frame, to: frame });
      if (!of) throw new Error("no picture");
      expect(differ(await photo.points(is), await photo.points(of), 1), "points").toBe(0);
      const again = await photo.save();
      expect(again.bytes.equals(is.bytes), "the same frame makes the same file").toBe(true);
    }
    await expect.poll(photo.says).toContain("640 × 360");
  });

  test("it is the same picture in every size", async ({ editor, page, lookAtFile }) => {
    const photo = new TodayPhoto(page);
    await begin(editor);
    await photo.open();
    const small = await lookAtFile(await photo.save());
    await photo.choose(SIZE, "4K");
    expect(await photo.size()).toEqual([3840, 2160]);
    const large = await photo.save();
    expect(sizeOfPng(large)).toEqual([3840, 2160]);
    film.isSame(await lookAtFile(large), small, "4K");

    await photo.type("Width", "1280");
    await photo.type("Height", "720");
    await expect.poll(() => photo.chosen(SIZE)).toBe("My own");
    const own = await photo.save();
    expect(sizeOfPng(own)).toEqual([1280, 720]);
    film.isSame(await lookAtFile(own), small, "my own");

    await photo.choose(SIZE, "As the film");
    expect(await photo.size()).toEqual([640, 360]);
    const back = await photo.save();
    film.isSame(await lookAtFile(back), small, "as the film again");
    // The other side is as the film has it, when only one is given.
    const given = await photo.save(() => editor.command("picture.save", { width: 320 }));
    expect(sizeOfPng(given)).toEqual([320, 180]);
  });

  /** A box near the camera, where nothing is sharp, and everything that moves has a streak. */
  async function softly(editor: FilmEditor, photo: TodayPhoto, quality: string) {
    await editor.makeBox("Blue", "#1010d0");
    await editor.putAt("Blue", "z", "3.5");
    await editor.putAt("Blue", "x", "0.5");
    await editor.enter("shoot");
    await editor.chooseNamed("Camera A");
    for (const [name, value] of Object.entries({
      "Aperture f/": "1.2",
      "Motion blur": "1",
      "Shutter angle": "360",
    }))
      await editor.type(name, value);
    await editor.type("Sharp at", "5");
    await photo.open();
    await photo.choose("Quality of the photo", quality);
  }
  /**
   * As much of the height is around each part then as at 8K: 448 points of 4320, and 64 more that
   * only keep it from having seams.
   */
  async function inParts(editor: FilmEditor, photo: TodayPhoto) {
    for (const [name, value] of Object.entries({ tile: 128, around: 101, drawn: 458 }))
      await editor.command("defaults.set", { path: `work/photo/${name}`, value });
    await photo.open();
    return photo.points(await photo.save());
  }

  test("a photo that is drawn in parts has no seam", async ({ editor, page }) => {
    const photo = new TodayPhoto(page);
    await begin(editor);
    await softly(editor, photo, "Fast");
    const whole = await photo.points(await photo.save());
    expect(differ(await inParts(editor, photo), whole, 10), "points that are others").toBeLessThan(
      20,
    );
  });

  test("a streak is as long in a photo that is drawn in parts", async ({ editor, page }) => {
    const photo = new TodayPhoto(page);
    await begin(editor, 2);
    // Of one picture, so that all of the streak is in that.
    await softly(editor, photo, "Draft");
    const whole = await photo.points(await photo.save());
    // Around a part are 37 points that count, so it has to be much longer than twice that.
    expect(streak(whole), "the control: it is a long one").toBeGreaterThan(110);
    const parts = await inParts(editor, photo);
    // #292, repaired: it was half as long.
    expect(streak(parts)).toBeGreaterThan(0.85 * streak(whole));
  });

  test("the shadow of what is fast is as in a better photo when a draft is drawn in parts", async ({
    editor,
    page,
  }) => {
    const photo = new TodayPhoto(page);
    await begin(editor, 4);
    await softly(editor, photo, "Draft");
    // #319: a draft in one piece is one picture, and the shadow in it is that of one moment. In
    // parts it is the mean of a few, with the shadow of each, and so nearer to what it has to be.
    const whole = await photo.points(await photo.save());
    await photo.choose("Quality of the photo", "Good");
    const good = await photo.points(await photo.save());
    await photo.choose("Quality of the photo", "Draft");
    const parts = await inParts(editor, photo);
    const others = (is: Points) => differ(is, good, 10);
    expect(others(parts), "points that are others").toBeLessThan(others(whole) / 2);
  });

  test("dark corners are as dark in a photo that is drawn in parts", async ({ editor, page }) => {
    const photo = new TodayPhoto(page);
    await begin(editor);
    /** How much light is missing, from 0 to 255 for each color of each point. */
    const darker = (is: Points, than: Points) =>
      is.all.reduce((sum, one, i) => sum + (than.all[i] ?? 0) - one, 0) / is.all.length;
    const corners = async (amount: number) => {
      const { scenes } = (await editor.command("project.outline")) as { scenes: { id: string }[] };
      const scene = scenes[0]?.id;
      await editor.command("scene.setCorners", { scene, reach: 1.5, amount });
      await photo.open();
      await photo.choose("Quality of the photo", "Draft");
    };
    await corners(0);
    const without = await photo.points(await photo.save());
    await corners(3);
    const whole = darker(await photo.points(await photo.save()), without);
    expect(whole, "the control: they are seen").toBeGreaterThan(0.15);
    const parts = darker(await inParts(editor, photo), without);
    if (parts < 0.8 * whole) known(318);
    expect(parts).toBeGreaterThan(0.8 * whole);
  });

  test("every kind of file has the same picture", async ({ editor, page, lookAtFile }) => {
    const photo = new TodayPhoto(page);
    await begin(editor);
    await photo.open();
    const png = await photo.save();
    expect(bitsOf(png)).toBe(8);
    const is = await photo.points(png);

    await photo.choose(KIND, "PNG with 16 bits");
    const deep = await photo.save();
    expect(bitsOf(deep)).toBe(16);
    expect(differ(await photo.points(deep), is, 2), "16 bits").toBe(0);

    await photo.choose(KIND, "JPG");
    const sizes: number[] = [];
    for (const quality of [100, 90, 1]) {
      await photo.type("JPG quality", String(quality));
      const jpg = await photo.save();
      expect(jpg.name).toMatch(/\.jpg$/);
      expect(isJpg(jpg), "it is a JPG").toBe(true);
      sizes.push(jpg.bytes.length);
      const points = await photo.points(jpg);
      if (quality > 1) expect(differ(points, is, 40), `JPG ${quality}`).toBeLessThan(600);
    }
    expect(sizes, "less quality, less bytes").toEqual(sizes.toSorted((a, b) => b - a));

    await photo.choose(KIND, "PNG");
    film.isSame(await lookAtFile(await photo.save()), await lookAtFile(png), "PNG again");
  });

  test("nothing is behind a transparent one", async ({ editor, page }) => {
    const photo = new TodayPhoto(page);
    await begin(editor);
    await photo.open();
    const whole = await photo.points(await photo.save());
    await photo.transparent(true);
    for (const kind of ["PNG with 16 bits", "PNG"]) {
      await photo.choose(KIND, kind);
      const is = await photo.points(await photo.save());
      const opaque = (x: number, y: number) => is.all[(y * is.width + x) * 4 + 3];
      expect(opaque(320, 5), `${kind}: the sky`).toBe(0);
      let [solid, other] = [0, 0];
      for (let i = 0; i < is.all.length; i += 4) {
        if (is.all[i + 3] !== 255) continue;
        solid++;
        if ([0, 1, 2].some((c) => Math.abs((is.all[i + c] ?? 0) - (whole.all[i + c] ?? 0)) > 3))
          other++;
      }
      expect(solid, `${kind}: the things are there`).toBeGreaterThan(20_000);
      expect(other, `${kind}: and look as before`).toBeLessThan(50);
    }
    await photo.transparent(false);
    expect(differ(await photo.points(await photo.save()), whole, 1)).toBe(0);
  });

  test("it is the moment of the press, whatever is done meanwhile", async ({ editor, page }) => {
    const photo = new TodayPhoto(page);
    await begin(editor);
    await photo.open();
    await photo.choose(SIZE, "4K");
    const is = await photo.points(await photo.save());
    const late = await photo.save(async () => {
      await photo.press();
      await editor.goToFrame(40);
      await editor.setOf("Red", "size", "3");
    });
    expect(late.name).toContain("frame 24");
    expect(differ(await photo.points(late), is, 1)).toBe(0);
  });

  test("while the film plays, and while a video is made", async ({ editor, page }) => {
    const photo = new TodayPhoto(page);
    await begin(editor);
    await photo.open();
    await editor.again(true);
    await editor.play();
    await page.waitForTimeout(500);
    const playing = await photo.save(async () => {
      await photo.press();
      // The film goes first, and it says so.
      await expect.poll(photo.says).toContain("the film is playing");
      await page.waitForTimeout(1500);
      expect(await editor.isPlaying(), "it goes on playing").toBe(true);
      await editor.stop();
    });
    const frame = Number(/frame (\d+)/.exec(playing.name)?.[1]);
    await editor.goToFrame(frame);
    await photo.open();
    const still = await photo.points(await photo.save());
    expect(differ(await photo.points(playing), still, 1), `frame ${frame}`).toBe(0);

    await editor.beginExport("video");
    await photo.open();
    const files: string[] = [];
    page.on("download", (one) => files.push(one.suggestedFilename()));
    await photo.press();
    await expect.poll(() => files.length, { timeout: 200_000 }).toBe(2);
    expect(files.filter((name) => /\.png$/.test(name))).toHaveLength(1);
    expect(files.filter((name) => /\.mp4$/.test(name))).toHaveLength(1);
  });

  test("one that was cancelled gives no file, and the next one does", async ({ editor, page }) => {
    const photo = new TodayPhoto(page);
    await begin(editor);
    await photo.open();
    await photo.choose(SIZE, "8K");
    const files: string[] = [];
    page.on("download", (one) => files.push(one.suggestedFilename()));
    await photo.press();
    const [name = ""] = await editor.jobs();
    await editor.job(name, "Cancel");
    expect(await editor.jobs()).toEqual([]);
    await page.waitForTimeout(3000);
    expect(files).toEqual([]);
    await photo.open();
    await photo.choose(SIZE, "As the film");
    expect(sizeOfPng(await photo.save())).toEqual([640, 360]);
  });

  test("numbers that cannot be are refused, and the last choice counts", async ({
    editor,
    page,
  }) => {
    const photo = new TodayPhoto(page);
    await begin(editor);
    await photo.open();
    for (const text of ["0", "1.5", "abc", "16385"])
      await refuses(editor, `Width ${text}`, () => photo.type("Width", text));
    await photo.choose(KIND, "JPG");
    for (const text of ["0", "101", "7.5"])
      await refuses(editor, `JPG quality ${text}`, () => photo.type("JPG quality", text));
    for (const [args, why] of [
      [{ as: "jpg", transparent: true }, "cannot be transparent"],
      [{ as: "jpg", bits: 16 }, "has 8 bits"],
      [{ as: "png", bits: 12 }, "8 or 16 bits"],
      [{ as: "png", width: 20_000 }, "from 1 to 16384"],
      [{ T: 2400 * 29_400_000 }, "has the frames 0 to"],
      [{ look: "none" }, "none"],
    ] as const)
      expect(String(await editor.command("picture.save", args))).toContain(why);
    expect(await editor.jobs(), "nothing is made").toEqual([]);

    await photo.open();
    await photo.choose(KIND, "PNG");
    await photo.choose(SIZE, "As the film");
    await photo.type("Height", "360*2");
    await expect.poll(photo.size, "a sum").toEqual([640, 720]);
    await photo.choose(SIZE, "As the film");
    for (const text of ["720", "360*2"]) {
      await photo.type("Height", text);
      await photo.choose(SIZE, "4K");
      await page.waitForTimeout(4000);
      const size = await photo.size();
      expect(size, `4K right after ${text}`).toEqual([3840, 2160]);
      await photo.choose(SIZE, "As the film");
    }
  });

  test("a scene alone is no frame of the film", async ({ editor, page }) => {
    const photo = new TodayPhoto(page);
    await begin(editor);
    await editor.showScene("001 Scene 1");
    await photo.open();
    expect(await photo.canSave()).toBe(false);
    // Which one is said in place of that.
    const is = await photo.save(() => editor.command("picture.save", { T: 24 * 29_400_000 }));
    expect(is.name).toContain("frame 24");
    await editor.showFilm();
    await photo.open();
    expect(await photo.canSave()).toBe(true);
  });
});
