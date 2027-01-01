// Runs where the sound device asks for its samples, and gives it those that wait in the queue.
import { Queue } from "./queue.ts";

declare const currentFrame: number;
declare const registerProcessor: (name: string, of: new () => object) => void;
declare class AudioWorkletProcessor {
  readonly port: MessagePort;
}

/** What it is told: samples for so many moments from `at` on, or that it is over. */
export type ToSpeaker = { at: number; samples: Float32Array<ArrayBuffer> } | "stop";
/** What it says, over and over: which moment comes next, and how many were missing so far. */
export type FromSpeaker = { now: number; missing: number };

/** It says so after so many moments. */
const TELLS = 1024;

class Speaker extends AudioWorkletProcessor {
  #queue = new Queue();
  #line: MessagePort | undefined;
  #told = 0;

  constructor() {
    super();
    // Whoever mixes talks to this without the page in between.
    this.port.onmessage = ({ data }: MessageEvent<MessagePort>) => {
      this.#line = data;
      data.onmessage = ({ data }: MessageEvent<ToSpeaker>) => {
        if (data === "stop") this.#queue.stop(currentFrame);
        else this.#queue.put(data.at, data.samples, currentFrame);
      };
    };
  }

  process(_: Float32Array[][], [to]: Float32Array[][]): boolean {
    const [left, right] = to ?? [];
    if (left && right) this.#queue.take(currentFrame, left, right);
    if (currentFrame - this.#told >= TELLS) {
      this.#told = currentFrame;
      const { missing } = this.#queue;
      this.#line?.postMessage({ now: currentFrame, missing } satisfies FromSpeaker);
    }
    return true;
  }
}

registerProcessor("speaker", Speaker);
