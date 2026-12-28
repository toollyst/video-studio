import {
  type DragEvent,
  type KeyboardEvent,
  type MouseEvent,
  memo,
  type ReactNode,
  type UIEvent,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { familyOf, HIGH, made, placeAt, type Row, type Side, unfolded } from "./rows.ts";

/** A key with a letter on it. */
export type Letter = { key: string; code: string; shiftKey: boolean };
type Props = {
  label: string;
  /** Every line comes after the one it is in. */
  rows: Row[];
  /** The ids of what is chosen. All is about the first one. */
  chosen: string[];
  choose: (ids: string[]) => void;
  folded: ReadonlySet<string>;
  fold: (ids: ReadonlySet<string>) => void;
  /** The first of the texts that begins with what was typed, or -1. */
  find: (texts: string[], typed: Letter[]) => number;
  /** Whether a key with a letter does something on the page, where no name is looked for. */
  isTaken: (event: globalThis.KeyboardEvent) => boolean;
  /** What everything here does, by the names that the page has for it. */
  does: { choose: string; carry: string; put: string; show: string; rename: string; fold: string };
  /** Puts one into another, or out of all with `null`. */
  carry: (id: string, to: string | null) => void;
  /** Puts one into another or into none, right after one there or before all. */
  put: (id: string, to: { parent: string | null; after: string | null }) => void;
  /** Hides one, or shows it again. */
  show: (id: string, seen: boolean) => void;
  /** What one is called by itself, and what it is called from now on. */
  nameOf: (id: string) => string;
  rename: (id: string, name: string) => void;
  /** What is said while that is on its way, and where it is let go to be in nothing. */
  says: { picked: (text: string) => string; onto: (text: string, to: string) => string };
  out: string;
};
/** What is on its way, by a hand or by keys, and where to by now: nowhere, into nothing, or into one. */
type Held = { id: string; by: "hand" | "keys"; to?: string | null; side?: Side };
/** So near to the edge of a line it is let go between two of them. */
const EDGE = 6;

/** What was typed longer ago begins something else. */
const TOGETHER = 1000;

/**
 * Any number of lines in each other, of which only those that are seen are on the page. What
 * has the focus is the list, and it says which line that is about.
 */
export function LongList(props: Props) {
  const { label, rows, chosen, choose, folded, fold, find, does, carry, says, out } = props;
  const { isTaken, put, show: showIt, nameOf, rename } = props;
  const list = useId();
  const box = useRef<HTMLDivElement>(null);
  const [{ top, high }, setSeen] = useState({ top: 0, high: 0 });
  /** What the keys are about. */
  const [now, setNow] = useState<string>();
  const [held, setHeld] = useState<Held>();
  /** What somebody gives another name. */
  const [naming, setNaming] = useState<string>();
  /** Where several begin. */
  const from = useRef<string>(undefined);
  /** Whether somebody pressed a line. Until the keys go through the list, those of the page count. */
  const byHand = useRef(false);
  const typed = useRef<{ letters: Letter[]; last: number }>({ letters: [], last: 0 });

  const family = useMemo(() => familyOf(rows), [rows]);
  const seen = useMemo(() => unfolded(rows, folded), [rows, folded]);
  /** Where each line is among those that are seen. */
  const places = useMemo(
    () => new Map(seen.map((at, place) => [rows[at]?.id, place])),
    [rows, seen],
  );
  const placeOf = (id: string | undefined | null) => places.get(id ?? undefined) ?? -1;
  const rowAt = (place: number) => rows[seen[place] ?? -1];
  const is = useMemo(() => new Set(chosen), [chosen]);
  const at = placeOf(now);
  const isFree = (id: string) => {
    const up = rows[family.parentOf(seen[placeOf(id)] ?? -1)];
    return !up || up.isHead === true;
  };

  /** Looks where it is scrolled to. Nothing is new while it is between the same two lines. */
  const look = () => {
    if (!box.current) return;
    const { scrollTop, clientHeight: high } = box.current;
    const top = Math.floor(scrollTop / HIGH) * HIGH;
    setSeen((is) => (is.top === top && is.high === high ? is : { top, high }));
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: it is always the same box
  useLayoutEffect(() => {
    look();
    const sizes = new ResizeObserver(look);
    if (box.current) sizes.observe(box.current);
    return () => sizes.disconnect();
  }, []);
  const show = (place: number) => {
    if (!box.current || place < 0) return;
    const { scrollTop, clientHeight } = box.current;
    const lowest = (place + 1) * HIGH - clientHeight;
    box.current.scrollTop = Math.min(place * HIGH, Math.max(scrollTop, lowest));
    look();
  };

  /** Whether what the keys are about has to be seen, wherever the whole list is by now. */
  const goes = useRef(false);
  useLayoutEffect(() => {
    if (!goes.current) return;
    goes.current = false;
    box.current?.querySelector("[data-here]")?.scrollIntoView({ block: "nearest" });
  });

  // Whatever was chosen elsewhere is shown here, and what it is in is opened for that.
  const last = useRef<string[]>([]);
  const [wanted, setWanted] = useState<string>();
  useLayoutEffect(() => {
    if (chosen === last.current) return;
    const before = new Set(last.current);
    const fresh = chosen.find((id) => !before.has(id));
    const its = fresh === undefined ? -1 : rows.findIndex(({ id }) => id === fresh);
    // What was only just made comes a bit later.
    if (fresh !== undefined && its < 0) return;
    last.current = chosen;
    if (fresh === undefined) return;
    const open = new Set(folded);
    for (let at = family.parentOf(its); at >= 0; at = family.parentOf(at)) {
      open.delete(rows[at]?.id ?? "");
    }
    if (open.size < folded.size) fold(open);
    from.current = fresh;
    setNow(fresh);
    setWanted(fresh);
  }, [chosen, rows, family, folded, fold]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: once, when it is there
  useLayoutEffect(() => {
    if (wanted === undefined || placeOf(wanted) < 0) return;
    show(placeOf(wanted));
    setWanted(undefined);
  }, [wanted, places]);

  const tell = (ids: string[]) => {
    last.current = ids;
    choose(ids);
  };
  /** Chooses it alone, one more or less, or all from where that began. */
  const pick = (place: number, how: "one" | "more" | "all") => {
    const { id, isHead } = rowAt(place) ?? {};
    if (id === undefined) return;
    setNow(id);
    if (isHead && how !== "all") return turn(id);
    const begin = placeOf(from.current);
    if (how === "all" && begin >= 0) {
      const step = begin <= place ? 1 : -1;
      const count = Math.abs(place - begin) + 1;
      const all = Array.from({ length: count }, (_, n) => rowAt(begin + n * step));
      return tell(all.flatMap((row) => (row && !row.isHead ? [row.id] : [])));
    }
    from.current = id;
    if (how !== "more") return tell([id]);
    tell(is.has(id) ? chosen.filter((one) => one !== id) : [...chosen, id]);
  };
  const turn = (id: string) => {
    const now = new Set(folded);
    if (!now.delete(id)) now.add(id);
    fold(now);
  };
  const letGo = () => {
    setHeld(undefined);
    if (!held || held.to === undefined || held.to === held.id) return;
    const between = held.side && held.side !== "on" && putAt(held.id, held.to, held.side);
    if (between) put(held.id, between);
    else carry(held.id, held.to);
  };
  const putAt = (id: string, at: string | null, side: Side) =>
    placeAt(rows, family, seen[placeOf(id)] ?? -1, seen[placeOf(at)] ?? -1, side);
  /** Before the one above it or after the one below it, of those that are in the same one. */
  const step = (id: string, by: -1 | 1) => {
    const at = seen[placeOf(id)] ?? -1;
    const its = family.parentOf(at);
    let next = at + by;
    while (next > its && next < rows.length && family.parentOf(next) !== its) next += by;
    const row = rows[next];
    const between = row && placeAt(rows, family, at, next, by < 0 ? "before" : "after");
    if (between && family.parentOf(next) === its) put(id, between);
  };

  /** Takes a key, or leaves it to others. */
  const press = (event: KeyboardEvent): boolean => {
    const { key, code, shiftKey, altKey } = event;
    const command = event.ctrlKey || event.metaKey;
    if (event.nativeEvent.isComposing || event.keyCode === 229) return false;
    const about = rowAt(at);
    if (altKey) {
      if (!/^Arrow(Up|Down)$/.test(key) || command || shiftKey || !about || held) return false;
      if (!about.isHead) step(about.id, key === "ArrowUp" ? -1 : 1);
      return true;
    }
    if (key === "F2" && about && !about.isHead) {
      setNaming(about.id);
      return true;
    }
    const { letters, last } = typed.current;
    // Anything else in between, and what is typed next is a new name.
    if (key.length > 1 && key !== "Shift") typed.current = { letters: [], last: 0 };
    const page = Math.max(1, Math.floor(high / HIGH) - 1);
    const steps: Record<string, number> = {
      ...{ ArrowUp: at - 1, ArrowDown: at + 1, PageUp: at - page, PageDown: at + page },
      ...{ Home: 0, End: seen.length - 1 },
    };
    const to = Math.min(seen.length - 1, Math.max(0, steps[key] ?? at));
    const id = rowAt(Math.max(at, 0))?.id;
    if (id === undefined) return false;
    if (held?.by === "keys") {
      if (key === "Escape") setHeld(undefined);
      else if (key === "Enter") letGo();
      else if (!(key in steps)) return true;
      else {
        const next = rowAt(to);
        // On what only stands above others it is in none of them.
        const out = isFree(held.id) ? held.id : null;
        setHeld({ ...held, to: next && !next.isHead ? next.id : out });
        setNow(next?.id);
        show(to);
      }
      return true;
    }
    if (key in steps && !command) {
      if (shiftKey) pick(to, "all");
      else setNow(rowAt(to)?.id);
      show(to);
      return true;
    }
    const row = seen[Math.max(at, 0)] ?? 0;
    const [opens, closes] = [key === "ArrowRight", key === "ArrowLeft"];
    if ((opens || closes) && !command && !shiftKey) {
      if (family.kidsOf(row) > 0 && folded.has(id) === opens) turn(id);
      else {
        const next = opens ? at + 1 : placeOf(rows[family.parentOf(row)]?.id);
        if (next < 0 || (opens && family.kidsOf(row) === 0)) return true;
        setNow(rowAt(next)?.id);
        show(next);
      }
      return true;
    }
    if (key === "Enter") {
      if (shiftKey && !rowAt(Math.max(at, 0))?.isHead) {
        setNow(id);
        setHeld({ id, by: "keys" });
      } else pick(Math.max(at, 0), command ? "more" : "one");
      return true;
    }
    if (key.length > 1 || key === " " || command) return false;
    const before = event.timeStamp - last < TOGETHER ? letters : [];
    // Numbers and capital letters are keys of their own, unless a name was begun with others.
    // Some letters of Korean are only there with Shift.
    const isKey = shiftKey ? !/[ㄲㄸㅃㅆㅉ]/.test(key) : /\d/.test(key);
    if (isKey && before.length === 0) return false;
    if (byHand.current && before.length === 0 && isTaken(event.nativeEvent)) return false;
    const all = [...before, { key, code, shiftKey }];
    typed.current = { letters: all, last: event.timeStamp };
    const begin = Math.max(0, all.length > 1 ? at : at + 1);
    const order = seen.map((_, n) => (begin + n) % seen.length);
    const found =
      order[
        find(
          order.map((place) => (rowAt(place)?.isHead ? "" : (rowAt(place)?.text ?? ""))),
          all,
        )
      ];
    if (found === undefined) return true;
    setNow(rowAt(found)?.id);
    show(found);
    return true;
  };

  /** The line that something happened on. In some browsers that is a text. */
  const lineOf = ({ target }: { target: EventTarget }) => {
    const is = target as Node;
    const one = (is.nodeType === 1 ? (is as Element) : is.parentElement)?.closest("[data-row]");
    return (one as HTMLElement | null | undefined)?.dataset.row;
  };
  const over = (event: DragEvent, to: string | null | undefined) => {
    if (held?.by !== "hand" || to === undefined || to === held.id) return;
    if (rowAt(placeOf(to))?.isHead) return held.to && setHeld({ id: held.id, by: "hand" });
    event.preventDefault();
    // In some browsers the text of a line has no box.
    const box = box0(event, to);
    const down = box === undefined ? HIGH / 2 : event.clientY - box;
    const near: Side = down < EDGE ? "before" : down >= HIGH - EDGE ? "after" : "on";
    const side = near !== "on" && putAt(held.id, to, near) ? near : "on";
    if (held.to !== to || held.side !== side) setHeld({ ...held, to, side });
  };
  /** Where the line begins, from the top of the window. */
  const box0 = (event: DragEvent, id: string | null) =>
    id === null
      ? undefined
      : event.currentTarget.querySelector(`[data-row="${CSS.escape(id)}"]`)?.getBoundingClientRect()
          .top;
  const drop = (event: DragEvent) => {
    event.preventDefault();
    letGo();
  };
  const textOf = (id: string | null | undefined) => rows.find((row) => row.id === id)?.text ?? "";
  const idOf = (at: number) => `${list}${at}`;
  const ready = made(seen.length, top, high, [at, placeOf(held?.id), placeOf(naming)]);
  const named = (name: string | undefined, back: boolean) => {
    if (naming !== undefined && name !== undefined && name !== nameOf(naming)) rename(naming, name);
    setNaming(undefined);
    if (back) box.current?.focus({ preventScroll: true });
  };

  return (
    <>
      <div
        ref={box}
        role="tree"
        tabIndex={0}
        aria-label={label}
        aria-multiselectable
        aria-activedescendant={at < 0 ? undefined : idOf(seen[at] ?? 0)}
        data-do={does.carry}
        onScroll={(_: UIEvent) => look()}
        onClick={(event: MouseEvent) => {
          byHand.current = true;
          const place = placeOf(lineOf(event));
          if ((event.target as HTMLElement).dataset?.fold !== undefined) {
            return turn(rowAt(place)?.id ?? "");
          }
          const eye = (event.target as HTMLElement).dataset?.eye;
          if (eye !== undefined) return showIt(rowAt(place)?.id ?? "", eye === "off");
          const { shiftKey, ctrlKey, metaKey } = event;
          pick(place, shiftKey ? "all" : ctrlKey || metaKey ? "more" : "one");
        }}
        onDoubleClick={(event) => {
          const row = rowAt(placeOf(lineOf(event)));
          const { fold, eye } = (event.target as HTMLElement).dataset ?? {};
          if (row && !row.isHead && fold === undefined && eye === undefined) setNaming(row.id);
        }}
        onKeyDown={(event) => {
          // What is typed into a name is not for the list.
          if (event.target !== event.currentTarget || !press(event)) return;
          byHand.current = false;
          goes.current = true;
          event.preventDefault();
          event.stopPropagation();
        }}
        onBlur={() => {
          byHand.current = false;
          if (held?.by === "keys") setHeld(undefined);
        }}
        onDragStart={(event) => {
          const id = lineOf(event);
          if (id === undefined) return;
          // Without anything to carry some browsers do not begin.
          event.dataTransfer.setData("application/x-row", id);
          setHeld({ id, by: "hand" });
        }}
        onDragOver={(event) => over(event, lineOf(event))}
        onDrop={drop}
        onDragEnd={() => setHeld(undefined)}
      >
        <div role="none" style={{ position: "relative", height: seen.length * HIGH }}>
          {ready.map((place) => {
            const at = seen[place] ?? 0;
            const { id, depth, text, isHead, seen: isSeen } = rows[at] ?? NONE;
            const isOver = held !== undefined && held.to === id && id !== held.id;
            return (
              <Line
                key={id}
                {...{ id, depth, text, isHead, seen: isSeen, does, html: idOf(at) }}
                top={place * HIGH}
                nth={family.nthOf(at)}
                among={family.kidsOf(family.parentOf(at))}
                opens={family.kidsOf(at) > 0 ? !folded.has(id) : undefined}
                isChosen={is.has(id)}
                isNow={id === now}
                over={isOver ? (held.side ?? "on") : undefined}
              >
                {naming === id && <NameField name={nameOf(id)} does={does.rename} done={named} />}
              </Line>
            );
          })}
        </div>
      </div>
      {held && !isFree(held.id) && (
        // biome-ignore lint/a11y/noStaticElementInteractions: what is dragged is let go here
        <div
          data-do={does.carry}
          onDragOver={(event) => over(event, null)}
          onDrop={drop}
          style={held.to === null ? { outline: "1px solid" } : {}}
        >
          {out}
        </div>
      )}
      <Said
        text={
          held?.by !== "keys"
            ? ""
            : held.to === undefined || held.to === held.id
              ? says.picked(textOf(held.id))
              : says.onto(textOf(held.id), textOf(held.to))
        }
      />
    </>
  );
}

/** It is always there, or nobody would be told what comes into it. */
function Said({ text }: { text: string }) {
  const [last, setLast] = useState("");
  useEffect(() => setLast(text), [text]);
  return (
    <p role="status" hidden={last === "" && text === ""}>
      {last}
    </p>
  );
}

const NONE: Row = { id: "", depth: 0, text: "" };

/** Nothing leaves the name as it was. `back` is whether the list has the keys again. */
type Named = (name: string | undefined, back: boolean) => void;

/** Enter or a press elsewhere keeps the name, and Escape leaves it as it was. */
function NameField(props: { name: string; does: string; done: Named }) {
  const { name, does, done } = props;
  const [text, setText] = useState(name);
  const over = useRef(false);
  const end: Named = (name, back) => {
    if (over.current) return;
    // The focus goes back to the list, which is a press elsewhere for the field.
    over.current = true;
    done(name, back);
  };
  const field = useRef<HTMLInputElement>(null);
  useLayoutEffect(() => field.current?.select(), []);
  return (
    <input
      ref={field}
      aria-label="Its name in this scene"
      data-do={does}
      value={text}
      onChange={(event) => setText(event.target.value)}
      onBlur={() => end(text, false)}
      onClick={(event) => event.stopPropagation()}
      onDoubleClick={(event) => event.stopPropagation()}
      onKeyDown={(event) => {
        if (event.nativeEvent.isComposing || event.keyCode === 229) return;
        const isEnd = event.key === "Enter";
        if (!isEnd && event.key !== "Escape") return;
        event.stopPropagation();
        end(isEnd ? text : undefined, true);
      }}
    />
  );
}

type LineProps = Pick<Row, "id" | "depth" | "text"> & {
  isHead: boolean | undefined;
  seen: boolean | undefined;
  does: Props["does"];
  html: string;
  top: number;
  nth: number;
  among: number;
  /** Whether what is in it is seen. Not said where nothing is. */
  opens: boolean | undefined;
  isChosen: boolean;
  isNow: boolean;
  /** Where something is let go at it. */
  over: Side | undefined;
  /** What stands there instead of its text. */
  children: ReactNode;
};

const Line = memo(function Line(props: LineProps) {
  const { id, depth, text, isHead, seen, does, html, top, nth, among, opens } = props;
  const { isChosen, isNow, over, children } = props;
  return (
    // biome-ignore lint/a11y/useFocusableInteractive: the list has the focus
    <div
      role="treeitem"
      id={html}
      // Without the sign in front.
      aria-label={seen === false ? `${text}, hidden` : text}
      aria-level={depth + 1}
      aria-posinset={nth}
      aria-setsize={among}
      aria-expanded={opens}
      aria-selected={isHead ? undefined : isChosen}
      data-row={id}
      data-head={isHead}
      data-off={seen === false || undefined}
      data-do={isHead ? does.fold : does.choose}
      data-here={isNow || undefined}
      data-over={over}
      draggable={!isHead && !children}
      title={text}
      style={{ position: "absolute", top, height: HIGH, left: 0, right: 0 }}
    >
      <i data-fold={opens === undefined ? undefined : ""} style={{ marginLeft: `${depth}em` }} />
      {children || text}
      {seen !== undefined && (
        <i
          data-eye={seen ? "on" : "off"}
          data-do={does.show}
          title={seen ? "Hide it" : "Show it"}
        />
      )}
    </div>
  );
});
