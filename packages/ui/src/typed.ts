import {
  type ChangeEvent,
  createContext,
  type KeyboardEvent,
  use,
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

/** Whether it was done, and whether that is what was there already. */
export type Sent = boolean | "same";
type Typing = HTMLInputElement | HTMLTextAreaElement;
export type Typed = {
  text: string;
  /** What was on its way when this was typed, and what was there. */
  over: (string | undefined)[];
  field: Typing;
  /** `alone` is whether Alt was held with Enter. */
  send: (text: string, alone: boolean) => Promise<Sent>;
  /** It was sent and done, and only stays until what is there is asked for again. */
  done?: boolean;
};
/** By then the answer is there, or what was typed is only another way to write what is there. */
const ANSWERED = 1000;

/** What was typed and is on its way, also when it still waits for what was typed before it. */
const underway = new Set<Promise<Sent>>();
/** When all that was typed until now is done, or was refused. */
export const allSent = async (): Promise<void> => void (await Promise.allSettled(underway));
/** Does something after all that was typed before it, or that would come after it and win. */
export function afterSent(does: () => unknown): void {
  if (underway.size === 0) does();
  else void allSent().then(does);
}

/** Whether the new value is seen, maybe written in another way. */
const isThere = ({ text, over }: Typed, is: string) => is === text || !over.includes(is);

/**
 * Hears of what was typed when that is what is there already. Nothing has to be done then, and what
 * was said of the text before it is over.
 */
export const Unchanged = createContext<(() => void) | undefined>(undefined);

/**
 * What is typed in a field until it is sent, to what it was typed for. That happens once: with
 * Enter, when something else is pressed, or when the field is left or goes away. Escape drops
 * it. When it is refused the field shows what is there, and with `keeps` what was refused stays.
 * An Escape that dropped nothing is for whoever hears it next.
 * What is there can change while somebody types, like with every picture of a film that plays.
 * Then what is typed stays.
 */
export function useTyped(is: string, send: Typed["send"], keeps = false) {
  const [typed, setTyped] = useState<Typed>();
  const unchanged = use(Unchanged);
  /** The same, as long as it is not sent. React does not tell a field that goes away of its end. */
  const held = useRef<Typed>(undefined);
  /** What is on its way, and until it is seen here also what was done. */
  const going = useRef<string>(undefined);
  /** What was done, and is not seen here yet. */
  const done = useRef<Typed>(undefined);
  const newest = useRef(is);
  const now = typed?.over.includes(is) ? typed : undefined;
  /** What is typed counts no longer, unless somebody typed something else by now. */
  const drop = useCallback((mine: Typed) => {
    if (going.current === mine.text) going.current = undefined;
    if (done.current === mine) done.current = undefined;
    setTyped((typed) => (typed === mine ? undefined : typed));
  }, []);
  useLayoutEffect(() => {
    newest.current = is;
    if (done.current && isThere(done.current, is)) drop(done.current);
    const mine = held.current;
    if (!mine || mine.over.includes(is)) return;
    held.current = { ...mine, over: [going.current, is] };
    setTyped(held.current);
  }, [is, drop]);
  const go = useCallback(
    async (alone = false) => {
      const mine = held.current;
      held.current = undefined;
      if (!mine) return;
      if (mine.text === (mine.over[0] ?? mine.over[1])) return unchanged?.();
      const { text } = mine;
      going.current = text;
      done.current = undefined;
      const sending = mine.send(text, alone);
      underway.add(sending);
      const isDone = await sending.finally(() => underway.delete(sending));
      if (!isDone) going.current = undefined;
      if (!isDone && keeps) return;
      if (!isDone || isDone === "same" || isThere(mine, newest.current)) return drop(mine);
      // Nobody sees the old one again before the new one is there.
      const waits = { ...mine, done: true };
      done.current = waits;
      setTyped((typed) => (typed === mine ? waits : typed));
      setTimeout(() => done.current === waits && drop(waits), ANSWERED);
    },
    [keeps, drop, unchanged],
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
    "data-unsent": (now && !now.done && now.text !== is) || undefined,
    onChange: ({ target }: ChangeEvent<Typing>) =>
      hold({ text: target.value, over: [going.current, is], field: target, send }),
    onKeyDown: (event: KeyboardEvent) => {
      const { nativeEvent, currentTarget } = event;
      if (entered(nativeEvent, "Escape")) {
        if (now && !now.done && now.text !== is) event.preventDefault();
        hold(undefined);
      }
      if (!entered(nativeEvent) || currentTarget.tagName === "TEXTAREA") return;
      // What was refused can be tried again.
      if (going.current === undefined) held.current ??= now;
      // The letters that are there are no change either.
      if (!held.current && going.current === undefined) unchanged?.();
      go(nativeEvent.altKey);
    },
    onBlur: () => void go(),
  };
}
