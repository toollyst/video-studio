import { Choice as Which } from "@kopfkino/ui";
import { type Ref, useEffect, useImperativeHandle, useReducer, useRef, useState } from "react";
import { type App, refused } from "../all/app.ts";
import type { Engine } from "../bridge/engine.ts";
import {
  askCodecs,
  askEncoder,
  type Choice,
  type Heard,
  type How,
  NAMES,
  sizesFor,
  videoSizes,
  type Wanted,
  whyNot,
} from "../bridge/media/codec.ts";
import type { Args, Draws, Seen as File, Lists, PartOfFilm, Refused } from "../bridge/messages.ts";
import { nearestFrame, startOf, timecode } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { type Defaults, defaults } from "../defaults/defaults.ts";
import { layerNames, layersIn } from "../move/layer.ts";
import { byId, titled } from "../names.ts";
import { useDefaults, useWatch, useWatchEach } from "../use.ts";
import type { Cells } from "../values/cells.ts";
import { type ReadTime, TimeField } from "../values/TimeField.tsx";
import { Levels } from "../view/Levels.tsx";
import { MY_OWN, OWN, wrongIn } from "../view/levels.ts";

/** What can be done here, also from the list of all commands. */
export type Exporter = Pick<App, Extract<keyof App, `export.${string}`>>;

type Props = {
  ref: Ref<Exporter>;
  engine: Engine | undefined;
  film: Lists["films"][number] | undefined;
  /** All shots there are, also of other films, and what is chosen, which can be anything. */
  shots: Lists["shots"] | undefined;
  chosen: string[];
  /** How many frames the film has, and the one on screen if that is one of them. */
  frames: number;
  now: number | undefined;
  read: ReadTime;
  understood: Cells["understood"];
  disabled: boolean;
};

/** What of the film somebody wants. The moments stay when it is something else for a while. */
type Part = { film?: string; what: string; from?: number; to?: number };
/** What a command says about that. */
type Asked = Pick<Args["export.sound"], "shots" | "from" | "to">;

const ALL: Part = { what: "film" };

type Short = Choice["short"];

const both = (short: Short) => ({ video: short, pictures: short });

/** The one with this name, or the first one that can be done. */
const pick = (all: Choice[], short: Short) =>
  all.find((one) => one.short === short && !one.why) ?? all.find(({ why }) => !why);

const points = (one: Choice | undefined) => one?.size.join(" × ");

/** What was chosen, and what the numbers in it are called. */
type Chosen = How & { quality: string };

/** What was asked for, and the rest as it was chosen, or why there is nothing like that. */
function howIs(asked: Args["export.how"], old: Chosen): Chosen | Refused {
  const { quality, bits, noise, codec, sound } = asked;
  const { sizes } = defaults.value.files;
  const all = [...Object.keys(sizes), OWN];
  if (quality != null && !all.includes(quality)) {
    return refused("badValue", `"${quality}" is no size of a file, only ${all.join(", ")}`);
  }
  const size = quality != null && quality !== OWN ? sizes[quality] : undefined;
  const isOwn = bits != null || noise != null || quality === OWN;
  const is = { bits: bits ?? size?.bits ?? old.bits, noise: noise ?? size?.noise ?? old.noise };
  const wrong = Object.entries(is).find(([, n]) => !(n > 0 && n <= 1000));
  if (wrong) return refused("outOfRange", `"${wrong[0]}" goes from above 0 to 1000`);
  return {
    quality: isOwn ? OWN : (quality ?? old.quality),
    ...is,
    codec: codec ?? old.codec,
    sound: sound ?? old.sound ?? "AAC",
  };
}

/** What is chosen until somebody chooses something else. */
function usualHow({ sizes, size, codec, sound }: Defaults["files"]): Chosen {
  const { bits = 1, noise = 1 } = sizes[size] ?? {};
  return { quality: size, bits, noise, codec: codec as Wanted, sound: sound as Heard };
}

/** How many points the shorter side can have, and those that somebody asked for. */
const sidesWith = (files: Defaults["files"], ...asked: string[]) => {
  const all = new Set([...files.shorter, ...asked.map(Number).filter((is) => is > 1)]);
  return { shorter: [...all].sort((a, b) => a - b), nearest: files.nearest };
};
const isSize = (short: string) => short === "film" || short === "near" || /^[1-9]\d*$/.test(short);
const noSize = (short: string) =>
  refused("badValue", `"${short}" is not a size`, 'take "film", or how many points a side has');

/** Why a file cannot have this size, and which one it can have. */
function cannot(as: File["as"], all: Choice[], one: Choice) {
  const what = as === "video" ? "a video" : "the pictures";
  const instead = `${points(pick(all, "near"))} can be made`;
  return refused("badValue", `${what} cannot be ${points(one)}: ${one.why}`, instead);
}

/** Makes a file of a film or a part of it. How far that is stands in the list of jobs. */
export function Export(props: Props) {
  const { ref, engine, film, chosen, frames, now, read, disabled } = props;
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
  const usual = useDefaults();
  const [said, setHow] = useState<Chosen>();
  const [drawn, setDraws] = useState<Draws>();
  const [how, draws] = [said ?? usualHow(usual.files), drawn ?? usual.quality.files];
  const sides = sidesWith(usual.files, short.video, short.pictures);
  const { bits, noise, codec } = how;
  const [allSides, coded] = [JSON.stringify(sides), JSON.stringify({ bits, noise, codec })];
  useEffect(() => {
    if (!open || !film || !side) return;
    askEncoder(film.size, film.fps, side, JSON.parse(allSides), JSON.parse(coded)).then(heard);
  }, [open, film, side, allSides, coded]);

  const [, draw] = useReducer((times: number) => times + 1, 0);
  /** Whoever types a moment and presses at once gets what was typed. */
  const latest = useRef(ALL);
  const partNow = () => (latest.current.film === film?.id ? latest.current : ALL);
  function setPart(to: Partial<Part>) {
    latest.current = { ...partNow(), ...to, ...(film && { film: film.id }) };
    draw();
  }
  const row = props.shots?.filter((shot) => shot.film === film?.id) ?? [];
  const on = new Set(chosen);
  const chosenShots = row.filter(({ id }) => on.has(id));
  const last = Math.max(0, frames - 1);
  const start = (n: number) => (film ? startOf(n, film.fps) : 0);
  const name = (t: number) =>
    film ? timecode(nearestFrame(t, film.fps), film.fps, film.startTimecode) : "";
  const { what, from = 0, to = start(last) } = partNow();

  /** Nothing is seen before the first frame, and nothing after the last one. */
  function choosePart({ what, from, to }: Args["export.part"]): Refused | undefined {
    for (const t of [from, to]) {
      const n = film && t != null ? nearestFrame(t, film.fps) : 0;
      if (n < 0 || n > last) {
        return refused("outOfRange", `the film goes from ${name(0)} to ${name(start(last))}`);
      }
    }
    setPart({ what, ...(from != null && { from }), ...(to != null && { to }) });
  }

  /** What a command asks for, or without that what is chosen here. */
  function partOf(asked: Asked): PartOfFilm | Refused {
    if (disabled || !engine || !film) return refused("badValue", "there is no film to export yet");
    const [all, now] = [{ film: film.id }, partNow()];
    const given = (Object.entries(asked) as [string, unknown][]).filter(([, is]) => is != null);
    if (given.length > 0) return named({ ...all, ...Object.fromEntries(given) });
    if (now.what === "shots") {
      const fix = "press one in the row of shots, and more of them with Ctrl";
      if (chosenShots.length === 0) return refused("badValue", "no shot is chosen", fix);
      return named({ ...all, shots: chosenShots.map(({ id }) => id) });
    }
    if (now.what !== "range") return all;
    const { from = 0, to } = now;
    if (to !== undefined && from > to) {
      return refused("badValue", `${name(from)} comes after ${name(to)}`, "put the earlier first");
    }
    return named({ ...all, from, to });
  }
  /** So that the files of two parts are not called the same. */
  function named(part: PartOfFilm): PartOfFilm {
    const { shots = [], from, to } = part;
    const [first] = shots;
    const one = shots.length > 1 ? `${shots.length} shots` : byId(row, first)?.number;
    const frame = (t: number) => (film ? nearestFrame(t, film.fps) : 0);
    const ends = [from === undefined ? 0 : frame(from), to === undefined ? last : frame(to)];
    const isPart = from !== undefined || to !== undefined;
    const said = [one, isPart && `frames ${ends.join("-")}`].filter(Boolean);
    return { ...part, called: said.join(" ") };
  }

  const most = side ?? Number.POSITIVE_INFINITY;
  const video = film ? videoSizes(film.size, film.fps, most, sides, how) : [];
  // Which codecs there are for a video of this size takes a moment to find out.
  const size = pick(video, short.video)?.size.join();
  const rate = film?.fps.join();
  useEffect(() => {
    if (!open || !size || !rate) return;
    const [wide = 0, high = 0, a = 0, b = 0] = `${size},${rate}`.split(",").map(Number);
    askCodecs([wide, high], [a, b], JSON.parse(coded)).then(heard);
  }, [open, size, rate, coded]);
  const pictures = film ? sizesFor(film.size, most, sides) : [];
  // A card makes pictures that no encoder takes.
  const differ = JSON.stringify(video) !== JSON.stringify(pictures);

  async function make(as: File["as"], asked: Args["export.video"]) {
    const { short: wanted, quality, codec, sound, ...some } = asked;
    const its = howIs({ quality, codec, sound }, how);
    if ("refused" in its) return its;
    if (wanted != null && !isSize(wanted)) return noSize(wanted);
    const none = refused("badValue", "there is no film to export yet");
    const part = partOf(some);
    if ("refused" in part) return part;
    if (disabled || !engine || !film) return none;
    const most = side ?? (await engine.ask("engine.card")).side;
    const sidesNow = sidesWith(usual.files, short.video, short.pictures, wanted ?? "");
    // The page can still be drawn as it was before the last command.
    const now = engine.watch("project.outline").value?.films.find(({ id }) => id === film.id);
    if (!now) return none;
    if (as === "video") await askEncoder(now.size, now.fps, most, sidesNow, its);
    const { size, fps } = now;
    const all =
      as === "video" ? videoSizes(size, fps, most, sidesNow, its) : sizesFor(size, most, sidesNow);
    const one = wanted
      ? all.find(({ short }) => short === wanted)
      : pick(all, differ ? short[as] : short.video);
    if (!one) return none;
    if (one.why) return cannot(as, all, one);
    const [width, height] = one.size;
    const how_ = as === "video" ? { how: its } : {};
    return engine.export({ ...part, width, height, as, draws, ...how_ });
  }
  function choose(short: Short) {
    if (!isSize(short)) return noSize(short);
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
    "export.part": choosePart,
    "export.how": ({ quality, bits, noise, codec, sound, ...drawn }) => {
      const asked = { quality, bits, noise, codec, sound };
      const wrong = wrongIn(drawn);
      if (wrong) return refused("outOfRange", wrong);
      const its = howIs(asked, how);
      if ("refused" in its) return its;
      const given = Object.entries(drawn).filter(([, is]) => is != null);
      if (given.length > 0) setDraws({ ...draws, ...Object.fromEntries(given) });
      if (Object.values(asked).some((one) => one != null)) setHow(its);
    },
    "export.video": (asked) => make("video", asked),
    "export.pictures": (asked) => make("pictures", asked),
    "export.sound": ({ as, ...asked }) => {
      const part = partOf(asked);
      if ("refused" in part) return part;
      return engine?.export({ ...part, as: as === "flac" ? "flac" : "sound" });
    },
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
          <Which
            label="What"
            does="export.part"
            value={what}
            options={[
              ["film", "All of the film"],
              ["shots", "The chosen shots"],
              ["range", "From … to …"],
            ]}
            choose={(what) => setPart({ what })}
          />
          {what === "shots" && <p>{chosenOnes(chosenShots.map(({ number }) => number))}</p>}
          {what === "range" && film && (
            <p>
              {(["from", "to"] as const).map((end) => {
                const t = end === "from" ? from : to;
                return (
                  <span key={`${film.id} ${end}`}>
                    <TimeField
                      label={end === "from" ? "From" : "to"}
                      as="film"
                      film={film.id}
                      value={name(t)}
                      now={t}
                      does="export.part"
                      read={read}
                      enter={({ frame = 0 }) => {
                        const no = choosePart({ what, [end]: start(frame) });
                        props.understood(no);
                        return !no;
                      }}
                    />{" "}
                    <Do
                      name="export.part"
                      given={{ what, [end]: start(now ?? 0) }}
                      off={now === undefined ? "the film is not on screen" : undefined}
                      aria-label={end === "from" ? "Begin now" : "End now"}
                    >
                      Now
                    </Do>{" "}
                  </span>
                );
              })}
            </p>
          )}
          <Sizes
            label="Size"
            all={video}
            short={short.video}
            choose={(to) => setShort({ ...short, video: to })}
          />{" "}
          <Which
            label="File"
            does="export.how"
            value={how.quality}
            options={[
              ...Object.keys(usual.files.sizes).map((name): [string, string] => [
                name,
                titled(name),
              ]),
              [OWN, MY_OWN],
            ]}
            choose={(quality) => does["export.how"]({ quality })}
          />{" "}
          {(how.quality === OWN
            ? ([
                ["bits", "Bits for each point"],
                ["noise", "Noise in its sound"],
              ] as const)
            : []
          ).map(([name, label]) => (
            <label key={name}>
              {label}{" "}
              <input
                type="number"
                data-do="export.how"
                {...{ min: 0.01, max: 1000, step: 0.01, value: how[name] }}
                onChange={({ target }) => {
                  if (target.valueAsNumber > 0)
                    does["export.how"]({ [name]: target.valueAsNumber });
                }}
              />{" "}
            </label>
          ))}
          <label>
            Codec{" "}
            <select
              data-do="export.how"
              value={how.codec}
              onChange={({ target }) => setHow({ ...how, codec: target.value as Wanted })}
            >
              <option value="any">The first that works</option>
              {NAMES.map((codec) => {
                const one = film && pick(video, short.video);
                const why = one ? whyNot(one.size, film.fps, { ...how, codec }) : "";
                return (
                  <option key={codec} value={codec} disabled={why !== ""}>
                    {why ? `${codec}: ${why}` : codec}
                  </option>
                );
              })}
            </select>
          </label>{" "}
          <Which
            label="Its sound"
            does="export.how"
            value={how.sound ?? "AAC"}
            options={[
              ["AAC", "AAC"],
              ["FLAC", "FLAC, nothing lost, not every program opens it"],
            ]}
            choose={(to) => setHow({ ...how, sound: to as Heard })}
          />{" "}
          <Levels does="export.how" level={draws} change={(to) => setDraws({ ...draws, ...to })} />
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
          <Do name="export.sound">Make a WAV file</Do>{" "}
          <Do name="export.sound" given={{ as: "flac" }}>
            Make a FLAC file
          </Do>
          {!film && " There is no film to export yet"}
          {alone.length > 0 && (
            <p>"Only this" is on for {alone.join(", ")}. The film has all layers.</p>
          )}
        </fieldset>
      )}
    </span>
  );
}

/** Of many only the first ones. */
function chosenOnes(numbers: string[]): string {
  if (numbers.length === 0) return "None is chosen. Press one in the row of shots, more with Ctrl.";
  const more = numbers.length > 5 ? ` and ${numbers.length - 5} more` : "";
  return numbers.slice(0, 5).join(", ") + more;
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
