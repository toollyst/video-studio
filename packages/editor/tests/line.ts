import type { Line } from "../src/bridge/engine.ts";
import type { Answer, Ask, Command } from "../src/bridge/messages.ts";

/** A command that no engine sees, so it can be called anything. */
export const named = (name: string, args?: object) => ({ name, args }) as unknown as Command;

/** Everything that arrives at a worker stands in one line, also what it tells itself. */
export class Channel {
  port1 = { onmessage: () => {} };
  port2 = { postMessage: () => void setImmediate(() => this.port1.onmessage()) };
}

/** A worker that is only written to, and answers when the test says so. */
export function line() {
  const asks: Ask[] = [];
  const line: Line = {
    postMessage: (ask: Ask) => asks.push(ask),
    terminate: () => {},
    onmessage: null,
    onerror: null,
  };
  const answer = async (data: Answer) => {
    line.onmessage?.({ data } as MessageEvent);
    await new Promise((done) => setImmediate(done));
  };
  return { asks, line, answer };
}
