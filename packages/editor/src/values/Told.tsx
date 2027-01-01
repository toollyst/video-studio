import type { Left, Outline } from "../bridge/messages.ts";
import { placementName } from "../names.ts";

type Props = { outline: Outline; left: Left[] | undefined };

/** What the last command left as it was, or changed beside what it was about, and why. */
export function Told({ outline, left }: Props) {
  return left?.map(({ placement, what, why }) => (
    <p key={`${placement} ${what} ${why}`} role="status">
      {placementName(outline, placement)}: {why}
    </p>
  ));
}
