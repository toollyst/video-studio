import type { Mark, Path, Point, Sight, Size } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND } from "../bridge/time.ts";
import { cssOf, defaults } from "../defaults/defaults.ts";
import type { Handle, HandleName } from "../move/handles.ts";
import { metersOf, pieceOf, type Spot, spotOf } from "../move/plane.ts";
import type { Spin } from "../move/rings.ts";
import type { Met } from "../move/snap.ts";

type Props = {
  sight: Sight | null;
  size: Size;
  /** Whether it is over a plan, where nobody sees how high something is. */
  isPlan: boolean;
  /** The paths of what is chosen, whose lines are in the picture, and where it is right now. */
  paths: { id: string; name: string; path: Path; now: Point | undefined }[];
  /** What is only a grey box, and the middle of that. */
  boxes: { id: string; name: string; p: Point }[];
  marks: (Mark & { name: string })[];
  /** What is chosen, as far as it stands somewhere. */
  all: string[];
  /** Two corners of the part whose things are chosen when the hand is gone. */
  box: [Spot, Spot] | undefined;
  /** What moves the chosen thing along the axes. */
  handles: Handle[];
  /** What turns it, and what makes it larger. */
  spins: Spin[];
  /** What meets what while a hand moves something. */
  met: Met;
  /** The points that are chosen, and the one whose handles are seen. */
  chosen: string[];
  open: string | undefined;
  /** What to say beside the hand while it moves something. */
  hand: { spot: Spot; text: string } | undefined;
};

/** Letters that can be read on anything. */
const OUTLINED = (letters: number) => ({
  stroke: "#000",
  strokeWidth: letters / 5,
  paintOrder: "stroke",
});

const COLORS: Record<HandleName, string> = {
  ...{ x: "#f55", y: "#6d4", z: "#59f" },
  ...{ yz: "#f55", xz: "#6d4", xy: "#59f" },
};
/** Where two things meet. */
const LINE = (side: number, dash?: string) => ({
  stroke: "#f0f",
  strokeWidth: side / 5,
  strokeDasharray: dash,
});

/** Half as large as a point is shown, however far away it is, beside the height of the picture. */
const half = () => defaults.value.marks.hand.point;

/** The lines of a point: its three axes, or where its front is. */
function markOf(sight: Sight, { form, p, axes, front }: Omit<Mark, "placement">): [Spot, Spot][] {
  const far = metersOf(sight, p, half());
  const to = (ways: [Point, number][]) =>
    [0, 1, 2].map((i) =>
      ways.reduce((sum, [way, times]) => sum + (way[i] ?? 0) * times * far, p[i] ?? 0),
    ) as unknown as Point;
  const line = (a: Point, b: Point) => pieceOf(sight, a, b);
  const [right, up] = axes;
  const lines = {
    ball: [],
    cross: axes.map((axis) => line(to([[axis, -1]]), to([[axis, 1]]))),
    // From where it is to where it looks, with two lines to each side of its tip.
    arrow: [
      line(p, to([[front, 2]])),
      ...[right, up].flatMap((side) =>
        [-0.5, 0.5].map((x) =>
          line(
            to([[front, 2]]),
            to([
              [front, 1.3],
              [side, x],
            ]),
          ),
        ),
      ),
    ],
  }[form];
  return lines.flatMap((one) => (one ? [one] : []));
}

/**
 * The points of the paths of what is chosen, other points, and names, over the picture. They are
 * in no picture that is given out.
 */
export function Overlay(props: Props) {
  const { sight, isPlan, paths, boxes, marks, all, box, chosen, open, hand, handles, spins, met } =
    props;
  const [width, height] = props.size;
  if (!sight) return null;
  const at = ([x, y]: Spot) => [x * width, y * height] as const;
  const [side, letters] = [width / 120, width / (isPlan ? 40 : 60)];
  const inside = (p: Point) => spotOf(sight, p)?.every((x) => x >= 0 && x <= 1);
  const points = paths.flatMap(({ path }) => path.points);
  return (
    <svg viewBox={`0 0 ${width} ${height}`} aria-hidden="true" fill="#fff" fontSize={letters}>
      {points.map(({ id, name, middle: p, t, ...handles }) => {
        const spot = spotOf(sight, p);
        if (!spot) return null;
        const [x, y] = at(spot);
        const fill = chosen.includes(id) ? "#fa0" : undefined;
        return (
          <g key={id} data-point={id} data-chosen={chosen.includes(id)} fill={fill}>
            {id === open &&
              (["in", "out"] as const).map((name) => {
                const [dx, dy, dz] = handles[name];
                const end: Point = [p[0] + dx, p[1] + dy, p[2] + dz];
                const piece = pieceOf(sight, p, end);
                const spot = spotOf(sight, end);
                // One without a length is under its point.
                if (!piece || !(dx || dy || dz)) return null;
                const [cx, cy] = spot ? at(spot) : [];
                return (
                  <g key={name} data-handle={name}>
                    <path
                      d={`M${at(piece[0])}L${at(piece[1])}`}
                      stroke={cssOf(defaults.value.marks.around.color)}
                    />
                    {spot && <circle cx={cx} cy={cy} r={side / 3} stroke="#000" />}
                  </g>
                );
              })}
            {t === null ? (
              <circle cx={x} cy={y} r={side / 2} stroke="#000" />
            ) : (
              <rect x={x - side / 2} y={y - side / 2} width={side} height={side} stroke="#000" />
            )}
            <text x={x + side} y={y - side}>
              {[
                name,
                isPlan && t !== null && `${(t / FLICKS_PER_SECOND).toFixed(2)} s`,
                isPlan && `${p[1].toFixed(2)} m high`,
              ]
                .filter(Boolean)
                .join(" · ")}
            </text>
          </g>
        );
      })}
      {paths.map(({ id, name, path, now }) => {
        const isSeen = now && inside(now);
        // Else its name is where its line comes into the picture.
        const by = isSeen ? now : path.line.find(inside);
        const spot = by && spotOf(sight, by);
        const [x, y] = spot ? at(spot) : [];
        return (
          <g key={id} data-path={path.points.length}>
            {isSeen && <circle data-dot cx={x} cy={y} r={side / 3} fill="#fa0" stroke="#000" />}
            {spot && (
              <text x={(x ?? 0) + side} y={(y ?? 0) + letters} {...OUTLINED(letters)}>
                {name}
              </text>
            )}
          </g>
        );
      })}
      {boxes.map(({ id, name, p }) => {
        const spot = spotOf(sight, p);
        if (!spot) return null;
        const [x, y] = at(spot);
        return (
          <text key={id} data-box={id} x={x} y={y} textAnchor="middle" {...OUTLINED(letters)}>
            {name}
          </text>
        );
      })}
      {marks.map(({ placement, name, ...mark }) => {
        const spot = spotOf(sight, mark.p);
        if (!spot) return null;
        const [x, y] = at(spot);
        const color = `rgb(${mark.color.map((x) => Math.round(x * 255)).join(" ")})`;
        const lines = markOf(sight, mark).map(([a, b]) => `M${at(a)}L${at(b)}`);
        return (
          <g key={placement} data-mark={placement} fill={color} stroke={color}>
            {mark.form === "ball" && <circle cx={x} cy={y} r={height * half()} fillOpacity={0.5} />}
            {/* One that points at the camera has no length there. */}
            {mark.form === "arrow" && <circle cx={x} cy={y} r={(height * half()) / 4} />}
            <path d={lines.join("")} fill="none" strokeWidth={height / 270} />
            {all.includes(placement) && (
              <circle
                data-chosen
                cx={x}
                cy={y}
                r={height * half() * 1.3}
                fill="none"
                stroke={cssOf(defaults.value.marks.around.color)}
              />
            )}
            <text x={x + height * half()} y={y - height * half()} {...OUTLINED(letters)}>
              {name}
            </text>
          </g>
        );
      })}
      {spins.map((one) => {
        const look = { "data-spin": `${one.is} ${one.name}`, stroke: COLORS[one.name] };
        if (one.is === "size") {
          const [x, y] = at(one.at);
          const box = { x: x - side / 2, y: y - side / 2, width: side, height: side };
          return <rect key={`size ${one.name}`} {...look} {...box} fill={COLORS[one.name]} />;
        }
        const d = `M${one.spots.map((spot) => at(spot)).join("L")}${one.isClosed ? "Z" : ""}`;
        return (
          <g key={`turn ${one.name}`} {...look} fill="none">
            <path d={d} stroke="#000" strokeWidth={side / 2.5} />
            <path d={d} strokeWidth={side / 5} />
          </g>
        );
      })}
      {handles.map(({ name, spots, isAlong }) => {
        const d = `M${spots.map((spot) => at(spot)).join("L")}`;
        const look = { "data-arrow": name, opacity: isAlong ? 0.5 : 1 };
        if (spots.length > 2)
          return <path key={name} {...look} d={`${d}Z`} fill={COLORS[name]} fillOpacity={0.6} />;
        const [a, b] = spots.map(at);
        if (!a || !b) return null;
        const turn = (Math.atan2(b[1] - a[1], b[0] - a[0]) * 180) / Math.PI;
        const tip = `M0 0L${-side * 1.4} ${-side * 0.6}V${side * 0.6}Z`;
        return (
          <g key={name} {...look} fill={COLORS[name]}>
            <path d={d} stroke="#000" strokeWidth={side / 2.5} />
            <path d={d} stroke={COLORS[name]} strokeWidth={side / 5} />
            <path d={tip} transform={`translate(${b}) rotate(${turn})`} stroke="#000" />
          </g>
        );
      })}
      {met.map(({ from, to, middle }) => {
        const piece = pieceOf(sight, from, to);
        if (!piece) return null;
        const [a, b] = [at(piece[0]), at(piece[1])];
        // Where both have the same middle the line has no length.
        const ring = `M${b[0] - side / 2} ${b[1]}a${side / 2} ${side / 2} 0 1 0 ${side} 0a${side / 2} ${side / 2} 0 1 0 ${-side} 0`;
        const dash = middle ? `${side / 2} ${side / 4}` : undefined;
        const is = { "data-met": middle ? "middle" : "side", ...LINE(side, dash) };
        return <path key={String([from, to])} {...is} fill="none" d={`M${a}L${b}${ring}`} />;
      })}
      {box && (
        <rect
          data-box-of="chosen"
          x={Math.min(box[0][0], box[1][0]) * width}
          y={Math.min(box[0][1], box[1][1]) * height}
          width={Math.abs(box[1][0] - box[0][0]) * width}
          height={Math.abs(box[1][1] - box[0][1]) * height}
          fill="#fa0"
          fillOpacity={0.1}
          stroke="#fa0"
          strokeWidth={width / 640}
        />
      )}
      {hand && (
        <text
          data-hand=""
          x={at(hand.spot)[0]}
          y={at(hand.spot)[1] - letters}
          textAnchor={hand.spot[0] > 0.5 ? "end" : "start"}
          {...OUTLINED(letters)}
        >
          {hand.text}
        </text>
      )}
    </svg>
  );
}
