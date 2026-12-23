import { type Ref, useImperativeHandle, useRef, useState } from "react";
import { type App, refused } from "../all/app.ts";
import { sizeFor } from "../bridge/codec.ts";
import type { Engine } from "../bridge/engine.ts";
import type { Exports, Lists } from "../bridge/messages.ts";
import { saveAs } from "../save-as.ts";

/** What can be done here, also from the list of all commands. */
export type Exporter = Pick<App, Extract<keyof App, `export.${string}`>>;

type Props = {
  ref: Ref<Exporter>;
  engine: Engine | undefined;
  /** What the project is called. */
  name: string;
  film: Lists["films"][number] | undefined;
  disabled: boolean;
};

/** How many points the shorter side can have. */
const SHORT = [720, 1080];

/** Makes a file of the whole film, while everything else goes on. */
export function Export({ ref, engine, name, film, disabled }: Props) {
  const [open, setOpen] = useState(false);
  const [short, setShort] = useState(720);
  const [now, setNow] = useState<Exports & { done: number }>();
  const [said, setSaid] = useState<{ done: string } | { failed: string }>();
  const stop = useRef<() => void>(undefined);

  const size = (short: number) => sizeFor(film?.size ?? [16, 9], short);
  const count = now && `${now.done} / ${now.frames}`;

  async function make(as: "video" | "pictures") {
    if (!engine || !film) return;
    const [width, height] = size(short);
    const project = name || "project";
    let about = { done: 0, frames: 0, codec: null } as Exports & { done: number };
    setSaid(undefined);
    setNow(about);
    const { finished, stop: end } = engine.export({ film: film.id, width, height, as }, (now) => {
      about = now;
      setNow(now);
    });
    stop.current = end;
    try {
      const made = await finished;
      if (!made) return setNow(undefined);
      saveAs(made.file, as === "video" ? `${project}.mp4` : `${project}-pictures.zip`);
      const [seconds, how] = [made.seconds.toFixed(3), about.codec ?? "PNG"];
      setSaid({ done: `${made.frames} frames, ${seconds} s, ${how}` });
    } catch (error) {
      setSaid({ failed: error instanceof Error ? error.message : String(error) });
    }
    setNow(undefined);
  }

  /** It only begins here. How far it is stands beside the button. */
  function begin(as: "video" | "pictures") {
    if (disabled || !film) return refused("badValue", "there is no film to export yet");
    if (now) return refused("badValue", "a film is being exported", "export.stop ends that");
    make(as);
  }
  const does: Exporter = {
    "export.open": () => setOpen(!open),
    "export.size": ({ short }) => setShort(Number(short)),
    "export.video": () => begin("video"),
    "export.pictures": () => begin("pictures"),
    "export.stop": () =>
      now ? stop.current?.() : refused("badValue", "nothing is being exported"),
  };
  useImperativeHandle(ref, () => does);

  return (
    <span className="export">
      <button
        type="button"
        data-do="export.open"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        {count && !open ? `Export ${count}` : "Export"}
      </button>
      {open && (
        <fieldset aria-label="Export">
          {now ? (
            <>
              <output>
                {count} frames{now.codec && `, ${now.codec}`}
              </output>{" "}
              <button type="button" data-do="export.stop" onClick={() => stop.current?.()}>
                Stop
              </button>
            </>
          ) : (
            <>
              {said && "done" in said && <output>{said.done}</output>}{" "}
              {said && "failed" in said && (
                <p role="alert">
                  {said.failed}{" "}
                  <button
                    type="button"
                    data-do="export.pictures"
                    disabled={disabled || !film}
                    onClick={() => make("pictures")}
                  >
                    Download the pictures
                  </button>
                </p>
              )}
              <label>
                Size{" "}
                <select
                  data-do="export.size"
                  value={short}
                  onChange={({ target }) => setShort(Number(target.value))}
                >
                  {SHORT.map((short) => (
                    <option key={short} value={short}>
                      {short}p ({size(short).join(" × ")})
                    </option>
                  ))}
                </select>
              </label>{" "}
              <button
                type="button"
                data-do="export.video"
                disabled={disabled || !film}
                onClick={() => make("video")}
              >
                Make the video
              </button>
              {!film && " There is no film to export yet"}
            </>
          )}
        </fieldset>
      )}
    </span>
  );
}
