import { type ComponentProps, createContext, use, useSyncExternalStore } from "react";
import { about } from "./all/app.ts";
import type { Name, Refused } from "./bridge/messages.ts";
import type { Value } from "./bridge/watch.ts";
import { type Facts, type Given, why } from "./does.ts";
import type { Way } from "./find/asks.ts";
import { keyOf } from "./keys.ts";

/** How everything is done by its name. These two are never other ones, only what is in them. */
export type Doing = {
  act: (name: Name, given?: Given, way?: Way) => Refused | undefined;
  facts: Value<Facts>;
};
export const DoingContext = createContext<Doing | undefined>(undefined);

const titles = new Map<Name, string>();
/** What it is called, its key and what it is for. */
function titleOf(name: Name): string {
  const is = about(name);
  const called = [is?.title.en, keyOf(name)].filter(Boolean).join(" · ");
  const title = titles.get(name) ?? `${called}\n${is?.help}`;
  titles.set(name, title);
  return title;
}

type Props = Omit<ComponentProps<"button">, "name" | "type" | "title"> & {
  name: Name;
  /** What is not chosen but said by the button. */
  given?: Given;
};

/**
 * Every button there is. It does what its name says, or `onClick` when that is less than the
 * whole of it. When it cannot be done the button is off, and its title says why.
 */
export function Do({ name, given, onClick, disabled, children, ...more }: Props) {
  const doing = use(DoingContext);
  if (!doing) throw new Error("a button outside of the editor");
  const { act, facts } = doing;
  // Only this text is listened to. Of thousands of buttons none is drawn again while it stays.
  const no = useSyncExternalStore(facts.subscribe, () => why(name, facts.value, given));
  const off = disabled || (!onClick && no !== undefined);
  return (
    <button
      type="button"
      data-do={name}
      title={off && no ? `${titleOf(name)}\n${no}` : titleOf(name)}
      disabled={off}
      onClick={onClick ?? (() => act(name, given))}
      {...more}
    >
      {children}
    </button>
  );
}
