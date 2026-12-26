import url from "../../wasm/media_bg.wasm?url";
import { Value } from "./watch.ts";

/** For so many seconds nothing may come. */
const PATIENCE = 30;

/** With this begins why something that needs the part could not be done. */
export const UNFETCHED = "the part that reads pictures and writes videos could not be fetched: ";
/** The same for the panels that come after the first picture. */
export const NO_PANELS = "the rest of the panels could not be fetched: ";

/** How far something is that does not come with the page. */
export type PartState<Module = WebAssembly.Module> =
  | { state: "none" | "getting" }
  | { state: "here"; module: Module }
  | { state: "failed"; why: string };

/** Something that does not come with the page. The page keeps it, so it is fetched only once. */
export class Part<Module> extends Value<PartState<Module>> {
  #coming: Promise<Module> | undefined;
  #fetch: () => Promise<Module>;
  #unfetched: string;
  #more: string;

  /** Why it did not come is said between the two texts. */
  constructor(fetch: () => Promise<Module>, unfetched: string, more = "") {
    super({ state: "none" });
    [this.#fetch, this.#unfetched, this.#more] = [fetch, unfetched, more];
  }

  /** Nothing as long as it is not here. */
  get here(): Module | undefined {
    return this.value.state === "here" ? this.value.module : undefined;
  }

  /** Does something with it as soon as it is here, however often it does not come before. */
  whenHere(does: (module: Module) => void): void {
    const hear = () => {
      if (!this.here) return;
      stop();
      does(this.here);
    };
    const stop = this.subscribe(hear);
    hear();
  }

  /** Fetches it when it is not here yet. One that did not come is fetched again the next time. */
  get(): Promise<Module> {
    this.#coming ??= this.#get();
    return this.#coming;
  }

  async #get(): Promise<Module> {
    this.value = { state: "getting" };
    try {
      const module = await this.#fetch();
      this.value = { state: "here", module };
      return module;
    } catch (error) {
      const is = error instanceof Error ? error.message : String(error);
      const why = this.#unfetched + is + this.#more;
      this.#coming = undefined;
      this.value = { state: "failed", why };
      throw new Error(why);
    }
  }
}

/** The part that reads pictures and writes videos. It outlives every engine. */
export class Parts extends Part<WebAssembly.Module> {
  constructor() {
    super(async () => WebAssembly.compile(await fetchAll(url)), UNFETCHED);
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
