import { changes, expect, film, onlyInNew, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { fieldTests } from "./bc-fields.ts";
import { sizeOfPng } from "./bc-files.ts";

const RED = "#d01010";
async function colors(editor: FilmEditor) {
  await editor.makeBox("Red", RED);
  await editor.enter("color");
}

test.describe("The color of a film", () => {
  onlyInNew();
  test.describe.configure({ timeout: 180_000 });
  const none = ["abc", ""];
  fieldTests(
    [
      {
        label: "Brightness",
        usual: "1",
        seen: true,
        refused: [...none, "21", "-21"],
        ends: ["-20", "20"],
      },
      {
        label: "Contrast",
        usual: "1.5",
        seen: true,
        refused: [...none, "-1", "11"],
        ends: ["0", "10"],
      },
      {
        label: "Temperature",
        usual: "3200",
        seen: true,
        refused: [...none, "999", "1000001"],
        ends: ["1000", "1000000"],
      },
      {
        label: "Tint",
        usual: "80",
        seen: true,
        refused: [...none, "151", "-151"],
        ends: ["-150", "150"],
      },
      {
        label: "Contrast turns around",
        usual: "0.5",
        refused: [...none, "0", "-1", "10001"],
        ends: ["0.0001", "10000"],
      },
    ],
    colors,
  );

  for (const [label, to] of [
    ["Brightness", 0.8],
    ["Contrast", 0.8],
    ["Temperature", 0.1],
    ["Tint", 0.9],
  ] as const)
    test(`the slider of ${label}, in one step`, async ({ editor, look }) => {
      await colors(editor);
      const [was, before] = [await editor.shown(label), await look("before")];
      await changes(
        editor,
        `slider ${label}`,
        () => editor.slide(`${label} slider`, to),
        async () => {
          expect(await editor.shown(label)).not.toBe(was);
          film.isOther(await look("after"), before);
        },
      );
    });

  test("each color transform makes another picture, and undo the old one", async ({
    editor,
    look,
  }) => {
    await colors(editor);
    const names = await editor.choices("Color transform");
    expect(names.length).toBeGreaterThan(1);
    const before = await look("the usual one");
    const usual = await editor.chosen("Color transform");
    for (const name of names.filter((one) => one !== usual))
      await changes(
        editor,
        name,
        () => editor.pick("Color transform", name),
        async () => {
          const is = await look(name);
          expect(is.spread, name).toBeGreaterThan(4);
          film.isOther(is, before, name);
        },
      );
    film.isSame(await look("the usual one again"), before);
  });

  test("Pull in colors that are too strong, on and off", async ({ editor }) => {
    await colors(editor);
    const box = "Pull in colors that are too strong";
    const was = await editor.isTicked(box);
    await changes(
      editor,
      box,
      () => editor.tick(box),
      async () => expect(await editor.isTicked(box)).toBe(!was),
    );
  });

  test("the exported picture has the same colors as the one on the page", async ({
    editor,
    look,
    lookAtFile,
  }) => {
    await colors(editor);
    await editor.type("Brightness", "0.7");
    await editor.type("Contrast", "1.4");
    await editor.type("Temperature", "4000");
    await editor.type("Tint", "30");
    await editor.drawBest();
    const seen = await look("on the page");
    const [file] = await editor.exportPictures({ from: 0, to: 0 });
    if (!file) throw new Error("no file");
    expect(sizeOfPng(file)).toEqual([1920, 1080]);
    film.isSame(await lookAtFile(file), seen, "the exported picture");
    await editor.undo();
    film.isOther(await look("with another tint"), seen);
  });

  test("the look stays after a reload", async ({ editor, look }) => {
    await colors(editor);
    await editor.type("Contrast", "1.6");
    const was = await look("before");
    await editor.reload();
    await editor.enter("color");
    expect(await editor.shown("Contrast")).toBe("1.6");
    film.isSame(await look("after the reload"), was);
  });
});
