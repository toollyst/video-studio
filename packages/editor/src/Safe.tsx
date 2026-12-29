import { Component, type ReactNode } from "react";

type Props = {
  /** What it is for whoever sees it. */
  part: string;
  /** Tried again as soon as this is another one. */
  again: unknown;
  /** What is needed all the same, whatever happened to it. */
  rest?: ReactNode;
  children?: ReactNode;
};
type State = { why?: string | undefined; again?: unknown };

/** A part of the editor that can fail alone. It says so in its place, and all the others stay. */
export class Safe extends Component<Props, State> {
  override state: State = {};

  static getDerivedStateFromError(error: unknown): State {
    return { why: error instanceof Error ? error.message : String(error) };
  }

  static getDerivedStateFromProps({ again }: Props, state: State): State | null {
    return again === state.again ? null : { why: undefined, again };
  }

  override render() {
    const { part, rest, children } = this.props;
    if (this.state.why === undefined) return children;
    return (
      <div>
        {rest}
        <p role="alert">
          {part} cannot be shown: {this.state.why}. Everything else goes on, and the next change
          tries it again.
        </p>
      </div>
    );
  }
}
