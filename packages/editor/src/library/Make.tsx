import { entered } from "@kopfkino/ui";
import { use, useState } from "react";
import type { Outline } from "../bridge/messages.ts";
import { Do, DoingContext } from "../Do.tsx";
import { nextName } from "../names.ts";

/** Everything that can be made, with the usual measures. */
export const KINDS = {
  Box: { kind: "shape", body: { shape: "box" } },
  Ball: { kind: "shape", body: { shape: "ball" } },
  Cylinder: { kind: "shape", body: { shape: "cylinder" } },
  Cone: { kind: "shape", body: { shape: "cone" } },
  Plane: { kind: "shape", body: { shape: "plane" } },
  Capsule: { kind: "shape", body: { shape: "capsule" } },
  Stairs: { kind: "shape", body: { shape: "stairs" } },
  Ramp: { kind: "shape", body: { shape: "ramp" } },
  Point: { kind: "point" },
  Sun: { kind: "light" },
  Camera: { kind: "camera" },
} as const;
type Kind = keyof typeof KINDS;

const focus = (input: HTMLInputElement | null) => input?.focus();

/** Makes an entity: what it is, then what it is called. */
export function Make({ outline }: { outline: Outline }) {
  const doing = use(DoingContext);
  const [open, setOpen] = useState(false);
  const [kind, setKind] = useState<Kind>();
  const [typed, setTyped] = useState("");
  const names = outline.entities.map(({ name }) => name);
  const usual = kind && nextName(kind, names);
  const close = () => {
    setKind(undefined);
    setTyped("");
    setOpen(false);
  };
  function make(kind: Kind, name: string) {
    // Closed at once, so that a second Enter makes no second one.
    close();
    doing?.act("entity.create", { name, ...KINDS[kind] });
  }
  return (
    <div>
      <Do
        name="entity.create"
        aria-expanded={open}
        onClick={() => (open ? close() : setOpen(true))}
      >
        + Make
      </Do>
      {open &&
        (Object.keys(KINDS) as Kind[]).map((one) => (
          <Do
            key={one}
            name="entity.create"
            aria-pressed={one === kind}
            onClick={() => setKind(one)}
          >
            {one}
          </Do>
        ))}
      {open && kind && usual && (
        <input
          key={kind}
          ref={focus}
          aria-label="Name of the new one"
          placeholder={usual}
          data-do="entity.create"
          data-unsent={typed || undefined}
          value={typed}
          onChange={({ target }) => setTyped(target.value)}
          onKeyDown={({ nativeEvent }) => {
            if (entered(nativeEvent)) make(kind, typed.trim() || usual);
            else if (nativeEvent.key === "Escape" && !nativeEvent.isComposing) close();
          }}
        />
      )}
    </div>
  );
}
