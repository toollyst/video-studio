import { Texts } from "@kopfkino/ui";
import { use } from "react";
import type { Engine } from "../bridge/engine.ts";
import { useWatch } from "../use.ts";
import { Covered } from "./Covered.tsx";
import { CellsContext } from "./cells.ts";
import { CALCULATED, FIXED, KEYED, Numbers } from "./Numbers.tsx";
import type { Now } from "./OverTime.tsx";
import { fieldOf, MAIN, type Of, TABLE, type ValueRow } from "./table.ts";
import { BELOW, isEven, numbersIn, numbersNow, withNumbers } from "./value.ts";

type Props = {
  /** What it is, see `TABLE`. */
  kind: string;
  of: Of;
  table?: typeof TABLE;
  engine?: Engine | undefined;
  now?: Now | undefined;
};

/** All values of a thing that its lines in the table say. */
export function ValueRows({ kind, table = TABLE, of, ...more }: Props) {
  return table[kind]?.map((row) => (
    <Row key={`${of.id} ${of.part?.part} ${row.label}`} row={row} of={of} {...more} />
  ));
}

type RowProps = Omit<Props, "kind" | "table"> & { row: ValueRow };

function Row({ row, of, engine, now }: RowProps) {
  const cells = use(CellsContext);
  const { path, as, does, min, max, step } = row;
  const own = path?.startsWith("body.") ? (of.part?.part ?? MAIN) : undefined;
  const labels = [row.label].flat();
  const its = of.rows?.find(({ field }) => field === (own && path ? fieldOf(own, path) : path));
  if (its?.keys && of.placement && as !== "text")
    return <Keyed {...{ row, now, engine }} is={its} placement={of.placement.id} />;
  const name = labels.join(", ");
  if (its?.keyed) return <p>{`${name}: ${BELOW}`}</p>;
  const is = row.read(of);
  if (is === undefined) return null;
  if (is === null) return <Unfixed {...{ engine, row, name, own }} id={of.id} />;
  if (typeof is === "string") return <p>{`${name} ${is}`}</p>;
  if (as === "text")
    return (
      <p>
        <Texts
          {...{ labels, does }}
          values={is.map(String)}
          enter={async (texts) => {
            const command = { name: does, args: row.args(of, texts, 0) };
            return (await cells?.run(command as Parameters<typeof cells.run>[0])) ?? false;
          }}
        />
      </p>
    );
  return (
    <p>
      <Numbers
        {...{ as, labels, does, min, max }}
        about={String(of.alone)}
        {...(step && { step })}
        values={is.map(Number)}
        mark={path === undefined ? undefined : row.moves?.(of) ? KEYED : FIXED}
        args={(values, { at, hand }) => {
          const args = row.args(of, values, at);
          // A hand only goes no further.
          return "refused" in args && hand ? undefined : cells?.understood(args);
        }}
      />
    </p>
  );
}

type KeyedProps = {
  row: ValueRow;
  is: NonNullable<Of["rows"]>[number];
  placement: string;
  now: Now | undefined;
  engine: Engine | undefined;
};

/** What it is at the moment on screen. Another number is only there from then on. */
function Keyed({ row, is, placement, now, engine }: KeyedProps) {
  const { as, label, min, max, step } = row;
  const { field, value } = is;
  const all = numbersIn(value);
  const one = isEven(field, all);
  const { when = { t: 0 }, shot } = now?.moment ?? {};
  return (
    <p>
      <Numbers
        about={`${placement} ${now?.about}`}
        ask={() => numbersNow(engine, now, placement, field)}
        as={as === "text" ? "number" : as}
        labels={[label].flat()}
        {...{ min, max }}
        {...(step && { step })}
        values={one ? all.slice(0, 1) : all}
        mark={KEYED}
        does="motion.setValueKey"
        seen={shot}
        args={(values, { ids }) => {
          const v = withNumbers(value, one ? all.map(() => values[0] ?? 0) : values);
          return { of: placement, field, ...when, v, ...ids };
        }}
      />{" "}
      <Covered {...{ engine, placement, is }} t={now?.t} />
    </p>
  );
}

type UnfixedProps = Pick<RowProps, "engine" | "row"> & {
  id: string;
  name: string;
  /** The part of an entity in which it is written. */
  own: string | undefined;
};

/** Something else than a fixed value: calculated, or something that nobody can show here. */
function Unfixed({ engine, row, id, name, own }: UnfixedProps) {
  const way = [...(own ? ["parts", own] : []), ...(row.path?.split(".") ?? [])];
  const said = useWatch(engine, "value.fields", { of: id, path: way.slice(0, -1) });
  const is = said && "fields" in said && said.fields.find((one) => one.name === way.at(-1))?.is;
  if (row.as === "text" || typeof is !== "object" || is === null || !("f" in is))
    return <p>{`${name}: not a fixed value`}</p>;
  const labels = [row.label].flat();
  return (
    <p>
      <Numbers
        {...{ as: row.as, labels, does: row.does }}
        values={labels.map(() => Number.NaN)}
        mark={CALCULATED}
        off="not calculated yet"
        args={() => undefined}
      />
    </p>
  );
}
