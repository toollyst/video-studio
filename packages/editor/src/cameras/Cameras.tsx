import { Panel } from "../Panel.tsx";

type Props = {
  /** The cameras of the scene that is on screen, and the one it is seen by. */
  cameras: [id: string, name: string][];
  now: string | undefined;
  look: (camera: string) => void;
  /** Puts a new camera to where one looks from. */
  place: () => void;
  disabled: boolean;
};

/** The cameras of the scene, and a new one from what is seen now. */
export function Cameras({ cameras, now, look, place, disabled }: Props) {
  return (
    <Panel is="cameras" label="Cameras">
      <button
        type="button"
        data-do="camera.createFromView"
        disabled={disabled}
        onClick={() => place()}
      >
        Place a camera here
      </button>
      <ul aria-label="Cameras">
        {cameras.map(([id, name]) => (
          <li key={id}>
            <button
              type="button"
              data-do="view.camera"
              aria-pressed={id === now}
              onClick={() => look(id)}
            >
              {name}
            </button>
          </li>
        ))}
      </ul>
    </Panel>
  );
}
