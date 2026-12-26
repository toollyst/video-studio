import { type ReactNode, useState } from "react";
import type { Drag } from "../bridge/drag.ts";
import type { Engine } from "../bridge/engine.ts";
import type { Baked, Command, Left, Less, Look, Outline, Path, Point } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import type { Chosen } from "../move/layer.ts";
import type { chosenOn } from "../move/path.ts";
import { byId, chosenIn, placementName } from "../names.ts";
import { Panel } from "../Panel.tsx";
import { useSteady } from "../use.ts";
import { Clock } from "./Clock.tsx";
import { Direction } from "./Facing.tsx";
import { Fields, numberIn } from "./Fields.tsx";
import { Follow } from "./Follow.tsx";
import { Layers } from "./Layers.tsx";
import { Made, measures } from "./Made.tsx";
import { type Now as Moment, OverTime, useOverTime } from "./OverTime.tsx";
import { Points } from "./Points.tsx";
import { Precisely } from "./Precisely.tsx";
import { Rig } from "./Rig.tsx";
import { ShotValues } from "./ShotValues.tsx";
import { Source } from "./Source.tsx";
import { Surface } from "./Surface.tsx";
import { Size } from "./Turned.tsx";
import { Whole } from "./Whole.tsx";

export type Does = {
  outline: Outline;
  run: (command: Command) => Promise<boolean>;
  drag: (name: string, seenShot?: string) => Drag;
};
type ValuesProps = Does & {
  engine: Engine | undefined;
  chosen: string;
  /** Where things are at the time that is on screen. */
  where: Look["where"];
  /** The paths of what is chosen and moves. */
  paths: Partial<Record<string, Path>>;
  /** What is chosen of one of them. */
  on: ReturnType<typeof chosenOn>;
  /** The layer that was chosen of what moves one of them, and how to choose another one. */
  layer: Chosen | undefined;
  chooseLayer: (layer: Chosen) => void;
  /** What the last command made slower than somebody said. */
  less: Less[] | undefined;
  /** What the last command says of the layers that it made into others. */
  baked: Baked[] | undefined;
  /** How many things looked at what the last command took away. */
  gone: number;
  /** What the last command could not do, and why. */
  left: Left[] | undefined;
  /** The moment that is on screen. */
  now: Moment;
  children: ReactNode;
};

/** What there is to know and to change about what is chosen. */
export function Values(props: ValuesProps) {
  const { engine, outline, run, drag, chosen, where, paths, on, less, gone, left, now, children } =
    props;
  const { layer, chooseLayer: choose, baked } = props;
  /** What the motion of was copied. It is read when it is pasted. */
  const [copied, copy] = useState<string>();
  const { entity, placements } = chosenIn(outline, chosen);
  const shot = byId(outline.shots, chosen);
  const filming = shot && byId(outline.placements, shot.camera ?? "");
  const change = entity ? placements : filming ? [filming] : [];
  const ids = change.map(({ id }) => id);
  const rows = useOverTime(engine, ids, now, layer);
  // Where a value has no keys it is still what the entity says, so that counts there.
  const others = outline.placements.filter((one) => one.entity === entity?.id);
  const ask = others.flatMap(({ id }) => (ids.includes(id) || !keyedIn(rows).size ? [] : [id]));
  const changes = keyedIn([...rows, ...useOverTime(engine, ask, now)]);
  const overTime = ({ id, scene }: Outline["placements"][number]) => (
    <OverTime
      {...{ engine, scene, now, run }}
      placement={id}
      rows={rows[change.findIndex((one) => one.id === id)] ?? []}
    />
  );
  const undo = <Do name="history.undoThis">Undo only this</Do>;
  return (
    <Panel is="values" label="Values">
      {children}
      {gone > 0 && (
        <p role="status">
          {gone} {gone === 1 ? "thing" : "things"} looked at it. They look where it was.
        </p>
      )}
      {left?.map(({ placement, what, why }) => (
        <p key={`${placement} ${what} ${why}`} role="status">
          {placementName(outline, placement)}: {why}
        </p>
      ))}
      {shot && (
        <fieldset>
          <legend>Shot</legend>
          <ShotValues key={shot.id} outline={outline} shot={shot} run={run} />
          {filming && overTime(filming)}
          {undo}
        </fieldset>
      )}
      {entity && (
        <fieldset>
          <legend>Chosen</legend>
          <p>
            <Fields
              key={entity.id}
              labels={["Name"]}
              values={[entity.name]}
              does="entity.rename"
              enter={([name = ""]) =>
                run({ name: "entity.rename", args: { entity: entity.id, name } })
              }
            />
            {entity.kind} · {entity.category}
          </p>
          <Made key={entity.id} entity={entity} run={run} changes={changes} />
          {placements.map((placement, at) => (
            <div key={placement.id} data-placement={placement.id}>
              <Position {...placement} outline={outline} run={run} drag={drag} />
              <Attached placement={placement} outline={outline} run={run} />
              <Direction {...{ engine, outline, placement, now, layer, run }} />
              {now.scene === placement.scene && (
                <Follow {...{ engine, outline, placement, now, layer, run, drag }} />
              )}
              {now.scene === placement.scene && (
                <Precisely {...{ engine, placement, layer, now, run }} rows={rows[at] ?? []} />
              )}
              {entity.kind !== "camera" && entity.kind !== "light" && (
                <Size
                  placement={placement}
                  run={run}
                  changes={rows[at]?.some((one) => one.field === "at.s" && one.keyed) ?? false}
                />
              )}
              <Now id={placement.id} is={where[placement.id]} />
              {now.scene === placement.scene && (
                <Clock {...{ engine, outline, now, run }} placement={placement.id} />
              )}
              {now.scene === placement.scene && (
                <Layers
                  {...{ engine, now, layer, choose, run, drag, baked }}
                  placement={placement.id}
                  moves={placement.moves}
                />
              )}
              <Whole
                {...{ outline, placement, copied, copy, now, run }}
                moves={placement.moves || (rows[at]?.some(({ keyed }) => keyed) ?? false)}
              />
              {now.scene === placement.scene && entity.kind === "camera" && (
                <Rig {...{ engine, outline, placement, now, layer, run }} />
              )}
              {overTime(placement)}
              {placement.moves && !placement.follows && (
                <Points
                  engine={engine}
                  less={less}
                  layer={layer}
                  placement={placement.id}
                  path={paths[placement.id]}
                  on={on?.placement === placement.id ? on : undefined}
                  run={run}
                />
              )}
            </div>
          ))}
          {measures(entity.body) && (
            <Surface
              key={`${entity.id} surface`}
              {...{ engine, run, drag, changes }}
              entity={entity.id}
            />
          )}
          {undo}
        </fieldset>
      )}
      {entity && <Source key={entity.id} engine={engine} entity={entity.id} run={run} />}
      {!entity && !shot && <p>Nothing is chosen</p>}
    </Panel>
  );
}

/** The values that have keys in every one of these, whichever layer that is in. */
function keyedIn(all: ReturnType<typeof useOverTime>): Set<string> {
  const has = all.map((rows) => rows.flatMap(({ field, keyed }) => (keyed ? [field] : [])));
  return new Set(has[0]?.filter((field) => has.every((one) => one.includes(field))));
}

// Rounded first, so that nothing is ever shown as -0.00.
const short = (x: number) => (Math.round(x * 100) / 100 + 0).toFixed(2);

function numbers(all: number[] | null): string {
  return all?.map(short).join(", ") ?? "not a fixed value";
}

type PositionProps = Outline["placements"][number] & Does;

/** Where an entity stands in one scene. */
function Position({ id, scene, p, parent, outline, run, drag, ...one }: PositionProps) {
  const sceneNumber = outline.scenes.find((one) => one.id === scene)?.number;
  const inside = parent && ` inside ${placementName(outline, parent.placement)}`;
  // It is looked through, so there is nothing of it to drag.
  const isCamera = byId(outline.entities, one.entity)?.kind === "camera";
  const now = useSteady(() => p);
  if (!p) return <p>In {sceneNumber}: not a fixed value</p>;
  return (
    <p>
      In {sceneNumber}
      {inside}:{" "}
      <Fields
        labels={["x", "y", "z"]}
        values={p.map(String)}
        does="placement.move"
        enter={(texts) =>
          run({ name: "placement.move", args: { placement: id, p: texts.map(numberIn) as Point } })
        }
        slide={(at) => {
          const held = drag("placement.move");
          // Something that was typed can still be on its way when the hand comes.
          let from: Point | undefined;
          const args = (by: number) => {
            from ??= now() ?? p;
            return { placement: id, p: from.with(at, (from[at] ?? 0) + by) };
          };
          return { ...held, update: (by) => held.update(() => args(by)) };
        }}
      />
      {one.moves && !one.follows && "moves the whole path"}
      {one.follows &&
        "Where it stands when it follows nothing. While a layer makes it follow something, its place is changed under Follow of that layer"}
      {one.follows && !isCamera && " or by dragging it in the picture"}
    </p>
  );
}

type AttachedProps = Omit<Does, "drag"> & { placement: Outline["placements"][number] };

/** With what it goes along. */
function Attached({ placement: { id, parent, k }, outline, run }: AttachedProps) {
  const leans = k.some((x) => x !== 0) && " its shape leans";
  if (!parent) return leans && <p>{leans}</p>;
  const { placement, inheritScale } = parent;
  return (
    <p>
      Attached to {placementName(outline, placement)}{" "}
      <label>
        <input
          type="checkbox"
          data-do="placement.setParent"
          checked={inheritScale}
          onChange={({ target }) => {
            const args = { placement: id, parent: placement, inheritScale: target.checked };
            run({ name: "placement.setParent", args });
          }}
        />{" "}
        Takes its size
      </label>{" "}
      <Do name="placement.setParent" given={{ placement: id, parent: null }}>
        Detach
      </Do>
      {leans}
    </p>
  );
}

/** Where it is at the time that is on screen. */
function Now({ id, is }: { id: string; is: Look["where"][string] | undefined }) {
  if (!is) return null;
  const text =
    "refused" in is
      ? is.refused.say
      : `${numbers(is.p)} m · facing ${numbers(is.facing)} · ${short(is.speed)} m/s`;
  return <p data-now={id}>now: {text}</p>;
}
