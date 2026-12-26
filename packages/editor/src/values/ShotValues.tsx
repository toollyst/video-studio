import { useTyped } from "@kopfkino/ui";
import type { Command, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { byId } from "../names.ts";
import { timeOf } from "../timeline/Blocks.tsx";
import { lengthOf } from "../timeline/Strip.tsx";
import { ValueRows } from "./ValueRows.tsx";

type Props = {
  outline: Outline;
  shot: Outline["shots"][number];
  run: (command: Command) => Promise<boolean>;
};

/** What there is to know and to change about a shot. */
export function ShotValues({ outline, shot, run }: Props) {
  const is = { shot: shot.id };
  const film = byId(outline.films, shot.film);
  const row = outline.shots.filter((one) => one.film === shot.film);
  const start = shot.off ? undefined : lengthOf(row.slice(0, row.indexOf(shot)));
  const note = useTyped(shot.note, (note) => run({ name: "shot.setNote", args: { ...is, note } }));
  return (
    <>
      {film && <p data-time>{timeOf(shot.length, start, film)}</p>}
      <ValueRows kind="shot" of={{ id: shot.id, shot }} />
      <p>
        <label>
          Note <textarea aria-label="Note" data-do="shot.setNote" {...note} />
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
