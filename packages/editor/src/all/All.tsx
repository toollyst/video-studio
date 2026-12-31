import { HELP } from "@kopfkino/api/help";
import { TABLE } from "@kopfkino/api/table";
import { type Ref, useImperativeHandle, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Command, Done, Name, QuestionName, Refused } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { Panel } from "../Panel.tsx";
import { useStillWhy } from "../use.ts";
import { type App, about, example, noGroup, refused, wrong } from "./app.ts";

const KINDS = ["command", "history", "drag", "question", "app"] as const;
/** So many characters of an answer are shown. More would make the page slow. */
const MOST = 20_000;

export type Mine = "all.show" | "all.choose" | "all.type" | "all.do";
type Props = {
  ref: Ref<Pick<App, Mine>>;
  /** Whether the list is open. */
  open: boolean;
  setOpen: (open: boolean) => void;
  engine: Engine | undefined;
  /** Runs a command the way every button does. Nothing when there was nobody to do it. */
  tell: (command: Command) => Promise<Done | Refused | undefined>;
  /** The shot on screen. What says a moment of the film means it as this one shows it. */
  onScreen: () => string | undefined;
  /** Is over when what was typed or done by hand before is. */
  settled: () => Promise<void>;
  app: Omit<App, Mine>;
  /** Why something cannot be done now, when it is given that. */
  off: (name: Name, given: object) => string | undefined;
  /** What is chosen or seen of every kind, by the first letters of its id. */
  here: Record<string, string | undefined>;
  /** Whether the engine runs. */
  ready: boolean;
};

/** The ends of new ids. No example needs more of them. */
const fresh = () => Array.from({ length: 8 }, () => newId(""));

/** Everything that can be done, by name. What has no button yet can be done here. */
export function All({
  ref,
  open,
  setOpen,
  engine,
  tell,
  onScreen,
  settled,
  app,
  off,
  here,
  ready,
}: Props) {
  const [name, setName] = useState<Name>("batch");
  /** What somebody made of the example. Until then it is about what is chosen by now. */
  const [text, setText] = useState<string>();
  /** The same new ids, until something was done with them. */
  const [news, setNews] = useState<string[]>([]);
  if (open && news.length === 0) setNews(fresh());
  const [said, setSaid] = useState("");
  const answer = useStillWhy(engine, said);
  const is = about(name);
  const exampleOf = (is: NonNullable<ReturnType<typeof about>>) => {
    const left = news.values();
    return example(is, here, (kind) => kind + (left.next().value ?? newId("")));
  };
  const args = text ?? (is && open ? exampleOf(is) : "");

  const mine: Pick<App, Mine> = {
    "all.show": () => setOpen(!open),
    "all.choose": ({ name }) => {
      const is = about(name);
      if (!is) return refused("badValue", `there is no "${name}"`);
      setName(is.name);
      setText(undefined);
      setSaid("");
      setOpen(true);
    },
    "all.type": ({ text }) => setText(text),
    "all.do": () => refused("badValue", "this would do itself without an end"),
  };
  const all: App = { ...app, ...mine };
  useImperativeHandle(ref, () => ({ ...mine, "all.do": run }));

  /** Nothing is waited for before it is called: a window to choose a file only opens then. */
  function call(args: unknown): unknown {
    const none = noGroup(args);
    if (none) return none;
    if (is?.kind === "question")
      return settled().then(() => engine?.ask(name as QuestionName, args as object));
    if (is?.kind !== "app") {
      // It is no argument, but whoever writes a moment is asked for it.
      const { seenShot, ...given } = args as { seenShot?: string };
      const seen = seenShot ?? (/"T":/.test(JSON.stringify(given)) ? onScreen() : undefined);
      return tell({ name, args: given, ...(seen && { seenShot: seen }) } as Command);
    }
    // What was typed is looked at here, so from here on it is right.
    const bad = wrong(is, args);
    if (bad) return bad;
    const why = off(name, args as object);
    const said = Promise.resolve(all[name as keyof App](args as never));
    // What does nothing now may not say so itself.
    return said.then((is) => {
      const isSaid = typeof is === "object" && is && "refused" in is;
      return why && !isSaid ? refused("badValue", why) : is;
    });
  }

  async function run() {
    let given: unknown;
    setSaid("");
    try {
      given = JSON.parse(args.trim() || "{}");
    } catch (error) {
      return setSaid(`This is not JSON: ${(error as Error).message}`);
    }
    try {
      const said = await call(given);
      setSaid(words(said));
      if (typeof said === "object" && said && "refused" in said) return;
      // These are somebody by now. Whoever does it once more means others.
      const next = fresh();
      setNews(next);
      setText(
        (text) => text && news.reduce((all, id, at) => all.replaceAll(id, next[at] ?? id), text),
      );
    } catch (error) {
      setSaid((error as Error).message);
    }
  }

  return (
    <Panel is="all" label="All commands">
      <Do name="all.show" aria-expanded={open}>
        All commands
      </Do>
      {open && (
        <>
          <p>
            <select
              aria-label="Command"
              data-do="all.choose"
              value={name}
              onChange={({ target }) => mine["all.choose"]({ name: target.value })}
            >
              {KINDS.map((kind) => (
                <optgroup key={kind} label={kind}>
                  {TABLE.filter((one) => one.kind === kind).map(({ name, title }) => (
                    <option key={name} value={name}>
                      {name} — {title.en}
                    </option>
                  ))}
                </optgroup>
              ))}
            </select>{" "}
            {HELP[name].help}
          </p>
          <ul>
            {is?.args.map(({ name: arg, is, needed }) => (
              <li key={arg}>
                <b>{arg}</b>: {is}
                {!needed && ", can be left out"}. {HELP[name].args[arg]}
              </li>
            ))}
          </ul>
          <textarea
            aria-label="Arguments"
            data-do="all.type"
            data-unsent={text !== undefined || undefined}
            rows={3}
            value={args}
            onChange={({ target }) => setText(target.value)}
          />
          {text !== undefined && (
            <Do name="all.choose" onClick={() => setText(undefined)}>
              Fill again
            </Do>
          )}
          <Do name="all.do" disabled={!ready && name !== "engine.restart"} onClick={run}>
            Do
          </Do>
          <pre role="status" aria-label="Answer">
            {answer}
          </pre>
        </>
      )}
    </Panel>
  );
}

/** What to say about an answer. */
export function words(said: unknown): string {
  if (typeof said !== "object" || !said) return "Done";
  if ("refused" in said) {
    const { say, fix } = (said as Refused).refused;
    return fix ? `${say} (${fix})` : say;
  }
  if ("changed" in said) {
    const { changed, others = 0 } = said as Done;
    return `Done: ${changed.length + others} changed`;
  }
  const text = JSON.stringify(said);
  if (text.length <= MOST) return text;
  return `Only the first ${MOST} of ${text.length} characters:\n${text.slice(0, MOST)}`;
}
