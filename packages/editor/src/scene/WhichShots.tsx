import type { Refused } from "@kopfkino/api";
import type { Command, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { placementName } from "../names.ts";

const MOST = 5;
/** Up to five of them, and how many more there are. */
function listed(all: string[]) {
  const [last, more] = [all.at(-1) ?? "", all.length - MOST];
  if (more > 1) return `${all.slice(0, MOST).join(", ")} and ${more} more`;
  return all.length > 1 ? `${all.slice(0, -1).join(", ")} and ${last}` : last;
}

/** What waits until somebody says which shots change with their camera. */
export type Waits = NonNullable<Refused["refused"]["shared"]> & { command: Command };

type Props = Waits & { outline: Outline; numberOf: (shot: string) => number };

/** Several shots are taken with the camera that somebody wants to change. */
export function WhichShots({ outline, command, cameras, shots, own, numberOf }: Props) {
  const seen = own ? command.seenShot : undefined;
  const film = outline.shots.find(({ id }) => id === command.seenShot)?.film;
  const others = shots.flatMap((id) => {
    const shot = outline.shots.find((one) => one.id === id && id !== seen);
    if (!shot) return [];
    const its = outline.films.find((one) => one.id === shot.film && film && one.id !== film);
    return [`${numberOf(id)}${its ? ` of ${its.name}` : ""}`];
  });
  const names = cameras.map((id) => placementName(outline, id));
  const isOne = others.length === 1;
  return (
    <p role="alert" data-which-shots>
      {`${isOne ? "Shot" : "Shots"} ${listed(others)} ${isOne ? "is" : "are"} taken with ${listed(names)}${seen ? " too" : ""}. `}
      {own && (
        <Do name="camera.decide" given={{ shots: "thisShot" }}>
          Only this shot
        </Do>
      )}{" "}
      <Do name="camera.decide" given={{ shots: "all" }}>
        Change all of them
      </Do>{" "}
      <Do name="camera.decide" given={{ shots: "none" }}>
        Leave it
      </Do>
    </p>
  );
}
