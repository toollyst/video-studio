import { useState } from "react";
import type { FilmFrames, FilmLook, Look, Outline } from "./bridge/messages.ts";
import { quietCamera } from "./names.ts";

type FilmBarProps = {
  outline: Outline;
  frames: FilmFrames;
  /** The frame that is wanted, and what is on screen by now. */
  n: number;
  look: Look | FilmLook;
  go: (n: number) => void;
  disabled: boolean;
};

/** The time of a film in frames, with a block for every shot below it. */
export function FilmBar({ outline, frames, n, look, go, disabled }: FilmBarProps) {
  /** What stands in the box for the frame while it is typed, as long as that frame is wanted. */
  const [typed, setTyped] = useState<{ text: string; n: number }>();
  const [perSecond, seconds] = frames.fps;
  const last = frames.frames - 1;
  const shots = new Map(outline.shots.map((shot) => [shot.id, shot]));
  const now = "shot" in look ? shots.get(look.shot) : undefined;
  return (
    // Without a `minWidth` a fieldset grows until all of its text fits.
    <fieldset
      disabled={disabled}
      style={{ width: 960, minWidth: 0, margin: 0, padding: 0, border: 0 }}
    >
      <input
        type="range"
        aria-label="Time"
        min={0}
        max={last}
        value={n}
        style={{ width: "100%", margin: 0 }}
        onChange={({ target }) => go(target.valueAsNumber)}
      />
      <div style={{ display: "flex" }}>
        {frames.shots.map(({ shot, start, first, frames: count }, at) => {
          const end = frames.shots[at + 1]?.start ?? frames.length;
          return (
            <button
              key={shot}
              type="button"
              data-shot={shot}
              data-do="view.frame"
              aria-current={shot === now?.id}
              disabled={count === 0}
              onClick={() => go(first)}
              style={{
                flex: `${end - start} 0 0`,
                padding: 0,
                // A border would take more room than a short shot has.
                border: 0,
                boxShadow: "inset 0 0 0 1px gray",
                fontWeight: shot === now?.id ? "bold" : undefined,
                overflow: "hidden",
                whiteSpace: "nowrap",
              }}
            >
              {shots.get(shot)?.number}
            </button>
          );
        })}
      </div>
      Frame{" "}
      <input
        type="number"
        aria-label="Frame"
        data-do="view.frame"
        value={typed?.n === n ? typed.text : n}
        onChange={({ target }) => {
          const wanted = Math.round(target.valueAsNumber);
          const to = Number.isFinite(wanted) ? Math.min(Math.max(wanted, 0), last) : n;
          setTyped({ text: target.value, n: to });
          if (Number.isFinite(wanted)) go(to);
        }}
        onBlur={() => setTyped(undefined)}
      />{" "}
      {((n * seconds) / perSecond).toFixed(2)} s
      {now && "shot" in look && (
        <p data-now-shot={now.id}>
          {[`Shot ${now.number}`, shows(outline, now, look.nothing)].filter(Boolean).join(" · ")}
        </p>
      )}
    </fieldset>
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
  const placement = outline.placements.find(({ id }) => id === camera);
  return placement?.label ?? outline.entities.find(({ id }) => id === placement?.entity)?.name;
}
