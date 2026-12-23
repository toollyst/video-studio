import type { Engine } from "../bridge/engine.ts";
import type { Command } from "../bridge/messages.ts";
import { useValue } from "../use.ts";

type Props = {
  engine: Engine | undefined;
  run: (command: Command) => Promise<boolean>;
  disabled: boolean;
};

export function Undo({ engine, run, disabled }: Props) {
  const can = useValue(engine?.history);
  const button = (way: "undo" | "redo", text: string) => (
    <button
      type="button"
      data-do={`history.${way}`}
      disabled={disabled || !can?.[way]}
      onClick={() => run({ name: `history.${way}` })}
    >
      {text}
    </button>
  );
  return (
    <span>
      {button("undo", "Undo")} {button("redo", "Redo")}
    </span>
  );
}
