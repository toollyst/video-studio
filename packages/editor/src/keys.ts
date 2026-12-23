/** What a key can stand for. From `play` on they are for a film that is looked at. */
export type Does =
  | "undo"
  | "redo"
  | "undoThis"
  | "here"
  | "play"
  | "split"
  | "tool"
  | "delete"
  | "cutTo"
  | "setCamera";

/** `camera` is its number, from 1 to 9. */
export type Pressed = { does: Does; camera?: number };

/** What a key stands for, or nothing. */
export function shortcut(event: KeyboardEvent): Pressed | undefined {
  const mac = /Mac|iP/.test(navigator.platform);
  // AltGr writes signs, and on some systems it also counts as Ctrl and Alt.
  if (event.isComposing || event.getModifierState("AltGraph")) return;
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
    if (altKey) return shiftKey ? undefined : { does: "undoThis" };
    return { does: shiftKey ? "redo" : "undo" };
  }
  if (takesText(event.target)) return;
  if (code === "Space") return alone ? { does: "play" } : undefined;
  // By their place, because not every keyboard writes numbers without Shift, and a Mac writes
  // other signs with Alt. Without its lock the block of numbers moves the caret.
  const [, block, number] = /^(Digit|Numpad)([1-9])$/.exec(code) ?? [];
  if (number && (block === "Digit" || (alone && key === number))) {
    if (alone) return { does: "cutTo", camera: Number(number) };
    const alt = altKey && !(ctrlKey || metaKey || shiftKey);
    return alt ? { does: "setCamera", camera: Number(number) } : undefined;
  }
  if (is("b") && !altKey && !shiftKey) {
    if (command) return { does: "split" };
    return alone ? { does: "tool" } : undefined;
  }
  if (is("p") && shiftKey && !(ctrlKey || metaKey || altKey)) return { does: "here" };
  return alone && (key === "Delete" || key === "Backspace") ? { does: "delete" } : undefined;
}

function takesText(target: EventTarget | null): boolean {
  // By its name, because in the second window the classes are other ones.
  const { tagName, type = "", isContentEditable } = (target ?? {}) as Partial<HTMLInputElement>;
  if (tagName === "INPUT") {
    return !/^(button|checkbox|color|file|radio|range|reset|submit)$/.test(type);
  }
  return tagName === "TEXTAREA" || isContentEditable === true;
}

/**
 * Whether this is the Enter that ends what was typed. While a syllable or a sign is being put
 * together it belongs to the keyboard, and Safari only says so by the number 229.
 */
export function entered(event: Pick<KeyboardEvent, "key" | "isComposing" | "keyCode">): boolean {
  return event.key === "Enter" && !event.isComposing && event.keyCode !== 229;
}
