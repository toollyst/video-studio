import { useEffect, useMemo, useRef, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Outline, Point, Sight, Size } from "../bridge/messages.ts";
import { cssOf } from "../defaults/defaults.ts";
import { type Spot, spotOf } from "../move/plane.ts";
import { placementName } from "../names.ts";
import { useDefaults, useValue } from "../use.ts";
import { gridOf, labelsOf, longOf } from "./marks.ts";
import type { Planned } from "./usePlan.ts";

type Props = {
  /** What the engine calls the picture that is under it. */
  id: string;
  engine: Engine | undefined;
  outline: Outline | undefined;
  plan: Planned;
  /** The shape of the picture. */
  size: Size;
  /** What is chosen. */
  all: string[];
  /** The camera of the shot. */
  filming: string | undefined;
  /** A camera that is not spoken of. */
  quiet: string | undefined;
  /** Begins to turn a camera at the end of what it sees. */
  turnSight: (camera: string, at: Point, from: PointerEvent) => void;
};

/** In points of the screen, as everything here. */
const LETTERS = 11;
const FONT = `${LETTERS}px system-ui, sans-serif`;
const HIGH = LETTERS * 1.3;
const DOT = 4;
/** How far what a camera sees is drawn, beside the width of the picture. */
const SEES = 1 / 8;
/** With more cameras than this only what the chosen ones see can be taken hold of. */
const HELD = 40;
/** How long the arrow of the sun is, and how far from the corner. */
const SUN = 24;

/** How wide a name is. Each is measured once. */
const wides = new Map<string, number>();
let pen: CanvasRenderingContext2D | null | undefined;
function wideOf(name: string): number {
  const known = wides.get(name);
  if (known !== undefined) return known;
  if (pen === undefined) {
    pen = document.createElement("canvas").getContext("2d");
    if (pen) pen.font = FONT;
  }
  const wide = pen?.measureText(name).width ?? name.length * LETTERS;
  // Names come and go, and nobody has so many of them at once.
  if (wides.size > 10_000) wides.clear();
  wides.set(name, wide);
  return wide;
}

/** How wide something is on the screen, now and whenever that changes. */
function useWide() {
  const at = useRef<SVGSVGElement>(null);
  const [wide, setWide] = useState(0);
  useEffect(() => {
    const { current } = at;
    const Observer = current?.ownerDocument.defaultView?.ResizeObserver;
    if (!current || !Observer) return;
    const observer = new Observer(([entry]) => setWide(entry?.contentRect.width ?? 0));
    observer.observe(current);
    return () => observer.disconnect();
  }, []);
  return [at, wide] as const;
}

/**
 * What says what is where in a plan: lines on the floor, how far it is from one to the next, the
 * names of things, what the cameras see and where the light of the sun goes. None of it is in a
 * picture that is given out.
 */
export function Marks({ id, engine, outline, size, all, filming, quiet, ...props }: Props) {
  const { plan, sight } = props.plan;
  const [ref, wide] = useWide();
  const chosenColor = cssOf(useDefaults().marks.around.color);
  const views = useValue(engine?.views);
  const over = views?.views.find((view) => view.id === id)?.plan;
  const spoken = <T extends { placement: string }>(all: T[] = []) =>
    all.filter(({ placement }) => placement !== quiet);
  const grid = useMemo(() => plan && sight && gridOf(plan, sight), [plan, sight]);
  const high = (wide * size[1]) / size[0];
  const at = ([x, y]: Spot): [number, number] => [x * wide, y * high];
  const seen = (sight: Sight, p: Point) => {
    const spot = spotOf(sight, p);
    return spot && at(spot);
  };
  if (!plan || !sight || !wide) return <svg ref={ref} data-marks="" aria-hidden="true" />;

  const line = ([a, b]: [Spot, Spot]) => `M${at(a)}L${at(b)}`;
  const lines = (strong: boolean) =>
    grid?.lines.flatMap((one) => (one.strong === strong ? [line(one.is)] : [])).join("");
  const names = spoken(over?.names).flatMap(({ placement, p, dot }) => {
    const at = seen(sight, p);
    const name = outline ? placementName(outline, placement) : "";
    return at ? [{ id: placement, name, at, dot }] : [];
  });
  const cameras = spoken(over?.cameras).flatMap(({ placement, p, ends }) => {
    const at = seen(sight, p);
    const far = SEES * plan.across;
    const sees = ends.map(([x, y, z]) =>
      seen(sight, [p[0] + x * far, p[1] + y * far, p[2] + z * far]),
    );
    return at ? [{ id: placement, p, at, sees }] : [];
  });
  const isCamera = new Set(cameras.map(({ id }) => id));
  const dots = names.filter(({ id, dot }) => dot && !isCamera.has(id));
  const colorOf = (id: string) => (all.includes(id) ? chosenColor : "#fff");
  const ruler = grid && (grid.step / plan.across) * wide;
  return (
    <svg
      ref={ref}
      data-marks=""
      aria-hidden="true"
      stroke="#000"
      style={{ font: FONT, userSelect: "none" }}
    >
      <path data-grid={grid?.lines.length} d={lines(false)} strokeOpacity={0.12} fill="none" />
      <path d={lines(true)} strokeOpacity={0.35} fill="none" />
      {cameras.map(({ id, at, sees }) => (
        <path
          key={id}
          data-sees={id}
          d={`M${at}${sees.map((end) => (end ? `L${end}` : "")).join("")}Z`}
          fill={id === filming ? chosenColor : "#fff"}
          fillOpacity={0.35}
        />
      ))}
      {cameras
        .filter(({ id }) => cameras.length <= HELD || all.includes(id))
        .flatMap(({ id, p, sees }) =>
          sees.map(
            (end, n) =>
              end && (
                <circle
                  // biome-ignore lint/suspicious/noArrayIndexKey: these are always the same corners
                  key={`${id} ${n}`}
                  data-turns={id}
                  data-do="placement.turnBy"
                  cx={end[0]}
                  cy={end[1]}
                  r={DOT}
                  fill={all.includes(id) ? chosenColor : "#ccc"}
                  style={{ pointerEvents: "all", cursor: "grab" }}
                  onPointerDown={(event) => {
                    if (event.button !== 0) return;
                    event.stopPropagation();
                    props.turnSight(id, p, event.nativeEvent);
                  }}
                />
              ),
          ),
        )}
      {[...dots, ...cameras].map(({ id, at }) => (
        <circle key={id} data-dot-of={id} cx={at[0]} cy={at[1]} r={DOT} fill={colorOf(id)} />
      ))}
      <g strokeWidth={LETTERS / 4} paintOrder="stroke" dominantBaseline="central">
        {labelsOf(names, wideOf, HIGH, [wide, high]).map(({ id, name, x, y }) => (
          <text key={id} data-name={id} x={x} y={y} fill={colorOf(id)}>
            {name}
          </text>
        ))}
        {grid && (
          <g data-ruler={grid.step} fill="#fff">
            <path d={`M8,${high - 8}h${ruler}m0,-4v8m${-(ruler ?? 0)},0v-8`} strokeWidth={4} />
            <path
              d={`M8,${high - 8}h${ruler}m0,-4v8m${-(ruler ?? 0)},0v-8`}
              stroke="#fff"
              strokeWidth={1}
            />
            <text x={8} y={high - 8 - LETTERS}>
              {longOf(grid.step)}
            </text>
          </g>
        )}
      </g>
      {over?.sun && <Sun to={goes(sight, over.sun)} at={[wide - SUN * 1.5, SUN * 1.5]} />}
    </svg>
  );
}

/** How far to the right and down in the picture the light goes that comes from there. */
function goes({ right, up }: Sight, from: Point): [number, number] {
  const along = (way: Point) =>
    (from[0] * way[0] + from[1] * way[1] + from[2] * way[2]) / Math.hypot(...way);
  return [-along(right), along(up)];
}

function Sun({ to: [x, y], at: [cx, cy] }: { to: [number, number]; at: [number, number] }) {
  const [dx, dy] = [x * SUN, y * SUN];
  const tip = [cx + dx, cy + dy] as const;
  // Each side of the tip is a part of the way back and a part to the side.
  const side = (by: number) => `M${tip}l${-dx / 4 + (dy / 4) * by},${-dy / 4 - (dx / 4) * by}`;
  return (
    <g data-sun={`${x.toFixed(2)},${y.toFixed(2)}`} stroke="#fd3" fill="none" strokeWidth={2}>
      <circle cx={cx} cy={cy} r={DOT} fill="#fd3" stroke="#000" strokeWidth={1} />
      <path d={`M${[cx, cy]}L${tip}${side(1)}${side(-1)}`} />
    </g>
  );
}
