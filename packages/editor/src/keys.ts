import type { Name } from "./bridge/messages.ts";

/** The key of everything that has one, right beside `shortcut`, which hears them. */
export const KEYS = {
  "audio.deleteClip": "Delete",
  "entity.groupFrom": "Ctrl+G",
  "find.open": "Ctrl+K",
  "find.things": "Ctrl+F",
  "help.show": "F1",
  "history.undo": "Ctrl+Z",
  "history.redo": "Ctrl+Shift+Z",
  "history.undoThis": "Ctrl+Alt+Z",
  "marker.add": "M",
  "marker.delete": "Delete",
  "motion.deletePoints": "Delete",
  "motion.drawPath": "P",
  "motion.setPointAt": "Shift+P",
  "placement.duplicate": "Ctrl+D",
  "placement.pin": "G",
  "placement.pinOthers": "Shift+G",
  "placement.toGround": "D",
  "placement.ungroup": "Ctrl+Shift+G",
  "plan.fit": "F",
  "play.loop": "Ctrl+L",
  "play.setRange": "I O",
  "play.shuttle": "J K L",
  "play.step": "← →",
  "play.toEnd": "End",
  "play.toPoint": "Ctrl+← →",
  "play.toShot": "↑ ↓",
  "play.toStart": "Home",
  "play.toggle": "Space",
  "shot.cutTo": "1–9",
  "shot.delete": "Delete",
  "shot.insert": "W E",
  "shot.join": "Delete",
  "shot.overwrite": "D",
  "shot.replace": "Shift+R",
  "shot.rollTo": "Shift+X",
  "shot.setCamera": "Alt+1–9",
  "shot.split": "Ctrl+B",
  "shot.trimTo": "Alt+[ ] \\",
  "trim.around": "/",
  "trim.by": ", .",
  "trim.go": "↑ ↓",
  "trim.side": "[ ] \\",
  "trim.start": "T",
  "trim.two": "U O",
  "view.aim": "C",
  "view.full": "Ctrl+Shift+F",
  "view.nextLens": "[ ]",
  "view.setSnap": "N",
  "view.setTimeline": "Shift+Z",
  "view.swap": "V",
  "view.tool": "B",
} as const satisfies Partial<Record<Name, string>>;

/** How the key of a name is written on this computer. */
export function keyOf(name: Name): string | undefined {
  const key: string | undefined = (KEYS as Partial<Record<Name, string>>)[name];
  if (!/Mac|iP/.test(navigator.platform)) return key;
  // There F1 alone changes how bright the screen is.
  return key?.replace("Ctrl", "⌘").replace("Alt", "⌥").replace("F1", "Fn F1");
}

/** The keys of `shot.delete` and `placement.toGround` stand for these too. */
type Too =
  "audio.deleteClip" | "marker.delete" | "shot.join" | "motion.deletePoints" | "shot.overwrite";
/**
 * `camera` is its number, from 1 to 9. `way` is 1 on, -1 back and 0 neither, `far` whether it is a
 * bigger step, and `end` which end of a part is meant, or that there is none any more. What is
 * put in with `end` comes to the end of the film.
 */
export type Pressed = {
  does: Exclude<keyof typeof KEYS, Too | `trim.${"around" | "by" | "go" | "side" | "two"}`>;
  camera?: number;
  way?: 1 | 0 | -1;
  far?: boolean;
  end?: "from" | "to";
  /** What goes away of a shot. */
  side?: "start" | "end" | "near";
};
/** By their places, because on many keyboards these signs need more than one key. */
const SIDES: Record<string, Pressed["side"]> = {
  BracketLeft: "start",
  BracketRight: "end",
  Backslash: "near",
};
const [ON, BACK] = [{ way: 1 }, { way: -1 }] as const;
/** What goes through a film. */
const GOES: Record<string, Pressed> = {
  Home: { does: "play.toStart" },
  End: { does: "play.toEnd" },
  ArrowUp: { does: "play.toShot", ...BACK },
  ArrowDown: { does: "play.toShot", ...ON },
  ArrowLeft: { does: "play.step", ...BACK },
  ArrowRight: { does: "play.step", ...ON },
};

/** What a key stands for, or nothing. */
export function shortcut(event: KeyboardEvent): Pressed | undefined {
  const mac = /Mac|iP/.test(navigator.platform);
  // AltGr writes signs, and on some systems it also counts as Ctrl and Alt.
  if (event.isComposing || event.keyCode === 229 || event.getModifierState("AltGraph")) return;
  const { code, key, ctrlKey, metaKey, altKey, shiftKey } = event;
  const alone = !(ctrlKey || metaKey || altKey || shiftKey);
  const command = mac ? metaKey && !ctrlKey : ctrlKey && !metaKey;
  // By the letter where there are Latin ones, and by the place of the key where there are not.
  const latin = /^[a-z]$/i.test(key);
  const is = (letter: string) =>
    latin ? key.toLowerCase() === letter : code === `Key${letter.toUpperCase()}`;

  if (is("z") && (mac ? metaKey : ctrlKey)) {
    // What was typed and not sent yet belongs to the field.
    if ((event.target as Partial<HTMLElement> | null)?.dataset?.unsent) return;
    if (altKey) return shiftKey ? undefined : { does: "history.undoThis" };
    return { does: shiftKey ? "history.redo" : "history.undo" };
  }
  if (is("k") && command && !altKey && !shiftKey) return { does: "find.open" };
  if (is("f") && command && !altKey && !shiftKey) return { does: "find.things" };
  // It means nothing in a field, where somebody may just have typed a number.
  if (is("d") && command && !altKey && !shiftKey) return { does: "placement.duplicate" };
  if (is("g") && command && !altKey)
    return { does: shiftKey ? "placement.ungroup" : "entity.groupFrom" };
  if (key === "F1" && alone) return { does: "help.show" };
  if (takesText(event.target)) return;
  const goes = GOES[key];
  if (goes) {
    // They choose something in there, or did so in a list.
    const { tagName } = (event.target ?? {}) as Partial<HTMLElement>;
    if (tagName === "INPUT" || tagName === "SELECT" || event.defaultPrevented || altKey) return;
    if (goes.does !== "play.step") return alone ? goes : undefined;
    if (command && !shiftKey) return { ...goes, does: "play.toPoint" };
    return ctrlKey || metaKey ? undefined : { ...goes, far: shiftKey };
  }
  if (is("l") && command && !altKey && !shiftKey) return { does: "play.loop" };
  if (is("f") && command && !altKey && shiftKey) return { does: "view.full" };
  const side = SIDES[code];
  if (side && altKey && !(ctrlKey || metaKey || shiftKey)) return { does: "shot.trimTo", side };
  if (is("x") && shiftKey && !(ctrlKey || metaKey || altKey)) return { does: "shot.rollTo" };
  if (is("x") && altKey && !(ctrlKey || metaKey || shiftKey)) return { does: "play.setRange" };
  if (alone) {
    if (is("j")) return { does: "play.shuttle", ...BACK };
    if (is("k")) return { does: "play.shuttle", way: 0 };
    if (is("l")) return { does: "play.shuttle", ...ON };
    if (is("i")) return { does: "play.setRange", end: "from" };
    if (is("o")) return { does: "play.setRange", end: "to" };
  }
  if (code === "Space") return alone ? { does: "play.toggle" } : undefined;
  // By their place, because not every keyboard writes numbers without Shift, and a Mac writes
  // other signs with Alt. Without its lock the block of numbers moves the caret.
  const [, block, number] = /^(Digit|Numpad)([1-9])$/.exec(code) ?? [];
  if (number && (block === "Digit" || (alone && key === number))) {
    if (alone) return { does: "shot.cutTo", camera: Number(number) };
    const alt = altKey && !(ctrlKey || metaKey || shiftKey);
    return alt ? { does: "shot.setCamera", camera: Number(number) } : undefined;
  }
  if (is("b") && !altKey && !shiftKey) {
    if (command) return { does: "shot.split" };
    return alone ? { does: "view.tool" } : undefined;
  }
  if (is("c") && alone) return { does: "view.aim" };
  // Letters are at these places on some keyboards, and no sign there means a letter.
  if (alone && (code === "BracketLeft" || code === "BracketRight") && !latin)
    return { does: "view.nextLens", ...(code === "BracketLeft" ? BACK : ON) };
  if (is("d") && alone) return { does: "placement.toGround" };
  if (is("w") && alone) return { does: "shot.insert" };
  if (is("e") && alone) return { does: "shot.insert", end: "to" };
  if (is("r") && shiftKey && !(ctrlKey || metaKey || altKey)) return { does: "shot.replace" };
  if (is("f") && alone) return { does: "plan.fit" };
  if (is("g") && alone) return { does: "placement.pin" };
  if (is("g") && shiftKey && !(ctrlKey || metaKey || altKey)) {
    return { does: "placement.pinOthers" };
  }
  if (is("z") && shiftKey && !(ctrlKey || metaKey || altKey)) return { does: "view.setTimeline" };
  if (is("m") && alone) return { does: "marker.add" };
  if (is("n") && alone) return { does: "view.setSnap" };
  if (is("t") && alone) return { does: "trim.start" };
  if (is("v") && alone) return { does: "view.swap" };
  if (is("p") && alone) return { does: "motion.drawPath" };
  if (is("p") && shiftKey && !(ctrlKey || metaKey || altKey)) return { does: "motion.setPointAt" };
  return alone && (key === "Delete" || key === "Backspace") ? { does: "shot.delete" } : undefined;
}

/** What a key does while somebody trims. Any other one means what it always does. */
export type TrimKey =
  | { does: "trim.go" | "trim.by" | "play.shuttle"; way: 1 | 0 | -1; far?: boolean }
  | { does: "trim.side"; side: "front" | "back" | "both" }
  /** Two pictures or one, or both on top of each other. */
  | { does: "trim.two"; over: boolean }
  /** Says a number, which begins with the sign that is pressed. */
  | { does: "trim.around" | "type" | "end" };

export function trimKey(event: KeyboardEvent): TrimKey | undefined {
  const { code, key, ctrlKey, metaKey, altKey, shiftKey } = event;
  if (event.isComposing || event.keyCode === 229 || ctrlKey || metaKey || altKey) return;
  if (takesText(event.target) || event.getModifierState("AltGraph")) return;
  if (key === "Escape") return { does: "end" };
  const { tagName } = (event.target ?? {}) as Partial<HTMLElement>;
  const goes = tagName === "INPUT" || tagName === "SELECT" ? undefined : GOES[key];
  if (goes?.does === "play.toShot" && !shiftKey) return { does: "trim.go", way: goes.way ?? 1 };
  // The sign decides, because on many keyboards these are at other places.
  if (key === "+" || key === "-") return { does: "type" };
  // With Shift they are other signs, and everywhere other ones.
  const by = shiftKey ? { Comma: BACK, Period: ON }[code] : { ",": BACK, ".": ON }[key];
  if (by) return { does: "trim.by", ...by, far: shiftKey };
  if (key === "/") return { does: "trim.around" };
  if (shiftKey) return;
  // These need more than one key on some keyboards, so their places count.
  if (code === "BracketLeft") return { does: "trim.side", side: "front" };
  if (code === "BracketRight") return { does: "trim.side", side: "back" };
  if (code === "Backslash" || key === "\\") return { does: "trim.side", side: "both" };
  const pressed = shortcut(event);
  if (/^[a-z]$/i.test(key) ? key.toLowerCase() === "u" : code === "KeyU")
    return { does: "trim.two", over: false };
  // This is what ends a part that is repeated, and around a cut another key repeats.
  if (pressed?.does === "play.setRange" && pressed.end === "to")
    return { does: "trim.two", over: true };
  return pressed?.does === "play.shuttle"
    ? { does: pressed.does, way: pressed.way ?? 0 }
    : undefined;
}

/** Whether somebody writes in there. */
export function takesText(target: EventTarget | null): boolean {
  // By its name, because in the second window the classes are other ones.
  const { tagName, type = "", isContentEditable } = (target ?? {}) as Partial<HTMLInputElement>;
  if (tagName === "INPUT") {
    return !/^(button|checkbox|color|file|radio|range|reset|submit)$/.test(type);
  }
  return tagName === "TEXTAREA" || isContentEditable === true;
}

/**
 * Fields with something in them that would be gone with the page. What begins something new is
 * only typed for the button beside it.
 */
export const UNSENT = '[data-unsent]:not([data-do="entity.create"], [data-do="all.type"])';
