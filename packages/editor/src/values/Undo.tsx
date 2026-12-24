import { Do } from "../Do.tsx";

export function Undo() {
  return (
    <span>
      <Do name="history.undo">Undo</Do> <Do name="history.redo">Redo</Do>
    </span>
  );
}
