import { useEffect, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { SmallOf } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { Panel } from "../Panel.tsx";
import { useOnScreen } from "../use.ts";
import { SmallPicture } from "../view/SmallPicture.tsx";

/** The moment of the scene that is on screen, and the shot in which that is. */
type When = { t: number; shot: string | undefined };

type Props = {
  engine: Engine | undefined;
  /** The cameras of the scene that is on screen, and the one it is seen by. */
  cameras: [id: string, name: string][];
  now: string | undefined;
  /** The one that the shot on screen is taken with. */
  filming: string | undefined;
  /** Nothing while the picture moves: the small ones wait until it stands still. */
  when: When | undefined;
  /** Something is on its way into the scene already. */
  disabled: boolean;
  /** Begins to carry a new one to a place in the plan. */
  carry: (from: PointerEvent) => void;
};

/** So long nothing may move before the small pictures follow, in milliseconds. */
const STILL = 300;
/** With thousands of buttons all of the page would be slow, also when nobody looks at them. */
const MOST = 200;

/** The cameras of the scene with what each of them sees, and a new one from what is seen now. */
export function Cameras({ engine, cameras, now, filming, when, disabled, carry }: Props) {
  const { t, shot } = when ?? {};
  const [still, setStill] = useState<When>();
  useEffect(() => {
    if (t === undefined) return;
    const timer = setTimeout(() => setStill({ t, shot }), STILL);
    return () => clearTimeout(timer);
  }, [t, shot]);
  const shown = cameras.filter(([id], at) => at < MOST || id === now || id === filming);
  const more = cameras.length - shown.length;
  return (
    <Panel is="cameras" label="Cameras">
      <Do
        name="camera.createFromView"
        disabled={disabled}
        style={{ touchAction: "none" }}
        onPointerDown={({ button, nativeEvent }) => button === 0 && carry(nativeEvent)}
      >
        Place a camera here
      </Do>{" "}
      or drag it into the plan
      <ul aria-label="Cameras">
        {shown.map(([id, name]) => (
          <li key={id}>
            <Do name="view.camera" given={{ id }} aria-pressed={id === now}>
              {still && <Look engine={engine} of={{ camera: id, ...still }} />}
              {name}
            </Do>
            {id === filming && " in the film"}
          </li>
        ))}
      </ul>
      {more > 0 && `and ${more.toLocaleString("en")} more`}
    </Panel>
  );
}

/** Nothing is drawn for those that nobody sees. */
function Look({ engine, of }: { engine: Engine | undefined; of: SmallOf }) {
  const [ref, isSeen] = useOnScreen();
  return (
    <span ref={ref} className="look">
      {isSeen && <SmallPicture engine={engine} of={of} />}
    </span>
  );
}
