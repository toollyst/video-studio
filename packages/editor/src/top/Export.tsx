import { type Ref, useImperativeHandle, useState } from "react";
import { words } from "../all/All.tsx";
import { type App, refused } from "../all/app.ts";
import { sizeFor } from "../bridge/codec.ts";
import type { Engine } from "../bridge/engine.ts";
import type { Lists } from "../bridge/messages.ts";
import { useWatch } from "../use.ts";

/** What can be done here, also from the list of all commands. */
export type Exporter = Pick<App, Extract<keyof App, `export.${string}`>>;

type Props = {
  ref: Ref<Exporter>;
  engine: Engine | undefined;
  film: Lists["films"][number] | undefined;
  disabled: boolean;
};

/** How many points the shorter side can have. */
const SHORT = [720, 1080];

/** Makes a file of the whole film. How far that is stands in the list of jobs. */
export function Export({ ref, engine, film, disabled }: Props) {
  const [open, setOpen] = useState(false);
  const [short, setShort] = useState(720);
  const [why, setWhy] = useState("");
  const side = useWatch(engine, "engine.card")?.side ?? Number.POSITIVE_INFINITY;

  const all = SHORT.map((short) => {
    const size = sizeFor(film?.size ?? [16, 9], short, side);
    const is = size.join(" × ");
    return { short, size, is, says: Math.min(...size) < short ? `${is}, the largest here` : "" };
  });
  // Both are the same when neither fits onto the card.
  const sizes = all.filter(({ is }, at) => is !== all[at - 1]?.is);
  const chosen = all.find((one) => one.short === short);
  const value = sizes.find(({ is }) => is === chosen?.is)?.short;

  async function make(as: "video" | "pictures") {
    const no = "there is no film to export yet";
    if (disabled || !engine || !film || !chosen) return refused("badValue", no);
    const [width, height] = chosen.size;
    const said = await engine.export({ film: film.id, width, height, as });
    setWhy(said ? words(said) : "");
    return said;
  }
  /** The first one in the row. */
  function stop() {
    const job = engine?.jobs.value.find(({ kind, canCancel }) => kind === "export" && canCancel);
    if (!job) return refused("badValue", "nothing is being exported");
    return engine?.job("job.cancel", { job: job.id });
  }
  const does: Exporter = {
    "export.open": () => setOpen(!open),
    "export.size": ({ short }) => setShort(Number(short)),
    "export.video": () => make("video"),
    "export.pictures": () => make("pictures"),
    "export.stop": stop,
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
        Export
      </button>
      {open && (
        <fieldset aria-label="Export">
          <label>
            Size{" "}
            <select
              data-do="export.size"
              value={value}
              onChange={({ target }) => setShort(Number(target.value))}
            >
              {sizes.map(({ short, is, says }) => (
                <option key={short} value={short}>
                  {says || `${short}p (${is})`}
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
          <button
            type="button"
            data-do="export.pictures"
            disabled={disabled || !film}
            onClick={() => make("pictures")}
          >
            Make the pictures
          </button>
          {why && <p role="alert">{why}</p>}
          {!film && " There is no film to export yet"}
        </fieldset>
      )}
    </span>
  );
}
