import { type RefObject, useEffect, useEffectEvent, useRef } from "react";
import { about } from "./all/app.ts";
import type { Drag } from "./bridge/drag.ts";
import type { FilmFrames, Outline } from "./bridge/messages.ts";
import type { Doing } from "./Do.tsx";
import { defaults } from "./defaults/defaults.ts";
import { shortcut, takesText, trimKey } from "./keys.ts";
import { camerasIn, shotAt } from "./names.ts";
import type { Joint } from "./timeline/Blocks.tsx";
import { ALL, bothOf, partWith } from "./timeline/play.ts";
import type { Trimmer } from "./timeline/Trimming.tsx";
import type { usePlaying } from "./timeline/usePlaying.ts";
import { isFull } from "./view/full.ts";

type Needs = {
  /** What a hand moves right now. */
  held: RefObject<Drag | undefined>;
  outline: Outline | undefined;
  film: Outline["films"][number] | undefined;
  frames: FilmFrames | undefined;
  plays: ReturnType<typeof usePlaying>;
  /** Whether there is something that all keys are for. */
  whole: boolean;
  /** Which of these is chosen says what is deleted. */
  isPoint: boolean;
  joint: Joint | undefined;
  sound: string;
  marker: string;
  act: Doing["act"];
  /** What trims with the keys, as long as somebody does that. */
  trimmer: RefObject<Trimmer | null>;
  /** Whether one of two pictures lies on the other then. */
  over: boolean;
  /** Calls off what the next press on the page was to do. Gives whether that was anything. */
  callOff: () => boolean;
  /** Lets go of the points that are chosen, or else of all that is. */
  chooseLess: () => void;
  /** Chooses where the part of the scene that is seen alone begins or ends, or no part. */
  setPart: ((end: "from" | "to" | undefined) => void) | undefined;
  /** Puts the part of a scene that was chosen to the end of the film. */
  putAtEnd: () => void;
  /** Whether a part of a scene was chosen. */
  hasPart: boolean;
};

const FAR = () => defaults.value.editor.trim.far;

/**
 * Hears the keys of this window and of the other one. Gives the one in which something was
 * pressed last.
 */
export function useKeys(other: Window | undefined, needs: Needs) {
  const { held, outline, film, frames, plays, whole, isPoint, joint, act } = needs;
  const { sound, marker, callOff, chooseLess, trimmer } = needs;
  const { wants, atOnce, shuttle, letGo } = plays;
  /** The window in which something was pressed last. What is typed next goes there. */
  const front = useRef(document);
  /** Whether that was in the timeline. */
  const inTime = useRef(false);

  /** What a key does here. Only those that play or change a film need one to be shown. */
  function keyOf(event: KeyboardEvent) {
    const pressed = shortcut(event);
    const deletes = pressed?.does === "shot.delete" && (isPoint || marker);
    const always =
      deletes ||
      (pressed?.does === "play.setRange" && needs.setPart) ||
      /^(history|marker|motion|placement|plan|find|help|view|shot\.(insert|replace))/.test(
        pressed?.does ?? "",
      );
    return always || whole ? pressed : undefined;
  }

  /** Gives whether the key was one of those that trim. */
  function trims(event: KeyboardEvent, its: Trimmer): boolean {
    // Who types how much calls that off alone.
    if (event.key === "Escape" && takesText(event.target)) {
      const field = event.target as HTMLElement;
      const isIts = field.closest("[data-trimming]") !== null;
      if (isIts) field.blur();
      return isIts;
    }
    const key = trimKey(event);
    if (!key || (event.key === "Escape" && isFull(front.current))) return false;
    // The sign itself is written into the field.
    if (key.does !== "type") event.preventDefault();
    if (key.does === "type") its.type();
    else if (key.does === "trim.by") act(key.does, { frames: key.way * (key.far ? FAR() : 1) });
    else if (key.does === "trim.go") act(key.does, { by: key.way });
    else if (key.does === "play.shuttle") its.shuttle(key.way, event.repeat);
    else if (event.repeat) return true;
    else if (key.does === "trim.side") act(key.does, { side: key.side });
    else if (key.does === "trim.around") act(key.does);
    else if (key.does === "trim.two") act(key.does, key.over ? { over: !needs.over } : {});
    else if (!its.cancel()) act("trim.start", { on: false });
    return true;
  }

  const press = useEffectEvent((event: KeyboardEvent) => {
    const its = trimmer.current;
    const isFree = !held.current || its?.holds();
    if (its && isFree && trims(event, its)) return;
    if (held.current && !its?.holds()) {
      if (event.key !== "Escape") return;
      held.current.cancel();
      return;
    }
    if (event.key === "Escape") {
      if (isFull(front.current)) return act("view.full", { on: false });
      const wasAny = callOff();
      // Not when it called off what a hand did or took back what was typed, nor as long as it is
      // held down then. A syllable that is being put together is one of the keyboard.
      const isOver = event.defaultPrevented || event.isComposing || event.repeat;
      if (!wasAny && !isOver) chooseLess();
    }
    const pressed = keyOf(event);
    if (!pressed) return;
    // Right now, or the browser does something else with it.
    event.preventDefault();
    const { does, camera, way = 0, far, end, side } = pressed;
    if (/^history/.test(does)) return act(does);
    if (does === "play.shuttle") return shuttle(way, event.repeat);
    if (does === "play.step") return act(does, { frames: far ? way * 10 : way });
    if (does === "play.toShot" || does === "play.toPoint") return act(does, { by: way });
    // The others do nothing more as long as they are held down.
    if (event.repeat) return;
    if (does === "help.show") return explain(event);
    if (side) return act(does, { side });
    if (does === "play.setRange" && needs.setPart) return needs.setPart(end);
    if (does === "shot.insert" && end) return needs.putAtEnd();
    // Whoever works with the shots means those, and otherwise it is about what is chosen.
    if (does === "placement.toGround" && needs.hasPart && inTime.current)
      return act("shot.overwrite");
    if (does === "play.setRange") {
      if (!frames) return;
      return act(does, bothOf(end ? partWith(wants.current.part, end, atOnce(), frames) : ALL));
    }
    if (does === "shot.delete" && isPoint) return act("motion.deletePoints");
    if (does === "plan.fit") return act(does, { what: "chosen" });
    if (does === "view.nextLens") return act(does, { back: way < 0 });
    if (does === "shot.delete" && joint) return act("shot.join");
    if (does === "shot.delete" && marker) return act("marker.delete", { marker });
    if (does === "shot.delete" && sound) return act("audio.deleteClip", { clip: sound });
    if (!camera) return act(does);
    const shot = outline && film && shotAt(outline, film, atOnce());
    const wanted = outline && camerasIn(outline, shot?.scene)[camera - 1]?.id;
    if (wanted) act(does, { camera: wanted });
  });
  /** Tells about what the mouse is over, or about where somebody writes. */
  function explain({ target }: KeyboardEvent) {
    // A button that is off hears nothing of the mouse, but this finds it too.
    const over = [...front.current.querySelectorAll("[data-do]:hover")].at(-1);
    const its = (target as Partial<Element> | null)?.closest?.("[data-do]");
    const one = (takesText(target) ? undefined : over) ?? its;
    const name = about(one?.getAttribute("data-do") ?? "")?.name;
    if (name) act("help.show", { name });
    else act("find.open");
  }
  const release = useEffectEvent((event: KeyboardEvent) => {
    // This is when a button would be pressed.
    const { does, way } = keyOf(event) ?? {};
    if (does === "play.toggle") event.preventDefault();
    if (does !== "play.shuttle") return;
    letGo(way);
  });

  useEffect(() => {
    const down = (event: KeyboardEvent) => press(event);
    const up = (event: KeyboardEvent) => release(event);
    const there = ({ currentTarget, type, target }: Event) => {
      front.current = (currentTarget as Window).document;
      if (type === "click")
        inTime.current = !!(target as Partial<Element>).closest?.('[data-panel="timeline"]');
    };
    const windows = [window, other];
    for (const one of windows) {
      // Before anything else hears of it.
      for (const press of ["keydown", "click"]) one?.addEventListener(press, there, true);
      one?.addEventListener("keydown", down);
      one?.addEventListener("keyup", up);
    }
    return () => {
      for (const one of windows) {
        for (const press of ["keydown", "click"]) one?.removeEventListener(press, there, true);
        one?.removeEventListener("keydown", down);
        one?.removeEventListener("keyup", up);
      }
    };
  }, [other]);
  return front;
}
