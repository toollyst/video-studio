import { afterEach, expect, test, vi } from "vitest";
import type { Lists, Outline } from "../src/bridge/messages.ts";
import { KEYS, keyOf, shortcut } from "../src/keys.ts";
import { camerasIn, numbered, shotAt } from "../src/names.ts";

const element = (tagName: string, more = {}) => ({ tagName, dataset: {}, type: "", ...more });

afterEach(() => vi.unstubAllGlobals());

/** What a key means that is written as `Ctrl+Alt+code key`. */
function press(keys: string, platform = "Linux", target: object = element("MAIN"), more = {}) {
  vi.stubGlobal("navigator", { platform });
  const [chord = "", key] = keys.split(" ");
  const held = chord.split("+");
  const code = held.pop();
  const [ctrlKey, metaKey] = [held.includes("Ctrl"), held.includes("Meta")];
  const [altKey, shiftKey] = [held.includes("Alt"), held.includes("Shift")];
  const getModifierState = (name: string) => held.includes(name);
  const event = { key, code, ctrlKey, metaKey, altKey, shiftKey, getModifierState, target };
  const { does, camera = "" } = shortcut({ ...event, ...more } as never) ?? {};
  return does && `${does}${camera}`;
}

test("a key means the same on every keyboard", () => {
  for (const [keys, platform, does] of [
    ["Digit1 1", "Linux", "shot.cutTo1"],
    ["Shift+KeyP P", "Linux", "motion.setPointAt"],
    ["KeyP p", "Linux", "motion.drawPath"],
    ["Ctrl+KeyP p", "Linux", undefined],
    ["KeyN n", "Linux", "view.setSnap"],
    ["KeyG g", "Linux", "placement.pin"],
    ["Shift+KeyG G", "Linux", "placement.pinOthers"],
    ["Digit2 é", "Win32", "shot.cutTo2"],
    ["Alt+Digit9 9", "Linux", "shot.setCamera9"],
    ["Alt+Digit1 ¡", "MacIntel", "shot.setCamera1"],
    ["Numpad3 3", "Linux", "shot.cutTo3"],
    ["Numpad3 PageDown", "Linux", undefined],
    ["Alt+Numpad3 3", "Win32", undefined],
    ["Digit0 0", "Linux", undefined],
    ["Shift+Digit1 !", "Linux", undefined],
    ["Ctrl+Digit1 1", "Linux", undefined],
    ["AltGraph+Digit2 @", "Win32", undefined],
    ["Ctrl+KeyB b", "Linux", "shot.split"],
    ["Ctrl+KeyD d", "Linux", "placement.duplicate"],
    ["Meta+KeyD d", "MacIntel", "placement.duplicate"],
    ["Ctrl+KeyD ㅇ", "Linux", "placement.duplicate"],
    ["Meta+KeyB b", "MacIntel", "shot.split"],
    ["Ctrl+KeyB b", "MacIntel", undefined],
    ["Ctrl+KeyB ㅠ", "Linux", "shot.split"],
    ["KeyB ㅠ", "Linux", "view.tool"],
    ["KeyN b", "Linux", "view.tool"],
    ["KeyB x", "Linux", undefined],
    ["Shift+KeyB B", "Linux", undefined],
    ["Delete Delete", "Linux", "shot.delete"],
    ["Backspace Backspace", "MacIntel", "shot.delete"],
    ["Ctrl+Delete Delete", "Linux", undefined],
    ["Space ", "Linux", "play.toggle"],
    ["Ctrl+KeyZ z", "Linux", "history.undo"],
    ["Ctrl+Shift+KeyZ Z", "Linux", "history.redo"],
    ["Meta+Alt+KeyZ Ω", "MacIntel", "history.undoThis"],
  ] as const) {
    expect(press(keys, platform), `${keys} ${platform}`).toBe(does);
  }
});

test("every key that is told is one that is heard, and the other way round", () => {
  const heard = Object.entries(KEYS).map(([name, keys]) => {
    const how = keys
      .replace("1–9", "Digit7 7")
      .replace(/\b[A-Z]$/, (key) => `Key${key} ${key}`)
      .replace("Space", "Space  ")
      .replace(/^(Delete|F1)$/, "$1 $1");
    // The same key stands for all four.
    const does = name.replace(/audio.deleteClip|shot.join|motion.deletePoints/, "shot.delete");
    expect(press(how), keys).toBe(does + (keys.includes("9") ? "7" : ""));
    return does;
  });
  expect(new Set(heard).size).toBe(Object.keys(KEYS).length - 3);
  const typed = element("INPUT", { type: "text" });
  expect(press("Ctrl+KeyK k", "Linux", typed)).toBe("find.open");
  expect(press("F1 F1", "Linux", typed)).toBe("help.show");
  expect(press("Ctrl+KeyK k", "Linux", typed, { keyCode: 229 })).toBeUndefined();
  vi.stubGlobal("navigator", { platform: "MacIntel" });
  const mac = (["history.undoThis", "help.show", "view.look"] as const).map(keyOf);
  expect(mac).toEqual(["⌘+⌥+Z", "Fn F1", undefined]);
});

test("where somebody writes, letters and numbers stay what they are", () => {
  const typed = element("INPUT", { type: "number" });
  const slider = element("INPUT", { type: "range" });
  const written = element("P", { isContentEditable: true });
  for (const keys of ["Digit1 1", "Alt+Digit1 1", "KeyB b", "Ctrl+KeyB b", "Delete Delete"]) {
    for (const target of [typed, element("TEXTAREA"), written]) {
      expect(press(keys, "Linux", target), keys).toBeUndefined();
    }
    expect(press(keys, "Linux", slider), keys).toBeDefined();
    expect(press(keys, "Linux", slider, { isComposing: true }), keys).toBeUndefined();
  }
  expect(press("Ctrl+KeyZ z", "Linux", typed)).toBe("history.undo");
});

test("a camera is counted in its scene, and a frame is in the shot that begins last", () => {
  const shot = (id: string, frames: number, off = false, film = "f") =>
    ({ id, film, off, length: frames * 29_400_000 }) as Lists["shots"][number];
  const film = { id: "f", fps: [24, 1] } as Lists["films"][number];
  const placement = (id: string, entity: string, scene = "s") =>
    ({ id, entity, scene, label: entity === "c" ? null : id }) as Lists["placements"][number];
  const outline = {
    entities: ["b", "c", "d"].map((id) => ({
      id,
      kind: id === "b" ? "shape" : "camera",
      name: id,
    })),
    placements: [
      placement("1", "c", "other"),
      placement("2", "d"),
      placement("3", "b"),
      placement("4", "c"),
    ],
    shots: [
      shot("a", 10),
      shot("off", 5, true),
      shot("other", 5, false, "g"),
      shot("short", 0.3),
      shot("b", 10.7),
    ],
  } as Outline;
  expect(numbered(outline, camerasIn(outline, "s"))).toEqual([
    ["2", "1 2"],
    ["4", "2 c"],
  ]);
  const at = [0, 9, 10, 20, 99].map((n) => shotAt(outline, film, n)?.id);
  expect(at).toEqual(["a", "a", "b", "b", "b"]);
  expect(shotAt({ ...outline, shots: [] }, film, 0)).toBeUndefined();
});
