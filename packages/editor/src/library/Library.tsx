import { entered, useSame, useSteady } from "@kopfkino/ui";
import { memo, type ReactNode, use, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Outline } from "../bridge/messages.ts";
import { Do, DoingContext } from "../Do.tsx";
import { byId, chosenIn, numberedAlike } from "../names.ts";
import { Panel } from "../Panel.tsx";
import { useDefaults, useOnScreen } from "../use.ts";
import { SmallPicture } from "../view/SmallPicture.tsx";
import { allCategories } from "./kinds.ts";
import { Make } from "./Make.tsx";
import { Mesh } from "./Mesh.tsx";

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  /** An entity that is not spoken of. */
  quiet: string | undefined;
  chosen: string;
  /** Something is on its way into the scene already. */
  disabled: boolean;
  /** Begins to carry one of them over the pictures. It is always the same function. */
  carry: (id: string, from: PointerEvent) => void;
  /** What there is to choose for all of them. */
  children: ReactNode;
};

type Row = Pick<Outline["entities"][number], "id" | "name" | "category"> & {
  /** Whether there is something to see. */
  looks: boolean;
  /** With a number when another one is called the same. */
  shown: string;
  /** Above the first one of its category. */
  head: string | undefined;
};
type RowsProps = Pick<Props, "engine" | "chosen" | "disabled" | "carry"> & {
  rows: Row[];
  remove: (id: string) => void;
};

/** There can be hundreds, so only those are drawn again about which something is new. */
const Rows = memo(function Rows({ rows, chosen, ...more }: RowsProps) {
  return (
    <ul aria-label="Entities">
      {rows.map((row) => (
        <Line key={row.id} row={row} isChosen={row.id === chosen} {...more} />
      ))}
    </ul>
  );
});

type LineProps = Omit<RowsProps, "rows" | "chosen"> & { row: Row; isChosen: boolean };

const Line = memo(function Line({ engine, row, isChosen, disabled, remove, carry }: LineProps) {
  const { id, name, shown, category, looks, head } = row;
  const [naming, setNaming] = useState(false);
  return (
    <li>
      {head && <h3>{head}</h3>}
      {naming ? (
        <Rename id={id} name={name} done={() => setNaming(false)} />
      ) : (
        <Do
          name="view.choose"
          given={{ id }}
          aria-pressed={isChosen}
          onDoubleClick={() => setNaming(true)}
          onPointerDown={({ button, nativeEvent }) => button === 0 && carry(id, nativeEvent)}
        >
          {looks && <Look engine={engine} entity={id} />}
          {shown} ({category})
        </Do>
      )}
      <Do name="placement.drop" given={{ entity: id }} disabled={disabled}>
        Put in the scene
      </Do>
      {isChosen && (
        <>
          <Do name="placement.hold" given={{ entity: id }}>
            Take in hand
          </Do>
          <Do name="entity.duplicate" given={{ entity: id }}>
            Duplicate
          </Do>
          <Do name="entity.delete" given={{ entity: id }} onClick={() => remove(id)}>
            Delete
          </Do>
        </>
      )}
    </li>
  );
});

/** How it looks. Nothing is drawn for those that nobody sees. */
function Look({ engine, entity }: { engine: Engine | undefined; entity: string }) {
  const [ref, isSeen] = useOnScreen();
  return (
    <span ref={ref} className="look">
      {isSeen && <SmallPicture engine={engine} of={{ entity }} />}
    </span>
  );
}

const marked = (input: HTMLInputElement | null) => input?.select();

/** The name where it stands in the list, until Enter or until something else is pressed. */
function Rename({ id, name, done }: { id: string; name: string; done: () => void }) {
  const doing = use(DoingContext);
  const [typed, setTyped] = useState(name);
  const end = () => {
    done();
    if (typed.trim() && typed !== name) doing?.act("entity.rename", { entity: id, name: typed });
  };
  return (
    <input
      ref={marked}
      aria-label={`New name of ${name}`}
      data-do="entity.rename"
      data-unsent={typed !== name || undefined}
      value={typed}
      onChange={({ target }) => setTyped(target.value)}
      onBlur={end}
      onKeyDown={(event) => {
        if (entered(event.nativeEvent)) event.currentTarget.blur();
        if (!entered(event.nativeEvent, "Escape")) return;
        event.preventDefault();
        done();
      }}
    />
  );
}

const many = (n: number, one: string) => `${n.toLocaleString("en")} ${one}${n === 1 ? "" : "s"}`;

/** Everything there is to put into scenes. */
export function Library({ engine, outline, quiet, chosen, disabled, carry, children }: Props) {
  const doing = use(DoingContext);
  const [asked, setAsked] = useState("");
  const { entity } = chosenIn(outline, chosen);
  const shown = outline.entities.filter(({ id }) => id !== quiet);
  const names = numberedAlike(shown.map(({ name }) => name));
  const all = shown.map(({ id, name, category, parts }, at) => {
    const looks = parts.some(({ kind }) => kind === "shape");
    return { id, name, category, looks, shown: names[at] ?? name };
  });
  const groups = Map.groupBy(all, ({ category }) => category);
  useDefaults();
  const categories = allCategories();
  const known = categories.map(({ is }) => is);
  // A newer version may know more of them.
  const order = [...known, ...[...groups.keys()].filter((is) => !known.includes(is))];
  const rows = useSame(
    order.flatMap((is, at) => {
      const its = groups.get(is) ?? [];
      const head = `${categories[at]?.many ?? is} ${its.length}`;
      return its.map((row, n): Row => ({ ...row, head: n ? undefined : head }));
    }),
  );
  const placed = (id: string) => outline.placements.filter((one) => one.entity === id);
  const goes = byId(outline.entities, asked);
  const its = goes ? placed(goes.id) : [];
  const from = new Set(its.map(({ id }) => id));
  const shots = goes ? outline.shots.filter(({ camera }) => camera && from.has(camera)) : [];
  const now = (id: string) => {
    setAsked("");
    doing?.act("entity.delete", { entity: id });
  };
  const remove = useSteady((id: string) => (placed(id).length ? setAsked(id) : now(id)));
  return (
    <Panel is="library" label="Library">
      <Make outline={outline} />
      {goes && (
        <div role="alertdialog" aria-label={`Delete ${goes.name}?`}>
          <p>
            {goes.name} stands in {many(its.length, "place")}. It goes from there too
            {its.some(({ pinned }) => pinned) && ", also where it is pinned"}.
            {shots.length > 0 &&
              ` ${many(shots.length, "shot")} ${shots.length === 1 ? "loses its" : "lose their"} camera.`}
          </p>
          <Do name="entity.delete" given={{ entity: goes.id }} onClick={() => now(goes.id)}>
            Delete it
          </Do>
          <Do name="entity.delete" onClick={() => setAsked("")}>
            Keep it
          </Do>
        </div>
      )}
      <h2>Entities</h2>
      {children}
      <Rows {...{ engine, rows, chosen, disabled, remove, carry }} />
      {entity && <Mesh engine={engine} entity={entity.id} />}
    </Panel>
  );
}
