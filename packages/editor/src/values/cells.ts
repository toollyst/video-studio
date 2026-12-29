import type { Turn } from "@kopfkino/ui";
import { createContext } from "react";
import type { Drag } from "../bridge/drag.ts";
import type { Args, Command, Name, Refused } from "../bridge/messages.ts";
import type { Count } from "../bridge/time.ts";
import type { ReadTime } from "./TimeField.tsx";

type Does = {
  run: (command: Command) => Promise<boolean>;
  /** Reads what somebody typed. When it is no amount, whoever typed it is told why. */
  read: (args: Args["amount.read"]) => Promise<number | undefined>;
  time: ReadTime;
};
/** What fields need to change something. These are always the same functions. */
export type Cells = Does & {
  /** How the frames of the film that is chosen are counted. */
  count: Count;
  /** Which one a shot is in its film, from 1 on. */
  numberOf?: (shot: string) => number;
  /** Passes on what the engine said. When that is no, whoever typed it is told why. */
  understood: <Said extends object>(said: Said | Refused | undefined) => Said | undefined;
  /** Without it nothing can be dragged. */
  drag?: (name: Name, seenShot?: string) => Drag;
  /** In a turn, the film and the layer count that were chosen when it was taken. */
  turn: () => Turn & Does;
};
export const CellsContext = createContext<Cells | undefined>(undefined);
