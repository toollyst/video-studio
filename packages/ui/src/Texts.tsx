import { Cell, useRow } from "./Cell.tsx";

type TextsProps = {
  labels: string[];
  values: string[];
  /** What the page calls that which they do. */
  does: string;
  /** `alone` is whether Alt was held with Enter. */
  enter: (texts: string[], alone: boolean) => Promise<boolean>;
  /** The id of a `datalist` with texts to choose from. */
  list?: string | undefined;
  /** What stands in an empty field. */
  hint?: string | undefined;
};

/** Texts that belong together. */
export function Texts({ labels, values, does, enter, list, hint }: TextsProps) {
  const row = useRow<string>({
    values,
    read: (text) => text,
    enter: (texts, { alone }) => enter(texts, alone),
  });
  return labels.map((label, at) => (
    <Cell
      key={label}
      {...{ label, at, does, list, hint }}
      is={values[at] ?? ""}
      going={row.going}
      send={row.send}
    />
  ));
}
