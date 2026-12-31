import type { Store } from "../bridge/keep/store.ts";
import { Do } from "../Do.tsx";
import { useValue } from "../use.ts";

/** Whether another tab changes the project, and how to go on with it here. */
export function Turn({ store }: { store: Store }) {
  const saving = useValue(store.saving);
  const came = useValue(store.came);
  if (!saving) return null;
  const { editing, turnWhy } = saving;
  if (editing === "here") return came ? <p data-editing="here">You can edit here now</p> : null;
  const why = turnWhy && ` (${turnWhy})`;
  return (
    <p data-editing={editing}>
      {editing === "waiting" && `Waiting for the other tab…${why}`}
      {editing === "tab" && (
        <>
          Being edited in another tab{why} <Do name="project.editHere">Edit here</Do>
        </>
      )}
      {editing === "taken" && (
        <>
          Another tab took this project over. What you did last is only here.{" "}
          <Do name="project.keepInBrowser">Keep mine as a new project</Do>{" "}
          <Do name="project.followOther">Follow the other tab</Do>
        </>
      )}
    </p>
  );
}
