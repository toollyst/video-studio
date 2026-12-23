import { useState } from "react";

type Props = {
  make: (kind: "3d" | "flat", color?: number[]) => void;
  disabled: boolean;
};

/** Two ways to begin. Nothing is asked, everything can be changed later. */
export function NewProject({ make, disabled }: Props) {
  const [color, setColor] = useState("#000000");
  const parts = [1, 3, 5].map((at) => Number.parseInt(color.slice(at, at + 2), 16) / 255);
  return (
    <span>
      <button type="button" data-do="project.new" disabled={disabled} onClick={() => make("3d")}>
        New: 3D
      </button>{" "}
      <button
        type="button"
        data-do="project.new"
        disabled={disabled}
        onClick={() => make("flat", parts)}
      >
        New: photos and text
      </button>{" "}
      <input
        type="color"
        aria-label="Color behind photos and text"
        value={color}
        onChange={({ target }) => setColor(target.value)}
      />
    </span>
  );
}
