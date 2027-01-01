import { type ReactNode, use, useLayoutEffect, useRef, useState } from "react";
import { ears } from "../bridge/media/device.ts";
import type { FilmFrames, FilmLook, Look, Outline } from "../bridge/messages.ts";
import { nearestFrame, startOf, timecode } from "../bridge/time.ts";
import { Do, DoingContext } from "../Do.tsx";
import { byId, placementName, quietCamera } from "../names.ts";
import { useValue } from "../use.ts";
import { CellsContext } from "../values/cells.ts";
import { type ReadTime, TimeField } from "../values/TimeField.tsx";
import { ALL, bothOf, faster, type Part, partWith } from "./play.ts";
import { Ruler, Widths } from "./Ruler.tsx";
import { Wide } from "./Stretching.tsx";

type FilmBarProps = {
  outline: Outline;
  film: Outline["films"][number];
  frames: FilmFrames;
  /** The frame that is wanted, and what is on screen by now. */
  n: number;
  look: Look | FilmLook;
  go: (n: number) => void;
  read: ReadTime;
  playing: boolean;
  /** How many frames there was no time for. */
  missed: number;
  /** How many times as fast it plays, and 0 when it does not. */
  rate: number;
  /** What comes again and again as soon as `again` is on. */
  part: Part;
  again: boolean;
  /** Both as somebody wants them, before the engine has said so, and the frame seen right now. */
  atOnce: () => { rate: number; part: Part; n: number };
  /** Whether it plays without a sound device. */
  silent: boolean;
  disabled: boolean;
  /** How long it is, in flicks. */
  whole: number;
  /** What belongs right below the slider and is as wide. */
  children: ReactNode;
};

/** The time of a film, as a timecode and in frames. */
export function FilmBar(props: FilmBarProps) {
  const { outline, film, frames, n, look, go, read, playing, missed, disabled, children } = props;
  const { rate, part } = props;
  /** What was typed in the box for the frame since somebody is in there. */
  const [typed, setTyped] = useState<{ text: string; n: number; from: number }>();
  // A film that plays does not write over it. One that stands does when it goes elsewhere.
  const kept = typed && (playing || typed.n === n) ? typed.text : undefined;
  const cells = use(CellsContext);
  const box = useRef<HTMLInputElement>(null);
  // Another number loses what was selected, and what is typed next would be added to it.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the other number is when
  useLayoutEffect(() => {
    const { current } = box;
    if (kept === undefined && current?.ownerDocument.activeElement === current) current?.select();
  }, [kept, n]);
  const last = frames.frames - 1;
  /** The film can become longer after somebody typed, and before that is understood. */
  const end = useRef(last);
  useLayoutEffect(() => {
    end.current = last;
  }, [last]);
  /** The nearest frame that there is. */
  const within = (n: number) => Math.min(Math.max(n, 0), end.current);
  /** What is no number by itself can be a sum, and is only read when it is all there. */
  async function calculated(text: string) {
    if (!text.trim() || Number.isFinite(Number(text))) return;
    const is = await cells?.read({ text, as: "number", now: n });
    if (is !== undefined) go(within(Math.round(is)));
  }
  const now = "shot" in look ? byId(outline.shots, look.shot) : undefined;
  return (
    <fieldset disabled={disabled}>
      <Do name="play.toggle" aria-pressed={playing}>
        {playing ? "Stop" : "Play"}
      </Do>{" "}
      <TimeField
        key={film.id}
        label="Timecode"
        as="film"
        film={film.id}
        value={timecode(n, frames.fps, film.startTimecode)}
        now={startOf(n, frames.fps)}
        does="play.seek"
        read={read}
        enter={({ frame = n }) => {
          go(within(frame));
          return true;
        }}
      />
      <Goes {...props} />
      <input
        type="range"
        aria-label="Time"
        data-do="play.seek"
        min={0}
        max={last}
        value={n}
        onChange={({ target }) => go(target.valueAsNumber)}
      />
      <Widths />
      <Wide>
        <Ruler
          film={film}
          whole={props.whole}
          count={{ rate: frames.fps, zero: film.startTimecode }}
          does="play.seek"
          go={(n) => go(within(n))}
        />
        {(part.from !== null || part.to !== null) && <Band {...{ part, frames }} />}
      </Wide>
      {children}
      Frame{" "}
      <input
        ref={box}
        inputMode="numeric"
        role="spinbutton"
        aria-label="Frame"
        aria-valuenow={n}
        data-do="view.frame"
        value={kept ?? n}
        // Unlike a change, this also comes when the number that just ran by is typed.
        onInput={({ currentTarget: { value } }) => {
          const wanted = value.trim() ? Math.round(Number(value)) : Number.NaN;
          const to = Number.isFinite(wanted) ? within(wanted) : n;
          setTyped({ text: value, n: to, from: kept === undefined ? n : (typed?.from ?? n) });
          if (Number.isFinite(wanted)) go(to);
        }}
        // There is no place for the caret in a number that runs.
        onClick={({ currentTarget }) => playing && kept === undefined && currentTarget.select()}
        onKeyDown={(event) => {
          const { key, currentTarget } = event;
          const by = { ArrowUp: 1, ArrowDown: -1 }[key];
          if (by) {
            event.preventDefault();
            go(within(n + by));
          }
          if (by || key === "Enter") setTyped(undefined);
          if (key === "Enter") calculated(currentTarget.value);
          if (key === "Escape" && typed && kept !== undefined) {
            event.preventDefault();
            setTyped(undefined);
            // One that plays goes on from there.
            go(within(typed.from));
          }
        }}
        onBlur={() => setTyped(undefined)}
      />{" "}
      {/* At the end of a line, so that nothing moves below a hand when they come and go. */}
      {rate !== 0 && rate !== 1 && <span data-rate={rate}> {rate}× </span>}
      {missed > 0 && <span data-missed>Missed frames {missed}</span>}{" "}
      {props.silent && <span data-silent>Plays without a sound device</span>}
      {now && "shot" in look && (
        <p data-now-shot={now.id}>
          {[`Shot ${now.number}`, shows(outline, now, look.nothing)].filter(Boolean).join(" · ")}
        </p>
      )}
    </fieldset>
  );
}

/** The buttons that go through a film, and those for the part that comes again and again. */
function Goes({ frames, rate, part, again, atOnce }: FilmBarProps) {
  const act = use(DoingContext)?.act;
  /** From what is so at the press: the one before it may not be on the page yet. */
  const toRate = (way: 1 | -1) => act?.("play.shuttle", { rate: faster(atOnce().rate, way) });
  const toPart = (end: keyof Part) => {
    const { part, n } = atOnce();
    act?.("play.setRange", bothOf(partWith(part, end, n, frames)));
  };
  return (
    <>
      <Do name="play.toStart">First frame</Do>{" "}
      <Do name="play.toShot" given={{ by: -1 }}>
        Shot ←
      </Do>{" "}
      <Do name="play.step" given={{ frames: -1 }}>
        − 1
      </Do>{" "}
      <Do name="play.step" given={{ frames: 1 }}>
        + 1
      </Do>{" "}
      <Do name="play.toShot" given={{ by: 1 }}>
        Shot →
      </Do>{" "}
      <Do name="play.toEnd">Last frame</Do>{" "}
      <Do name="play.shuttle" given={{ rate: faster(rate, -1) }} onClick={() => toRate(-1)}>
        Rewind
      </Do>{" "}
      <Do name="play.shuttle" given={{ rate: faster(rate, 1) }} onClick={() => toRate(1)}>
        Faster
      </Do>{" "}
      <Do name="play.setRange" given={bothOf(part)} onClick={() => toPart("from")}>
        Part from here
      </Do>{" "}
      <Do name="play.setRange" given={bothOf(part)} onClick={() => toPart("to")}>
        Part to here
      </Do>{" "}
      {(part.from !== null || part.to !== null) && (
        <Do name="play.setRange" given={bothOf(ALL)}>
          Whole film
        </Do>
      )}{" "}
      <Do name="play.loop" aria-pressed={again}>
        Again and again
      </Do>{" "}
      <Hears /> <Do name="view.full">Whole screen</Do>{" "}
    </>
  );
}

/** Whether a film that plays is heard. */
function Hears() {
  return (
    <Do name="play.setSound" aria-pressed={useValue(ears)?.on}>
      Sound
    </Do>
  );
}

/** Where the part that comes again and again is, below the slider. */
function Band({ part, frames }: { part: Part; frames: FilmFrames }) {
  const from = part.from === null ? 0 : nearestFrame(part.from, frames.fps);
  const to = part.to === null ? frames.frames - 1 : nearestFrame(part.to, frames.fps);
  const at = (n: number) => `${(Math.min(Math.max(n, 0), frames.frames) / frames.frames) * 100}%`;
  return (
    <div className="part">
      <span
        data-part={`${from}-${to}`}
        style={{ left: at(from), right: `calc(100% - ${at(to + 1)})` }}
      />
    </div>
  );
}

/** The camera of a shot, or why there is none. Nothing when it is not spoken of. */
function shows(
  outline: Outline,
  { kind, camera, scene }: Outline["shots"][number],
  nothing: string | null,
): string | undefined {
  if (kind === "live" && !camera) return "No camera";
  if (nothing) return nothing;
  if (kind === "blank") return "blank";
  if (quietCamera(outline, scene)?.id === camera) return undefined;
  return placementName(outline, camera);
}
