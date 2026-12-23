import { expect, test } from "vitest";
import { drag } from "../src/bridge/drag.ts";
import type { Command } from "../src/bridge/messages.ts";

test("only the newest of what comes too fast is sent, and a refused commit is cleared", async () => {
  const asked: Command[] = [];
  const waiting: ((done: boolean) => void)[] = [];
  const run = (command: Command) => {
    asked.push(command);
    return new Promise<boolean>((done) => waiting.push(done));
  };
  const answer = async (done: boolean) => {
    waiting.shift()?.(done);
    await new Promise((later) => setTimeout(later));
  };
  const held = drag(run, "placement.move");
  for (let x = 1; x <= 10; x++) held.update({ x });
  await answer(true);
  for (let x = 11; x <= 20; x++) held.update({ x });
  const ended = held.commit();
  held.update({ x: 21 });
  held.cancel();
  for (const done of [true, true, false, true]) await answer(done);
  await ended;
  expect(asked).toEqual([
    { name: "drag.begin", args: { name: "placement.move" } },
    { name: "drag.update", args: { args: { x: 10 } } },
    { name: "drag.update", args: { args: { x: 20 } } },
    { name: "drag.commit" },
    { name: "drag.cancel" },
  ]);
});
