type Does = "undo" | "redo" | "undoThis" | "play";

/** What a key stands for, or nothing. */
export function shortcut(event: KeyboardEvent): Does | undefined {
  const mac = /Mac|iP/.test(navigator.platform);
  // AltGr writes signs, and on some systems it also counts as Ctrl and Alt.
  if (event.isComposing || event.getModifierState("AltGraph")) return;
  if (event.code === "Space") {
    const alone = !(event.ctrlKey || event.metaKey || event.altKey || event.shiftKey);
    return alone && !takesText(event.target) ? "play" : undefined;
  }
  if (!(mac ? event.metaKey : event.ctrlKey)) return;
  // By the letter where there are Latin ones, and by the place of the key where there are not.
  const latin = /^[a-z]$/i.test(event.key);
  if (latin ? event.key.toLowerCase() !== "z" : event.code !== "KeyZ") return;
  // What was typed and not sent yet belongs to the field.
  if (event.target instanceof HTMLElement && event.target.dataset.unsent) return;
  if (event.altKey) return event.shiftKey ? undefined : "undoThis";
  return event.shiftKey ? "redo" : "undo";
}

function takesText(target: EventTarget | null): boolean {
  if (target instanceof HTMLInputElement) {
    return !/^(button|checkbox|color|file|radio|range|reset|submit)$/.test(target.type);
  }
  if (target instanceof HTMLTextAreaElement) return true;
  return target instanceof HTMLElement && target.isContentEditable;
}

/**
 * Whether this is the Enter that ends what was typed. While a syllable or a sign is being put
 * together it belongs to the keyboard, and Safari only says so by the number 229.
 */
export function entered(event: Pick<KeyboardEvent, "key" | "isComposing" | "keyCode">): boolean {
  return event.key === "Enter" && !event.isComposing && event.keyCode !== 229;
}
