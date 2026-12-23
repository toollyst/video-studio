import type { ProjectFile } from "./messages.ts";

const TEXT = '{"format":"project/1","name":"Untitled"}';

/** A project with nothing in it. */
export const EMPTY: ProjectFile[] = [
  { path: "project.json", bytes: new TextEncoder().encode(TEXT) },
];
