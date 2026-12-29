import { chooseFile, type Engine } from "../bridge/engine.ts";
import type { SurfaceValue } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { Numbers } from "./Numbers.tsx";

/** What a picture is like when nothing is written, as far as it is shown here. */
const USUAL = {
  name: "",
  space: "",
  channel: "",
  move: [0, 0] as unknown,
  size: [1, 1] as unknown,
  turn: 0 as unknown,
  repeat: "repeat",
  lay: "uv",
  green: "up",
};
type Written = typeof USUAL;

const DOES = "entity.setMaterial";
const SPACES = {
  "": "As the file says",
  srgb: "sRGB",
  p3: "Display P3",
  linear: "Linear",
  acescg: "ACEScg",
  data: "Data (not a color)",
};
const REPEATS = { repeat: "Repeat", mirror: "Mirror", edge: "Edge" };
const CHANNELS = { r: "Red", g: "Green", b: "Blue", a: "Opacity" };

type AddProps = {
  engine: Engine | undefined;
  is: SurfaceValue;
  /** Changes what is written about the picture, or takes it out. */
  set: (map: object | null) => Promise<boolean>;
  fail: (why: string) => void;
};

/** Puts a picture there instead of the value. */
export function AddPicture({ engine, is, set, fail }: AddProps) {
  const add = async () => {
    const file = await chooseFile("picture");
    if (!file || !engine) return;
    fail("");
    try {
      const is = await engine.addPicture(file);
      if ("refused" in is) return fail(is.refused.say);
      await set({ asset: is.asset, name: is.name });
    } catch (error) {
      fail(error instanceof Error ? error.message : String(error));
    }
  };
  return (
    <Do name="picture.add" onClick={add} aria-label={`Picture for ${is.name}`}>
      Picture…
    </Do>
  );
}

/** The picture that says a value, and how it lies on the shape. */
export function PictureOf({
  is,
  label,
  set,
  as,
  after,
}: Omit<AddProps, "engine" | "fail"> & {
  label: string;
  /** What says that it is about this picture. */
  as: (map: object) => object;
  after: () => Promise<unknown>;
}) {
  const { map } = is;
  if (!map) return null;
  const written: Written = { ...USUAL, ...(map.is as Partial<Written>) };
  // A number comes from red when nobody says otherwise, and what is cut out from what is not there.
  written.channel ||= is.name === "geometry_opacity" ? "a" : "r";
  const choice = (what: keyof Written, called: string, all: Record<string, string>) => (
    <label>
      {called}{" "}
      <select
        aria-label={`${label} ${called.toLowerCase()}`}
        data-do="entity.setMaterial"
        value={written[what] as string}
        onChange={({ target }) => set({ [what]: target.value })}
      >
        {Object.entries(all).map(([value, says]) => (
          <option key={value} value={value}>
            {says}
          </option>
        ))}
      </select>{" "}
    </label>
  );
  const numbers = (what: "move" | "size" | "turn", names: string[]) => {
    const value = written[what];
    const all = Array.isArray(value) ? value : [value];
    if (!all.every((x) => typeof x === "number")) return `${names[0]}: not a fixed value `;
    return (
      <Numbers
        as={what === "turn" ? "angle" : "number"}
        labels={names.map((name) => `${label} ${name}`)}
        values={all}
        show={String}
        unit=""
        does={DOES}
        args={(now) => as({ [what]: what === "turn" ? now[0] : now })}
        after={after}
      />
    );
  };
  const guessed = `As the file says${map.guessed ? ` (${map.uses}, guessed)` : ""}`;
  const usual = is.kind === "color" ? guessed : "Data, because it is no color";
  return (
    <>
      {label}: {written.name || "a picture"} {map.width > 0 && `${map.width} × ${map.height} `}
      {map.state === "waiting" && "is read… "}
      <Do name={DOES} onClick={() => set(null)} aria-label={`Remove the picture of ${is.name}`}>
        Remove
      </Do>{" "}
      {choice("space", "Color space", { ...SPACES, "": usual })}
      <details>
        <summary data-do="entity.setMaterial">Placing</summary>
        {numbers("move", ["move across", "move down"])}
        {numbers("size", ["picture width", "picture height"])}
        {numbers("turn", ["turn"])}
        {choice("repeat", "Beyond its edge", REPEATS)}
        {is.kind !== "color" && is.kind !== "direction" && choice("channel", "Channel", CHANNELS)}
        {is.kind === "direction" &&
          choice("green", "Green points", { up: "up (OpenGL)", down: "down (DirectX)" })}
        <label>
          <input
            type="checkbox"
            data-do="entity.setMaterial"
            checked={written.lay === "sides"}
            onChange={({ target }) => set({ lay: target.checked ? "sides" : "uv" })}
          />
          From the sides, in metres
        </label>
      </details>
      {map.why && <span role="alert">{map.why}</span>}
    </>
  );
}
