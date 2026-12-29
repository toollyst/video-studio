import type { Asked, Case, Said } from "./speed-worker.ts";

export type { Case, Said };

/** Measures with an engine of its own. Gives what stops it. */
export function measure(
  asked: Omit<Asked, "canvas">,
  on: HTMLCanvasElement,
  heard: (said: Said) => void,
): () => void {
  const worker = new Worker(new URL("./speed-worker.ts", import.meta.url), { type: "module" });
  worker.onmessage = ({ data }: MessageEvent<Said>) => heard(data);
  worker.onerror = (event) => heard({ broken: event.message || "the worker stopped" });
  const canvas = on.transferControlToOffscreen();
  worker.postMessage({ ...asked, canvas } satisfies Asked, [canvas]);
  return () => worker.terminate();
}
