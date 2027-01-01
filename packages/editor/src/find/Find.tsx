import { entered } from "@kopfkino/ui";
import { type KeyboardEvent, use, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Color, Name } from "../bridge/messages.ts";
import { ColorField } from "../ColorField.tsx";
import { Do, type Doing } from "../Do.tsx";
import { type Given, type Here, why } from "../does.ts";
import { hangulAt } from "../hangul.ts";
import { keyOf, shortcut } from "../keys.ts";
import { useValue } from "../use.ts";
import { CellsContext } from "../values/cells.ts";
import { type Step, stepsOf, type Way, WHICH } from "./asks.ts";
import { find, rowsNow } from "./find.ts";
import { recent } from "./recent.ts";

/** What is typed to find something, or what `way` still has to know. */
export type Finding = {
  text: string;
  way?: Way;
  given?: Given;
  which?: string;
  /** What is asked. It stays, also when something else is chosen in the meantime. */
  step?: Step | undefined;
  /** Where one was before this was asked. */
  before?: Finding;
};

/** So many lines are drawn, and as many more whenever somebody comes to the last one. */
const SOME = 50;
/** One line. One with `no` cannot be chosen, and that is why. */
type Line = {
  id: string;
  does: Name;
  text: string;
  pick: () => void;
  key?: string | undefined;
  no?: string | undefined;
  now?: boolean;
};

type Props = Doing & { first: Finding; close: () => void; here: Here; engine: Engine | undefined };

/** Finds whatever can be done by a few letters, asks for what is missing, and does it. */
export function Find({ first, close, here, engine, act, facts }: Props) {
  const [at, setAt] = useState(first);
  const [said, setSaid] = useState("");
  const [last] = useState(recent);
  const dialog = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const is = dialog.current;
    is?.showModal();
    // This is what gives the focus back to where it was.
    return () => is?.close();
  }, []);
  const now = useValue(facts) ?? facts.value;
  /** What is asked by now, for what takes a while. Nothing any more when this is closed. */
  const asked = useRef<Finding>(undefined);
  useLayoutEffect(() => {
    asked.current = at;
    return () => {
      asked.current = undefined;
    };
  });
  const { way, given = {}, step, before, text } = at;
  const found = useMemo(
    () => (way ? [] : find(rowsNow(), text, now, last)),
    [way, text, now, last],
  );

  /** Asks for the next thing, or does it when nothing is missing any more. */
  const go = (to: Finding & { way: Way }) => {
    const { way, given = {}, which } = to;
    const no = why(way.name, facts.value, { ...way.given, ...given });
    setSaid(no ?? "");
    if (no) return;
    const [step] = stepsOf(way, here, given, which) ?? [];
    if (step && "options" in step && step.options.length === 0) {
      return setSaid(`${step.label}? There is none yet`);
    }
    if (step) return setAt({ ...to, step });
    const finish = (given: Given) => {
      const said = act(way.name, given, way);
      if (said) setSaid(said.refused.say);
      else close();
    };
    const late = Object.entries(given).filter(([, value]) => value instanceof Promise);
    if (late.length === 0) return finish(given);
    Promise.all(late.map(async ([arg, value]) => [arg, await value])).then((all) => {
      const isRead = all.every(([, value]) => value !== undefined);
      // Whoever went back or out in the meantime wants something else.
      if (isRead && asked.current === at) finish({ ...given, ...Object.fromEntries(all) });
    });
  };
  /** Asks the engine, while the next thing is asked already. When it is no time, goes back. */
  const readTime = async (text: string, step: Extract<Step, { type: "time" }>) => {
    const film = here.film?.id;
    const said = await engine?.ask("time.read", { text, as: step.time, film });
    if (!said || !("refused" in said)) return said?.t;
    if (asked.current !== at) setAt({ ...at, step: { ...step, usual: text } });
    setSaid(said.refused.say);
    return undefined;
  };
  const answer = (value: unknown) => {
    if (!way || !step) return;
    const next = { ...at, text: "", way, before: at };
    if (step.arg === WHICH) return go({ ...next, which: String(value) });
    const isTime = "type" in step && step.type === "time";
    const is = isTime ? readTime(value as string, step) : step.as ? step.as(value as never) : value;
    go({ ...next, given: { ...given, [step.arg]: is } });
  };
  const back = () => {
    setSaid("");
    if (before) setAt(before);
    else close();
  };
  const type = (text: string) => {
    setSaid("");
    setAt({ ...at, text });
  };
  const press = (event: KeyboardEvent) => {
    // Whatever is typed here is no key of the editor, except for these two.
    if (!/^(find|help)/.test(shortcut(event.nativeEvent)?.does ?? "")) event.stopPropagation();
    if (event.key !== "Escape" || event.nativeEvent.isComposing) return;
    event.preventDefault();
    back();
  };

  const title = way && (way.title ?? rowsNow().find((row) => row.way.name === way.name)?.title);
  const all = { name: way?.name ?? "find.open", label: step?.label ?? "What to do", back };
  const key = `${way?.name} ${at.which} ${step?.arg}`;
  const lines = found.map(({ row: { id, way, title }, no }): Line => {
    const pick = () => go({ text: "", way, before: at });
    return {
      id,
      does: way.name,
      text: `${title.en} · ${title.ko}`,
      key: keyOf(way.name),
      no,
      pick,
    };
  });
  if (way && step && "options" in step) lines.push(...choices(way.name, step, text, answer));
  return (
    <dialog
      ref={dialog}
      className="find"
      aria-label="Find something to do"
      data-do="find.open"
      closedby="any"
      onKeyDown={press}
      onCancel={(event) => {
        event.preventDefault();
        back();
      }}
    >
      {title && <p>{`${title.en} · ${title.ko}: ${step?.label}`}</p>}
      {step && "type" in step ? (
        <Value key={key} {...all} step={step} engine={engine} enter={answer} />
      ) : (
        <List key={key} {...all} text={text} type={type} lines={lines} />
      )}
      <p role="status">{said}</p>
    </dialog>
  );
}

/** The lines to choose an answer from. What begins with what was typed comes first. */
function choices(does: Name, step: Step, typed: string, answer: (id: string) => void): Line[] {
  const options = "options" in step ? step.options : [];
  const small = typed.normalize("NFC").toLowerCase().trim();
  const at = (label: string) => hangulAt(label.toLowerCase(), small);
  return options
    .filter(([, label]) => at(label) >= 0)
    .sort(([, a], [, b]) => Number(at(a) > 0) - Number(at(b) > 0))
    .map(([id, text]) => ({ id, does, text, now: id === step.usual, pick: () => answer(id) }));
}

type Asking = { name: Name; label: string; back: () => void };
type ListProps = Asking & { text: string; type: (text: string) => void; lines: Line[] };

/** A field with a list below it. The field keeps the focus, and arrows go through the list. */
function List({ label, name, text, type, lines, back }: ListProps) {
  const [at, setAt] = useState(0);
  const [most, setMost] = useState(SOME);
  const list = useRef<HTMLDivElement>(null);
  const to = (next: number) => {
    if (next < 0 || next >= lines.length) return;
    if (next >= most - 1) setMost(most + SOME);
    setAt(next);
    list.current?.children[next]?.scrollIntoView({ block: "nearest" });
  };
  const press = (event: KeyboardEvent) => {
    const { key } = event;
    if (entered(event.nativeEvent)) lines[at]?.pick();
    else if (event.nativeEvent.isComposing || event.keyCode === 229) return;
    else if (key === "Backspace" && text === "" && name !== "find.open") back();
    else if (key === "ArrowDown" || key === "ArrowUp") to(at + (key === "ArrowDown" ? 1 : -1));
    else return;
    event.preventDefault();
  };
  return (
    <>
      <input
        ref={focus}
        role="combobox"
        aria-label={label}
        aria-expanded
        aria-controls="found"
        aria-activedescendant={lines[at] && `found-${at}`}
        data-do={name}
        value={text}
        onChange={({ target }) => {
          setAt(0);
          setMost(SOME);
          type(target.value);
        }}
        onKeyDown={press}
      />
      <div
        ref={list}
        id="found"
        role="listbox"
        aria-label={label}
        onScroll={({ currentTarget: { scrollTop, clientHeight, scrollHeight } }) => {
          const isEnd = scrollTop + clientHeight > scrollHeight - 4;
          if (isEnd && most < lines.length) setMost(most + SOME);
        }}
      >
        {lines.slice(0, most).map(({ id, does, text, key, no, now, pick }, i) => (
          // biome-ignore lint/a11y/useKeyWithClickEvents: the field above has the keys
          <div
            key={id}
            id={`found-${i}`}
            role="option"
            tabIndex={-1}
            data-do={does}
            aria-selected={i === at}
            aria-disabled={no !== undefined}
            aria-current={now}
            onClick={() => {
              setAt(i);
              pick();
            }}
          >
            {text}
            {now && " (now)"} {key && <kbd>{key}</kbd>} {no && <small>{no}</small>}
          </div>
        ))}
      </div>
      <small>{`${Math.min(most, lines.length)} of ${lines.length}`}</small>
    </>
  );
}

/** What is not a number never becomes 0. JSON makes nothing of it, and the engine says so. */
const numberIn = (text: string) => (text.trim() === "" ? Number.NaN : Number(text));

const focus = (input: HTMLInputElement | null) => {
  input?.focus();
  input?.select();
};

type ValueProps = Asking & {
  step: Extract<Step, { type: unknown }>;
  engine: Engine | undefined;
  enter: (value: unknown) => void;
};

/** A text, numbers or a color, beginning with what it is now. */
function Value({ name, step, label, engine, enter, back }: ValueProps) {
  const { type, usual, blank } = step;
  const [typed, setTyped] = useState([usual ?? []].flat().join(" "));
  const [color, setColor] = useState(usual as Color);
  const done = () => {
    const numbers = typed.trim().split(/[\s,]+/);
    if (type === "color") enter(color);
    else if (type === "time") enter(typed);
    else if (type === "text") enter(typed.trim() ? typed : (blank ?? typed));
    else enter(type === "number" ? numberIn(typed) : numbers.map(numberIn));
  };
  const press = (event: KeyboardEvent<HTMLElement>) => {
    if (type !== "color" && event.key === "Backspace" && typed === "") back();
    // A number of a color that is not sent yet goes to the color first.
    else if (entered(event.nativeEvent) && !(event.target as HTMLElement).dataset.unsent) done();
    else return;
    event.preventDefault();
  };
  const cells = use(CellsContext);
  /** What is chosen is only the argument, until all of it is done. */
  const run = async ({ args }: { args?: unknown }) => {
    setColor(args as Color);
    return true;
  };
  const keeps = cells && {
    ...{ run, read: cells.read, time: cells.time },
    ...{ understood: cells.understood, count: cells.count },
    turn: () => ({ ...cells.turn(), run }),
  };
  const surface = name === "entity.setMaterial";
  const all = useRef<HTMLFieldSetElement>(null);
  // A color has a field of its own, and it is as ready as the others.
  useLayoutEffect(() => {
    if (type === "color") all.current?.querySelector("input")?.focus();
  }, [type]);
  return (
    <fieldset ref={all} data-do={name} onKeyDown={press}>
      {type === "color" ? (
        <CellsContext value={keeps}>
          <ColorField {...{ engine, label, color, surface }} does={name} args={(color) => color} />
        </CellsContext>
      ) : (
        <input
          ref={focus}
          aria-label={label}
          placeholder={blank}
          data-do={name}
          value={typed}
          onChange={({ target }) => setTyped(target.value)}
        />
      )}{" "}
      <Do name={name} onClick={done}>
        Do
      </Do>
    </fieldset>
  );
}
