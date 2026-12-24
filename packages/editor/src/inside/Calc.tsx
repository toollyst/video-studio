import { useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { byId, placementName } from "../names.ts";
import { useWatch } from "../use.ts";

/** In flicks. */
const SECOND = 705_600_000;

type Said = Answers["project.tryCalc"];
type Differs = Exclude<Said, { refused: unknown }>;
type Props = { engine: Engine | undefined; outline: Outline };

/** The ways of calculating the project is made with. A newer one says first what it changes. */
export function Calc({ engine, outline }: Props) {
  const ways = useWatch(engine, "project.calc")?.ways ?? [];
  // Another one after every step, because then the numbers are no longer right.
  const steps = useWatch(engine, "history.list", { last: 1 });
  const [asked, setAsked] = useState<{ name: string; steps: typeof steps; said?: Said }>();
  const tried = asked?.steps === steps ? asked : undefined;
  const look = async (name: string, to: number) => {
    const now = { name, steps };
    setAsked(now);
    const said = await engine?.ask("project.tryCalc", { name, to });
    // Somebody can have asked for another one, or have changed something.
    if (said) setAsked((asked) => (asked === now ? { ...now, said } : asked));
  };
  return (
    <table aria-label="Ways of calculating">
      <tbody>
        {ways.map(({ name, title, is, newest }) => (
          <tr key={name}>
            <th scope="row">{title}</th>
            <td>{is}</td>
            <td>
              {is === newest && "newest"}
              {is !== newest && !outline.readOnly && (
                <Do name="project.tryCalc" onClick={() => look(name, newest)}>
                  Use the new way ({newest})
                </Do>
              )}
              {tried?.name === name && (
                <div>
                  <output>{tried.said ? words(outline, tried.said) : "Looking…"}</output>{" "}
                  {tried.said && !("refused" in tried.said) && (
                    <>
                      <Do name="project.setCalc" given={{ name, to: newest }}>
                        Change
                      </Do>{" "}
                      <Do name="project.tryCalc" onClick={() => setAsked(undefined)}>
                        Leave it
                      </Do>
                    </>
                  )}
                </div>
              )}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function words(outline: Outline, said: Said): string {
  if ("refused" in said) return said.refused.say;
  if (said.moved === 0) return "Nothing moves differently.";
  const where = (at: Differs["at"]) => {
    if (!at) return "";
    const scene = byId(outline.scenes, at.scene)?.name;
    const time = (at.time / SECOND).toFixed(3);
    return `, "${placementName(outline, at.placement)}" in ${scene} at ${time} s`;
  };
  const far = `Biggest difference: ${said.far.toFixed(3)} m${where(said.at)}.`;
  const turn = said.turnAt && `Biggest turn: ${said.turn.toFixed(1)}°${where(said.turnAt)}.`;
  const count = `${said.moved} of ${said.of} move differently.`;
  return [far, turn, count].filter(Boolean).join(" ");
}
