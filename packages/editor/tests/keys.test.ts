import { afterEach, expect, test, vi } from "vitest";
import type { Lists, Outline } from "../src/bridge/messages.ts";
import { shortcut } from "../src/keys.ts";
import { camerasIn, numbered, shotAt } from "../src/names.ts";

class HTMLElement {
  dataset = {};
  isContentEditable = false;
  type = "";
}
class HTMLInputElement extends HTMLElement {}
class HTMLTextAreaElement extends HTMLElement {}

afterEach(() => vi.unstubAllGlobals());

/** What a key means that is written as `Ctrl+Alt+code key`. */
function press(keys: string, platform = "Linux", target: object = new HTMLElement(), more = {}) {
  vi.stubGlobal("navigator", { platform });
  vi.stubGlobal("HTMLElement", HTMLElement);
  vi.stubGlobal("HTMLInputElement", HTMLInputElement);
  vi.stubGlobal("HTMLTextAreaElement", HTMLTextAreaElement);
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
    ["Digit1 1", "Linux", "cutTo1"],
    ["Shift+KeyP P", "Linux", "here"],
    ["KeyP p", "Linux", undefined],
    ["Digit2 é", "Win32", "cutTo2"],
    ["Alt+Digit9 9", "Linux", "setCamera9"],
    ["Alt+Digit1 ¡", "MacIntel", "setCamera1"],
    ["Numpad3 3", "Linux", "cutTo3"],
    ["Numpad3 PageDown", "Linux", undefined],
    ["Alt+Numpad3 3", "Win32", undefined],
    ["Digit0 0", "Linux", undefined],
    ["Shift+Digit1 !", "Linux", undefined],
    ["Ctrl+Digit1 1", "Linux", undefined],
    ["AltGraph+Digit2 @", "Win32", undefined],
    ["Ctrl+KeyB b", "Linux", "split"],
    ["Meta+KeyB b", "MacIntel", "split"],
    ["Ctrl+KeyB b", "MacIntel", undefined],
    ["Ctrl+KeyB ㅠ", "Linux", "split"],
    ["KeyB ㅠ", "Linux", "tool"],
    ["KeyN b", "Linux", "tool"],
    ["KeyB x", "Linux", undefined],
    ["Shift+KeyB B", "Linux", undefined],
    ["Delete Delete", "Linux", "delete"],
    ["Backspace Backspace", "MacIntel", "delete"],
    ["Ctrl+Delete Delete", "Linux", undefined],
    ["Space ", "Linux", "play"],
    ["Ctrl+KeyZ z", "Linux", "undo"],
    ["Ctrl+Shift+KeyZ Z", "Linux", "redo"],
    ["Meta+Alt+KeyZ Ω", "MacIntel", "undoThis"],
  ] as const) {
    expect(press(keys, platform), `${keys} ${platform}`).toBe(does);
  }
});

test("where somebody writes, letters and numbers stay what they are", () => {
  const typed = Object.assign(new HTMLInputElement(), { type: "number" });
  const slider = Object.assign(new HTMLInputElement(), { type: "range" });
  const written = Object.assign(new HTMLElement(), { isContentEditable: true });
  for (const keys of ["Digit1 1", "Alt+Digit1 1", "KeyB b", "Ctrl+KeyB b", "Delete Delete"]) {
    for (const target of [typed, new HTMLTextAreaElement(), written]) {
      expect(press(keys, "Linux", target), keys).toBeUndefined();
    }
    expect(press(keys, "Linux", slider), keys).toBeDefined();
    expect(press(keys, "Linux", slider, { isComposing: true }), keys).toBeUndefined();
  }
  expect(press("Ctrl+KeyZ z", "Linux", typed)).toBe("undo");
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
