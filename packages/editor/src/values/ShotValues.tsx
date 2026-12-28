import { Choice, useTyped } from "@kopfkino/ui";
import { use, useState } from "react";
import { newId } from "../bridge/id.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { timeText } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { byId, camerasIn, numbered } from "../names.ts";
import { timeOf } from "../timeline/Blocks.tsx";
import { lengthOf } from "../timeline/Strip.tsx";
import { CellsContext } from "./cells.ts";
import { fraction, Numbers, short } from "./Numbers.tsx";
import { TimeField } from "./TimeField.tsx";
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
  const cells = use(CellsContext);
  const [keep, setKeep] = useState("action");
  const cameras = numbered(outline, camerasIn(outline, shot.scene));
  const isShared = row.some(({ id, camera }) => camera && camera === shot.camera && id !== shot.id);
  const trim = (by: number) => run({ name: "shot.trim", args: { ...is, edge: "end", by } });
  const note = useTyped(shot.note, (note) => run({ name: "shot.setNote", args: { ...is, note } }));
  return (
    <>
      {film && <p data-time>{timeOf(shot.length, start, film)}</p>}
      {film && cells && (
        <p>
          <TimeField
            label="How long"
            as="length"
            film={film.id}
            value={timeText(shot.length, cells.count)}
            now={shot.length}
            does="shot.trim"
            read={cells.time}
            enter={({ t = shot.length }) => trim(t - shot.length)}
          />
        </p>
      )}
      <ValueRows kind="shot" of={{ id: shot.id, shot }} />
      <p>
        <Numbers
          as="number"
          labels={["Speed of the shot"]}
          values={[shot.rate ? (100 * shot.rate[0]) / shot.rate[1] : 100]}
          show={(x) => short(x, 2)}
          step={1}
          unit="%"
          does="shot.setTimeMap"
          args={([percent = 100]) => ({
            ...is,
            rate: fraction(percent / 100),
            // Without it all that happens stays.
            ...(keep === "length" && { keep }),
          })}
        />
        {!shot.rate && " It changes in the shot. "}
        <Choice
          label="and keep"
          does="shot.setTimeMap"
          value={keep}
          options={[
            ["action", "all that happens"],
            ["length", "how long it is"],
          ]}
          choose={setKeep}
        />
      </p>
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
      {cameras.length > 0 && (
        <Choice
          label="Once more with"
          does="shot.again"
          value=""
          options={[["", "…"], ...cameras]}
          choose={(camera) => {
            if (camera) run({ name: "shot.again", args: { id: newId("sh"), ...is, camera } });
          }}
        />
      )}{" "}
      {isShared && (
        <Do name="camera.forkForShot" given={is}>
          A camera of its own
        </Do>
      )}{" "}
      <Do name="shot.delete" given={is}>
        Take out
      </Do>{" "}
    </>
  );
}
