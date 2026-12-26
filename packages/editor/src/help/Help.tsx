import { HELP } from "@kopfkino/api/help";
import { useSyncExternalStore } from "react";
import { about } from "../all/app.ts";
import type { Name } from "../bridge/messages.ts";
import { Do, type Doing } from "../Do.tsx";
import { why } from "../does.ts";
import { keyOf } from "../keys.ts";
import { Panel } from "../Panel.tsx";

type Props = Pick<Doing, "facts"> & { name: Name; close: () => void };

/** What one button does, what it needs to know, and why it cannot be pressed now. */
export function Help({ name, facts, close }: Props) {
  const no = useSyncExternalStore(facts.subscribe, () => why(name, facts.value));
  const is = about(name);
  const key = keyOf(name);
  return (
    <Panel is="help" label="Help">
      <h2>
        {is?.title.en} · {is?.title.ko} {key && <kbd>{key}</kbd>}
      </h2>
      <p>{HELP[name].help}</p>
      <ul>
        {Object.entries(HELP[name].args).map(([arg, help]) => (
          <li key={arg}>
            <b>{arg}</b>: {help}
          </li>
        ))}
      </ul>
      {no && <p>Not now: {no}</p>}
      <Do name="help.show" onClick={close}>
        Close
      </Do>
    </Panel>
  );
}
