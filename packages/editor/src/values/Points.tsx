import { Choice, Texts } from "@kopfkino/ui";
import type { Engine } from "../bridge/engine.ts";
import type { Args, Command, Legs, Less, Path } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { GoesWith } from "../markers/GoesWith.tsx";
import { type Chosen, goesInto, into, layersIn } from "../move/layer.ts";
import type { chosenOn } from "../move/path.ts";
import { useWatch } from "../use.ts";
import { IN_ITS_OWN, useClock } from "./Clock.tsx";
import { useStillTime } from "./Covered.tsx";
import { useFilmTime } from "./film.ts";
import { Numbers } from "./Numbers.tsx";
import type { Now } from "./OverTime.tsx";

type Props = {
  engine: Engine | undefined;
  placement: string;
  scene: string;
  now: Now;
  /** Nothing until it is asked for. */
  path: Path | undefined;
  /** What is chosen of it. */
  on: ReturnType<typeof chosenOn>;
  less: Less[] | undefined;
  layer: Chosen | undefined;
  run: (command: Command) => Promise<boolean>;
};
type Row = Legs["points"][number];
type Leg = Legs["legs"][number];

const SHAPES: [Args["motion.setPointShape"]["shape"], string][] = [
  ["auto", "Smooth"],
  ["corner", "Corner"],
  ["free", "By hand"],
];
const KMH = 3.6;
const only = (alone: boolean) => (alone ? { keepRest: true } : {});
const inKmh = (speed: number) => (speed * KMH).toFixed(1);

/** Where something has to be and when, how fast it goes, and the shape of the chosen point. */
export function Points(props: Props) {
  const { engine, placement, scene, now, path, on, less, layer, run } = props;
  const said = useWatch(engine, "motion.legs", into("motion.legs", { placement }, layer));
  const all = said && "points" in said ? said : undefined;
  const clock = useClock(engine, placement);
  const t = useStillTime(now.t);
  const layers = useWatch(t === undefined ? undefined : engine, "motion.layers", { placement, t });
  const adds = goesInto(layersIn(layers), layer)?.mode === "add";
  const rows = path?.points.map(({ id }) => all?.points.find((row) => row.id === id)) ?? [];
  // One that only bends the path is passed at some moment too.
  const moments = path?.points.map(({ t }, at) => t ?? rows[at]?.passes ?? 0) ?? [];
  const seen = { engine, film: now.film?.id, scene, shot: now.moment?.shot };
  const film = useFilmTime(seen, moments);
  const [slow] = less?.filter(({ point }) => all?.points.some(({ id }) => id === point)) ?? [];
  return (
    <>
      <p>Enter moves the rest along. Alt+Enter changes only this.</p>
      {clock?.usual === false && <p>{IN_ITS_OWN}</p>}
      {adds && <p>How far and how fast is only what this layer adds</p>}
      <ol aria-label="Points">
        {path?.points.map(({ id, name, t, shape }, at) => {
          const row = rows[at];
          const leg = all?.legs.find(({ from }) => from === id);
          return (
            <li key={id}>
              <Do
                name="point.choose"
                given={{ point: id }}
                aria-pressed={on?.points.includes(id) ?? false}
                aria-label={`Choose point ${at + 1}`}
              >
                {at + 1}
              </Do>
              <Texts
                labels={[`Point ${at + 1}`]}
                values={[name ?? ""]}
                does="motion.setPointName"
                enter={([name = ""]) =>
                  run({ name: "motion.setPointName", args: { placement, point: id, name } })
                }
              />
              {t === null && (row?.passes === null ? "never reached " : "bends only ")}
              <Numbers
                as={film.as}
                labels={["Arrives"]}
                values={[t === null ? Number.NaN : film.value(at)]}
                hint={row?.passes == null ? undefined : film.text(at)}
                does="motion.setPointTime"
                args={async ([to = 0], { alone, hand }) => {
                  const t = await film.ofScene(at, to, hand);
                  if (t === undefined) return undefined;
                  return { placement, point: id, t, ...only(alone) };
                }}
              />{" "}
              {(on?.points[0] === id || !film.isSeen(at)) && (
                <small data-seen-in>{film.say(at)}</small>
              )}
              {all && row && t !== null && <Passes {...{ placement, row, run }} legs={all.legs} />}
              {on?.points[0] === id && (
                <div>
                  {on.one && (
                    <Choice
                      label="Shape"
                      does="motion.setPointShape"
                      value={SHAPES.some(([one]) => one === shape) ? shape : "auto"}
                      options={SHAPES}
                      choose={(to) => {
                        const shape = to as (typeof SHAPES)[number][0];
                        const args = { placement, point: id, shape };
                        run({ name: "motion.setPointShape", args });
                      }}
                    />
                  )}{" "}
                  {t !== null && now.timeline && (
                    <GoesWith
                      {...{ engine, scene }}
                      marker={together(path.points, on.points)}
                      film={now.timeline}
                      choose={(marker) => {
                        const args = { of: placement, points: on.points, marker };
                        run({ name: "motion.goWith", args });
                      }}
                    />
                  )}{" "}
                  {t !== null && (
                    <Do name="motion.clearPointTime" given={{ placement, point: id }}>
                      Take its time away
                    </Do>
                  )}{" "}
                  <Do name="motion.deletePoints" given={{ placement, points: on.points }}>
                    Delete
                  </Do>
                </div>
              )}
              {row && leg && <Between {...{ placement, row, leg }} />}
            </li>
          );
        })}
      </ol>
      <Do name="motion.evenSpeed" given={{ placement }}>
        Even speed
      </Do>
      {slow && (
        <p role="status">
          Too fast to never go back: {inKmh(slow.is)} km/h instead of {inKmh(slow.asked)}.
        </p>
      )}
    </>
  );
}

/** The marker that all of these go along with, `null` for none, and nothing when it is not the same. */
function together(all: Path["points"], chosen: string[]): string | null | undefined {
  const [first = null, ...rest] = all
    .filter(({ id }) => chosen.includes(id))
    .map(({ marker }) => marker);
  return rest.every((one) => one === first) ? first : undefined;
}

const HOWS: [string, string][] = [
  ["auto", "Passes"],
  ["even", "Steady"],
  ["slow", "Gently"],
  ["stops", "Stops"],
  ["own", "Own speed"],
];
type PassesProps = { placement: string; row: Row; legs: Leg[]; run: Props["run"] };

/** How something comes to a point and leaves it. At the ends only one of these counts. */
function Passes({ placement, row, legs, run }: PassesProps) {
  const { id: point, stay } = row;
  const comes = legs.some(({ to }) => to === point);
  const leaves = legs.some(({ from }) => from === point);
  const said = [...(comes ? [row.arrive] : []), ...(leaves ? [row.leave] : [])].map((pace) =>
    pace === "even" || pace === "slow" || typeof pace === "number" ? pace : "auto",
  );
  const [first = "auto"] = said;
  const same = typeof first === "string" && said.every((pace) => pace === first);
  const how = stay > 0 ? "stops" : same ? first : "own";
  const choose = (to: string) => {
    const stays = (stay: number) => ({ name: "motion.setStay", args: { placement, point, stay } });
    if (to === "stops") return run(stays(FLICKS_PER_SECOND) as Command);
    const pace = (name: string, speed: number) => {
      return { name, args: { placement, point, to: to === "own" ? speed : to } };
    };
    const commands = [
      ...(stay > 0 ? [stays(0)] : []),
      ...(comes ? [pace("motion.setArrive", row.in)] : []),
      ...(leaves ? [pace("motion.setLeave", row.out)] : []),
    ];
    const name = "Change how it passes a point";
    return run({ name: "batch", args: { name, commands } } as Command);
  };
  const own = (label: string, does: "motion.setArrive" | "motion.setLeave", speed: number) => (
    <Numbers
      as="speed"
      labels={[label]}
      values={[speed]}
      min={0}
      does={does}
      args={([to]) => ({ placement, point, to })}
    />
  );
  return (
    <>
      <Choice label="How" does="motion.setArrive" value={how} options={HOWS} choose={choose} />{" "}
      {how === "stops" && (
        <Numbers
          as="span"
          labels={["Stays"]}
          values={[stay]}
          min={0}
          does="motion.setStay"
          args={([stay = 0], { alone }) => ({
            ...{ placement, point, stay },
            ...only(alone),
          })}
        />
      )}
      {how === "own" && comes && own("In", "motion.setArrive", row.in)}
      {how === "own" && leaves && own("Out", "motion.setLeave", row.out)}
    </>
  );
}

/** The way from a point to the next one with a moment. */
function Between({ placement, row, leg }: Pick<PassesProps, "placement" | "row"> & { leg: Leg }) {
  const left = (row.own ?? 0) + row.stay;
  return (
    <div>
      {leg.meters.toFixed(1)} m ·{" "}
      <Numbers
        as="span"
        labels={["Takes"]}
        values={[leg.time]}
        min={0}
        does="motion.setPointTime"
        args={([time = 0], { alone }) => ({
          ...{ placement, point: leg.to, own: left + time },
          ...only(alone),
        })}
      />
      ·{" "}
      <Numbers
        as="speed"
        labels={["Speed"]}
        values={[leg.kmh / KMH]}
        does="motion.setSpeed"
        args={([speed], { alone }) => ({ placement, from: leg.from, speed, ...only(alone) })}
      />
    </div>
  );
}
