import type { Page } from "@playwright/test";
import { covers, expect, known, onlyIn, same, test, thereAndBack } from "./a-app.ts";
import type { Any, EditorA } from "./a-editor.ts";
import { TodayFilm } from "./bc-today.ts";
import type { Spot } from "./editor.ts";
import { TodayPhoto } from "./photo-today.ts";

/**
 * Several things that become one, and single things again. Above all nothing in the picture may
 * move by either of them, so the points of the pictures are compared and not only how they look.
 */
onlyIn("new");
test.use({ viewport: { width: 1600, height: 1000 } });
test.describe.configure({ timeout: 400_000 });

let made = 0;
/** The id of something new, as the page makes them too. */
const newId = (kind: string) => `${kind}_01${String(++made).padStart(4, "0")}9spvb7exsvvfe3yn9j1a`;
const inAll = async (a: EditorA) => (await a.ask("project.outline")) as Any;
async function idOf(a: EditorA, name: string): Promise<string> {
  const { placements, entities } = await inAll(a);
  const its = (one: Any) =>
    one.label || entities.find(({ id }: Any) => id === one.entity)?.name || "";
  const one = placements.find((one: Any) => its(one) === name.replace(" (camera)", ""));
  if (!one) throw new Error(`there is no ${name}`);
  return one.id;
}
const entityOf = async (a: EditorA, name: string): Promise<string> =>
  (await inAll(a)).entities.find((one: Any) => one.name === name).id;
const does = async (a: EditorA, name: string, args: object) =>
  expect(String(await a.ask(name, args)), name).toMatch(/^Done/);

/** What stands in the scene, without the kinds that the list puts it under. */
const stands = async (a: EditorA) =>
  (await a.names())
    .filter((name) => !/^(Cast|Cameras|Lights|Background and props) \d+$/.test(name))
    .sort();

/** A box "Red" in the middle and a ball "Blue" on its left. */
async function two(a: EditorA) {
  await a.add("Box", "Red");
  await a.add("Ball", "Blue");
  await a.write("x", "-2");
}
async function moves(a: EditorA, page: Page, name = "Red", to: Spot = [0.25, 0.8]) {
  await new TodayFilm(page).moveOver(name, 48, to);
  await a.goTo("place");
  await a.toStart();
}
/** The box "Blue" looks at "Red", which is on a path. */
async function looks(a: EditorA, page: Page) {
  await a.add("Box", "Red");
  await a.add("Box", "Blue");
  await a.write("x", "-2");
  await moves(a, page);
  const [placement, target] = [await idOf(a, "Blue"), await idOf(a, "Red")];
  const ids = { take: newId("tk"), layer: newId("ly") };
  await does(a, "motion.setFacing", { placement, target, kind: "at", ...ids });
}

/** The picture at these frames, to the point. Nothing is chosen in it. */
async function seen(a: EditorA, page: Page, frames: number[]) {
  const all: string[] = [];
  for (const frame of frames) {
    await a.write("Frame", String(frame));
    await a.chooseNothing();
    await page.mouse.move(2, 2);
    all.push(await rested(a, page));
  }
  return all;
}
async function rested(a: EditorA, page: Page) {
  // What lies on it is not of the film: where a group stood that leans, a cross says what is left.
  const style = "[data-panel=view] svg, [data-panel=small] { visibility: hidden }";
  let last = "";
  await expect
    .poll(
      async () => {
        const clip = await a.shows("picture");
        const were = last;
        last = (await page.screenshot({ clip, style })).toString("base64");
        return last === were;
      },
      { message: "the picture rests", intervals: [500], timeout: 30_000 },
    )
    .toBe(true);
  const body = Buffer.from(last, "base64");
  await test.info().attach("picture", { body, contentType: "image/png" });
  return last;
}
/** How many of a thousand points are not the same in two pictures. */
const differs = (page: Page, one: string, other: string) =>
  page.evaluate(
    async (both) => {
      const read = async (data: string) => {
        const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
        const image = await createImageBitmap(new Blob([bytes]));
        const paper = new OffscreenCanvas(image.width, image.height).getContext("2d");
        if (!paper) throw new Error("no canvas");
        paper.drawImage(image, 0, 0);
        return paper.getImageData(0, 0, image.width, image.height).data;
      };
      const [a, b] = await Promise.all(both.map(read));
      if (!a || a.length !== b?.length) throw new Error("one picture is larger than the other");
      let many = 0;
      for (let i = 0; i < a.length; i += 4)
        if ([0, 1, 2].some((k) => Math.abs((a[i + k] ?? 0) - (b[i + k] ?? 0)) > 3)) many++;
      return (many / (a.length / 4)) * 1000;
    },
    [one, other],
  );
async function samePictures(page: Page, is: string[], was: string[], what: string) {
  for (const [i, one] of is.entries())
    expect(await differs(page, one, was[i] ?? ""), `${what}, picture ${i + 1}`).toBeLessThan(0.3);
}

/** Made and taken apart nothing is to be seen of it, and Undo and Redo know every byte. */
async function thereAndApart(a: EditorA, page: Page, names: string[], frames = [0]) {
  const was = await a.project();
  const before = await seen(a, page, frames);
  await a.write("Frame", String(frames[0]));
  const name = await a.makeOne(names);
  expect(await a.names()).toContain(name);
  await samePictures(page, await seen(a, page, frames), before, `made of ${names}`);
  await thereAndBack(a, was);
  await a.redo();
  const one = await a.project();
  await a.write("Frame", String(frames[0]));
  await a.takeApart(name);
  expect(await a.names()).not.toContain(name);
  await samePictures(page, await seen(a, page, frames), before, `${names} taken apart`);
  await thereAndBack(a, one);
  await a.undo();
  await same(a, was);
}

test.describe("Nothing in the picture moves", () => {
  test("with things that stand, turned, of any size, mirrored, hidden", async ({ a, page }) => {
    await two(a);
    await thereAndApart(a, page, ["Red"]);
    await a.chooseNamed("Red");
    await a.write("turn y", "30");
    await does(a, "placement.scale", { placement: await idOf(a, "Red"), s: [-1.5, 0.5, 2] });
    await a.chooseNamed("Blue");
    await a.write("turn x", "40");
    await thereAndApart(a, page, ["Red", "Blue"]);
    await thereAndApart(a, page, ["Red", "Floor"]);
    await does(a, "placement.setShow", { placements: [await idOf(a, "Blue")], picture: false });
    await thereAndApart(a, page, ["Red", "Floor"]);
  });

  test("with a path, at its beginning, in its middle, and with a slow clock", async ({
    a,
    page,
  }) => {
    await two(a);
    await moves(a, page);
    await thereAndApart(a, page, ["Red", "Blue"], [0, 30, 60]);
    await thereAndApart(a, page, ["Red", "Blue"], [30, 0, 60]);
    const placement = await idOf(a, "Red");
    await does(a, "clock.set", { placement, rate: [1, 2], shift: 352800000 });
    await thereAndApart(a, page, ["Red", "Blue"], [0, 30, 60]);
  });

  for (const names of [["Red"], ["Blue"], ["Red", "Blue"]]) {
    const which = names.join(" and ");
    test(`when Blue goes along with Red, made of ${which}`, async ({ a, page }) => {
      await two(a);
      await moves(a, page);
      await a.attach("Blue", "Red");
      await thereAndApart(a, page, names, [0, 30, 60]);
    });
    test(`when Blue looks at Red, made of ${which}`, async ({ a, page }) => {
      await looks(a, page);
      await thereAndApart(a, page, names, [0, 24, 48]);
    });
  }

  test("when a camera follows one of them and is sharp there", async ({ a, page }) => {
    await two(a);
    await moves(a, page);
    const [camera, target] = [await idOf(a, "Camera A"), await idOf(a, "Red")];
    const ids = () => ({ take: newId("tk"), layer: newId("ly") });
    const follows = { placement: camera, target, kind: "follow", distance: 5, ...ids() };
    await does(a, "camera.follow", follows);
    await does(a, "camera.setFocus", { camera, target, t: 0, ...ids() });
    await thereAndApart(a, page, ["Red", "Blue"], [0, 30, 60]);
  });

  test("with lamps in it, and with the sun", async ({ a, page }) => {
    await two(a);
    await a.add("Lamp", "Bulb");
    await a.write("y", "2");
    await a.add("Spotlight", "Spot");
    await a.write("x", "2");
    await a.write("y", "3");
    await thereAndApart(a, page, ["Red", "Bulb", "Spot"]);
    await thereAndApart(a, page, ["Blue", "Sun"]);
  });

  test("with layers that are alone, off or locked", async ({ a, page }) => {
    await two(a);
    await moves(a, page);
    const its = { placement: await idOf(a, "Red"), layer: newId("ly") };
    await does(a, "layer.add", { ...its, take: newId("tk"), mode: "add" });
    await a.write("Frame", "20");
    await a.chooseNamed("Red");
    await a.write("turn y", "60");
    await a.toStart();
    for (const args of [{ solo: true }, { solo: false, on: false }, { on: true }, { locked: true }])
      await test.step(JSON.stringify(args), async () => {
        await does(a, "layer.set", { ...its, ...args });
        await thereAndApart(a, page, ["Red", "Blue"], [0, 20, 40]);
      });
  });

  test("in a photo, to the byte, and while the film plays", async ({ a, page }) => {
    await two(a);
    await moves(a, page);
    await a.write("Frame", "24");
    const photo = new TodayPhoto(page);
    const file = async () => {
      await a.write("Frame", "24");
      await photo.open();
      return (await photo.save()).bytes.toString("base64");
    };
    const before = await file();
    const were = await seen(a, page, [0, 48]);
    await a.chooseNamed("Red");
    await a.chooseAlso("Blue");
    await a.play();
    await a.press("Make one of these");
    await expect.poll(() => a.names()).toContain("Group 1");
    expect(await a.isPlaying()).toBe(true);
    await a.stop();
    await samePictures(page, await seen(a, page, [0, 48]), were, "made while it plays");
    expect((await file()) === before, "the photo is the same file").toBe(true);
    await a.takeApart("Group 1");
    expect((await file()) === before, "and again when taken apart").toBe(true);
  });
});

test.describe("One thing", () => {
  test("is turned, mirrored, sized, put in another, and taken apart where it is", async ({
    a,
    page,
  }) => {
    await two(a);
    await a.chooseNamed("Red");
    await a.write("turn y", "30");
    const one = await a.makeOne(["Red", "Blue"]);
    expect(one).toBe("Group 1");
    expect(await a.madeOf(one)).toEqual(["Red", "Blue"]);
    await a.write("turn x", "35");
    await does(a, "placement.scale", { placement: await idOf(a, one), s: [-2, 1, 0.5] });
    await a.add("Box", "Green");
    await a.write("z", "-2");
    const were = await seen(a, page, [0]);
    const other = await a.makeOne([one, "Green"]);
    expect(other).toBe("Group 2");
    await samePictures(page, await seen(a, page, [0]), were, "a group in a group");
    await a.chooseNamed(other);
    await a.write("turn y", "-50");
    await a.write("x", "1");
    const turned = await seen(a, page, [0]);
    expect(await differs(page, turned[0] ?? "", were[0] ?? ""), "it turned").toBeGreaterThan(5);
    await a.takeApart(other);
    await samePictures(page, await seen(a, page, [0]), turned, "the outer one apart");
    await a.takeApart(one);
    await samePictures(page, await seen(a, page, [0]), turned, "the inner one apart");
    const { scenes, entities } = await inAll(a);
    expect(scenes, "the scenes of both are gone").toHaveLength(1);
    expect(entities.filter((is: Any) => is.kind === "group")).toEqual([]);
  });

  test("with a path in it, and tilted, stays as it was when it is taken apart", async ({
    a,
    page,
  }) => {
    await two(a);
    await moves(a, page);
    await a.makeOne(["Red", "Blue"]);
    await a.write("turn x", "30");
    const were = await seen(a, page, [0, 24]);
    await a.toStart();
    await a.takeApart("Group 1");
    const says = await a.notes();
    const are = await seen(a, page, [0, 24]);
    const far = await differs(page, are[0] ?? "", were[0] ?? "");
    // While it turns, the page has to say so.
    if (far > 0.3) expect(says).toContain("Red: it looks where its path goes");
    // #323, repaired
    await samePictures(page, are, were, "taken apart");
  });

  test("in which one looks at another, and mirrored, stays as it was, or the page says so", async ({
    a,
    page,
  }) => {
    await looks(a, page);
    await a.makeOne(["Red", "Blue"]);
    await a.press("Flip x");
    const were = await seen(a, page, [0, 24]);
    await a.toStart();
    await a.takeApart("Group 1");
    const says = await a.notes();
    const are = await seen(a, page, [0, 24]);
    const far = await differs(page, are[1] ?? "", were[1] ?? "");
    // #323, repaired
    expect.soft(far > 0.3 && !says.includes("Blue:"), "it turns and nothing says so").toBe(false);
    await samePictures(page, are, were, "taken apart");
  });

  test("stands in several scenes, and only one of them is taken apart", async ({ a, page }) => {
    await two(a);
    await moves(a, page);
    await a.makeOne(["Red", "Blue"]);
    const [scene, entity] = [newId("sc"), await entityOf(a, "Group 1")];
    const place = { newLocation: newId("lo"), locationName: "There" };
    await does(a, "scene.create", { id: scene, name: "Other", ...place });
    const turned = { q: [0, 0.3826834, 0, 0.9238795], s: [1.5, 1.5, 1.5] };
    await does(a, "placement.drop", { id: newId("pl"), scene, entity, ...turned });
    await does(a, "placement.drop", { id: newId("pl"), scene, entity, p: [5, 0, -3] });
    await a.pick("Show", "002 Other");
    await expect.poll(() => stands(a)).toEqual(["Group 1", "Group 1"]);
    await a.chooseNothing();
    const were = await rested(a, page);
    await a.takeApart("Group 1");
    expect(await stands(a)).toEqual(["Blue", "Group 1", "Red"]);
    await a.chooseNothing();
    await page.mouse.move(2, 2);
    await samePictures(page, [await rested(a, page)], [were], "one of two apart");
    await a.pick("Show", "Film");
    await expect.poll(() => a.names()).toContain("Group 1");
  });

  test("in which a movement goes with a marker still goes with it", async ({ a, page }) => {
    const film = new TodayFilm(page);
    await two(a);
    await film.moveOver("Red", 48, [0.25, 0.7]);
    await film.enter("move");
    await film.goToFrame(48);
    await a.chooseNamed("Red");
    await film.key("m");
    await a.chooseNamed("Red");
    await a.press("Choose point 2");
    await a.pick("Goes with", "Marker 1");
    await expect.poll(() => film.framesOf("Red")).toEqual([0, 48]);
    await film.pullFlag("Marker 1", -20);
    await expect.poll(() => film.framesOf("Red"), "it goes along").toEqual([0, 28]);
    await a.undo();
    await a.makeOne(["Red", "Blue"]);
    const says = await a.notes();
    const were = await seen(a, page, [24]);
    const was = await a.project();
    await film.pullFlag("Marker 1", -20);
    expect(await a.project(), "the marker was pulled").not.toBe(was);
    const are = await seen(a, page, [24]);
    const far = await differs(page, are[0] ?? "", were[0] ?? "");
    // #322, repaired
    // Either it goes along, or whoever made the group was told.
    expect(far > 1 || /marker/i.test(says), "it goes along, or the page says so").toBe(true);
  });

  test("and a copy of it do not change with each other", async ({ a, page }) => {
    await two(a);
    await a.makeOne(["Red", "Blue"]);
    const entity = await entityOf(a, "Group 1");
    await does(a, "entity.duplicate", { id: newId("en"), entity, name: "Copy" });
    await a.putIn("Copy");
    const placements = [await idOf(a, "Copy")];
    await does(a, "placement.setShow", { placements, picture: false, shadow: false });
    const were = await seen(a, page, [0]);
    await a.goInside("Copy, hidden");
    await a.chooseNamed("Red");
    await a.write("size", "0.3");
    await a.goOutside();
    const are = await seen(a, page, [0]);
    // #328, repaired
    await samePictures(page, are, were, "the first one");
  });

  test("takes its scene along when its entity is deleted", async ({ a }) => {
    await two(a);
    await a.makeOne(["Red", "Blue"]);
    await does(a, "entity.delete", { entity: await entityOf(a, "Group 1") });
    await expect.poll(() => a.names()).not.toContain("Group 1");
    known(329);
    expect((await a.choices("Show")).map((name) => name.trim())).not.toContain("Group 1");
  });
});

test.describe("Inside", () => {
  test("a change is seen everywhere it stands, and Undo takes it back", async ({ a, page }) => {
    covers("view.inside", "view.outside");
    await two(a);
    await a.makeOne(["Red", "Blue"]);
    await a.key("Control+d");
    await a.write("z", "-3");
    const were = await seen(a, page, [0]);
    await a.goInside("Group 1", [0.49, 0.72]);
    expect(await stands(a)).toEqual(["Blue", "Red"]);
    const was = await a.project();
    await a.chooseNamed("Red");
    await a.write("turn y", "40");
    await thereAndBack(a, was);
    await a.redo();
    await a.add("Ball", "Green");
    await a.write("y", "1.5");
    await a.goOutside();
    expect(await a.chosen(), "where one came from").toEqual(["Group 1"]);
    const are = await seen(a, page, [0]);
    const far = await differs(page, are[0] ?? "", were[0] ?? "");
    expect(far, "both changed").toBeGreaterThan(5);
    await a.takeApart("Group 1");
    expect(await a.names()).toContain("Green");
    await samePictures(page, await seen(a, page, [0]), are, "changed inside, then apart");
  });

  test("two deep, out by one and by all, and by other ways", async ({ a }) => {
    await two(a);
    await a.add("Box", "Green");
    await a.write("x", "2");
    await a.makeOne([await a.makeOne(["Red", "Blue"]), "Green"]);
    await a.goInside("Group 2");
    await a.goInside("Group 1");
    expect(await a.isInside()).toEqual(["Group 2", "Group 1"]);
    await a.goOutside();
    expect(await a.chosen()).toEqual(["Group 1"]);
    await a.goInside("Group 1");
    await a.goOutside(2);
    expect(await a.chosen()).toEqual(["Group 2"]);
    await a.goInside("Group 2");
    await a.pick("Show", "001 Scene 1");
    await expect.poll(() => a.isInside(), "another scene is no way in").toEqual([]);
    await a.goInside("Group 2");
    await a.goOutside();
    expect(await a.choice("Show"), "where one came from").toBe("001 Scene 1");
    await a.goInside("Group 2");
    await a.chooseShot(1);
    await expect.poll(() => a.isInside()).toEqual([]);
    expect(await a.choice("Show")).toBe("Film");
  });

  test("when what one is in goes away and comes again, and after a reload", async ({ a }) => {
    await two(a);
    const was = await a.project();
    await a.makeOne(["Red", "Blue"]);
    const one = await a.project();
    await a.goInside("Group 1");
    await a.undo();
    await same(a, was);
    await expect.poll(() => a.names(), "the film is there").toContain("Floor");
    expect(await a.isInside()).toEqual([]);
    await a.redo();
    await same(a, one);
    await a.pick("Show", "Film");
    await expect.poll(() => a.names()).toContain("Group 1");
    await a.goInside("Group 1");
    await a.reload();
    await same(a, one, "a reload changes nothing");
    await expect.poll(() => a.names()).toContain("Group 1");
  });

  test("nothing can be in itself, and the last thing can go", async ({ a }) => {
    await two(a);
    await a.makeOne(["Red", "Blue"]);
    await a.goInside("Group 1");
    const was = await a.project();
    await a.putIn("Group 1");
    await expect.poll(() => a.notes()).toContain("which has inside it");
    await same(a, was);
    for (const name of ["Red", "Blue"])
      await does(a, "placement.delete", { placement: await idOf(a, name) });
    await expect.poll(() => stands(a)).toEqual([]);
    await a.goOutside();
    await expect.poll(() => a.names()).toContain("Group 1");
    await a.takeApart("Group 1");
    expect(await stands(a)).toEqual(["Camera A (camera)", "Floor", "Sun"]);
  });
});

test.describe("Different only here", () => {
  test("hidden in one of two, and as everywhere again", async ({ a, page }) => {
    await two(a);
    await a.makeOne(["Red", "Blue"]);
    await a.key("Control+d");
    await a.write("z", "-3");
    const was = await a.project();
    const were = await seen(a, page, [0]);
    const ofBlue = async () => {
      await a.chooseNamed("Group 1");
      await a.pick("Different only here", "Blue");
    };
    await ofBlue();
    await a.press("Hide it only here");
    const are = await seen(a, page, [0]);
    expect(await differs(page, are[0] ?? "", were[0] ?? "")).toBeGreaterThan(1);
    await thereAndBack(a, was);
    await a.redo();
    const all: Any[] = (await inAll(a)).placements;
    const only = all.flatMap((one) => one.only ?? []).map(({ field }) => field);
    expect(only, "in one of them").toEqual(["show.picture"]);
    await ofBlue();
    await a.press("As everywhere");
    await same(a, was, "as everywhere means every byte");
  });

  test("moved, turned, sized and named only here, and then taken apart", async ({ a, page }) => {
    await two(a);
    await a.makeOne(["Red", "Blue"]);
    const inside = [await idOf(a, "Red")];
    const first = await idOf(a, "Group 1");
    await a.chooseNamed("Group 1");
    await a.key("Control+d");
    await a.write("z", "-2");
    const { placements } = await inAll(a);
    const { entity } = placements.find(({ id }: Any) => id === first);
    const its = placements.find((one: Any) => one.entity === entity && one.id !== first);
    const plain = await seen(a, page, [0]);
    for (const [field, value] of [
      ["at.p", [0, 2, 0]],
      ["at.q", [0, 0.3826834, 0, 0.9238795]],
      ["at.s", [1, 2, 1]],
      ["show.shadow", false],
      ["label", "Mine"],
    ]) {
      const args = { placement: its.id, inside, field, value, seed: newId("sd") };
      await does(a, "placement.setInside", args);
    }
    const were = await seen(a, page, [0]);
    expect(await differs(page, were[0] ?? "", plain[0] ?? "")).toBeGreaterThan(1);
    await does(a, "placement.ungroup", { placement: its.id, seed: newId("sd") });
    expect(await a.names()).toContain("Mine");
    expect(await a.names()).toContain("Group 1");
    await samePictures(page, await seen(a, page, [0]), were, "taken apart");
  });

  for (const axis of ["x", "y", "z"])
    test(`"${axis} only here" moves it in this one`, async ({ a }) => {
      await two(a);
      await a.makeOne(["Red", "Blue"]);
      const was = await a.project();
      await a.write(`${axis} only here`, "2.5");
      const says = await a.notes();
      // #321, repaired
      expect(says).not.toContain("is missing");
      expect(await a.read(`${axis} only here`)).toBe("2.5");
      await thereAndBack(a, was);
    });
});

test.describe("Refused, and pressed wrongly", () => {
  test("what is pinned, outside and inside", async ({ a }) => {
    await two(a);
    const red = await idOf(a, "Red");
    await does(a, "placement.pin", { placements: [red] });
    const was = await a.project();
    const ids = { id: newId("en"), inside: newId("sc"), placement: newId("pl") };
    const one = await a.ask("entity.groupFrom", { placements: [red], name: "One", ...ids });
    expect(String(one)).toContain("is pinned");
    await same(a, was);
    await a.undo();
    await a.makeOne(["Red", "Blue"]);
    const placement = await idOf(a, "Group 1");
    await does(a, "placement.pin", { placements: [red] });
    const inside = await a.project();
    await a.takeApart("Group 1");
    await expect.poll(() => a.notes()).toMatch(/"Red".* in it is pinned/);
    await same(a, inside);
    await does(a, "placement.pin", { placements: [placement] });
    const both = await a.project();
    const hides = { placement, inside: [red], field: "show.picture", value: false };
    for (const [name, args] of [
      ["placement.ungroup", { placement }],
      ["placement.setInside", hides],
    ] as const)
      expect(String(await a.ask(name, { ...args, seed: newId("sd") }))).toContain("is pinned");
    await same(a, both);
  });

  test("the camera of a shot, and the page says why", async ({ a }) => {
    await two(a);
    const was = await a.project();
    await a.chooseNamed("Red");
    await a.chooseAlso("Camera A (camera)");
    await a.press("Make one of these");
    await expect.poll(() => a.notes()).toContain("is taken with a camera");
    await same(a, was);
  });

  test("the keys, also twice as fast as one can", async ({ a, page }) => {
    await two(a);
    const was = await a.project();
    await a.chooseNamed("Red");
    await a.chooseAlso("Blue");
    await page.keyboard.press("Control+g");
    await page.keyboard.press("Control+g");
    await expect.poll(() => a.names()).toContain("Group 2");
    await a.undo();
    await a.undo();
    await same(a, was, "two steps");
    await a.makeOne(["Red", "Blue"]);
    await page.keyboard.press("Control+Shift+G");
    await page.keyboard.press("Control+Shift+G");
    await expect.poll(() => a.names()).toContain("Red");
    expect((await inAll(a)).scenes).toHaveLength(1);
    await a.undo();
    await a.undo();
    await same(a, was, "two steps again");
  });
});

test("Find asks for all that is different only here", async ({ a, page }) => {
  await two(a);
  await a.makeOne(["Red", "Blue"]);
  const was = await a.project();
  await a.find("Change only this one");
  const asks = page.getByRole("dialog");
  await asks.getByRole("option", { name: "Red", exact: true }).click();
  await asks.getByRole("option", { name: "Where it is", exact: true }).click();
  await asks.locator("input").fill("0 2 0");
  await page.keyboard.press("Enter");
  await expect.poll(() => a.project(), "it was moved").not.toBe(was);
  await thereAndBack(a, was);
});
