import { useState } from "react";
import type { Point } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";

const AXES = ["x", "y", "z"] as const;
/** What is in one line then, along each axis. */
const SPOTS = {
  x: { start: "Left", middle: "Middle x", end: "Right" },
  y: { start: "Bottom", middle: "Middle y", end: "Top" },
  z: { start: "Far side", middle: "Middle z", end: "Near side" },
} as const;
const WITH = { all: "All of them", first: "The first one", floor: "0" } as const;

/** So many more are made at once. The engine says the same. */
const MOST = 10_000;

/** Puts what is chosen into the scene once more, lines it up and spaces it evenly. */
export function Arrange({ count }: { count: number }) {
  const [times, setTimes] = useState("2");
  const [far, setFar] = useState("2");
  const [along, setAlong] = useState<(typeof AXES)[number]>("x");
  const [whole, setWhole] = useState(false);
  const [to, setTo] = useState<keyof typeof WITH>("all");
  const [room, setRoom] = useState("");
  // What is chosen is the first one of the row.
  const more = Number(times) - 1;
  const step = whole ? Number(far) / (more || 1) : Number(far);
  const wrong = () => {
    if (!(more >= 1)) return "A row has two or more";
    if (!Number.isInteger(more)) return "Say how many as a whole number";
    if (more > MOST) return `A row of ${times} is too long: at most ${MOST + 1}`;
    // All of them would stand in the same place, and nobody would see it.
    if (Number(far) === 0) return "Say how many meters";
  };
  const by = AXES.map((axis) => (axis === along ? step : 0)) as Point;
  const against = to === "floor" ? { at: 0 } : to === "first" && { with: to };
  return (
    <>
      <p>
        <Do name="placement.duplicate" given={{}}>
          Duplicate here
        </Do>{" "}
        <label>
          Row of{" "}
          <input
            type="number"
            min="2"
            data-do="placement.duplicate"
            value={times}
            onChange={(event) => setTimes(event.target.value)}
          />
        </label>{" "}
        <label>
          Meters{" "}
          <input
            type="number"
            step="any"
            data-do="placement.duplicate"
            value={far}
            onChange={(event) => setFar(event.target.value)}
          />
        </label>{" "}
        <select
          aria-label="Meters are"
          data-do="placement.duplicate"
          value={String(whole)}
          onChange={(event) => setWhole(event.target.value === "true")}
        >
          <option value="false">from one to the next</option>
          <option value="true">to the last one</option>
        </select>{" "}
        <select
          aria-label="Row along"
          data-do="placement.duplicate"
          value={along}
          onChange={(event) => setAlong(event.target.value as typeof along)}
        >
          {AXES.map((axis) => (
            <option key={axis}>{axis}</option>
          ))}
        </select>{" "}
        <Do name="placement.duplicate" given={{ times: more, by }} off={wrong()}>
          Make the row
        </Do>
      </p>
      {count > 1 && (
        <p>
          Line up{" "}
          {AXES.flatMap((axis) =>
            (["start", "middle", "end"] as const).map((spot) => (
              <Do
                key={`${axis} ${spot}`}
                name="placement.align"
                given={{ axis, to: spot, ...against }}
              >
                {SPOTS[axis][spot]}
              </Do>
            )),
          )}{" "}
          <select
            aria-label="Line up with"
            data-do="placement.align"
            value={to}
            onChange={(event) => setTo(event.target.value as typeof to)}
          >
            {Object.entries(WITH).map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </p>
      )}
      {count > 1 && (
        <p>
          Same{" "}
          {(["gaps", "middles"] as const).flatMap((what) =>
            AXES.map((axis) => (
              <Do
                key={`${what} ${axis}`}
                name="placement.distribute"
                off={
                  count > 2 || room !== ""
                    ? undefined
                    : "It takes three of them, or a number of meters"
                }
                given={{
                  axis,
                  ...(what !== "gaps" && { what }),
                  ...(room !== "" && { far: Number(room) }),
                }}
              >
                {`${what} ${axis}`}
              </Do>
            )),
          )}{" "}
          <label>
            of{" "}
            <input
              type="number"
              step="any"
              placeholder="as it fits"
              data-do="placement.distribute"
              value={room}
              onChange={(event) => setRoom(event.target.value)}
            />{" "}
            m
          </label>
        </p>
      )}
    </>
  );
}
