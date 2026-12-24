import type { Command } from "./messages.ts";

/** A command that is still being decided while a hand moves. After its end nothing happens. */
export type Drag = {
  /** All arguments of the command as they are now, or what says them once it has begun. */
  update: (args: object | (() => object)) => void;
  /** Runs the command with the last arguments, as one step. Both are over when that is done. */
  commit: () => Promise<void>;
  /** As if nothing had been. */
  cancel: () => Promise<void>;
};

/**
 * Starts to drag the command with this name. `run` says whether it was done and never fails.
 * A hand is faster than the engine: of what comes during an answer only the newest is sent.
 * The shot that is on screen now counts until the end.
 */
export function drag(
  run: (command: Command) => Promise<boolean>,
  name: string,
  seenShot?: string,
): Drag {
  let newest: object | (() => object) | undefined;
  let over = false;
  let last: Promise<unknown> = run({ name: "drag.begin", args: { name }, seenShot });

  async function end(how: () => Promise<unknown>) {
    if (!over) last = last.then(how);
    over = true;
    await last;
  }
  return {
    update(args) {
      if (over) return;
      const waiting = newest !== undefined;
      newest = args;
      if (waiting) return;
      last = last.then(() => {
        const args = typeof newest === "function" ? newest() : newest;
        const command: Command = { name: "drag.update", args: { args } };
        newest = undefined;
        return run(command);
      });
    },
    commit: () =>
      end(async () => {
        // After a commit that was refused, this brings back what was there before.
        if (!(await run({ name: "drag.commit" }))) await run({ name: "drag.cancel" });
      }),
    cancel: () => end(() => run({ name: "drag.cancel" })),
  };
}
