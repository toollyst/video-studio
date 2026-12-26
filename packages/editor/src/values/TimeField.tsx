import { Texts } from "@kopfkino/ui";
import { type MouseEvent, useLayoutEffect, useRef, useState } from "react";
import type { Answers, Args, Name, Refused } from "../bridge/messages.ts";

type Said = Exclude<Answers["time.read"], Refused>;
/** Reads what somebody typed. When it is no time, whoever typed it is told why. */
export type ReadTime = (args: Args["time.read"]) => Promise<Said | undefined>;

type Props = {
  label: string;
  /** What the time is, and the film whose frames are counted. */
  as: Args["time.read"]["as"];
  film: string | undefined;
  value: string;
  /** The same moment in flicks. `+` and `-` go on from there. */
  now?: number;
  does: Name;
  read: ReadTime;
  enter: (said: Said) => Promise<boolean> | boolean;
};

/** A field for a time. Everything can be typed there that `time.read` knows. */
export function TimeField({ label, as, film, value, now, does, read, enter }: Props) {
  /** What was there when somebody began to type. Until that is over nothing runs over it. */
  const [held, setHeld] = useState<{ value: string; now: number | undefined }>();
  const from = useRef(now);
  const box = useRef<HTMLSpanElement>(null);
  const input = () => box.current?.querySelector("input");
  const isIn = () => input()?.ownerDocument.activeElement === input();
  // What is typed takes the place of all that is there. Another text loses what was selected.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the other text is when
  useLayoutEffect(() => {
    if (!held && isIn()) input()?.select();
  }, [held, value]);
  /** Whether nobody pressed or typed here since the last time was entered. */
  const fresh = useRef(true);
  /** Whoever begins by a press has all of it selected. The next press puts the caret. */
  const press = (event: MouseEvent) => {
    if (event.target !== input() || !fresh.current) return;
    fresh.current = false;
    // The browser would put the caret there, and sometimes only after the click.
    event.preventDefault();
    input()?.focus();
    input()?.select();
  };
  const hold = () => {
    fresh.current = false;
    if (held) return;
    from.current = now;
    setHeld({ value, now });
  };
  const letGo = () => {
    fresh.current = true;
    setHeld(undefined);
  };
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: all of it is about the field in here
    <span
      ref={box}
      data-do={does}
      onMouseDown={press}
      onInput={hold}
      onBlur={letGo}
      onKeyDown={({ key }) => key === "Escape" && letGo()}
    >
      <Texts
        labels={[label]}
        values={[held?.value ?? value]}
        does={does}
        enter={async ([text = ""]) => {
          const said = await read({ text, as, film, now: from.current });
          const done = said ? await enter(said) : false;
          letGo();
          return done;
        }}
      />
    </span>
  );
}
