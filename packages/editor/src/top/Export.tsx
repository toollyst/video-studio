import { type Ref, useEffect, useImperativeHandle, useReducer, useState } from "react";
import { type App, refused } from "../all/app.ts";
import { askEncoder, type Choice, sizesFor, videoSizes } from "../bridge/codec.ts";
import type { Engine } from "../bridge/engine.ts";
import type { Seen as File, Lists } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { layerNames, layersIn } from "../move/layer.ts";
import { useWatch, useWatchEach } from "../use.ts";

/** What can be done here, also from the list of all commands. */
export type Exporter = Pick<App, Extract<keyof App, `export.${string}`>>;

type Props = {
  ref: Ref<Exporter>;
  engine: Engine | undefined;
  film: Lists["films"][number] | undefined;
  disabled: boolean;
};

type Short = Choice["short"];

const both = (short: Short) => ({ video: short, pictures: short });

/** The one with this name, or the first one that can be done. */
const pick = (all: Choice[], short: Short) =>
  all.find((one) => one.short === short && !one.why) ?? all.find(({ why }) => !why);

const points = (one: Choice | undefined) => one?.size.join(" × ");

/** Why a file cannot have this size, and which one it can have. */
function cannot(as: File["as"], all: Choice[], one: Choice) {
  const what = as === "video" ? "a video" : "the pictures";
  const instead = `${points(pick(all, "near"))} can be made`;
  return refused("badValue", `${what} cannot be ${points(one)}: ${one.why}`, instead);
}

/** Makes a file of the whole film. How far that is stands in the list of jobs. */
export function Export({ ref, engine, film, disabled }: Props) {
  const [open, setOpen] = useState(false);
  const alone = useAlone(open ? engine : undefined, film?.id);
  const [short, setShort] = useState(both("film"));
  const [before, setBefore] = useState(film?.id);
  if (film?.id !== before) {
    setBefore(film?.id);
    setShort(both("film"));
  }
  const side = useWatch(engine, "engine.card")?.side;
  const [, heard] = useReducer((times: number) => times + 1, 0);
  useEffect(() => {
    if (open && film && side) askEncoder(film.size, film.fps, side).then(heard);
  }, [open, film, side]);

  const most = side ?? Number.POSITIVE_INFINITY;
  const video = film ? videoSizes(film.size, film.fps, most) : [];
  const pictures = film ? sizesFor(film.size, most) : [];
  // A card makes pictures that no encoder takes.
  const differ = JSON.stringify(video) !== JSON.stringify(pictures);

  async function make(as: File["as"], asked?: Short | null) {
    const none = refused("badValue", "there is no film to export yet");
    if (disabled || !engine || !film) return none;
    const most = side ?? (await engine.ask("engine.card")).side;
    // The page can still be drawn as it was before the last command.
    const now = engine.watch("project.outline").value?.films.find(({ id }) => id === film.id);
    if (!now) return none;
    if (as === "video") await askEncoder(now.size, now.fps, most);
    const { size, fps } = now;
    const all = as === "video" ? videoSizes(size, fps, most) : sizesFor(size, most);
    const one = asked
      ? all.find(({ short }) => short === asked)
      : pick(all, differ ? short[as] : short.video);
    if (!one) return none;
    if (one.why) return cannot(as, all, one);
    const [width, height] = one.size;
    return engine.export({ film: film.id, width, height, as });
  }
  function choose(short: Short) {
    const [own] = pictures;
    // Where only the video cannot be like this, that takes what is nearest.
    if (short === "film" && own?.why) return cannot("pictures", pictures, own);
    setShort(both(short));
  }
  /** The first one in the row. */
  function stop() {
    const job = engine?.jobs.value.find(({ kind, canCancel }) => kind === "export" && canCancel);
    if (!job) return refused("badValue", "nothing is being exported");
    return engine?.job("job.cancel", { job: job.id });
  }
  const does: Exporter = {
    "export.open": () => setOpen(!open),
    "export.size": ({ short }) => choose(short),
    "export.video": ({ short }) => make("video", short),
    "export.pictures": ({ short }) => make("pictures", short),
    "export.sound": () =>
      disabled || !engine || !film
        ? refused("badValue", "there is no film to export yet")
        : engine.export({ film: film.id, as: "sound" }),
    "export.stop": stop,
  };
  useImperativeHandle(ref, () => does);

  return (
    <span className="export">
      <Do name="export.open" aria-expanded={open}>
        Export
      </Do>
      {open && (
        <fieldset aria-label="Export">
          <Sizes
            label="Size"
            all={video}
            short={short.video}
            choose={(to) => setShort({ ...short, video: to })}
          />{" "}
          <Do name="export.video">Make the video</Do>
          {differ && (
            <Sizes
              label="Size of the pictures"
              all={pictures}
              short={short.pictures}
              choose={(to) => setShort({ ...short, pictures: to })}
            />
          )}
          <Do name="export.pictures">Make the pictures</Do>{" "}
          <Do name="export.sound">Make a WAV file</Do>
          {!film && " There is no film to export yet"}
          {alone.length > 0 && (
            <p>"Only this" is on for {alone.join(", ")}. The film has all layers.</p>
          )}
        </fieldset>
      )}
    </span>
  );
}

/** The layers of what is in the film that are seen alone. That is only so while one works. */
function useAlone(engine: Engine | undefined, film: string | undefined): string[] {
  const outline = useWatch(engine, "project.outline");
  const shots = outline?.shots.filter((shot) => shot.film === film) ?? [];
  const scenes = new Set(shots.map(({ scene }) => scene));
  const all = outline?.placements.filter(({ scene }) => scenes.has(scene)) ?? [];
  const said = useWatchEach(
    engine,
    "motion.layers",
    all.map(({ id }) => ({ placement: id, t: 0 })),
  );
  return said.flatMap((one) =>
    layerNames(layersIn(one)).flatMap((row) => (row.solo && row.on ? [row.name] : [])),
  );
}

type SizesProps = {
  label: string;
  all: Choice[];
  short: Short;
  choose: (short: Short) => void;
};

/** Every size once. One that cannot be done says why. */
function Sizes({ label, all, short, choose }: SizesProps) {
  const like = (it: Choice | undefined) => all.find((one) => points(one) === points(it));
  return (
    <label>
      {label}{" "}
      <select
        data-do="export.size"
        value={like(pick(all, short))?.short}
        onChange={({ target }) => choose(target.value as Short)}
      >
        {all
          .filter((one) => like(one) === one)
          .map((one) => (
            <option key={one.short} value={one.short} disabled={one.why !== ""}>
              {one.note ? `${points(one)}, ${one.note}` : `${one.short}p (${points(one)})`}
              {one.why && `: ${one.why}`}
            </option>
          ))}
      </select>
    </label>
  );
}
