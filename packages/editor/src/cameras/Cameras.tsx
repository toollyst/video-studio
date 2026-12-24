import { Do } from "../Do.tsx";
import { Panel } from "../Panel.tsx";

type Props = {
  /** The cameras of the scene that is on screen, and the one it is seen by. */
  cameras: [id: string, name: string][];
  now: string | undefined;
  /** Something is on its way into the scene already. */
  disabled: boolean;
};

/** The cameras of the scene, and a new one from what is seen now. */
export function Cameras({ cameras, now, disabled }: Props) {
  return (
    <Panel is="cameras" label="Cameras">
      <Do name="camera.createFromView" disabled={disabled}>
        Place a camera here
      </Do>
      <ul aria-label="Cameras">
        {cameras.map(([id, name]) => (
          <li key={id}>
            <Do name="view.camera" given={{ id }} aria-pressed={id === now}>
              {name}
            </Do>
          </li>
        ))}
      </ul>
    </Panel>
  );
}
