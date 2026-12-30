import { TABLE, type When } from "@kopfkino/api/table";
import { afterEach, expect, test, vi } from "vitest";
import { type Facts, WHY, why } from "../src/does.ts";
import { find, rowsNow, rowsOf } from "../src/find/find.ts";
import { did, recent } from "../src/find/recent.ts";
import synonyms from "../src/find/synonyms.json";
import { hangulAt } from "../src/hangul.ts";

/** Everything is so, except for these. */
const without = (...words: When[]) =>
  Object.fromEntries(Object.keys(WHY).map((is) => [is, !words.includes(is as When)])) as Facts;
/** The first lines that are found. */
const first = (query: string, count: number) =>
  find(rowsNow(), query, without(), [])
    .slice(0, count)
    .map(({ row }) => row);
const names = (query: string) => first(query, 3).map(({ way }) => way.name);
const titles = (query: string) => first(query, 5).map(({ title }) => title.ko);

test("everything is found by its titles and its name", () => {
  for (const { name, title } of TABLE) {
    for (const text of [title.en, title.ko, name]) expect(names(text), text).toContain(name);
  }
  for (const { title, way } of rowsNow().filter(({ way }) => way.title)) {
    for (const text of [title.en, title.ko]) expect(first(text, 1)[0]?.way, text).toBe(way);
  }
});

test("the words of other programs lead to ours", () => {
  const words = {
    "motion.setPointAt": "keyframe 키프레임",
    "motion.drawPath": "spline waypoint 스플라인",
    "placement.pin": "잠그기 freeze",
    "placement.unpin": "unlock",
    "placement.setShow": "visibility eye 숨김",
    "view.onlyInShot": "outliner filter 거르기",
    "view.setArrows": "gizmo 기즈모 손잡이",
    "view.setSnap": "magnet align 자석 격자",
    "view.quality": "viewport 뷰포트",
    "entity.create": "object 오브젝트 actor",
    "placement.drop": "instance 인스턴스",
    "shot.split": "razor blade 레이저",
    "shot.add": "클립",
    "audio.addClip": "clip",
    "film.create": "sequence 시퀀스 composition",
    "film.setFormat": "fps resolution 해상도",
    "export.video": "render 렌더",
    "entity.setMaterial": "material 머티리얼",
    "placement.move": "translate",
    "scene.setSky": "skybox",
    "play.seek": "playhead",
    "view.look": "orbit",
    "room.enter": "workspace",
    "shot.cutTo": "multicam",
    "picture.save": "screenshot",
    "view.nextLens": "focal 화각",
    "view.setGuides": "thirds letterbox",
  };
  const each = Object.entries(words).flatMap(([name, all]) =>
    all.split(" ").map((word) => [name, word] as const),
  );
  expect(each).toHaveLength(54);
  for (const [name, word] of each) expect(names(word), word).toContain(name);
  for (const ours of Object.values(synonyms).flat()) expect(names(ours), ours).not.toEqual([]);
});

test("a consonant stands for every syllable that begins with it", () => {
  for (const query of ["ㅅㅈ", "상ㅈ", "사", "상자ㅁㄷㄱ"]) {
    expect(titles(query), query).toContain("상자 만들기");
  }
  expect(titles("ㄷㄷㄹㄱ")).toContain("되돌리기");
  expect(titles("ㅅㅈㄹㄱ")).toContain("샷 자르기");
  expect(titles("ㅍㄹㅇㄹ")).toContain("프레임률 바꾸기");
  expect(titles("ㅋㅋㅋ")).toEqual([]);
  // What a keyboard puts together is the same as one after the other.
  const syllable = (initial: string) =>
    String.fromCharCode(0xac00 + "ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ".indexOf(initial) * 588);
  for (const all of "ㄳㄱㅅ ㄵㄴㅈ ㄶㄴㅎ ㄺㄹㄱ ㄻㄹㅁ ㄼㄹㅂ ㄽㄹㅅ ㄾㄹㅌ ㄿㄹㅍ ㅀㄹㅎ ㅄㅂㅅ".split(
    " ",
  )) {
    const [one = "", ...two] = all;
    const text = `나${two.map(syllable).join("")}`;
    expect([hangulAt(text, one), hangulAt(text, two.join(""))], one).toEqual([1, 1]);
  }
  for (const [text, query, at] of [
    ["옮기기", "옴", -1],
    ["오면", "옴", 0],
    ["달고", "닭", 0],
    ["a.b", ".", 1],
    ["ab", ".", -1],
  ] as const) {
    expect(hangulAt(text, query), `${query} in ${text}`).toBe(at);
  }
});

test("the best comes first, then what can be done, what was done last, and what is short", () => {
  const facts = without("later");
  const order = (query: string, recent: string[] = []) =>
    find(rowsNow(), query, facts, recent).map(({ row }) => row.id);
  expect(order("", ["history.undo", "entity.create Make a box", "gone"]).slice(0, 2)).toEqual([
    "history.undo",
    "entity.create Make a box",
  ]);
  expect(order("").slice(-2).sort()).toEqual(["calc.run", "picture.save"]);
  expect(order("make").indexOf("film.create")).toBeGreaterThan(0);
  expect(order("make", ["film.create"])[0]).toBe("film.create");
  // It is the shortest of all that fit equally well, but it cannot be done.
  expect(order("picture").at(-1)).toBe("picture.save");
  // The first in the table is another one, but "Delete data" is the shortest.
  expect(order("delete")[0]).toBe("data.delete");
  // With its whole name even what cannot be done is the first, together with why.
  const [one] = find(rowsNow(), "Save the picture", facts, []);
  expect(one).toMatchObject({ row: { id: "picture.save" }, no: "Not here yet" });
});

test("what was done last is remembered, also when something else stands there", () => {
  const kept = new Map<string, string>();
  const localStorage = {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, text: string) => kept.set(key, text),
  };
  vi.stubGlobal("localStorage", localStorage);
  for (let n = 0; n < 30; n++) did(`${n % 25}`);
  expect(recent()).toHaveLength(20);
  expect(recent().slice(0, 6)).toEqual(["4", "3", "2", "1", "0", "24"]);
  for (const text of ["{", "7", '{"a":1}']) {
    kept.set("kopfkino.recent", text);
    expect(recent()).toEqual([]);
  }
});
afterEach(() => vi.unstubAllGlobals());

test("only what a button needs decides whether it can be pressed", () => {
  // A cut to a scene without a camera is nothing new for the others.
  expect(why("shot.delete", without("camera", "scene"))).toBeUndefined();
  expect(why("shot.cutTo", without("camera"))).toBe(WHY.camera);
  expect(why("entity.setBody", without("shape", "entity"))).toBe(WHY.entity);
  // What is given does not have to be chosen.
  expect(why("placement.delete", without("placement"))).toBe(WHY.placement);
  expect(why("placement.delete", without("placement"), { placement: "pl_1" })).toBeUndefined();
});

test("two thousand lines are gone through before the next frame", () => {
  const words =
    "샷 카메라 자르기 바꾸기 만들기 하늘 빛 shot camera cut change make sky light".split(" ");
  const some = (n: number, from: number) =>
    [n, n * 7, n * 13].map((x) => words[from + (x % 7)]).join(" ");
  const table = Array.from({ length: 2000 }, (_, n) => {
    const title = { ko: `${some(n, 0)} ${n}`, en: `${some(n, 7)} ${n}` };
    return { ...TABLE[0], name: `made.up${n}`, title };
  });
  const rows = rowsOf(table as never, []);
  const typed =
    "카메라 바꾸기|camera|ㅋㅁㄹ|make sky|샷 만|zzzz|keyframe|빛 하늘|ㅅ ㄱ|cut 12".split("|");
  const queries = typed.flatMap((text) => [...text].map((_, at) => text.slice(0, at + 1)));
  const [facts, times]: [Facts, number[]] = [without(), []];
  for (let n = 0; n < 220 + queries.length; n++) {
    // What it takes itself, however busy the computer is with something else.
    const before = process.cpuUsage();
    find(rows, queries[n % queries.length] ?? "", facts, []);
    const { user, system } = process.cpuUsage(before);
    if (n >= 20) times.push((user + system) / 1000);
  }
  times.sort((a, b) => a - b);
  expect(times[Math.floor(times.length * 0.95)]).toBeLessThanOrEqual(8);
});
