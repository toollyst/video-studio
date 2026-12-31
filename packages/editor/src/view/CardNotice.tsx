import { useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { Do } from "../Do.tsx";
import { useValue } from "../use.ts";

type Props = {
  engine: Engine | undefined;
  /** What the quality on screen is called, and the one with which as little as possible is drawn. */
  quality: string;
  least: string;
};

/** Says that there is no graphics card right now, and asks when that happens again and again. */
export function CardNotice({ engine, quality, least }: Props) {
  const card = useValue(engine?.card);
  const [heard, setHeard] = useState<typeof card>();
  /** The last time that less could be drawn. Whoever chose that then has answered. */
  const [asked, setAsked] = useState<typeof card>();
  if (card && quality !== least && asked !== card) setAsked(card);
  if (card && "gone" in card) {
    const { gone, wait } = card;
    const again = `Trying again in ${wait / 1000} s. Reloading the page with the browser's button may help`;
    return (
      <p role={wait > 0 ? "alert" : undefined} data-card="gone">
        Getting the graphics card back. All you do is kept meanwhile.
        {wait > 0 && ` It stopped: ${gone}. ${again}.`}
      </p>
    );
  }
  const none = quality === least;
  if (!card?.often || heard === card || (none && asked === card)) return null;
  return (
    <p role="alert" data-card="often">
      The graphics card stopped three times within a minute. It may have too much to do.{" "}
      {none ? (
        "Nothing less can be chosen here, but other programs may need it too, or its driver a newer version."
      ) : (
        <Do name="view.quality" given={{ quality: least }}>
          Draw less
        </Do>
      )}{" "}
      <Do name="view.quality" onClick={() => setHeard(card)}>
        Leave it as it is
      </Do>
    </p>
  );
}
