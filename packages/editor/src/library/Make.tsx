import { entered } from "@kopfkino/ui";
import { use, useState } from "react";
import type { Outline } from "../bridge/messages.ts";
import { Do, DoingContext } from "../Do.tsx";
import { nextName } from "../names.ts";
import { useDefaults } from "../use.ts";
import { allCategories, kinds, madeOf, type Of } from "./kinds.ts";

const focus = (input: HTMLInputElement | null) => input?.focus();

/** Makes an entity: what it is, what stands for it, and what it is called. */
export function Make({ outline }: { outline: Outline }) {
  const doing = use(DoingContext);
  const [open, setOpen] = useState(false);
  const [is, setIs] = useState<{ kind: string; of?: Of }>();
  useDefaults();
  const all = Object.entries(kinds());
  // What stands for something is a shape. A light and a camera are what they are.
  const shapes = all.filter(([, { kind }]) => !kind || kind === "shape" || kind === "point");
  const others = all.filter((one) => !shapes.includes(one)).map(([name]) => name);
  const first = [...allCategories().filter(({ as }) => as), ...others];
  const [typed, setTyped] = useState("");
  const usual =
    is &&
    nextName(
      is.of?.one ?? is.kind,
      outline.entities.map(({ name }) => name),
    );
  const close = () => {
    setIs(undefined);
    setTyped("");
    setOpen(false);
  };
  function make({ kind, of }: NonNullable<typeof is>, name: string) {
    // Closed at once, so that a second Enter makes no second one.
    close();
    doing?.act("entity.create", { name, ...madeOf(kind, of) });
  }
  const pick = (name: string, pressed: boolean, next: NonNullable<typeof is>) => (
    <Do key={name} name="entity.create" aria-pressed={pressed} onClick={() => setIs(next)}>
      {name}
    </Do>
  );
  return (
    <div>
      <Do
        name="entity.create"
        aria-expanded={open}
        onClick={() => (open ? close() : setOpen(true))}
      >
        + Make
      </Do>
      {open && (
        <div>
          {first.map((one) =>
            typeof one === "string"
              ? pick(one, is?.kind === one, { kind: one })
              : pick(one.one, is?.of?.is === one.is, { kind: one.as ?? "Box", of: one }),
          )}
        </div>
      )}
      {open && (
        <div>
          {shapes.map(([kind, one]) => {
            // A point is nobody, whatever was chosen before.
            const of = one.kind === "point" ? undefined : is?.of;
            return pick(kind, is?.kind === kind, { kind, ...(of && { of }) });
          })}
        </div>
      )}
      {is && usual && (
        <input
          key={`${is.of?.is} ${is.kind}`}
          ref={focus}
          aria-label="Name of the new one"
          placeholder={usual}
          data-do="entity.create"
          data-unsent={typed || undefined}
          value={typed}
          onChange={({ target }) => setTyped(target.value)}
          onKeyDown={(event) => {
            if (entered(event.nativeEvent)) make(is, typed.trim() || usual);
            if (!entered(event.nativeEvent, "Escape")) return;
            event.preventDefault();
            close();
          }}
        />
      )}
    </div>
  );
}
