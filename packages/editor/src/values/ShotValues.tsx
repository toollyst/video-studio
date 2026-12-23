import { useState } from "react";
import { newId } from "../bridge/id.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { Fields } from "./Values.tsx";

type Props = {
  shot: Outline["shots"][number];
  run: (command: Command) => Promise<boolean>;
  choose: (id: string) => void;
};

/** What there is to know and to change about a shot. */
export function ShotValues({ shot, run, choose }: Props) {
  /** The note while it is typed. It is sent when the field is left. */
  const [note, setNote] = useState<string>();
  const does = (name: string, more?: object) => run({ name, args: { shot: shot.id, ...more } });
  const field = (label: string, value: string, name: string) => (
    <Fields
      labels={[label]}
      values={[value]}
      does={name}
      enter={([text]) => does(name, { [label.toLowerCase()]: text })}
    />
  );
  return (
    <>
      <p>{field("Number", shot.number, "shot.setNumber")}</p>
      <p>{field("Name", shot.name, "shot.rename")}</p>
      <p>
        <label>
          Note{" "}
          <textarea
            aria-label="Note"
            data-do="shot.setNote"
            data-unsent={note !== undefined || undefined}
            value={note ?? shot.note}
            onChange={({ target }) => setNote(target.value)}
            onBlur={async () => {
              if (note !== undefined && note !== shot.note) await does("shot.setNote", { note });
              setNote(undefined);
            }}
          />
        </label>
      </p>
      <p>
        <label>
          <input
            type="checkbox"
            data-do="shot.setEnabled"
            checked={!shot.off}
            onChange={({ target }) => does("shot.setEnabled", { enabled: target.checked })}
          />{" "}
          In the film
        </label>
      </p>
      <button
        type="button"
        data-do="shot.duplicate"
        onClick={async () => {
          const id = newId("sh");
          if (await does("shot.duplicate", { id })) choose(id);
        }}
      >
        Duplicate
      </button>{" "}
      <button type="button" data-do="shot.delete" onClick={() => does("shot.delete")}>
        Take out
      </button>{" "}
    </>
  );
}
