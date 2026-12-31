import { beforeEach, expect, test, vi } from "vitest";
import type { Level } from "../src/bridge/messages.ts";

const kept = new Map<string, string>();
vi.stubGlobal("localStorage", {
  getItem: (name: string) => kept.get(name) ?? null,
  setItem: (name: string, is: string) => void kept.set(name, is),
  removeItem: (name: string) => void kept.delete(name),
});

/** As somebody has it who opens the page. */
async function opened() {
  vi.resetModules();
  return import("../src/defaults/defaults.ts");
}
type Json = import("../src/defaults/defaults.ts").Json;

beforeEach(() => kept.clear());

test("what the app brings is right by its own rules", async () => {
  const { APP, wrongDefaults } = await opened();
  expect(wrongDefaults(APP)).toBeUndefined();
});

test("every value of every file is looked at", async () => {
  const { APP, at, canMiss, isAny, isGroup, isOpen, withDefault, wrongDefaults } = await opened();
  let looked = 0;
  const walk = (path: string, is: Json | undefined) => {
    if (isGroup(is) && !isAny(path)) {
      for (const [name, one] of Object.entries(is)) walk(path ? `${path}/${name}` : name, one);
      return;
    }
    looked++;
    expect(at(APP as unknown as Json, path), path).toEqual(is);
    // Nothing of another kind can stand there. Gone can only be what others miss too, and names.
    const other = typeof is === "string" ? 5 : "five";
    expect(wrongDefaults(withDefault(path, other)), path).toBeTypeOf("string");
    if (!canMiss(path) && !isOpen(path.slice(0, path.lastIndexOf("/")))) {
      expect(wrongDefaults(withDefault(path, undefined)), path).toBeTypeOf("string");
    }
  };
  walk("", APP as unknown as Json);
  expect(looked).toBeGreaterThan(150);
});

test("only what is different is kept, and what the app has anew comes to that", async () => {
  const first = await opened();
  const { APP, defaults, keepDefaults, withDefault } = first;
  keepDefaults(withDefault("new/fog/density", 0.5));
  const { fast } = APP.quality.sets;
  keepDefaults(withDefault("quality/sets/draft", { ...fast, points: 0.25 }));
  keepDefaults(withDefault("library/categories/title", undefined));
  expect(JSON.parse(kept.get("kopfkino.defaults") ?? "")).toEqual({
    new: { fog: { density: 0.5 } },
    quality: { sets: { draft: { ...fast, points: 0.25 } } },
    library: { categories: { title: null } },
  });
  const again = await opened();
  expect(again.defaults.value).toEqual(defaults.value);
  expect(again.defaults.value).not.toEqual(APP);
  again.keepDefaults(again.APP);
  expect(kept.size).toBe(0);
});

test("what was kept and cannot be used any more does not stop the page", async () => {
  for (const text of ["", "[]", "{", '{"new":5}', '{"nobody":{"a":1}}', '{"new":{"fog":null}}']) {
    kept.set("kopfkino.defaults", text);
    const { APP, defaults } = await opened();
    expect(defaults.value, text).toEqual(APP);
  }
});

test("a file from a time when the app had less is taken with what is new", async () => {
  const { APP, asToday, withNames, wrongDefaults } = await opened();
  const { films, film, filmWithoutCard, ...old } = APP.quality;
  const { pictures, ...draft } = films.draft as Level;
  const was = withNames({ quality: { ...old, files: { ...draft, ways: 7 } } } as unknown as {
    quality: Json;
  });
  const quality = asToday("quality", was.quality as Json);
  // Those that have a name since are there too.
  expect(quality).toMatchObject({ film: "Mine", films: { ...films, Mine: { ways: 7, pictures } } });
  const { hand, ...marks } = APP.marks;
  const { stands, ...less } = hand;
  const now = asToday("marks", { ...marks, hand: { ...less, reach: 0.5 } } as unknown as Json);
  expect(now).toEqual({ ...APP.marks, hand: { ...hand, reach: 0.5 } });
  // Whoever has only one size has no others by that.
  const { small, ...sizes } = APP.files.sizes;
  const files = asToday("files", { ...APP.files, sizes } as unknown as Json);
  expect(files).toEqual({ ...APP.files, sizes });
  const all = { ...APP, quality, marks: now, files };
  expect(wrongDefaults({ ...all, files: APP.files } as unknown as typeof APP)).toBeUndefined();
  expect([film, filmWithoutCard, stands, small]).not.toContain(undefined);
});

test("one that cannot be used any more takes no other one with it", async () => {
  const draft = { points: 0.25, samples: 1, ways: 0, pictures: 1 };
  const own = {
    files: { codec: "", shorter: [360] },
    quality: { screen: "draft", sets: { own: draft, draft } },
  };
  kept.set("kopfkino.defaults", JSON.stringify(own));
  const { APP, defaults } = await opened();
  const { files, quality } = defaults.value;
  expect([files.codec, files.shorter]).toEqual([APP.files.codec, [360]]);
  expect(quality.screen).toBe("draft");
  expect(Object.keys(quality.sets)).toEqual([...Object.keys(APP.quality.sets), "draft"]);
  // It is from before some of these numbers were there.
  const { within, shadows, soft, lamps, faint } = APP.quality.sets.fast as Level;
  const { blur, widest, streaks, longest } = Object.values(APP.quality.sets)[0] ?? {};
  const anew = { within, shadows, soft, lamps, faint, blur, widest, streaks, longest };
  expect(quality.sets.draft).toEqual({ ...draft, ...anew });
});

test("files are made as before for whoever changed how they are, before that had a name", async () => {
  kept.set("kopfkino.defaults", '{"quality":{"files":{"ways":7},"screen":"fast"}}');
  const { APP, defaults } = await opened();
  const { quality } = defaults.value;
  const Mine = { ...APP.quality.films.draft, ways: 7 };
  expect(quality.films).toEqual({ ...APP.quality.films, Mine });
  expect([quality.film, quality.filmWithoutCard, quality.screen]).toEqual(["Mine", "Mine", "fast"]);
});

test("what another window changed is there before this one changes anything", async () => {
  const [one, other] = [await opened(), await opened()];
  one.keepDefaults(one.withDefault("new/fog/density", 0.05));
  expect(other.hearOthers()).toBe(true);
  expect(other.hearOthers()).toBe(false);
  other.keepDefaults(other.withDefault("new/fog/falloff", 33));
  expect(one.hearOthers()).toBe(true);
  for (const { defaults } of [one, other, await opened()]) {
    expect(defaults.value.new.fog).toEqual({ density: 0.05, dims: 1, falloff: 33 });
  }
});

test("what no file can be made with is refused", async () => {
  const { wrongDefaults, withDefault, APP } = await opened();
  const draft = { ...APP.quality.sets.fast };
  for (const [path, is, why] of [
    ["files/sizes/normal/bits", 1e300, "1000"],
    ["files/codec", "", "H.264"],
    ["files/sound", "MP2", "FLAC"],
    ["quality/sets/own", draft, "in no set"],
    ["files/sizes/own", { bits: 1, noise: 1, coarse: 1 }, "in no set"],
    ["quality/sets/Best ", draft, "ends with a space"],
    ["quality/sets/Best", draft, "look the same"],
    ["worlds/mine", { ...(APP.worlds.earth as object) }, "look the same"],
    ["worlds/mine", { ...(APP.worlds.earth as object), label: "earth " }, "look the same"],
    ["worlds/mine", { ...(APP.worlds.earth as object), label: "EARTH" }, "look the same"],
    ["worlds/mine", { ...(APP.worlds.earth as object), label: "TWO Suns" }, "look the same"],
    ["worlds/mars/says", 5, "is a text"],
  ] as const) {
    expect(wrongDefaults(withDefault(path, is)), path).toContain(why);
  }
});

test("a name that something needs cannot go", async () => {
  const { wrongDefaults, withDefault, APP } = await opened();
  const { screen } = APP.quality;
  expect(wrongDefaults(withDefault(`quality/sets/${screen}`, undefined))).toContain(screen);
  expect(wrongDefaults(withDefault("files/size", "nobody"))).toContain("nobody");
  expect(wrongDefaults(withDefault("editor/lenses", [0]))).toContain("more than 0");
  expect(wrongDefaults(withDefault("editor/lenses", []))).toBeUndefined();
  expect(wrongDefaults(withDefault("editor/ratios", ["wide"]))).toContain("16:9");
});

test("what the page cannot do is refused", async () => {
  const { wrongDefaults, withDefault } = await opened();
  const wrong = { "ghosts/count": 11, "ghosts/every": 0, "snap/grid": -1, "aside/tilt": 90 };
  for (const [name, is] of Object.entries(wrong)) {
    expect(wrongDefaults(withDefault(`editor/${name}`, is))).toContain(`"editor/${name}"`);
  }
});
