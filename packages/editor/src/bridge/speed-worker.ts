import init, { Engine, Files } from "../../wasm/kino.js";
import { EMPTY } from "./empty.ts";

/** What is measured: how many things, how many of them move, how many lamps, and how large. */
export type Case = { things: number; moving: number; lamps: number; size: [number, number] };
export type Asked = { canvas: OffscreenCanvas; cases: Case[]; seconds: number };
export type Said = { line: string } | { done: true } | { broken: string };

/** How many flicks a millisecond has. */
const FLICKS = 705_600;
/** When a picture takes longer, in milliseconds, a browser soon takes the card away. */
const SLOW = 1000;
/** How far things stand from each other, in meters. */
const STEP = 1.2;
const SCENE = id("sc", 1);
const BODIES = [
  { shape: "box", params: { size: [0.6, 0.6, 0.6] } },
  { shape: "ball", params: { radius: 0.3 } },
  { shape: "cylinder", params: { radius: 0.25, height: 0.6 } },
];

function id(kind: string, n: number): string {
  return `${kind}_01kdvdna${String(n).padStart(18, "0")}`;
}

type Command = { name: string; args: Record<string, unknown> };

/** Things in rows on a floor, always the same ones. */
function build({ things, moving, lamps }: Case): Command[] {
  const all: Command[] = [];
  const add = (name: string, args: Command["args"]) => all.push({ name, args });
  const row = Math.ceil(Math.sqrt(things));
  const wide = row * STEP;
  const put = (n: number, entity: number, p: number[], more = {}) =>
    add("placement.drop", { id: id("pl", n), scene: SCENE, entity: id("en", entity), p, ...more });
  add("scene.create", { id: SCENE, name: "Speed", newLocation: id("lo", 1) });
  BODIES.forEach((body, n) => {
    add("entity.create", { id: id("en", n + 1), name: body.shape, kind: "shape", body });
  });
  const floor = { shape: "plane", params: { size: [wide + 20, wide + 20] } };
  add("entity.create", { id: id("en", 4), name: "Floor", kind: "shape", body: floor });
  put(90_000, 4, [0, 0, 0]);
  const at = (n: number) => [
    ((n % row) - row / 2) * STEP,
    0.3,
    (Math.floor(n / row) - row / 2) * STEP,
  ];
  for (let n = 0; n < things; n++) put(n + 1, (n % 3) + 1, at(n));
  for (let n = 0; n < moving; n++) {
    const which = Math.floor((n * things) / moving);
    const [x = 0, y, z = 0] = at(which);
    const points = [1, 2, 3, 4].map((k) => ({ p: [x + (k % 2), y, z + (k % 3)] }));
    const placement = id("pl", which + 1);
    add("motion.drawPath", { placement, points, t: 0, seed: id("sd", n + 1) });
  }
  if (lamps === 0) {
    const body = { shape: "sun", params: { power: 80_000 } };
    add("entity.create", { id: id("en", 5), name: "Sun", kind: "light", body });
    put(90_001, 5, [0, 0, 0], { q: [-0.36, 0.316, 0.13, 0.868] });
    return all;
  }
  add("scene.setDaylight", { scene: SCENE, daylight: 0 });
  add("scene.setExposure", { scene: SCENE, ev: 5 });
  const body = { shape: "point", params: { power: 1500, reach: 8 } };
  add("entity.create", { id: id("en", 5), name: "Lamp", kind: "light", body });
  const side = Math.ceil(Math.sqrt(lamps));
  for (let n = 0; n < lamps; n++) {
    const place = (k: number) => ((k + 0.5) / side - 0.5) * wide;
    put(91_000 + n, 5, [place(n % side), 2.5, place(Math.floor(n / side))]);
  }
  return all;
}

const wait = () => new Promise<number>((next) => requestAnimationFrame(next));
const say = (said: Said) => self.postMessage(said);
const ms = (x: number) => `${x < 10 ? x.toFixed(2) : Math.round(x)} ms`;

function middle(all: number[]): number {
  return all.toSorted((a, b) => a - b)[Math.floor(all.length / 2)] ?? 0;
}

class Measuring {
  readonly #engine: Engine;
  #wide = 0;

  constructor(engine: Engine) {
    this.#engine = engine;
  }

  #run(name: string, args: Command["args"]) {
    const said = JSON.parse(this.#engine.run(JSON.stringify({ name, args, by: "pe_me" })));
    if (said.refused) throw new Error(`${name}: ${said.refused.say}`);
  }

  #open(all: { path: string; bytes: Uint8Array }[]) {
    const files = new Files();
    for (const { path, bytes } of all) files.add(path, bytes);
    this.#engine.open(files);
    files.free();
  }

  /** The picture at a moment. Whoever looks goes slowly around the middle. */
  #draw(t: number) {
    const turn = t / 8000;
    const far = this.#wide * 0.45 + 4;
    const up = 0.35;
    const [s, c] = [Math.sin(turn / 2), Math.cos(turn / 2)];
    const [a, b] = [Math.sin(-up / 2), Math.cos(-up / 2)];
    const view = {
      p: [Math.sin(turn) * far, far * 0.37, Math.cos(turn) * far],
      q: [c * a, s * b, -s * a, c * b],
      lens: 35,
      sensor: [36, 20.25],
    };
    const flicks = Math.round(t * FLICKS);
    this.#engine.showScene(SCENE, undefined, flicks, JSON.stringify(view));
  }

  async #size([width, height]: [number, number]) {
    await this.#engine.finished();
    this.#engine.setViews(JSON.stringify([{ id: "main", size: [width, height] }]));
  }

  /** Gives nothing when that is too much for this card. */
  async measure(one: Case, seconds: number): Promise<string | undefined> {
    const engine = this.#engine;
    this.#open(EMPTY);
    let start = performance.now();
    this.#run("batch", { name: "All", commands: build(one) });
    const made = performance.now() - start;
    this.#wide = Math.ceil(Math.sqrt(one.things)) * STEP;
    await this.#size(one.size);

    const draw = async (t: number) => {
      const before = performance.now();
      this.#draw(t);
      await engine.finished();
      return performance.now() - before;
    };
    // The first one also waits until the card has read how things are drawn.
    const first = await draw(0);
    const second = await draw(16);
    if (second > SLOW) return;

    // Alone it would also be measured how long the browser takes to say that it is finished.
    let n = 1;
    const own: number[] = [];
    const each: number[] = [];
    const many = Math.max(1, Math.min(20, Math.round(100 / second)));
    const end = performance.now() + seconds * 1000;
    do {
      start = performance.now();
      for (let k = 0; k < many; k++) {
        const before = performance.now();
        this.#draw(++n * 16);
        own.push(performance.now() - before);
      }
      await engine.finished();
      each.push((performance.now() - start) / many);
    } while (performance.now() < end);

    // As it plays: whenever the screen wants a picture and the card is not behind.
    let [shown, asked, longest, behind] = [0, 0, 0, 0];
    const begin = await wait();
    let [now, last] = [begin, begin];
    while (now - begin < seconds * 1000) {
      asked++;
      if (behind < 2) {
        this.#draw(now - begin);
        behind++;
        engine.finished().then(() => behind--);
        longest = Math.max(longest, now - last);
        last = now;
        shown++;
      }
      now = await wait();
    }
    const every = (now - begin) / asked;
    const rate = (shown * 1000) / (now - begin);
    longest = Math.max(longest, now - last);

    start = performance.now();
    const times = 10;
    for (let k = 0; k < times; k++) {
      this.#run("placement.move", { placement: id("pl", 2), p: [k * 0.01, 3, 0] });
    }
    const command = (performance.now() - start) / times;

    const { things, moving, lamps, size } = one;
    const what = [`${things} things`, moving && `${moving} move`, lamps ? `${lamps} lamps` : "sun"];
    return [
      `${what.filter(Boolean).join(", ")}, ${size.join(" x ")}`,
      `  a picture: ${ms(middle(each))}, of it ${ms(middle(own))} the processor; the first ${ms(first)}`,
      `  playing: ${rate.toFixed(1)} a second of ${(1000 / every).toFixed(1)}, longest gap ${ms(longest)}`,
      `  made in ${ms(made)}, one change ${ms(command)}`,
    ].join("\n");
  }
}

self.onmessage = async ({ data }: MessageEvent<Asked>) => {
  try {
    const start = performance.now();
    await init();
    const engine = await Engine.start();
    engine.cardLost().then((why) => say({ broken: `the graphics card stopped: ${why}` }));
    const [from, size] = [null, [64, 36]];
    const quality = { points: 1, samples: 4, ways: 1, pictures: 1 };
    const view = { id: "main", what: "filmed", from, size, quality, hidden: false, stripes: false };
    engine.addView(JSON.stringify(view), data.canvas);
    say({ line: `ready after ${ms(performance.now() - start)}` });
    const measuring = new Measuring(engine);
    for (const one of data.cases) {
      const line = await measuring.measure(one, data.seconds);
      say({ line: line ?? `${one.things} things: too slow here, so nothing more was measured` });
      if (!line) break;
    }
    say({ done: true });
  } catch (error) {
    say({ broken: error instanceof Error ? error.message : String(error) });
  }
};
