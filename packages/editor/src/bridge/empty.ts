import type { ProjectFile } from "./messages.ts";

const CALC = { path: 1, progress: 1, facing: 5, layers: 1, evalOrder: 1, expr: 1, lens: 2 };
const TEXT = JSON.stringify({ format: "project/3", name: "Untitled", calc: CALC });

/** A project with nothing in it. */
export const EMPTY: ProjectFile[] = [
  { path: "project.json", bytes: new TextEncoder().encode(TEXT) },
];
