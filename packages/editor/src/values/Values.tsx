import { Choice } from "@kopfkino/ui";
import { Fragment, type ReactNode, useState } from "react";
import type { Drag } from "../bridge/drag.ts";
import type { Engine } from "../bridge/engine.ts";
import type { Baked, Command, Left, Less, Look, Outline, Path } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { categories } from "../library/kinds.ts";
import type { Chosen } from "../move/layer.ts";
import type { chosenOn } from "../move/path.ts";
import { byId, chosenIn, placementName } from "../names.ts";
import { Panel } from "../Panel.tsx";
import { Arrange } from "./Arrange.tsx";
import { Clock } from "./Clock.tsx";
import { Exposure } from "./Exposure.tsx";
import { Direction } from "./Facing.tsx";
import { Focus } from "./Focus.tsx";
import { Follow } from "./Follow.tsx";
import { Layers } from "./Layers.tsx";
import { Lens } from "./Lens.tsx";
import { brief, KMH, Numbers } from "./Numbers.tsx";
import { type Now as Moment, OverTime, useOverTime } from "./OverTime.tsx";
import { Parts } from "./Parts.tsx";
import { Points } from "./Points.tsx";
import { Precisely } from "./Precisely.tsx";
import { Rig } from "./Rig.tsx";
import { ShotValues } from "./ShotValues.tsx";
import { Source } from "./Source.tsx";
import { Surface } from "./Surface.tsx";
import { fieldOf, MAIN, measuresOf } from "./table.ts";
import { ValueRows } from "./ValueRows.tsx";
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
  /** Whether it is shown in the picture where all is white. */
  stripes: boolean;
  /** How many things in the scene on screen are chosen. */
  many: number;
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
  /** Only one of all the places where it stands is shown, first one of the scene on screen. */
  const [last, setLast] = useState("");
  const place = byId(placements, last) ?? placements.find((one) => one.scene === now.scene);
  const placement = place ?? placements[0];
  if (placement && placement.id !== last) setLast(placement.id);
  const at = placement ? placements.indexOf(placement) : 0;
  const shot = byId(outline.shots, chosen);
  const filming = shot && byId(outline.placements, shot.camera ?? "");
  const change = entity ? placement : filming;
  const [rows = []] = useOverTime(engine, change ? [change.id] : [], now, layer);
  // Where a value of the entity has no keys it is still what that says, so that counts there.
  const its = keyedIn([rows]).filter((field) => /^(body|materials|parts)\./.test(field));
  const others = outline.placements.filter(
    (one) => its.length > 0 && one.entity === entity?.id && one.id !== placement?.id,
  );
  // One that nothing moves can have keys all the same.
  const more = useOverTime(
    engine,
    others.map(({ id }) => id),
    now,
  );
  const changes = new Set(keyedIn([rows, ...more]));
  const overTime = ({ id, scene }: Outline["placements"][number]) => (
    <OverTime {...{ engine, scene, now, run }} placement={id} rows={rows} />
  );
  const lens = (placement: Outline["placements"][number]) => {
    const eye = byId(outline.entities, placement.entity)?.camera ?? MAIN;
    const value = rows.find(({ field }) => field === fieldOf(eye, "body.lens"))?.value;
    return (
      <Fragment key={`${placement.id} lens`}>
        <Lens {...{ engine, outline, placement, value, now, run }} />
        <Exposure {...{ engine, outline, placement, now, stripes: props.stripes, run }} />
        <Focus {...{ engine, outline, placement, now, layer, run }} />
      </Fragment>
    );
  };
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
          <ShotValues key={shot.id} engine={engine} outline={outline} shot={shot} run={run} />
          {filming && lens(filming)}
          {filming && overTime(filming)}
          {undo}
        </fieldset>
      )}
      {entity && (
        <fieldset>
          <legend>Chosen</legend>
          <p>
            {entity.kind}{" "}
            <Choice
              label="Category"
              does="entity.setCategory"
              value={entity.category}
              options={categories(entity.category)}
              choose={(category) =>
                run({
                  name: "entity.setCategory",
                  args: { entity: entity.id, category },
                } as Command)
              }
            />
          </p>
          <Numbers
            as="speed"
            labels={["Usual speed"]}
            show={(speed) => brief(speed * KMH, 3)}
            values={[entity.speed]}
            min={0}
            does="entity.setCruise"
            args={([speed]) => ({ entity: entity.id, speed })}
          />{" "}
          {entity.cruise !== null && (
            <Do name="entity.setCruise" given={{ entity: entity.id }}>
              As its category
            </Do>
          )}
          <ValueRows kind="entity" of={{ id: entity.id, entity }} />
          <Parts
            key={`${entity.id} parts`}
            {...{ engine, entity, placement, now, run }}
            rows={rows.filter((is) => changes.has(is.field))}
          />
          {placement && placements.length > 1 && (
            <p>
              Where it stands: {at + 1} of {placements.length.toLocaleString("en")}{" "}
              {(["Previous", "Next"] as const).map((name, back) => {
                const to = placements[at + (back ? 1 : -1)];
                const off = to ? undefined : "There is no other one";
                return (
                  <Do key={name} name="view.choose" off={off} onClick={() => to && setLast(to.id)}>
                    {name}
                  </Do>
                );
              })}
            </p>
          )}
          {placement && (
            <div key={placement.id} data-placement={placement.id}>
              <Stands placement={placement} outline={outline} />
              {entity.camera !== null && lens(placement)}
              {now.scene === placement.scene && <Arrange count={props.many} />}
              <Attached placement={placement} outline={outline} run={run} />
              <Direction {...{ engine, outline, entity, placement, layer, now, rows, run }} />
              {now.scene === placement.scene && (
                <Follow {...{ engine, outline, placement, now, layer, run, drag }} />
              )}
              {now.scene === placement.scene && (
                <Precisely {...{ engine, placement, layer, now, run }} rows={rows} />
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
                moves={placement.moves || rows.some(({ keyed }) => keyed)}
              />
              {now.scene === placement.scene && entity.camera !== null && (
                <Rig {...{ engine, outline, placement, now, layer, run }} />
              )}
              {overTime(placement)}
              {placement.moves && !placement.follows && (
                <Points
                  engine={engine}
                  less={less}
                  layer={layer}
                  placement={placement.id}
                  scene={placement.scene}
                  now={now}
                  path={paths[placement.id]}
                  on={on?.placement === placement.id ? on : undefined}
                  run={run}
                />
              )}
            </div>
          )}
          {slotsOf(entity).map((slot) => (
            <Surface
              key={`${entity.id} surface ${slot}`}
              {...{ engine, run, changes, slot }}
              entity={entity.id}
            />
          ))}
          {undo}
        </fieldset>
      )}
      {entity && <Source key={entity.id} engine={engine} entity={entity.id} run={run} />}
      {!entity && !shot && <p>Nothing is chosen</p>}
    </Panel>
  );
}

/** The materials that its shapes look like. */
const slotsOf = ({ parts }: Outline["entities"][number]) => [
  ...new Set(parts.flatMap((part) => (measuresOf(part) ? [part.material] : []))),
];

/** The values that have keys in every one of these, whichever layer that is in. */
function keyedIn(all: ReturnType<typeof useOverTime>): string[] {
  const [first = [], ...others] = all.map(
    (rows) => new Set(rows.flatMap(({ field, keyed }) => (keyed ? [field] : []))),
  );
  return [...first].filter((field) => others.every((one) => one.has(field)));
}

// Rounded first, so that nothing is ever shown as -0.00.
const short = (x: number) => (Math.round(x * 100) / 100 + 0).toFixed(2);

function numbers(all: number[] | null): string {
  return all?.map(short).join(", ") ?? "not a fixed value";
}

/** In which scene it stands, and what moving it there does. */
function Stands({ placement, outline }: Omit<AttachedProps, "run">) {
  const { scene, parent, moves, follows } = placement;
  const inside = parent && ` inside ${placementName(outline, parent.placement)}`;
  // It is looked through, so there is nothing of it to drag.
  const isCamera = byId(outline.entities, placement.entity)?.kind === "camera";
  return (
    <p>
      In {byId(outline.scenes, scene)?.number}
      {inside} {moves && !follows && "moves the whole path"}
      {follows &&
        "Where it stands when it follows nothing. While a layer makes it follow something, its place is changed under Follow of that layer"}
      {follows && !isCamera && " or by dragging it in the picture"}{" "}
      <Do name="placement.toGround">To the ground</Do>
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
