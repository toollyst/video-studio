import type { Engine } from "../bridge/engine.ts";
import type { Command, Name } from "../bridge/messages.ts";
import { useValue } from "../use.ts";

type Props = {
  engine: Engine | undefined;
  run: (command: Command) => Promise<boolean>;
  disabled: boolean;
};

export function Undo({ engine, run, disabled }: Props) {
  const can = useValue(engine?.history);
  const button = (way: "undo" | "redo", text: string) => {
    const does = `history.${way}` satisfies Name;
    return (
      <button
        type="button"
        data-do={does}
        disabled={disabled || !can?.[way]}
        onClick={() => run({ name: does })}
      >
        {text}
      </button>
    );
  };
  return (
    <span>
      {button("undo", "Undo")} {button("redo", "Redo")}
    </span>
  );
}
