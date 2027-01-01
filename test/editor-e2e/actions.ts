import type { Editor } from "./editor.ts";

/**
 * One thing that somebody does. `on` is chosen before it. `again` is false when a second time makes
 * no difference, because the same value is there already.
 */
export type Action = {
  name: string;
  on?: "Red" | "Camera A";
  again?: false;
  /** After these it cannot be done, and that is meant that way. */
  notAfter?: string[];
  do: (editor: Editor) => Promise<void>;
};

export const actions: Action[] = [
  { name: "move x", on: "Red", again: false, do: (e) => e.type("x", "1.5") },
  { name: "move up", on: "Red", again: false, do: (e) => e.type("y", "0.7") },
  { name: "turn y", on: "Red", again: false, do: (e) => e.type("turn y", "30") },
  { name: "size", on: "Red", again: false, do: (e) => e.type("size", "1.4") },
  { name: "flip x", on: "Red", do: (e) => e.press("Flip x") },
  { name: "drag in the picture", on: "Red", do: (e) => e.dragChosen([60, 0]) },
  { name: "pin", on: "Red", again: false, do: (e) => e.press("Pin this") },
  { name: "duplicate", on: "Red", do: (e) => e.press("Duplicate here") },
  { name: "take out", on: "Red", do: (e) => e.find("Take out of the scene") },
  { name: "new layer", on: "Red", do: (e) => e.press("New layer") },
  {
    name: "x over time",
    // Then a path says where it is, and the page says so.
    notAfter: ["go there"],
    on: "Red",
    again: false,
    do: (e) => e.press("Place x over time"),
  },
  {
    name: "go there",
    on: "Red",
    do: async (e) => {
      await e.press("Go there");
      await e.choose([0.3, 0.85]);
      await e.key("Enter");
    },
  },
  { name: "fog", do: (e) => e.tick("Fog") },
  { name: "dark corners", again: false, do: (e) => e.type("Dark corners", "0.8") },
  { name: "daylight", again: false, do: (e) => e.type("Daylight", "0.5") },
  {
    name: "exposure",
    // Then the exposure follows the sky, and has no field.
    notAfter: ["night"],
    again: false,
    do: (e) => e.type("Exposure of the scene", "13"),
  },
  { name: "night", again: false, do: (e) => e.press("Night of a film") },
  { name: "scene number", again: false, do: (e) => e.type("Scene number", "007") },
  {
    name: "cut here",
    again: false,
    do: async (e) => {
      await e.type("Frame", "60");
      await e.press("Cut here");
    },
  },
  { name: "new shot", do: (e) => e.press("+ Shot") },
  { name: "add a lamp", do: (e) => e.add("Lamp", "Bulb") },
  { name: "add a camera", do: (e) => e.add("Camera", "Second") },
  { name: "add a ball", do: (e) => e.add("Ball", "Green") },
  {
    name: "lens",
    on: "Camera A",
    again: false,
    do: async (e) => {
      await e.type("Length of the lens", "85");
    },
  },
  {
    name: "aperture",
    on: "Camera A",
    again: false,
    do: async (e) => {
      await e.type("Aperture f/", "2");
    },
  },
  { name: "aim", do: (e) => e.aim([40, 10]) },
];
