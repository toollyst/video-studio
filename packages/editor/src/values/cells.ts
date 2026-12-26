import type { Turn } from "@kopfkino/ui";
import { createContext } from "react";
import type { Drag } from "../bridge/drag.ts";
import type { Args, Command, Name } from "../bridge/messages.ts";

type Does = {
  run: (command: Command) => Promise<boolean>;
  /** Reads what somebody typed. When it is no amount, whoever typed it is told why. */
  read: (args: Args["amount.read"]) => Promise<number | undefined>;
};
/** What fields need to change something. These are always the same functions. */
export type Cells = Does & {
  /** Without it nothing can be dragged. */
  drag?: (name: Name, seenShot?: string) => Drag;
  /** In a turn, the film and the layer count that were chosen when it was taken. */
  turn: () => Turn & Does;
};
export const CellsContext = createContext<Cells | undefined>(undefined);
