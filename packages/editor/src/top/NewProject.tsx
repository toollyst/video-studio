import { useState } from "react";
import type { Point } from "../bridge/messages.ts";
import { fromHex } from "../colors.ts";

type Props = {
  make: (kind: "3d" | "flat", color?: Point) => void;
  disabled: boolean;
};

/** Two ways to begin. Nothing is asked, everything can be changed later. */
export function NewProject({ make, disabled }: Props) {
  const [color, setColor] = useState("#000000");
  return (
    <span>
      <button type="button" data-do="project.new" disabled={disabled} onClick={() => make("3d")}>
        New: 3D
      </button>{" "}
      <button
        type="button"
        data-do="project.new"
        disabled={disabled}
        onClick={() => make("flat", fromHex(color))}
      >
        New: photos and text
      </button>{" "}
      <input
        type="color"
        data-do="project.new"
        aria-label="Color behind photos and text"
        value={color}
        onChange={({ target }) => setColor(target.value)}
      />
    </span>
  );
}
