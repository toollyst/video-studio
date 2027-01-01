import { useCallback, useEffect, useEffectEvent, useRef, useState } from "react";
import { BACK, WAITS } from "../bridge/card.ts";
import { Engine, NoCard } from "../bridge/engine.ts";
import { JobList } from "../bridge/job-list.ts";
import type { Past } from "../bridge/keep/past.ts";
import { Store } from "../bridge/keep/store.ts";
import type { Refused } from "../bridge/messages.ts";
import { isReplaced, wasReloaded } from "../bridge/page.ts";
import { NO_PANELS, Parts, UNFETCHED } from "../bridge/parts.ts";
import { defaults } from "../defaults/defaults.ts";
import { setShown, wasShown } from "../example/shown.ts";
import { saveAs } from "../save-as.ts";
import type { Trouble } from "../top/Top.tsx";
import { example } from "./fetch.ts";

/** An engine that stops again so soon is not started again by itself, in milliseconds. */
const SOON = 10_000;
/** What was on its way when the engine stopped can be in the project or not. */
export const MISSING = "The picture stopped for a moment. The last thing you did may be missing";

/**
 * Starts the engine, and once more when it stopped or the graphics card is gone, and says what
 * went wrong. `ended` is called when it stopped, and `shows` when it opened the example by itself.
 */
export function useEngine(ended: () => void, shows: () => void) {
  const [state, setState] = useState<"starting" | "ready" | "failed" | "reopening">("starting");
  const [turn, setTurn] = useState(0);
  const [trouble, setTrouble] = useState<Trouble>();
  const [engine, setEngine] = useState<Engine>();
  /** The engine that runs now. A stopped one is still shown, but has nothing to say any more. */
  const running = useRef<Engine>(undefined);
  const [store] = useState(() => new Store());
  /** What was asked of any engine and takes long. */
  const [list] = useState(() => new JobList(saveAs));
  /** What every engine only gets when it needs it. */
  const [parts] = useState(() => new Parts());
  /** Whether the engine stopped before it said what became of the last thing that was done. */
  const dropped = useRef(false);
  const past = useRef<Past>(undefined);
  /** When the engine was last started again by itself. */
  const again = useRef(Number.NEGATIVE_INFINITY);
  /** How often in a row the graphics card was gone, and since when it is there. */
  const card = useRef({ gone: 0, since: Number.POSITIVE_INFINITY });

  function start() {
    let gone = false;
    let later: ReturnType<typeof setTimeout> | undefined;
    const next = () => setTurn((turn) => turn + 1);
    /** Asks for the card again. Gives what to say meanwhile, when that takes a while. */
    const reopen = (why: string): string => {
      if (performance.now() - card.current.since > BACK) card.current.gone = 0;
      card.current.since = Number.POSITIVE_INFINITY;
      const wait = WAITS[Math.min(card.current.gone++, WAITS.length - 1)] ?? 0;
      later = setTimeout(next, wait);
      if (wait === 0) return "";
      const help = "Reloading the page with the browser's button may help";
      return `${why}. Trying again in ${wait / 1000} s. ${help}`;
    };
    const fail = (why: string, broke = false, isCard = false) => {
      if (gone) return;
      gone = true;
      running.current = undefined;
      ended();
      const reopens = isCard || (broke && performance.now() - again.current > SOON);
      setState(reopens ? "reopening" : "failed");
      if (!reopens) return setTrouble({ why, restart: true });
      again.current = performance.now();
      const waits = isCard ? reopen(why) : "";
      setTrouble(waits ? { why: waits, restart: true } : undefined);
      if (!isCard) next();
    };
    /** Gets the newer version of this page when there is one, as long as nothing was done here. */
    const renews = async () => {
      if (gone || turn > 0 || wasReloaded() || !(await isReplaced())) return false;
      location.reload();
      return true;
    };
    (async () => {
      const started = await Engine.start(store, defaults.value, list, parts);
      if (store.isGone && (await renews())) return;
      if (gone) return started.close();
      running.current = started;
      started.onlost = (why) => fail(why, true);
      let why = await started.openLast(past.current);
      past.current = started.past;
      if (turn === 0 && started.fresh && !wasShown()) {
        why = await showExample(started).catch(({ message }: Error) => message);
        if (gone) return;
      }
      // It counts from here, however long it took.
      if (state === "reopening") again.current = performance.now();
      card.current.since = performance.now();
      setEngine(started);
      if (dropped.current) why ||= MISSING;
      dropped.current = false;
      setTrouble(why ? { why, restart: false } : undefined);
      setState("ready");
    })().catch(async (error: Error) => {
      // Whoever has no card at all hears it at once.
      const isCard = error instanceof NoCard && past.current !== undefined;
      if (!isCard && (await renews())) return;
      const newer = !isCard && (await isReplaced());
      const help = newer ? ". There is a newer version of this page, reload it" : "";
      fail(error.message + help, false, isCard);
    });
    return () => {
      gone = true;
      clearTimeout(later);
      running.current?.close();
      running.current = undefined;
    };
  }

  /** Whoever is here for the first time sees a film at once. Gives why not. */
  async function showExample(started: Engine): Promise<string> {
    const { files, assets } = await example();
    const empty = store.saving.value?.project;
    // Nothing was done to the empty project yet, so nothing is in the way.
    if (typeof (await started.open(files, false, assets, true)) === "string") return "";
    // Whoever closes the page before the film is kept sees it again the next time.
    if (started.keeps) onceKept(empty, setShown);
    shows();
    return "";
  }

  /** Does something when all of the project that is open is saved, and that is not this one. */
  function onceKept(not: string | undefined, does: () => void) {
    const { saving } = store;
    const look = () => {
      const { state, project } = saving.value ?? {};
      if (state !== "saved" || project === not) return;
      stop();
      does();
    };
    const stop = saving.subscribe(look);
    look();
  }

  const begin = useEffectEvent(start);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a turn is when to start again
  useEffect(() => begin(), [turn]);

  function restart() {
    setState("starting");
    setTrouble(undefined);
    setTurn((turn) => turn + 1);
  }

  const refuse = useCallback((error: unknown, refused = false, fix?: string, at?: string) => {
    // When the engine stopped, the page says so already.
    if (!running.current) {
      dropped.current = true;
      return;
    }
    const why = error instanceof Error ? error.message : String(error);
    // The line with "Try again" says this one, whatever needed the part.
    if (why.startsWith(UNFETCHED) || why.startsWith(NO_PANELS)) return;
    setTrouble({ why, restart: false, refused, fix, at });
  }, []);

  /** What was typed for something, or nothing. Then the page says why. */
  const understood = useCallback(
    <Said extends object>(said: Said | Refused | undefined): Said | undefined => {
      const no = said && "refused" in said ? said.refused : undefined;
      if (no) refuse(no.say, true, no.fix);
      else setTrouble((old) => (old?.refused ? undefined : old));
      return said && "refused" in said ? undefined : (said as Said | undefined);
    },
    [refuse],
  );

  const kept = { engine, running, store, list, parts };
  useEffect(() => {
    list.onlack = refuse;
  }, [list, refuse]);

  return { ...kept, state, turn, restart, trouble, setTrouble, refuse, understood };
}
