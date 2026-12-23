import type { Line } from "../src/bridge/engine.ts";
import type { Answer, Ask } from "../src/bridge/messages.ts";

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
    await new Promise((done) => setTimeout(done));
  };
  return { asks, line, answer };
}
