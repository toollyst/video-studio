import { changes, expect, film, onlyInNew, test, worst } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { type Field, fieldTests } from "./bc-fields.ts";

const NONE = "abc";
/** A red box in front of the camera, which is chosen. */
async function camera(editor: FilmEditor) {
  await editor.makeBox("Red", "#d01010");
  await editor.enter("shoot");
  await editor.chooseNamed("Camera A");
}
const switchOn = (part: string) => async (editor: FilmEditor) => {
  if (!(await editor.isTicked(`${part}: On`))) await editor.tick(`${part}: On`);
};
const most = "1000000";
/** As usual the picture stays as bright as it was, whatever is done here. */
const asItIs = async (editor: FilmEditor) => {
  const box = "Keep the brightness of the scene";
  if (await editor.isTicked(box)) await editor.tick(box);
};

test.describe("The numbers of a camera", () => {
  onlyInNew();
  const all: Field[] = [
    {
      label: "Length of the lens",
      usual: "85",
      ends: ["0.001", most],
      refused: ["0", "-5", `${most}0`, NONE, ""],
      seen: true,
    },
    { label: "How much it sees", usual: "90", refused: ["0", "180", NONE], seen: true },
    {
      label: "Aperture f/",
      usual: "1.4",
      ends: ["0.001", most],
      refused: ["0", "-1", NONE],
      seen: true,
      first: asItIs,
    },
    {
      label: "Shutter angle",
      usual: "45",
      ends: ["0.001", "360"],
      refused: ["0", "361", NONE],
      seen: true,
      first: asItIs,
    },
    {
      label: "ISO",
      usual: "3200",
      ends: ["0.001", most],
      refused: ["0", "-1", NONE],
      seen: true,
      first: asItIs,
    },
    { label: "Filter", usual: "3", ends: ["0", "60"], refused: ["-1", "61", NONE], seen: true },
    {
      label: "Brighter by",
      usual: "2",
      ends: ["-60", "60"],
      refused: ["61", "-61", NONE],
      seen: true,
    },
    { label: "Motion blur", usual: "1", ends: ["10"], refused: ["-1", "11", NONE] },
    { label: "Shutter opens", usual: "0", ends: ["-1"], refused: ["1", "-2", NONE] },
    { label: "Sharp at", usual: "2", refused: ["0", "-1", NONE] },
  ];
  fieldTests(all, camera);
});

test.describe("What carries a camera", () => {
  onlyInNew();
  const far = ["-1000000000", "1000000000"];
  const all: Field[] = [
    ...[
      ["Arm", "Arm length m", "2"],
      ["Head", "Head pan °", "20"],
      ["Head", "Head tilt °", "10"],
      ["Head", "Head roll °", "15"],
      ["Fix", "Fix x m", "1"],
      ["Fix", "Fix y m", "0.5"],
      ["Fix", "Fix z m", "1"],
      ["Fix", "Fix pan °", "15"],
      ["Fix", "Fix tilt °", "10"],
      ["Fix", "Fix roll °", "20"],
    ].map(([part = "", label = "", usual = ""]) => ({
      label,
      usual,
      ends: far,
      refused: [NONE, ""],
      seen: true,
      first: switchOn(part),
    })),
    ...[
      ["Arm swing °", "40"],
      ["Arm raise °", "30"],
    ].map(([label = "", usual = ""]) => ({
      label,
      usual,
      ends: far,
      refused: [NONE],
      seen: true,
      // An arm without a length has nothing to swing.
      first: async (editor: FilmEditor) => {
        await switchOn("Arm")(editor);
        await editor.type("Arm length m", "3");
      },
    })),
    {
      label: "Hand size % of the picture",
      usual: "3",
      refused: [NONE, "-1"],
      first: switchOn("Hand"),
    },
    { label: "Hand roll °", usual: "2", ends: ["-1"], refused: [NONE], first: switchOn("Hand") },
    { label: "Hand speed", usual: "2", refused: [NONE, "-1"], first: switchOn("Hand") },
    { label: "Hand seed", usual: "7", refused: [NONE], first: switchOn("Hand") },
  ];
  fieldTests(all, camera);

  for (const part of ["Dolly", "Arm", "Head", "Hand", "Fix"])
    test(`${part} is switched on and off`, async ({ editor }) => {
      await camera(editor);
      const was = await editor.isTicked(`${part}: On`);
      await changes(
        editor,
        `${part} on or off`,
        () => editor.tick(`${part}: On`),
        async () => expect(await editor.isTicked(`${part}: On`)).toBe(!was),
      );
    });

  test("a hand shakes the picture over time, and off it stands still", async ({ editor, look }) => {
    await camera(editor);
    await switchOn("Hand")(editor);
    await editor.type("Hand size % of the picture", "8");
    await editor.toStart();
    const first = await look("frame 0");
    // Every camera shakes in its own way, and comes by the place of its first frame now and then.
    const away = [];
    for (const frame of [24, 36, 48]) {
      await editor.goToFrame(frame);
      away.push(worst(await look(`frame ${frame}`), first));
    }
    expect(Math.max(...away), `it stands still: ${away}`).toBeGreaterThan(10);
    await editor.tick("Hand: On");
    const still = await look("frame 48, off");
    await editor.toStart();
    film.isSame(await look("frame 0, off"), still);
  });

  test("the head looks at a thing that moves, and goes on looking at it", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Red", "#d01010");
    await editor.moveOver("Red", 48, [0.15, 0.7]);
    await editor.goToFrame(48);
    const aside = film.redIsAt(await look("without the head"));
    expect(aside.x).toBeLessThan(0.35);
    await editor.enter("shoot");
    await editor.chooseNamed("Camera A");
    await changes(
      editor,
      "Look at Red",
      () => editor.pick("Look at", "Red"),
      async () => {
        const is = film.redIsAt(await look("the head looks at it"));
        expect(Math.abs(is.x - 0.5)).toBeLessThan(0.04);
        expect(Math.abs(is.y - 0.5)).toBeLessThan(0.08);
      },
    );
  });
});

test.describe("The lists of a camera", () => {
  onlyInNew();

  test("a usual lens and a usual angle, taken from the lists", async ({ editor }) => {
    await camera(editor);
    await changes(
      editor,
      "a usual lens",
      () => editor.pick("A usual one", "75 mm"),
      async () => expect(await editor.shown("Length of the lens")).toBe("75"),
    );
  });

  test("it keeps the brightness of the scene when the aperture changes", async ({
    editor,
    look,
  }) => {
    await camera(editor);
    await asItIs(editor);
    const bright = await look("f/2.8");
    await editor.type("Aperture f/", "11");
    const dark = await look("f/11");
    expect(dark.mean).toBeLessThan(bright.mean * 0.8);
    await editor.undo();
    await changes(editor, "Keep the brightness", () =>
      editor.tick("Keep the brightness of the scene"),
    );
    await editor.tick("Keep the brightness of the scene");
    const kept = await look("f/2.8, kept");
    await editor.type("Aperture f/", "11");
    expect(Math.abs((await look("f/11, kept")).mean - kept.mean)).toBeLessThan(kept.mean * 0.1);
  });

  test("a focus on a thing, and back to none", async ({ editor }) => {
    await camera(editor);
    await changes(editor, "Sharp on Red", () => editor.pick("On", "Red"));
  });

  test("a second camera where one looks from, and a camera of its own for a shot", async ({
    editor,
  }) => {
    await camera(editor);
    await changes(editor, "Place a camera here", () => editor.press("Place a camera here"));
    // Only a shot that shares its camera with another one can get its own.
    await editor.goToFrame(120);
    await editor.cutHere();
    await editor.chooseShot(2);
    await changes(
      editor,
      "A camera of its own",
      () => editor.press("A camera of its own"),
      async () => {
        const [first, second] = await editor.shots();
        expect(second?.camera).not.toBe(first?.camera);
      },
    );
  });
});
