import { Choice } from "@kopfkino/ui";
import type { Drag } from "../bridge/drag.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { Panel } from "../Panel.tsx";
import { brief, Numbers } from "../values/Numbers.tsx";
import { Slider } from "../values/Slider.tsx";

type Film = Outline["films"][number];
type Does = {
  run: (command: Command) => Promise<boolean>;
  drag: (name: string) => Drag;
};
type Props = Does & { film: Film | undefined };

const TRANSFORMS: [id: string, name: string][] = [
  ["aces2", "ACES 2.0"],
  ["agx", "AgX"],
  ["plain", "As it is"],
];

/** The hand reaches this far, and a number can go further. */
const SLIDERS = [
  { label: "Brightness", name: "bright", min: -5, max: 5, step: 0.1 },
  { label: "Contrast", name: "contrast", min: 0.5, max: 2, step: 0.01 },
  { label: "Temperature", name: "temperature", min: 2000, max: 12000, step: 50 },
  { label: "Tint", name: "tint", min: -150, max: 150, step: 1 },
] as const;

/** How the light of a whole film becomes colors. */
export function Grade({ film, run, drag }: Props) {
  if (!film)
    return (
      <Panel is="grade" label="Color">
        There is no film yet
      </Panel>
    );
  const { transform } = film.output;
  const set = (args: object) => run({ name: "film.setGrade", args: { film: film.id, ...args } });
  const known = TRANSFORMS.some(([id]) => id === transform);
  return (
    <Panel is="grade" label="Color">
      <Choice
        label="Color transform"
        does="film.setGrade"
        value={transform}
        options={known ? TRANSFORMS : [...TRANSFORMS, [transform, `${transform} (not known here)`]]}
        choose={(transform) => set({ transform })}
      />
      {SLIDERS.map((slider) => (
        <One key={`${film.id} ${slider.name}`} {...slider} film={film} drag={drag} />
      ))}
      <p>
        <Numbers
          as="number"
          step={0.005}
          min={0.0001}
          max={10000}
          labels={["Contrast turns around"]}
          values={[film.grade.middle]}
          show={(x) => brief(x, 4)}
          hint="Light as bright as that stays as it is. 0.18 is middle grey, and 1 is white"
          does="film.setGrade"
          args={([middle = 0.18]) => ({ film: film.id, middle })}
        />
      </p>
      <p>
        <label>
          <input
            type="checkbox"
            data-do="film.setGrade"
            checked={film.grade.compress}
            disabled={transform === "plain" || !known}
            onChange={({ target }) => set({ compress: target.checked })}
          />{" "}
          Pull in colors that are too strong
        </label>
      </p>
    </Panel>
  );
}

type NumberProps = Pick<Does, "drag"> & (typeof SLIDERS)[number] & { film: Film };

function One({ label, name, film, drag, ...ends }: NumberProps) {
  const is = film.grade[name];
  const args = (value: number) => ({ film: film.id, [name]: value });
  return (
    <p>
      <Numbers
        as={name === "temperature" ? "temperature" : "number"}
        labels={[label]}
        values={[is]}
        {...ends}
        does="film.setGrade"
        args={([value = 0]) => args(value)}
      />
      <Slider {...{ label, is, args, drag }} {...ends} does="film.setGrade" />
    </p>
  );
}
