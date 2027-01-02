import {
  type ComponentProps,
  createContext,
  type PointerEvent,
  use,
  useSyncExternalStore,
} from "react";
import { about } from "./all/app.ts";
import type { Name, Refused } from "./bridge/messages.ts";
import type { Part } from "./bridge/parts.ts";
import type { Value } from "./bridge/watch.ts";
import { type Facts, type Given, why } from "./does.ts";
import type { Way } from "./find/asks.ts";
import { keyOf } from "./keys.ts";

/** How everything is done by its name. These are never other ones, only what is in them. */
export type Doing = {
  act: (name: Name, given?: Given, way?: Way) => Refused | undefined;
  facts: Value<Facts>;
  /** What comes after the first picture. What everything is for is in it. */
  panels: Part<typeof import("./later.ts")>;
};
export const DoingContext = createContext<Doing | undefined>(undefined);

/**
 * What was typed before is taken when the next button goes down, and the page can grow above it
 * until it comes up again. The browser only calls it a press when the button is still below.
 */
function keeps(down: PointerEvent<HTMLButtonElement>) {
  const { currentTarget: button, clientX: x, clientY: y, pointerId } = down;
  if (down.button !== 0) return;
  const page = button.ownerDocument;
  const over = (up: globalThis.PointerEvent) => {
    if (up.pointerId !== pointerId) return;
    page.removeEventListener("pointerup", over);
    page.removeEventListener("pointercancel", over);
    const below = up.target as Element;
    // What has taken the hand, such as a row of keys, does by itself what a press is for.
    if (up.type !== "pointerup" || below.hasPointerCapture?.(pointerId)) return;
    const stays = Math.hypot(up.clientX - x, up.clientY - y) < STAYS;
    if (stays && !button.contains(below)) button.click();
  };
  page.addEventListener("pointerup", over);
  page.addEventListener("pointercancel", over);
}
/** Who moves the mouse farther while it is down, in points, lets go of the button. */
const STAYS = 4;

const titles = new Map<Name, string>();
/** What it is called and its key. */
function titleOf(name: Name): string {
  const title =
    titles.get(name) ?? [about(name)?.title.en, keyOf(name)].filter(Boolean).join(" · ");
  titles.set(name, title);
  return title;
}

type Props = Omit<ComponentProps<"button">, "name" | "type" | "title"> & {
  name: Name;
  /** What is not chosen but said by the button. */
  given?: Given;
  /** Why it is off, where only whoever shows it knows that. */
  off?: string | undefined;
};

/**
 * Every button there is. It does what its name says, or `onClick` when that is less than the
 * whole of it. When it cannot be done the button is off, and its title says why.
 */
export function Do({ name, given, onClick, disabled, off, children, ...more }: Props) {
  const doing = use(DoingContext);
  if (!doing) throw new Error("a button outside of the editor");
  const { act, facts, panels } = doing;
  // Only this text is listened to. Of thousands of buttons none is drawn again while it stays.
  const known = useSyncExternalStore(facts.subscribe, () => why(name, facts.value, given));
  const help = useSyncExternalStore(panels.subscribe, () => panels.here?.HELP[name].help);
  const no = off ?? known;
  const isOff = disabled || off !== undefined || (!onClick && known !== undefined);
  const says = [titleOf(name), help, isOff && no].filter(Boolean).join("\n");
  return (
    <button
      type="button"
      data-do={name}
      title={says}
      disabled={isOff}
      onPointerDown={keeps}
      onClick={onClick ?? (() => act(name, given))}
      {...more}
    >
      {children}
    </button>
  );
}
