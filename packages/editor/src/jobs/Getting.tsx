import type { Parts } from "../bridge/parts.ts";
import { Do } from "../Do.tsx";
import { useValue } from "../use.ts";

/** Says that something is still on its way that is needed now, or why it did not come. */
export function Getting({ parts }: { parts: Parts }) {
  const is = useValue(parts);
  if (is?.state === "getting") {
    return <output> Getting the part that reads pictures and writes videos…</output>;
  }
  if (is?.state !== "failed") return null;
  return (
    <span role="alert">
      {" "}
      {is.why} <Do name="part.fetch">Try again</Do>
    </span>
  );
}
