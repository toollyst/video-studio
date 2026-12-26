import {
  type ChangeEvent,
  type KeyboardEvent,
  type RefObject,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

/**
 * Whether this is the Enter that ends what was typed. While a syllable or a sign is being put
 * together it belongs to the keyboard, and Safari only says so by the number 229.
 */
export function entered(
  event: Pick<globalThis.KeyboardEvent, "key" | "isComposing" | "keyCode">,
  key = "Enter",
): boolean {
  return event.key === key && !event.isComposing && event.keyCode !== 229;
}

type Typing = HTMLInputElement | HTMLTextAreaElement;
export type Typed = {
  text: string;
  /** What was on its way when this was typed, and what was there. */
  over: (string | undefined)[];
  field: Typing;
  /** `alone` is whether Alt was held with Enter. */
  send: (text: string, alone: boolean) => Promise<boolean>;
};

/**
 * What is typed in a field until it is sent, to what it was typed for. That happens once: with
 * Enter, when something else is pressed, or when the field is left or goes away. Escape drops
 * it. When it is refused, or changes in another way, the field shows what is there, and with
 * `keeps` what was refused stays. `beside` counts what is on its way from here and beside it.
 */
export function useTyped(
  is: string,
  send: Typed["send"],
  keeps = false,
  beside?: RefObject<number>,
) {
  const [typed, setTyped] = useState<Typed>();
  /** The same, as long as it is not sent. React does not tell a field that goes away of its end. */
  const held = useRef<Typed>(undefined);
  /** What is on its way. */
  const going = useRef<string>(undefined);
  const now = typed?.over.includes(is) ? typed : undefined;
  useLayoutEffect(() => {
    const mine = held.current;
    if (!mine || mine.over.includes(is)) return;
    // What is taken beside it can change this one as well, and a hand is still typing here.
    held.current = beside?.current ? { ...mine, over: [going.current, is] } : undefined;
    setTyped(held.current);
  }, [is, beside]);
  const go = useCallback(
    async (alone = false) => {
      const mine = held.current;
      held.current = undefined;
      if (!mine || mine.text === (mine.over[0] ?? mine.over[1])) return;
      going.current = mine.text;
      const done = await mine.send(mine.text, alone);
      going.current = undefined;
      if (done || !keeps) setTyped((typed) => (typed === mine ? undefined : typed));
    },
    [keeps],
  );
  useEffect(() => () => void go(), [go]);
  useEffect(() => {
    // The field is only left after this, and by then a hand has begun something else. A screen
    // reader can press without a pointer or moving the focus, and that click has no `detail`. The
    // one of a hand comes after its press, and anywhere when it marked letters.
    const press = ({ type, target, detail }: UIEvent) =>
      (type === "pointerdown" || !detail) && target !== typed?.field && go();
    const all = new AbortController();
    const early = { capture: true, signal: all.signal };
    const page = typed?.field.ownerDocument;
    for (const how of ["pointerdown", "click"] as const) page?.addEventListener(how, press, early);
    return () => all.abort();
  }, [typed, go]);
  const hold = (next: Typed | undefined) => {
    held.current = next;
    setTyped(next);
  };
  return {
    value: now?.text ?? is,
    "data-unsent": (now && now.text !== is) || undefined,
    onChange: ({ target }: ChangeEvent<Typing>) =>
      hold({ text: target.value, over: [going.current, is], field: target, send }),
    onKeyDown: ({ nativeEvent, currentTarget }: KeyboardEvent) => {
      if (entered(nativeEvent, "Escape")) hold(undefined);
      if (!entered(nativeEvent) || currentTarget.tagName === "TEXTAREA") return;
      // What was refused can be tried again.
      if (going.current === undefined) held.current ??= now;
      go(nativeEvent.altKey);
    },
    onBlur: () => void go(),
  };
}
