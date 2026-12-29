import { type Case, measure, type Said } from "../bridge/speed.ts";

const FULL: Case["size"] = [1920, 1080];
const CASES: Case[] = [
  { things: 1000, moving: 0, lamps: 0, size: FULL },
  { things: 1000, moving: 0, lamps: 0, size: [3840, 2160] },
  { things: 10_000, moving: 50, lamps: 0, size: FULL },
  { things: 1000, moving: 0, lamps: 20, size: FULL },
  { things: 1000, moving: 0, lamps: 200, size: FULL },
];

/** What draws here, as far as the browser says so. */
async function card(): Promise<string> {
  // Only this page needs it, so there are no types for it.
  type Info = Partial<Record<"vendor" | "architecture" | "device" | "description", string>>;
  type Gpu = { requestAdapter(how: object): Promise<{ info: Info } | null> };
  const { gpu } = navigator as { gpu?: Gpu };
  if (!gpu) return "this browser has no WebGPU";
  const info = (await gpu.requestAdapter({ powerPreference: "high-performance" }))?.info;
  if (!info) return "no graphics card";
  const all = [info.vendor, info.architecture, info.device, info.description];
  return all.filter(Boolean).join(", ") || "a card without a name";
}

/** Fills the page on which everybody can measure how fast it is on their own computer. */
export function measurePage(page: HTMLElement): void {
  const asked = new URLSearchParams(location.search);
  const seconds = Number(asked.get("seconds")) || 3;
  // A test without a graphics card asks for less.
  const things = Number(asked.get("things"));
  const small: Case = { things, moving: 5, lamps: 1, size: [320, 180] };
  const cases = things ? [small] : CASES;
  const make = <K extends keyof HTMLElementTagNameMap>(tag: K, text = "") => {
    const is = document.createElement(tag);
    is.textContent = text;
    page.append(is);
    return is;
  };
  make("h1", "How fast is Kopfkino here?");
  make(
    "p",
    "This draws large scenes for about a minute and says how long that took. Nothing is sent anywhere. Leave this tab in front meanwhile.",
  );
  const go = make("button", "Measure");
  const copy = make("button", "Copy");
  const state = make("p");
  state.role = "status";
  const result = make("pre");
  const place = make("div");
  copy.disabled = true;

  go.onclick = async () => {
    go.disabled = true;
    copy.disabled = true;
    const { width, height } = screen;
    const lines = [
      `Kopfkino, ${new Date().toISOString().slice(0, 16)}`,
      navigator.userAgent,
      `card: ${await card()}`,
      `${navigator.hardwareConcurrency} threads, screen ${width} x ${height} at ${devicePixelRatio}`,
    ];
    const canvas = document.createElement("canvas");
    canvas.style.cssText = "width: 480px; height: 270px; background: #222";
    place.replaceChildren(canvas);
    let hidden = document.hidden;
    const hides = () => {
      hidden ||= document.hidden;
    };
    document.addEventListener("visibilitychange", hides);
    let n = 0;
    const show = () => {
      result.textContent = lines.join("\n");
    };
    const end = (why: string) => {
      stop();
      document.removeEventListener("visibilitychange", hides);
      if (hidden) lines.push("the tab was not in front all the time, so measure once more");
      show();
      state.textContent = why;
      go.disabled = false;
      copy.disabled = false;
    };
    const heard = (said: Said) => {
      if ("line" in said) {
        lines.push(said.line);
        show();
        state.textContent = `Measuring ${Math.min(++n, cases.length)} of ${cases.length}`;
      } else if ("done" in said) end("Done");
      else {
        lines.push(said.broken);
        end("It stopped");
      }
    };
    show();
    state.textContent = "Starting";
    const stop = measure({ cases, seconds }, canvas, heard);
  };
  copy.onclick = async () => {
    try {
      await navigator.clipboard.writeText(result.textContent ?? "");
      state.textContent = "Copied";
    } catch {
      getSelection()?.selectAllChildren(result);
      state.textContent = "Chosen: copy it with the keyboard";
    }
  };
}
