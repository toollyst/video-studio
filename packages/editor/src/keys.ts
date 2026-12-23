/** The command a key stands for, or nothing. */
export function shortcut(event: KeyboardEvent): "undo" | "redo" | "undoThis" | undefined {
  const mac = /Mac|iP/.test(navigator.platform);
  // AltGr writes signs, and on some systems it also counts as Ctrl and Alt.
  if (event.isComposing || event.getModifierState("AltGraph")) return;
  if (!(mac ? event.metaKey : event.ctrlKey)) return;
  // By the letter where there are Latin ones, and by the place of the key where there are not.
  const latin = /^[a-z]$/i.test(event.key);
  if (latin ? event.key.toLowerCase() !== "z" : event.code !== "KeyZ") return;
  // What was typed and not sent yet belongs to the field.
  if (event.target instanceof HTMLElement && event.target.dataset.unsent) return;
  if (event.altKey) return event.shiftKey ? undefined : "undoThis";
  return event.shiftKey ? "redo" : "undo";
}
