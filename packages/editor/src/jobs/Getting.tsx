import type { ReactNode } from "react";
import type { Part } from "../bridge/parts.ts";
import { Do } from "../Do.tsx";
import { useValue } from "../use.ts";

type Props = {
  part: Part<unknown>;
  /** What to say while it is on its way. */
  children: ReactNode;
};

/** Says that something is still on its way that is needed now, or why it did not come. */
export function Getting({ part, children }: Props) {
  const is = useValue(part);
  if (is?.state === "getting") return children && <output> {children}</output>;
  if (is?.state !== "failed") return null;
  return (
    <span role="alert">
      {" "}
      {is.why} <Do name="part.fetch">Try again</Do>
    </span>
  );
}
