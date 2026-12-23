import { useState } from "react";
import { newId } from "../bridge/id.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { Fields } from "./Fields.tsx";

type Props = {
  shot: Outline["shots"][number];
  run: (command: Command) => Promise<boolean>;
  choose: (id: string) => void;
};

/** What there is to know and to change about a shot. */
export function ShotValues({ shot, run, choose }: Props) {
  /** The note while it is typed. It is sent when the field is left. */
  const [note, setNote] = useState<string>();
  const is = { shot: shot.id };
  return (
    <>
      <p>
        <Fields
          labels={["Number"]}
          values={[shot.number]}
          does="shot.setNumber"
          enter={([number = ""]) => run({ name: "shot.setNumber", args: { ...is, number } })}
        />
      </p>
      <p>
        <Fields
          labels={["Name"]}
          values={[shot.name]}
          does="shot.rename"
          enter={([name = ""]) => run({ name: "shot.rename", args: { ...is, name } })}
        />
      </p>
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
              if (note !== undefined && note !== shot.note) {
                await run({ name: "shot.setNote", args: { ...is, note } });
              }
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
            onChange={({ target }) => {
              run({ name: "shot.setEnabled", args: { ...is, enabled: target.checked } });
            }}
          />{" "}
          In the film
        </label>
      </p>
      <button
        type="button"
        data-do="shot.duplicate"
        onClick={async () => {
          const id = newId("sh");
          if (await run({ name: "shot.duplicate", args: { ...is, id } })) choose(id);
        }}
      >
        Duplicate
      </button>{" "}
      <button
        type="button"
        data-do="shot.delete"
        onClick={() => run({ name: "shot.delete", args: is })}
      >
        Take out
      </button>{" "}
    </>
  );
}
