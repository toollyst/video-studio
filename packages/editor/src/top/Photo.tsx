import { Choice } from "@kopfkino/ui";
import { type Ref, useImperativeHandle, useRef, useState } from "react";
import { type App, refused } from "../all/app.ts";
import type { Engine } from "../bridge/engine.ts";
import type { JobList } from "../bridge/job-list.ts";
import type { Args, Lists } from "../bridge/messages.ts";
import { nearestFrame, startOf } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { titled } from "../names.ts";
import { useDefaults, useValue, useWatch } from "../use.ts";
import { Amount } from "../values/Amount.tsx";
import { changedLook, usualLook } from "../view/quality.ts";

/** What can be done here, also from the list of all commands. */
export type Photographer = Pick<App, "picture.open" | "picture.save">;

type Props = {
  ref: Ref<Photographer>;
  engine: Engine | undefined;
  film: Lists["films"][number] | undefined;
  /** How many frames the film has, and the one on screen if that is one of them. */
  frames: number;
  now: number | undefined;
  disabled: boolean;
};

type Asked = Args["picture.save"];
/** What is chosen here. What is left out is as it is usual. */
type Chosen = Pick<Asked, "as" | "width" | "height" | "transparent" | "bits" | "quality" | "look">;

const FILM = "film";

/** So large that its longer side has so many points. */
function scaled([width, height]: [number, number], longer: number): [number, number] {
  const side = (points: number) =>
    Math.max(1, Math.round((points * longer) / Math.max(width, height)));
  return [side(width), side(height)];
}

/** Makes the frame on screen into a file of any size. */
export function Photo({ ref, engine, film, frames, now, disabled }: Props) {
  const [open, setOpen] = useState(false);
  const [chosen, setChosen] = useState<Chosen>({});
  const card = useWatch(engine, "engine.card");
  const usual = useDefaults();
  const { most, sizes, jpeg } = usual.work.photo;
  const isJpg = chosen.as === "jpg";
  /** The same at once: a number is read first, and another one can come before this is drawn. */
  const latest = useRef(chosen);
  const choose = (to: Chosen) => {
    latest.current = { ...latest.current, ...to };
    setChosen(latest.current);
  };

  /** What was asked for, and the rest in the shape of the film. */
  function sizeOf({ width, height }: Chosen, film: [number, number]): [number, number] {
    const side = (given: number, [of, other]: [number, number]) =>
      Math.max(1, Math.round((given * other) / of));
    const [w, h] = film;
    if (width == null && height == null) return film;
    return [width ?? side(height ?? 1, [h, w]), height ?? side(width ?? 1, [w, h])];
  }

  async function save(asked: Asked) {
    const none = refused("badValue", "there is no film to take a picture of yet");
    if (disabled || !engine || !film) return none;
    const { T: t, ...own } = asked;
    const given = Object.fromEntries(Object.entries(own).filter(([, is]) => is != null)) as Chosen;
    const chosen = latest.current;
    const isNew = given.width !== undefined || given.height !== undefined;
    const size = isNew ? { width: given.width, height: given.height } : chosen;
    const is: Chosen = { ...chosen, ...given, width: size.width, height: size.height };
    const n = t != null ? nearestFrame(t, film.fps) : now;
    if (n === undefined) return refused("badValue", "the film is not on screen", 'give "T"');
    if (n < 0 || n >= frames) {
      return refused("outOfRange", `the film has the frames 0 to ${frames - 1}`);
    }
    // The page can still be drawn as it was before the last command.
    const seen = engine.watch("project.outline").value?.films.find(({ id }) => id === film.id);
    const [width, height] = sizeOf(is, (seen ?? film).size);
    const isWhole = [width, height].every((side) => Number.isInteger(side) && side >= 1);
    if (!isWhole || Math.max(width, height) > most) {
      const fix = 'more can be allowed in "Defaults": "work", "photo", "most"';
      return refused("outOfRange", `a picture has from 1 to ${most} points on a side here`, fix);
    }
    const isJpg = is.as === "jpg";
    // What only a PNG can be is only refused when somebody asks for both at once.
    if (isJpg && given.transparent) return refused("badValue", "a JPG cannot be transparent");
    if (isJpg && given.bits === 16) return refused("badValue", "a JPG has 8 bits for a color");
    if (is.bits != null && is.bits !== 8 && is.bits !== 16) {
      return refused("badValue", "a color has 8 or 16 bits");
    }
    const quality = is.quality ?? jpeg;
    if (!(Number.isInteger(quality) && quality >= 1 && quality <= 100)) {
      return refused("outOfRange", '"quality" goes from 1 to 100');
    }
    const { software } = card ?? (await engine.ask("engine.card"));
    const drawn = changedLook(usualLook(!software), is.look);
    if (typeof drawn === "string") return refused("badValue", drawn);
    const start = startOf(n, film.fps);
    const kind = isJpg
      ? { open: false, deep: false, quality }
      : { open: !!is.transparent, deep: is.bits === 16 };
    const part = { film: film.id, from: start, to: start, called: `frame ${n}` };
    return engine.export({ ...part, width, height, as: "photo", draws: drawn.level, kind });
  }
  useImperativeHandle(ref, () => ({ "picture.open": () => setOpen(!open), "picture.save": save }));

  const size = film ? sizeOf(chosen, film.size) : [1, 1];
  const named = Object.entries(sizes).find(
    ([, longer]) => film && `${scaled(film.size, longer)}` === `${size}`,
  )?.[0];
  const isOwn = chosen.width != null && !named;
  const look = chosen.look ?? usualLook(!card?.software).name;
  return (
    <span className="export">
      <Do name="picture.open" aria-expanded={open}>
        Photo
      </Do>
      {open && (
        <fieldset aria-label="Photo">
          <Choice
            label="Size of the photo"
            does="picture.save"
            value={chosen.width == null ? FILM : (named ?? "own")}
            options={[
              [FILM, film ? `As the film (${film.size.join(" × ")})` : "As the film"],
              ...Object.entries(sizes).map(([name, longer]): [string, string] => [
                name,
                film ? `${name} (${scaled(film.size, longer).join(" × ")})` : name,
              ]),
              ...(isOwn ? [["own", "My own"] as [string, string]] : []),
            ]}
            choose={(name) => {
              const longer = sizes[name as keyof typeof sizes];
              if (name === "own" || !film) return;
              const [width, height] = longer ? scaled(film.size, longer) : [undefined, undefined];
              choose({ width, height });
            }}
          />{" "}
          {(["width", "height"] as const).map((side, at) => (
            <Amount
              key={side}
              label={titled(side)}
              does="picture.save"
              {...{ min: 1, max: most, value: size[at] ?? 1 }}
              set={(is) => {
                if (!Number.isInteger(is) || is < 1 || is > most) {
                  return `a picture has from 1 to ${most} points on a side here`;
                }
                const [width, height] = film ? sizeOf(latest.current, film.size) : size;
                choose({ width, height, [side]: is });
              }}
            />
          ))}{" "}
          <Choice
            label="Kind of photo"
            does="picture.save"
            value={isJpg ? "jpg" : chosen.bits === 16 ? "png16" : "png"}
            options={[
              ["png", "PNG"],
              ["png16", "PNG with 16 bits"],
              ["jpg", "JPG"],
            ]}
            choose={(kind) =>
              choose({ as: kind === "jpg" ? "jpg" : "png", bits: kind === "png16" ? 16 : 8 })
            }
          />{" "}
          {isJpg ? (
            <Amount
              label="JPG quality"
              does="picture.save"
              {...{ min: 1, max: 100, value: chosen.quality ?? jpeg }}
              set={(quality) => {
                if (!Number.isInteger(quality) || quality < 1 || quality > 100) {
                  return "the quality of a JPG goes from 1 to 100";
                }
                choose({ quality });
              }}
            />
          ) : (
            <label>
              <input
                type="checkbox"
                data-do="picture.save"
                checked={chosen.transparent === true}
                onChange={({ target }) => choose({ transparent: target.checked })}
              />{" "}
              Transparent background
            </label>
          )}{" "}
          <Choice
            label="Quality of the photo"
            does="picture.save"
            value={look}
            options={Object.keys(usual.quality.films).map((name) => [name, titled(name)])}
            choose={(look) => choose({ look })}
          />{" "}
          <Do name="picture.save" off={now === undefined ? "the film is not on screen" : undefined}>
            Save this frame
          </Do>{" "}
          {engine && <Last jobs={engine.jobs} />}
        </fieldset>
      )}
    </span>
  );
}

/** How far the last one is, or the file that it became. */
function Last({ jobs }: { jobs: JobList }) {
  const job = (useValue(jobs) ?? []).find(({ id }) => jobs.asked(id)?.as === "photo");
  const file = job && jobs.file(job.id);
  const says =
    job && (job.why ?? job.made ?? (job.total > 1 ? `${job.done} / ${job.total}…` : "…"));
  return (
    <>
      <output aria-label="The photo">{says}</output>{" "}
      {file && (
        <a href={file.url} target="_blank" rel="noreferrer">
          Look at it
        </a>
      )}
    </>
  );
}
