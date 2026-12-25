import { memo, useState } from "react";
import { fromHex } from "../colors.ts";
import { Do } from "../Do.tsx";

/** Two ways to begin. Nothing is asked, everything can be changed later. */
export const NewProject = memo(function NewProject() {
  const [color, setColor] = useState("#000000");
  return (
    <span>
      <Do name="project.new" given={{ kind: "3d" }}>
        New: 3D
      </Do>{" "}
      <Do name="project.new" given={{ kind: "flat", color: fromHex(color) }}>
        New: photos and text
      </Do>{" "}
      <input
        type="color"
        data-do="project.new"
        aria-label="Color behind photos and text"
        value={color}
        onChange={({ target }) => setColor(target.value)}
      />
    </span>
  );
});
