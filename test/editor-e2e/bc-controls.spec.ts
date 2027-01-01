import { changes, covers, expect, film, known, onlyInNew, refuses, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { tone } from "./bc-files.ts";

const RED = "#d01010";
const red = async (editor: FilmEditor) => {
  await editor.makeBox("Red", RED);
  await editor.enter("place");
  await editor.chooseNamed("Red");
};

/** A hand pulls a number by its name: one step, and Escape gives it back. */
test.describe("Numbers pulled by their names", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  const fold = { part: "Where it is in Red", all: "All values" };
  const groups: [string, string[]][] = [
    ["", ["width", "height", "depth", "round edges", "pieces of an edge"]],
    ["", ["x", "y", "z", "turn x", "turn y", "turn z", "size"]],
    [fold.part, ["part x", "part y", "part z", "part turn x", "part turn y", "part turn z"]],
    [fold.part, ["part size x", "part size y", "part size z"]],
    ["", ["Roughness", "Metal", "Coat", "Glow"]],
    [
      fold.all,
      [
        "base_weight",
        "base_diffuse_roughness",
        "base_metalness",
        "specular_weight",
        "specular_roughness",
      ],
    ],
    [
      fold.all,
      [
        "specular_roughness_anisotropy",
        "specular_ior",
        "transmission_weight",
        "transmission_depth",
        "transmission_scatter_anisotropy",
      ],
    ],
    [
      fold.all,
      [
        "transmission_dispersion_scale",
        "transmission_dispersion_abbe_number",
        "subsurface_weight",
        "subsurface_radius",
      ],
    ],
    [
      fold.all,
      [
        "subsurface_radius_scale red",
        "subsurface_radius_scale green",
        "subsurface_radius_scale blue",
        "subsurface_scatter_anisotropy",
      ],
    ],
    [
      fold.all,
      ["coat_weight", "coat_roughness", "coat_roughness_anisotropy", "coat_ior", "coat_darkening"],
    ],
    [
      fold.all,
      [
        "fuzz_weight",
        "fuzz_roughness",
        "emission_luminance",
        "thin_film_weight",
        "thin_film_thickness",
        "thin_film_ior",
      ],
    ],
  ];
  for (const [folded, labels] of groups)
    test(`pulled: ${labels.join(", ")}`, async ({ editor }) => {
      await red(editor);
      if (folded) await editor.unfold(folded);
      for (const label of labels) {
        const [was, shown] = [await editor.project(), await editor.shown(label)];
        // Some are at their end already, so that they can go to one side only.
        let by = 40;
        await editor.pullNumber(label, by);
        if ((await editor.shown(label)) === shown) {
          // At its end it can only be written down, and that is a step too.
          if ((await editor.project()) !== was) await editor.undo();
          by = -40;
          await editor.pullNumber(label, by);
        }
        expect.soft((await editor.project()) !== was, `${label} is another one`).toBe(true);
        expect.soft(await editor.shown(label), `${label} shows it`).not.toBe(shown);
        await editor.undo();
        expect.soft((await editor.project()) === was, `${label}: one step back`).toBe(true);
        await editor.pullNumberAndEscape(label, by);
        expect.soft((await editor.project()) === was, `${label}: Escape`).toBe(true);
      }
    });

  test("Opacity pulled lets the picture through", async ({ editor, look }) => {
    await red(editor);
    const seen = async (name: string) => {
      await editor.chooseNothing();
      const is = await look(name);
      await editor.chooseNamed("Red");
      return is;
    };
    const before = await seen("before");
    await changes(
      editor,
      "Opacity",
      () => editor.pullNumber("Opacity", -60),
      async () => {
        film.isOther(await seen("less of it"), before);
      },
    );
  });
});

/** What a camera does from a moment on. */
test.describe("Another thing from here on", () => {
  onlyInNew();
  test.describe.configure({ timeout: 250_000 });

  for (const [level, field, value] of [
    ["Arm", "Arm length m", "2"],
    ["Head", "Head pan °", "25"],
    ["Hand", "Hand size % of the picture", "20"],
    ["Fix", "Fix pan °", "25"],
  ] as const)
    test(`${level}: added at a moment, it is another picture after it and the same before`, async ({
      editor,
      look,
    }) => {
      await editor.makeBox("Red", RED);
      await editor.enter("shoot");
      await editor.press("Hide");
      const seen = async (frame: number, name: string) => {
        await editor.chooseNothing();
        await editor.goToFrame(frame);
        return look(name);
      };
      const [early, late] = [await seen(24, "frame 24"), await seen(120, "frame 120")];
      await editor.goToFrame(72);
      await editor.chooseNamed("Camera A");
      const spans = await editor.spans(level);
      await changes(
        editor,
        "Add span",
        () => editor.addSpan(level, "1s"),
        async () => {
          expect((await editor.spans(level)).length).toBeGreaterThan(spans.length);
          expect((await editor.spans(level)).join()).toContain("00:00:01:00");
        },
      );
      // The proof took it back, and a step forward chooses the first one again.
      await editor.redo();
      expect((await editor.spans(level)).length).toBeGreaterThan(spans.length);
      await editor.chooseSpan(level, (await editor.spans(level)).length);
      await editor.type(field, value);
      film.isNearly(await seen(24, "frame 24 now"), early, "before it");
      film.isOther(await seen(120, "frame 120 now"), late, "after it");
      await editor.goToFrame(120);
      await editor.chooseNamed("Camera A");
      const many = await editor.spans(level);
      await changes(
        editor,
        "Delete span",
        () => editor.deleteSpan(level),
        async () => {
          expect((await editor.spans(level)).length).toBe(many.length - 1);
        },
      );
    });

  test("Dolly: from here on it stays in one place, although its way goes on", async ({
    editor,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("shoot");
    await editor.chooseNamed("Camera A");
    await editor.goToFrame(48);
    await editor.pickOf("Dolly", "From here on", "Stays in one place");
    await changes(
      editor,
      "Add span",
      () => editor.addSpan("Dolly", "0.5s"),
      async () => {
        expect((await editor.spans("Dolly")).join()).toContain("stay");
      },
    );
    await refuses(editor, "a length that is no time", () => editor.addSpan("Dolly", "abc"));
  });

  test("Head: from here on it looks at Red", async ({ editor, look }) => {
    await editor.makeBox("Red", RED);
    await editor.putAt("Red", "x", "1.5");
    await editor.enter("shoot");
    await editor.press("Hide");
    await editor.goToFrame(48);
    await editor.chooseNamed("Camera A");
    await editor.pickOf("Head", "From here on", "Red");
    await changes(
      editor,
      "Add span",
      () => editor.addSpan("Head", "0.5s"),
      async () => {
        await editor.chooseNothing();
        await editor.goToFrame(24);
        const before = film.redIsAt(await look("frame 24")).x;
        await editor.goToFrame(96);
        const after = film.redIsAt(await look("frame 96")).x;
        expect(before).toBeGreaterThan(0.55);
        expect(after).toBeCloseTo(0.5, 1);
        await editor.goToFrame(48);
        await editor.chooseNamed("Camera A");
      },
    );
  });
});

test.describe("Data that only commands know", () => {
  onlyInNew();
  const id = "da_01kdvdna0ae00800000000000a";
  const none = "a".repeat(64);

  test("made from a file that is there, its pieces changed, and deleted", async ({ editor }) => {
    covers("data.create");
    covers("data.swap");
    covers("data.delete");
    const file = tone("tone.wav", 1, 0.25, 440);
    await editor.addSound(file, 0);
    const hash = await editor.fileOfSound("tone");
    const piece = { hash, bytes: file.bytes.length, full: file.bytes.length };
    const about = { id, name: "Mine", mime: "audio/wav", item: 1, word: 1 };
    const does = async (name: string, args: object) =>
      JSON.stringify(await editor.command(name, args));
    for (const [what, name, args] of [
      ["no data", "data.swap", { data: id, swaps: [{ index: 0, to: piece }] }],
      ["no data", "data.delete", { data: id }],
    ] as const) {
      const was = await editor.project();
      expect(await does(name, args), `${name}: ${what}`).not.toMatch(/Done|^"da_/);
      expect((await editor.project()) === was, `${name}: ${what} changes nothing`).toBe(true);
    }
    await changes(
      editor,
      "data.create",
      async () => void (await does("data.create", { ...about, parts: [piece] })),
    );
    await editor.redo();
    await changes(
      editor,
      "data.swap",
      async () => void (await does("data.swap", { data: id, swaps: [{ index: 1, to: piece }] })),
    );
    await editor.redo();
    await changes(
      editor,
      "data.delete",
      async () => void (await does("data.delete", { data: id })),
    );
  });

  test("a piece whose file is not there is refused", async ({ editor }) => {
    const was = await editor.project();
    const said = JSON.stringify(
      await editor.command("data.create", {
        id,
        name: "Mine",
        parts: [{ hash: none, bytes: 5, full: 5 }],
      }),
    );
    expect(said, "the control: the command was understood").not.toMatch(/missing|should be/);
    known(240);
    expect((await editor.project()) === was, said).toBe(true);
  });
});
