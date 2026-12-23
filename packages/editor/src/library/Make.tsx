import { useState } from "react";
import { newId } from "../bridge/id.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { entered } from "../keys.ts";
import { nextName } from "../names.ts";

/** Everything that can be made, with the usual measures. */
const KINDS = {
  Box: { kind: "shape", body: { shape: "box" } },
  Ball: { kind: "shape", body: { shape: "ball" } },
  Plane: { kind: "shape", body: { shape: "plane" } },
  Sun: { kind: "light" },
  Camera: { kind: "camera" },
} as const;
type Kind = keyof typeof KINDS;

type Props = {
  outline: Outline;
  run: (command: Command) => Promise<boolean>;
  choose: (id: string) => void;
};

const focus = (input: HTMLInputElement | null) => input?.focus();

/** Makes an entity: what it is, then what it is called. */
export function Make({ outline, run, choose }: Props) {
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
  async function make(kind: Kind, name: string) {
    // Closed at once, so that a second Enter makes no second one.
    close();
    const id = newId("en");
    const { body, ...is } = { body: undefined, ...KINDS[kind] };
    if (await run({ name: "entity.create", args: { id, name, ...is, body } })) choose(id);
  }
  return (
    <div>
      <button
        type="button"
        data-do="entity.create"
        aria-expanded={open}
        onClick={() => (open ? close() : setOpen(true))}
      >
        + Make
      </button>
      {open &&
        (Object.keys(KINDS) as Kind[]).map((one) => (
          <button
            key={one}
            type="button"
            data-do="entity.create"
            aria-pressed={one === kind}
            onClick={() => setKind(one)}
          >
            {one}
          </button>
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
