import { afterEach, expect, test, vi } from "vitest";
import type { Lists, Outline } from "../src/bridge/messages.ts";
import { KEYS, keyOf, shortcut, trimKey } from "../src/keys.ts";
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
    ["Shift+KeyZ Z", "Linux", "view.setTimeline"],
    ["KeyG g", "Linux", "placement.pin"],
    ["BracketRight ]", "Linux", "view.nextLens"],
    ["BracketLeft ü", "Linux", "view.nextLens"],
    ["BracketLeft x", "Linux", undefined],
    ["Ctrl+BracketLeft [", "Linux", undefined],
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
    ["Ctrl+KeyG g", "Linux", "entity.groupFrom"],
    ["Meta+KeyG g", "MacIntel", "entity.groupFrom"],
    ["Ctrl+Shift+KeyG G", "Linux", "placement.ungroup"],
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
    ["KeyW w", "Linux", "shot.insert"],
    ["KeyE ㄷ", "Linux", "shot.insert"],
    ["Shift+KeyR R", "Linux", "shot.replace"],
    ["Ctrl+Shift+KeyR R", "Linux", undefined],
    ["Ctrl+KeyZ z", "Linux", "history.undo"],
    ["Ctrl+Shift+KeyZ Z", "Linux", "history.redo"],
    ["Meta+Alt+KeyZ Ω", "MacIntel", "history.undoThis"],
  ] as const) {
    expect(press(keys, platform), `${keys} ${platform}`).toBe(does);
  }
});

test("every key that is told is one that is heard, and the other way round", () => {
  // Those of trimming are heard only then, and have a test of their own.
  const its = Object.entries(KEYS).filter(([name]) => !/^trim\.(?!start)/.test(name));
  const heard = its.map(([name, keys]) => {
    const how = keys
      .replace(/(?<=[^+]) .*/, "")
      .replace("1–9", "Digit7 7")
      .replace("←", "ArrowLeft ArrowLeft")
      .replace("↑", "ArrowUp ArrowUp")
      .replace("[", "BracketLeft [")
      .replace(/\b[A-Z]$/, (key) => `Key${key} ${key}`)
      .replace("Space", "Space  ")
      .replace(/^(Delete|F1|Home|End)$/, "$1 $1");
    // The same key stands for all five, and another one for two.
    const does = name
      .replace(/audio.deleteClip|marker.delete|shot.join|motion.deletePoints/, "shot.delete")
      .replace("shot.overwrite", "placement.toGround");
    expect(press(how), keys).toBe(does + (keys.includes("9") ? "7" : ""));
    return does;
  });
  expect(new Set(heard).size).toBe(its.length - 5);
  const typed = element("INPUT", { type: "text" });
  expect(press("Ctrl+KeyK k", "Linux", typed)).toBe("find.open");
  expect(press("Ctrl+KeyF f", "Linux", typed)).toBe("find.things");
  expect(press("F1 F1", "Linux", typed)).toBe("help.show");
  expect(press("Ctrl+KeyK k", "Linux", typed, { keyCode: 229 })).toBeUndefined();
  vi.stubGlobal("navigator", { platform: "MacIntel" });
  const mac = (["history.undoThis", "help.show", "view.look"] as const).map(keyOf);
  expect(mac).toEqual(["⌘+⌥+Z", "Fn F1", undefined]);
});

test("while somebody trims, some keys do something else, but not where one writes", () => {
  vi.stubGlobal("navigator", { platform: "Linux" });
  const hear = (chord: string, key: string, target: object = element("MAIN"), more = {}) => {
    const held = chord.split("+");
    const code = held.pop();
    const [ctrlKey, altKey, shiftKey] = ["Ctrl", "Alt", "Shift"].map((one) => held.includes(one));
    const getModifierState = (name: string) => held.includes(name);
    const event = { key, code, ctrlKey, metaKey: false, altKey, shiftKey, getModifierState };
    return trimKey({ ...event, target, ...more } as never);
  };
  const [front, back, both] = ["front", "back", "both"].map((side) => ({
    does: "trim.side",
    side,
  }));
  for (const [chord, key, means] of [
    ["ArrowUp", "ArrowUp", { does: "trim.go", way: -1 }],
    ["ArrowDown", "ArrowDown", { does: "trim.go", way: 1 }],
    ["BracketLeft", "[", front],
    ["BracketLeft", "ü", front],
    ["BracketRight", "]", back],
    ["Backslash", "\\", both],
    ["Backslash", "₩", both],
    ["Comma", ",", { does: "trim.by", way: -1, far: false }],
    ["Period", ".", { does: "trim.by", way: 1, far: false }],
    ["Shift+Comma", "<", { does: "trim.by", way: -1, far: true }],
    ["Shift+Period", ":", { does: "trim.by", way: 1, far: true }],
    ["Shift+Equal", "+", { does: "type" }],
    ["NumpadAdd", "+", { does: "type" }],
    ["Minus", "-", { does: "type" }],
    ["Slash", "/", { does: "trim.around" }],
    ["Shift+Digit7", "/", { does: "trim.around" }],
    ["KeyJ", "j", { does: "play.shuttle", way: -1 }],
    ["KeyK", "ㅏ", { does: "play.shuttle", way: 0 }],
    ["KeyL", "l", { does: "play.shuttle", way: 1 }],
    ["Escape", "Escape", { does: "end" }],
    ["Ctrl+Comma", ",", undefined],
    ["AltGraph+Period", "…", undefined],
    ["ArrowLeft", "ArrowLeft", undefined],
    ["KeyT", "t", undefined],
    ["Ctrl+KeyZ", "z", undefined],
  ] as const) {
    expect(hear(chord, key), `${chord} ${key}`).toEqual(means);
  }
  const typed = element("INPUT", { type: "text" });
  for (const key of [",", "+", "k"]) {
    expect(hear("KeyK", key, typed)).toBeUndefined();
    expect(hear("KeyK", key, element("MAIN"), { isComposing: true })).toBeUndefined();
  }
});

test("a film is gone through with the keys that editing programs have", () => {
  vi.stubGlobal("navigator", { platform: "Linux" });
  const hear = (chord: string, key: string, target: object = element("MAIN"), more = {}) => {
    const held = chord.split("+");
    const code = held.pop();
    const [ctrlKey, altKey, shiftKey] = ["Ctrl", "Alt", "Shift"].map((one) => held.includes(one));
    const getModifierState = () => false;
    const event = { key, code, ctrlKey, metaKey: false, altKey, shiftKey, getModifierState };
    return shortcut({ ...event, target, ...more } as never);
  };
  for (const [chord, key, means] of [
    ["KeyJ", "j", { does: "play.shuttle", way: -1 }],
    ["KeyK", "k", { does: "play.shuttle", way: 0 }],
    ["KeyL", "ㅣ", { does: "play.shuttle", way: 1 }],
    ["Ctrl+KeyL", "l", { does: "play.loop" }],
    ["KeyI", "i", { does: "play.setRange", end: "from" }],
    ["KeyO", "o", { does: "play.setRange", end: "to" }],
    ["Alt+KeyX", "≈", { does: "play.setRange" }],
    ["ArrowLeft", "ArrowLeft", { does: "play.step", way: -1, far: false }],
    ["Shift+ArrowRight", "ArrowRight", { does: "play.step", way: 1, far: true }],
    ["Ctrl+ArrowRight", "ArrowRight", { does: "play.toPoint", way: 1 }],
    ["Ctrl+Shift+ArrowRight", "ArrowRight", undefined],
    ["Alt+ArrowLeft", "ArrowLeft", undefined],
    ["Shift+ArrowUp", "ArrowUp", undefined],
    ["ArrowDown", "ArrowDown", { does: "play.toShot", way: 1 }],
    ["Home", "Home", { does: "play.toStart" }],
    ["Ctrl+End", "End", undefined],
    ["Ctrl+Shift+KeyF", "F", { does: "view.full" }],
    ["Alt+KeyF", "f", undefined],
  ] as const) {
    expect(hear(chord, key), chord).toEqual(means);
    expect(hear(chord, key, undefined, { isComposing: true }), chord).toBeUndefined();
    const arrows = /Arrow|Home|End/.test(chord);
    for (const [tag, type] of [
      ["INPUT", "range"],
      ["SELECT", "select-one"],
    ] as const) {
      const said = hear(chord, key, element(tag, { type }));
      expect(said, `${chord} in ${tag}`).toEqual(arrows ? undefined : means);
    }
    // A list has taken it for itself.
    const taken = hear(chord, key, undefined, { defaultPrevented: true });
    expect(taken, chord).toEqual(arrows ? undefined : means);
    if (!chord.includes("Ctrl")) {
      expect(hear(chord, key, element("INPUT", { type: "text" })), chord).toBeUndefined();
    }
  }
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
      camera: id === "b" ? null : "main",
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
