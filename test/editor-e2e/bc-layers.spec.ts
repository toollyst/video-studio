import { changes, covers, expect, film, onlyInNew, refuses, type Seen, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";

const RED = "#d01010";
type Look = (name: string) => Promise<Seen>;

/** A red box with a path, and a new layer on it that moves it up by hand at frame 24. */
async function layered(editor: FilmEditor) {
  await editor.makeBox("Red", RED);
  await editor.moveOver("Red", 48, [0.2, 0.8]);
  await editor.enter("move");
  await editor.chooseNamed("Red");
  await editor.press("New layer");
}
async function seenAt(editor: FilmEditor, look: Look, frame: number, what = "") {
  await editor.goToFrame(frame);
  // What is chosen has marks around it, and they are not a part of the film.
  await editor.chooseNothing();
  const seen = await look(`frame ${frame}${what}`);
  await editor.chooseNamed("Red");
  film.redIsAt(seen);
  return seen;
}

test.describe("Layers of a motion", () => {
  onlyInNew();
  test.describe.configure({ timeout: 180_000 });

  test("a new layer changes nothing that is seen, and undo takes it away", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 48, [0.2, 0.8]);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    const was = await seenAt(editor, look, 24);
    const names = await editor.layers();
    await changes(
      editor,
      "New layer",
      () => editor.press("New layer"),
      async () => {
        expect(await editor.layers()).toHaveLength(names.length + 1);
        film.isSame(await seenAt(editor, look, 24, " with it"), was);
      },
    );
    expect(await editor.layers()).toEqual(names);
  });

  test("what a hand does goes into the new layer, and off it is not seen", async ({
    editor,
    look,
  }) => {
    await layered(editor);
    const [top = ""] = await editor.layers();
    await editor.goToFrame(24);
    const was = await seenAt(editor, look, 24, " before");
    await changes(
      editor,
      "Place y over time",
      async () => {
        await editor.unfold("Precisely");
        await editor.press("Place y over time");
        await editor.type("Precise place y", "2");
      },
      async () => film.isOther(await seenAt(editor, look, 24, " moved up"), was),
    );
    await editor.press("Be here at 00:00:01:00");
    await editor.choose([0.7, 0.8]);
    await editor.chooseNamed("Red");
    const moved = await seenAt(editor, look, 24, " moved by the layer");
    film.isOther(moved, was);
    await changes(
      editor,
      "off",
      () => editor.tick(`${top}: On`),
      async () => film.isSame(await seenAt(editor, look, 24, " off"), was, "without the layer"),
    );
    await changes(
      editor,
      "0 %",
      () => editor.type(`${top} %`, "0"),
      async () => film.isSame(await seenAt(editor, look, 24, " 0 percent"), was, "at 0 %"),
    );
    await changes(
      editor,
      "50 % with the slider",
      () => editor.slide(`${top} slider`, 0.5),
      async () => {
        const [a, b, c] = [was, await seenAt(editor, look, 24, " half"), moved].map(
          (seen) => film.redIsAt(seen).x,
        );
        expect((b ?? 0) > (a ?? 0) && (b ?? 0) < (c ?? 0), `${a} ${b} ${c}`).toBe(true);
      },
    );
  });

  test("the name, the switches and how much of it", async ({ editor }) => {
    await layered(editor);
    const [top = ""] = await editor.layers();
    await changes(
      editor,
      "a name",
      () => editor.type(`${top}: what it is called`, "Hop"),
      async () => expect(await editor.layers()).toContain("Hop"),
    );
    for (const box of ["On", "Only this", "Locked", "Over time"])
      await changes(editor, box, () => editor.tick(`${top}: ${box}`));
    for (const much of ["0", "33.3", "100"]) {
      await editor.type(`${top} %`, "50");
      await editor.type(`${top} %`, much);
      expect(await editor.shown(`${top} %`), much).toBe(much);
    }
    for (const no of ["abc", ""])
      await refuses(editor, `${no} %`, () => editor.type(`${top} %`, no));
    await changes(editor, "pulled", () => editor.pullNumber(`${top} %`, -30));
  });

  test("a locked layer takes nothing from a hand, and says so", async ({ editor }) => {
    await layered(editor);
    const [top = ""] = await editor.layers();
    await editor.tick(`${top}: Locked`);
    await editor.goToFrame(24);
    const was = await editor.project();
    await editor.press("Be here at 00:00:01:00");
    await editor.choose([0.7, 0.8]);
    await expect.poll(() => editor.message()).toContain("is locked");
    expect(await editor.project()).toBe(was);
  });

  test("Adds becomes Covers and looks the same", async ({ editor, look }) => {
    await layered(editor);
    const [top = ""] = await editor.layers();
    await editor.goToFrame(24);
    await editor.press("Be here at 00:00:01:00");
    await editor.choose([0.7, 0.8]);
    await editor.chooseNamed("Red");
    const all = [await seenAt(editor, look, 12), await seenAt(editor, look, 40)];
    const to = (await editor.layerMode(top)) === "Adds" ? "Covers" : "Adds";
    await changes(
      editor,
      to,
      () => editor.setLayerMode(top, to),
      async () => {
        expect(await editor.layerMode(top)).toBe(to);
        film.isSame(await seenAt(editor, look, 12, " after"), all[0] as Seen, "frame 12");
        film.isSame(await seenAt(editor, look, 40, " after"), all[1] as Seen, "frame 40");
      },
    );
  });

  test("merged with the one below it looks the same", async ({ editor, look }) => {
    await layered(editor);
    await editor.press("New layer");
    await editor.goToFrame(24);
    await editor.press("Be here at 00:00:01:00");
    await editor.choose([0.7, 0.8]);
    await editor.chooseNamed("Red");
    const [names, was] = [await editor.layers(), await seenAt(editor, look, 24)];
    await changes(
      editor,
      "Merge",
      () => editor.press("Merge with the one below"),
      async () => {
        expect(await editor.layers()).toHaveLength(names.length - 1);
        film.isSame(await seenAt(editor, look, 24, " merged"), was);
      },
    );
  });

  test("no effect from here, and none until here", async ({ editor, look }) => {
    await layered(editor);
    const without = await seenAt(editor, look, 60, " without");
    await editor.goToFrame(24);
    await editor.press("Be here at 00:00:01:00");
    await editor.choose([0.7, 0.8]);
    await editor.chooseNamed("Red");
    const withIt = await seenAt(editor, look, 60, " with");
    film.isOther(withIt, without);
    await editor.goToFrame(30);
    await editor.type("How long it fades", "12f");
    await changes(
      editor,
      "No effect from here",
      () => editor.press("No effect from here"),
      async () => film.isSame(await seenAt(editor, look, 60, " faded"), without, "after it faded"),
    );
    await editor.goToFrame(30);
    await changes(
      editor,
      "No effect until here",
      () => editor.press("No effect until here"),
      async () =>
        film.isSame(await seenAt(editor, look, 60, " after it came"), withIt, "after it came"),
    );
  });

  test("a layer pulled below another one, also with keys, and deleted", async ({ editor }) => {
    await layered(editor);
    await editor.press("New layer");
    const was = await editor.layers();
    const [top = "", next = ""] = was;
    const other = [next, top, ...was.slice(2)];
    await changes(
      editor,
      "pulled",
      () => editor.dragLayer(top, next),
      async () => expect(await editor.layers()).toEqual(other),
    );
    await changes(
      editor,
      "with keys",
      () => editor.layerKeys(top, ["Shift+Enter", "ArrowDown", "Enter"]),
      async () => expect(await editor.layers()).toEqual(other),
    );
    await editor.layerKeys(top, ["Shift+Enter", "ArrowDown", "Escape"]);
    expect(await editor.layers(), "Escape leaves it").toEqual(was);
    await changes(
      editor,
      "Delete layer",
      () => editor.press("Delete layer"),
      async () => expect(await editor.layers()).toHaveLength(was.length - 1),
    );
  });

  test("with an empty layer chosen, typed numbers say where they go", async ({ editor, look }) => {
    // #191, repaired
    await layered(editor);
    const before = await seenAt(editor, look, 0);
    await changes(
      editor,
      "x 1",
      () => editor.type("x", "1"),
      async () => {
        film.isOther(await look("x 1"), before);
        expect(await editor.isSaid("where it stands, below all layers")).toBe(true);
      },
    );
  });
});

test.describe("Values over time", () => {
  onlyInNew();
  test.describe.configure({ timeout: 180_000 });
  const boxes = [
    "Size",
    "Seen",
    "Shadow",
    "size",
    "round",
    "Color",
    "Metal",
    "Roughness",
    "Coat",
    "Glow",
    "Opacity",
    "base weight",
    "base diffuse roughness",
    "specular weight",
    "specular ior",
    "coat roughness",
    "coat ior",
    "coat darkening",
    "emission color",
  ];
  for (let i = 0; i < boxes.length; i += 5)
    test(`ticks: ${boxes.slice(i, i + 5).join(", ")}`, async ({ editor }) => {
      await editor.makeBox("Red", RED);
      await editor.enter("move");
      await editor.chooseNamed("Red");
      await editor.unfold("All that can change");
      for (const box of boxes.slice(i, i + 5)) {
        await editor.goToFrame(24);
        await changes(
          editor,
          `${box} over time`,
          () => editor.tick(`${box} over time`),
          async () => expect(await editor.isTicked(`${box} over time`), box).toBe(true),
        );
        expect(await editor.isTicked(`${box} over time`), `${box} after undo`).toBe(false);
      }
    });

  const lens = [
    "sensor",
    "Lens",
    "Aperture",
    "Shutter",
    "Film speed",
    "Filter in stops",
    "Brighter in stops",
    "Motion blur",
    "Shutter opens",
  ];
  for (let i = 0; i < lens.length; i += 5)
    test(`ticks of a camera: ${lens.slice(i, i + 5).join(", ")}`, async ({ editor }) => {
      await editor.enter("shoot");
      await editor.chooseNamed("Camera A");
      for (const box of lens.slice(i, i + 5))
        await changes(
          editor,
          `${box} over time`,
          () => editor.tick(`${box} over time`),
          async () => expect(await editor.isTicked(`${box} over time`), box).toBe(true),
        );
    });

  test("a lens that changes over time: in between it is between", async ({ editor, look }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("shoot");
    await editor.chooseNamed("Camera A");
    await editor.toStart();
    await editor.tick("Lens over time");
    await editor.goToFrame(48);
    await editor.type("Length of the lens", "70");
    const sizes = [];
    for (const frame of [0, 24, 48]) {
      await editor.goToFrame(frame);
      sizes.push(film.redIsAt(await look(`frame ${frame}`)).size);
    }
    const [a = 0, b = 0, c = 0] = sizes;
    expect(a < b && b < c, sizes.join()).toBe(true);
    await editor.goToFrame(24);
    const between = Number(await editor.shown("Length of the lens"));
    expect(between).toBeGreaterThan(36);
    expect(between).toBeLessThan(69);
    await editor.undo();
    await editor.goToFrame(48);
    expect(await editor.shown("Length of the lens")).toBe("35");
  });

  test("x over time: another x at another moment, and the key taken away again", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.unfold("Precisely");
    await editor.toStart();
    await editor.press("Place x over time");
    await editor.goToFrame(48);
    await editor.type("Precise place x", "1.5");
    const last = film.redIsAt(await look("frame 48")).x;
    await editor.toStart();
    expect(last).toBeGreaterThan(film.redIsAt(await look("frame 0")).x + 0.1);
    await editor.goToFrame(48);
    await editor.chooseNamed("Red");
    await changes(
      editor,
      "take this key away",
      () => editor.press("Place x: take this key away"),
      async () => {
        await editor.goToFrame(48);
        expect(film.redIsAt(await look("without the key")).x).toBeLessThan(last - 0.1);
      },
    );
  });

  test("a point pulled in the timeline comes at another moment", async ({ editor, look }) => {
    covers("motion.setPointTime");
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 48, [0.2, 0.8]);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    const was = await editor.keysOf("Red");
    const last = film.redIsAt(await seenAt(editor, look, 48)).x;
    await changes(
      editor,
      "pulled",
      () => editor.dragKey("Red", 2, 120),
      async () => {
        const is = await editor.keysOf("Red");
        expect(is).toHaveLength(was.length);
        expect(is).not.toEqual(was);
        expect(film.redIsAt(await seenAt(editor, look, 48, " now")).x).toBeGreaterThan(last + 0.02);
      },
    );
  });
});
