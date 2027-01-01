import type { Command } from "./messages.ts";

/** Nothing when there is nothing to say. */
type Says = () => object | undefined | Promise<object | undefined>;

/** A command that is still being decided while a hand moves. After its end nothing happens. */
export type Drag = {
  /** All arguments of the command as they are now, or what says them once it has begun. */
  update: (args: object | Says) => void;
  /**
   * Runs the command with the last arguments, as one step. Both are over when that is done. When
   * `counts` says that nothing came of it, it is as if nothing had been.
   */
  commit: (counts?: () => boolean) => Promise<void>;
  /** When everything that it was told until now is done. */
  done: () => Promise<unknown>;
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
  let newest: object | Says | undefined;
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
      last = last.then(async () => {
        const says = newest;
        newest = undefined;
        const args = typeof says === "function" ? await says() : says;
        return args && run({ name: "drag.update", args: { args } });
      });
    },
    commit: (counts) =>
      end(async () => {
        if (counts && !counts()) return run({ name: "drag.cancel" });
        // After a commit that was refused, this brings back what was there before.
        if (!(await run({ name: "drag.commit" }))) await run({ name: "drag.cancel" });
      }),
    done: () => last,
    cancel: () => end(() => run({ name: "drag.cancel" })),
  };
}
