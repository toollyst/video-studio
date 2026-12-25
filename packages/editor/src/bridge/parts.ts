import url from "../../wasm/media_bg.wasm?url";
import { Value } from "./watch.ts";

/** For so many seconds nothing may come. */
const PATIENCE = 30;

/** With this begins why something that needs the part could not be done. */
export const UNFETCHED = "the part that reads pictures and writes videos could not be fetched: ";

/** How far a part of the engine is that is only fetched when somebody needs it. */
export type PartState =
  | { state: "none" | "getting" }
  | { state: "here"; module: WebAssembly.Module }
  | { state: "failed"; why: string };

/**
 * The part that reads pictures and writes videos. The page keeps it, so it is fetched only once
 * and outlives every engine. After that no connection is needed any more.
 */
export class Parts extends Value<PartState> {
  #media: Promise<WebAssembly.Module> | undefined;

  constructor() {
    super({ state: "none" });
  }

  /** Fetches it when it is not here yet. One that did not come is fetched again the next time. */
  media(): Promise<WebAssembly.Module> {
    this.#media ??= this.#get();
    return this.#media;
  }

  async #get(): Promise<WebAssembly.Module> {
    this.value = { state: "getting" };
    try {
      const module = await WebAssembly.compile(await fetchAll(url));
      this.value = { state: "here", module };
      return module;
    } catch (error) {
      const is = error instanceof Error ? error.message : String(error);
      const why = UNFETCHED + is;
      this.#media = undefined;
      this.value = { state: "failed", why };
      throw new Error(why);
    }
  }
}

async function fetchAll(url: string): Promise<ArrayBuffer> {
  const stop = new AbortController();
  const give = () => stop.abort(new Error(`nothing came for ${PATIENCE} seconds`));
  let timer = setTimeout(give, PATIENCE * 1000);
  try {
    const { ok, status, body } = await fetch(url, { signal: stop.signal });
    // The files have other names whenever something in them is new.
    if (status === 404) throw new Error("it is not there any more, reload the page");
    if (!ok || !body) throw new Error(`the server said ${status}`);
    const all: Uint8Array<ArrayBuffer>[] = [];
    const reader = body.getReader();
    for (;;) {
      const { done, value } = await reader.read();
      if (done) return await new Blob(all).arrayBuffer();
      all.push(value);
      clearTimeout(timer);
      timer = setTimeout(give, PATIENCE * 1000);
    }
  } finally {
    clearTimeout(timer);
  }
}
