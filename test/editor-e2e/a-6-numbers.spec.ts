import { expect, onlyIn, same, test } from "./a-app.ts";
import type { EditorA } from "./a-editor.ts";

onlyIn("new");

/** A number that can be typed: a usual one, the smallest and the largest, and what is refused. */
type Numbers = [field: string, usual: string, taken: string[], refused: string[]];
const LETTERS = "abc";
const ANGLE = (field: string): Numbers => [
  field,
  "30",
  ["-1000000", "1000000"],
  ["1e9", "-1e9", LETTERS, ""],
];
const SHARE = (field: string, usual = "0.4"): Numbers => [
  field,
  usual,
  ["0", "1"],
  ["-0.1", "1.1", LETTERS, ""],
];
const ANY = (field: string, usual = "1.5"): Numbers => [
  field,
  usual,
  ["-1000000", "1000000"],
  [LETTERS, ""],
];
const ABOVE_0 = (field: string, usual = "2"): Numbers => [
  field,
  usual,
  ["0.001", "1000000"],
  ["0", "-1", LETTERS, ""],
];
const FROM_0 = (field: string, usual = "2"): Numbers => [
  field,
  usual,
  ["0", "1000000"],
  ["-1", LETTERS, ""],
];

const ABOUT: { what: string; begin: (a: EditorA) => Promise<unknown>; numbers: Numbers[] }[] = [
  {
    what: "a box",
    begin: async (a) => {
      await a.add("Box", "Red");
      await a.chooseNamed("Red");
    },
    numbers: [
      ANY("x"),
      ANY("y"),
      ANY("z"),
      ANGLE("turn x"),
      ANGLE("turn y"),
      ANGLE("turn z"),
      ["size", "2", ["0.001", "-1", "1000000"], ["0", LETTERS, ""]],
      ANY("Precise place x"),
      ANY("Precise place y"),
      ANY("Precise place z"),
      ANGLE("Precise turn x"),
      ANGLE("Precise turn y"),
      ANGLE("Precise turn z"),
      ABOVE_0("width"),
      ABOVE_0("height"),
      ABOVE_0("depth"),
      FROM_0("round edges", "0.2"),
      ["pieces of an edge", "6", ["1", "64"], ["0", "65", LETTERS, ""]],
      ["Usual speed", "7.2", ["0.1", "1000000"], ["0", "-1", LETTERS, ""]],
      ANY("part x"),
      ANY("part y"),
      ANY("part z"),
      ANGLE("part turn x"),
      ANGLE("part turn y"),
      ANGLE("part turn z"),
      ["part size x", "2", ["-3", "0.001"], ["0", LETTERS, ""]],
      ["part size y", "2", ["-3", "0.001"], ["0", LETTERS, ""]],
      ["part size z", "2", ["-3", "0.001"], ["0", LETTERS, ""]],
      ANY("Speed of time", "0.5"),
    ],
  },
  {
    what: "a surface",
    begin: async (a) => {
      await a.add("Ball", "Red");
      await a.chooseNamed("Red");
    },
    numbers: [
      SHARE("Roughness"),
      SHARE("Metal"),
      SHARE("Coat"),
      FROM_0("Glow", "300"),
      SHARE("Opacity"),
      SHARE("base_weight"),
      SHARE("base_diffuse_roughness"),
      SHARE("base_metalness"),
      ["specular_weight", "0.4", ["0", "1", "2"], ["-0.1", LETTERS, ""]],
      SHARE("specular_roughness"),
      SHARE("specular_roughness_anisotropy"),
      ["specular_ior", "2", ["1", "3"], ["-1", LETTERS, ""]],
      SHARE("transmission_weight"),
      FROM_0("transmission_depth"),
      ["transmission_scatter_anisotropy", "0.5", ["-1", "1"], ["2", LETTERS]],
      SHARE("transmission_dispersion_scale"),
      ["transmission_dispersion_abbe_number", "30", ["20", "60"], ["-1", LETTERS]],
      SHARE("subsurface_weight"),
      FROM_0("subsurface_radius"),
      SHARE("subsurface_radius_scale red"),
      SHARE("subsurface_radius_scale green"),
      SHARE("subsurface_radius_scale blue"),
      ["subsurface_scatter_anisotropy", "0.5", ["-1", "1"], ["2", LETTERS]],
      SHARE("coat_weight"),
      SHARE("coat_roughness"),
      SHARE("coat_roughness_anisotropy"),
      ["coat_ior", "2", ["1", "3"], ["-1", LETTERS]],
      SHARE("coat_darkening"),
      SHARE("fuzz_weight"),
      SHARE("fuzz_roughness"),
      FROM_0("emission_luminance", "300"),
      SHARE("thin_film_weight"),
      FROM_0("thin_film_thickness"),
      ["thin_film_ior", "2", ["1", "3"], ["-1", LETTERS]],
      SHARE("geometry_opacity"),
      ABOVE_0("radius"),
      ["pieces around", "32", ["3", "512"], ["2", "1e9", LETTERS]],
      ["pieces up", "16", ["2", "256"], ["1", "1e9", LETTERS]],
    ],
  },
  {
    what: "a spotlight",
    begin: async (a) => {
      await a.add("Spotlight", "Spot");
      await a.chooseNamed("Spot");
    },
    numbers: [
      FROM_0("Power", "1200"),
      ABOVE_0("Temperature K", "3200"),
      FROM_0("Bulb radius", "0.1"),
      ["Cone", "30", ["1", "179"], ["-1", "1e9", LETTERS]],
      SHARE("Soft edge"),
    ],
  },
  {
    what: "the sun",
    begin: (a) => a.chooseNamed("Sun"),
    numbers: [
      FROM_0("Lux", "50000"),
      ABOVE_0("Temperature K", "5000"),
      ["Degrees wide", "2", ["0", "90"], ["-1", "91", LETTERS]],
    ],
  },
  {
    what: "a camera",
    begin: (a) => a.chooseNamed("Camera A"),
    numbers: [
      ABOVE_0("Length of the lens", "50"),
      ["How much it sees", "60", ["1", "179"], ["0", "180", LETTERS]],
      ABOVE_0("Aperture f/", "4"),
      ["Shutter angle", "90", ["1", "360"], ["-1", "361", LETTERS]],
      ABOVE_0("ISO", "400"),
      ["Filter", "2", ["0", "10"], ["-1", LETTERS]],
      ["Brighter by", "1", ["-5", "5"], ["1e9", LETTERS]],
      ["Motion blur", "1", ["0", "2"], ["-1", LETTERS]],
      ["Shutter opens", "-0.25", ["-1", "0"], ["0.1", "-1.1", LETTERS]],
      ABOVE_0("sensor width", "24"),
      ABOVE_0("sensor height", "18"),
    ],
  },
  {
    what: "a plain day",
    begin: (a) => a.goTo("place"),
    numbers: [
      FROM_0("Its sun", "50000"),
      ["Comes from the right", "1", ["-1", "0"], ["1e12", LETTERS]],
      ["from above", "1", ["0.5", "2"], ["1e12", LETTERS]],
      ["from behind", "1", ["-1", "0"], ["1e12", LETTERS]],
      ["Wide", "2", ["0.001", "90"], ["0", "91", LETTERS]],
      FROM_0("From all around", "8000"),
      ["Dark corners", "2", ["0", "10"], ["-1", "11", LETTERS]],
      ["They reach", "0.7", ["0.1", "1"], ["-1", LETTERS]],
      ["Exposure of the scene", "12", ["-60", "60"], ["-61", "61", LETTERS]],
      ["Daylight", "0.5", ["0", "60"], ["-1", "61", LETTERS, ""]],
    ],
  },
  {
    what: "a sky at an hour",
    begin: async (a) => {
      await a.goTo("place");
      await a.pick("Behind everything", "The sky at an hour");
      await expect.poll(() => a.hasField("Hour")).toBe(true);
    },
    numbers: [
      ["Hour", "18", ["0", "23", "25"], ["-1", "1e9", LETTERS]],
      ["Minute", "30", ["0", "59"], [LETTERS]],
      SHARE("Clouds"),
      ["Haze", "2", ["0", "10"], ["-1", LETTERS]],
      ["North of the equator", "60", ["-90", "90"], ["-91", "91", LETTERS]],
      ["East of Greenwich", "100", ["-180", "180"], ["1e9", LETTERS]],
      ["North is", "45", ["-180", "180"], [LETTERS]],
      ["Clocks ahead of Greenwich", "2", ["-12", "14"], ["1e9", LETTERS]],
      FROM_0("Lux without air", "60000"),
      ["Kelvins", "4000", ["1", "1000000"], ["0", "-1", LETTERS, ""]],
      ["How wide it is", "2", ["0.001", "90"], ["91", LETTERS]],
      ABOVE_0("Air gets thinner every", "6"),
      ABOVE_0("It ends", "80"),
      ABOVE_0("Dust gets thinner every", "2"),
      ABOVE_0("How large the world is", "3000"),
      FROM_0("Light at night", "0.5"),
      FROM_0("Stars", "2"),
      SHARE("Exposure looks at the sky"),
      SHARE("Through full clouds"),
    ],
  },
  {
    what: "fog",
    begin: async (a) => {
      await a.goTo("place");
      await a.toggle("Fog");
      await expect.poll(() => a.hasField("One sees")).toBe(true);
    },
    numbers: [
      ["One sees", "50", ["0.4", "100000"], ["0", "-1", LETTERS]],
      ["It begins after", "5", ["0", "100000"], ["-1", "100001", LETTERS, ""]],
      SHARE("It hides at most"),
      ["It takes from lights", "2", ["0", "1000"], ["-1", "1001", LETTERS, ""]],
      SHARE("Around the sun"),
      ["How close to it", "0.5", ["-0.9", "0.9"], ["1", LETTERS]],
    ],
  },
  {
    what: "the colors of a film",
    begin: async (a) => {
      await a.goTo("color" as "place");
      await expect.poll(() => a.hasField("Brightness")).toBe(true);
    },
    numbers: [
      ["Brightness", "1", ["-5", "5"], ["1e9", LETTERS]],
      ["Contrast", "1.2", ["0.5", "2"], ["-1", "1e9", LETTERS]],
      ["Temperature", "5000", ["2000", "12000"], ["0", LETTERS]],
      ["Tint", "20", ["-100", "100"], ["1e9", LETTERS]],
      ["Contrast turns around", "0.3", ["0.1", "1"], ["-1", LETTERS]],
    ],
  },
];

for (const { what, begin, numbers } of ABOUT)
  test.describe(`Numbers of ${what}`, () => {
    test.beforeEach(({ a }) => begin(a));
    for (const [field, usual, taken, refused] of numbers)
      test(`${field}: ${[usual, ...taken].join(", ")}, but not ${refused.map((x) => x || "nothing").join(", ")}`, async ({
        a,
      }) => {
        const old = await a.read(field);
        const before = await a.project();
        await a.write(field, usual);
        await expect.poll(() => a.read(field)).toBe(usual);
        const after = await a.project();
        expect(after, "it is in the project").not.toBe(before);
        await a.undo();
        await same(a, before);
        expect(await a.read(field), "undone").toBe(old);
        await a.redo();
        await same(a, after);
        for (const value of taken) {
          await a.write(field, value);
          expect.soft(await a.says(), `${value} is taken without a word`).toBe("");
          expect.soft(Number(await a.read(field)), `${value} stays`).toBeCloseTo(Number(value), 3);
          await a.write(field, usual);
        }
        for (const value of refused) {
          await a.write(field, value);
          expect.soft(await a.says(), `why "${value}" is refused`).not.toBe("");
          expect.soft(await a.read(field), `"${value}" does not stay`).toBe(usual);
        }
        await same(a, after, "in the end only the usual value is there");
      });
  });

test("the message about a refused number goes when the field is right again", async ({ a }) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
  await a.write("x", "1.5");
  await a.write("x", "abc");
  expect(await a.says()).not.toBe("");
  await a.write("x", "1.5");
  expect(await a.read("x")).toBe("1.5");
  // Repaired: issue 221.
  expect(await a.says()).toBe("");
});

test("Usual speed shows what was typed, also when it is small", async ({ a }) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
  await a.write("Usual speed", "0.05");
  await a.chooseNamed("Floor");
  await a.chooseNamed("Red");
  expect((await a.outline()).entities.at(-1).cruise * 3.6).toBeCloseTo(0.05, 6);
  // Repaired: issue 234.
  expect(await a.read("Usual speed")).toBe("0.05");
});
