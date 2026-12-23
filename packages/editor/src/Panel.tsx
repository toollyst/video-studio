import type { ReactNode } from "react";

type Props = { is: string; label: string; children?: ReactNode };

/** One place of the editor. What it says about itself is what people and tests find it by. */
export function Panel({ is, label, children }: Props) {
  return (
    <section data-panel={is} aria-label={label}>
      {children}
    </section>
  );
}
