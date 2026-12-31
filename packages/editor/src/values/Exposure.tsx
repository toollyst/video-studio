import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { useLastly, useWatch } from "../use.ts";
import { brief, Numbers, short } from "./Numbers.tsx";
import type { Now } from "./OverTime.tsx";

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  placement: Outline["placements"][number];
  now: Now;
  /** Whether it is shown in the picture where all is white. */
  stripes: boolean;
  run: (command: Command) => Promise<boolean>;
};

const FIELDS = [
  { is: "aperture", label: "Aperture f/", unit: "", step: 0.05, min: 1.2, max: 22 },
  { is: "shutter", label: "Shutter angle", as: "angle", step: 1, min: 45, max: 360 },
  { is: "iso", label: "ISO", unit: "", step: 10, min: 100, max: 6400 },
  { is: "filter", label: "Filter", unit: "stops", step: 0.02, min: 0, max: 15 },
  { is: "brighter", label: "Brighter by", unit: "stops", step: 0.02, min: -5, max: 5 },
  // As large as with a real camera at 1, and more is no mistake.
  { is: "motionBlur", label: "Motion blur", unit: "×", step: 0.02, min: 0, max: 2 },
  { is: "opens", label: "Shutter opens", unit: "", step: 0.01, min: -1, max: 0 },
] as const;

const stops = (x: number) => `${short(x, 1)} ${Math.abs(x) === 1 ? "stop" : "stops"}`;

/** What the filter does, or what is missing. */
export function sayFilter(filter: number, keep: boolean): string {
  if (keep && filter < -0.05)
    return `${stops(-filter)} of light are missing: open the aperture or raise the ISO.`;
  return filter < 0.05 ? "No filter is needed." : `The filter takes ${stops(filter)} of light.`;
}

/** What a camera is set to, and how bright its picture gets by that. */
export function Exposure({ engine, outline, placement, now, stripes, run }: Props) {
  const film = outline.films.find(({ id }) => id === now.film?.id);
  const shot = now.moment?.shot;
  const isHere = placement.scene === now.scene && now.moment !== undefined;
  const t = isHere ? (now.t ?? 0) : 0;
  const said = useLastly(engine, "camera.exposure", { camera: placement.id, t, shot });
  const metered = useWatch(
    stripes && isHere ? engine : undefined,
    "view.meter",
    now.moment && { ...now.moment.ask, size: [480, 270] },
  );
  if (!said || "refused" in said) return null;

  const does = "camera.setExposure";
  const when = isHere ? now.moment?.when : { t };
  const its = (to: object) => ({ camera: placement.id, ...when, ...to });
  const seen = isHere ? shot : undefined;
  const { keep } = said;
  // Half a turn of 24 frames a second is 1/48 of a second, which is what others say.
  const [frames = 24, seconds = 1] = film?.fps ?? [];
  const long = Math.round((360 / said.shutter) * (frames / seconds));
  const meter = metered && "average" in metered ? metered : undefined;
  return (
    <>
      <p>
        {FIELDS.map(({ is, label, ...kind }) => (
          <span key={is}>
            <Numbers
              as="number"
              {...kind}
              labels={[label]}
              values={[said[is]]}
              show={(x) => brief(x, 2)}
              does={does}
              seen={seen}
              args={([to], { ids }) => its({ [is]: to, ...ids })}
            />{" "}
          </span>
        ))}
      </p>
      <p>
        <label>
          <input
            type="checkbox"
            data-do={does}
            checked={keep}
            onChange={({ target }) => {
              const args = its({ keep: target.checked, take: newId("tk"), layer: newId("ly") });
              run({ name: does, args, seenShot: seen } as Command);
            }}
          />
          Keep the brightness of the scene
        </label>{" "}
        <Do name="view.setStripes" aria-pressed={stripes}>
          Show what is too bright
        </Do>
      </p>
      <p data-exposure>
        {`${sayFilter(said.filter, keep)} Light comes in for 1/${long} s. `}
        {Math.abs(said.scene - said.ev) > 0.05 &&
          `The picture is ${stops(Math.abs(said.scene - said.ev))} ${
            said.ev < said.scene ? "brighter" : "darker"
          } than the scene says.`}
      </p>
      {meter && (
        <p data-meter>
          {meter.stops !== null &&
            `On average ${stops(Math.abs(meter.stops))} ${
              meter.stops < 0 ? "below" : "above"
            } middle grey. `}
          {`${short(100 * meter.over, 1)}% of the picture is all white.`}
        </p>
      )}
    </>
  );
}
