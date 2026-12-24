import type { Path, Point, Sight, Size } from "../bridge/messages.ts";
import { pieceOf, type Spot, spotOf } from "../move/plane.ts";

type Props = {
  sight: Sight | null;
  size: Size;
  paths: Path[];
  /** What is only a grey box, and the middle of that. */
  boxes: { id: string; name: string; p: Point }[];
  /** What to say beside the hand while it moves something. */
  hand: { spot: Spot; text: string } | undefined;
};

/** Letters that can be read on anything. */
const OUTLINED = (letters: number) => ({
  stroke: "#000",
  strokeWidth: letters / 5,
  paintOrder: "stroke",
});

/**
 * The paths of what is chosen and the names of grey boxes, over the picture. They are in no
 * picture that is given out.
 */
export function Overlay({ sight, size: [width, height], paths, boxes, hand }: Props) {
  if (!sight) return null;
  const at = ([x, y]: Spot) => [x * width, y * height] as const;
  const [side, letters] = [width / 120, width / 60];
  const line = ({ line }: Path) =>
    line.slice(1).map((to, i) => {
      const piece = pieceOf(sight, line[i] ?? to, to);
      return piece ? `M${at(piece[0])}L${at(piece[1])}` : "";
    });
  const points = paths.flatMap(({ points }) => points);
  return (
    <svg viewBox={`0 0 ${width} ${height}`} aria-hidden="true" fill="#fff" fontSize={letters}>
      {paths.map((path) => (
        <path
          key={path.points[0]?.id}
          data-path={path.points.length}
          d={line(path).join("")}
          fill="none"
          stroke="#fff"
          strokeWidth={width / 640}
        />
      ))}
      {points.map(({ id, name, p }) => {
        const spot = spotOf(sight, p);
        if (!spot) return null;
        const [x, y] = at(spot);
        return (
          <g key={id} data-point={id}>
            <rect x={x - side / 2} y={y - side / 2} width={side} height={side} stroke="#000" />
            <text x={x + side} y={y - side}>
              {name}
            </text>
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
