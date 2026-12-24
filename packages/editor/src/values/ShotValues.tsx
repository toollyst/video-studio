import { useState } from "react";
import type { Command, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { Fields } from "./Fields.tsx";

type Props = {
  shot: Outline["shots"][number];
  run: (command: Command) => Promise<boolean>;
};

/** What there is to know and to change about a shot. */
export function ShotValues({ shot, run }: Props) {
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
      <Do name="shot.duplicate" given={is}>
        Duplicate
      </Do>{" "}
      <Do name="shot.delete" given={is}>
        Take out
      </Do>{" "}
    </>
  );
}
