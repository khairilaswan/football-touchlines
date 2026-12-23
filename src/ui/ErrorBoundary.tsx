import React from "react";
import { logUiError } from "./diagnostics";

type Props = {
  /** "app" covers the whole window; "pane" covers one screen inside the career. */
  scope: "app" | "pane";
  /** When this changes (for example the open tab), a caught error is cleared. */
  resetKey?: unknown;
  /** The pane's way back (for example to the inbox). */
  onReset?: () => void;
  resetLabel?: string;
  children: React.ReactNode;
};

type State = { error: Error | null; key: unknown };

/**
 * Catches a render error so one broken panel does not blank the whole window.
 * The game state lives in the Rust core, so dropping the broken view loses
 * nothing: going back (or reloading the window) shows the same game.
 */
export default class ErrorBoundary extends React.Component<Props, State> {
  state: State = { error: null, key: this.props.resetKey };

  static getDerivedStateFromProps(props: Props, state: State): Partial<State> | null {
    if (props.resetKey !== state.key) return { error: null, key: props.resetKey };
    return null;
  }

  static getDerivedStateFromError(error: Error): Partial<State> {
    return { error };
  }

  componentDidCatch(error: Error, info: React.ErrorInfo) {
    console.error(`[${this.props.scope}] render error`, error, info.componentStack);
    logUiError(`${this.props.scope} render error${info.componentStack ? ` in ${info.componentStack.trim().split("\n")[0]}` : ""}`, error);
  }

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    const msg = error.message || String(error);
    if (this.props.scope === "pane") {
      return (
        <div className="card" role="alert" style={{ margin: 16, display: "grid", gap: 10 }}>
          <h3 style={{ margin: 0 }}>This screen hit a problem</h3>
          <p className="muted" style={{ margin: 0 }}>
            Your game is safe. The rest of the game still works, so you can carry on from another screen.
          </p>
          <code style={{ fontSize: 12, whiteSpace: "pre-wrap" }}>{msg}</code>
          <div className="row tight">
            <button
              type="button"
              onClick={() => {
                this.setState({ error: null });
                this.props.onReset?.();
              }}
            >
              {this.props.resetLabel ?? "Back to inbox"}
            </button>
            <button type="button" className="secondary" onClick={() => this.setState({ error: null })}>
              Try again
            </button>
          </div>
        </div>
      );
    }
    return (
      <div role="alert" style={{ padding: 32, display: "grid", gap: 12, maxWidth: 640 }}>
        <h2 style={{ margin: 0 }}>Something went wrong</h2>
        <p style={{ margin: 0 }}>
          The window hit an error while drawing. Your game is kept by the game itself, so reloading the window brings you back
          to it.
        </p>
        <code style={{ fontSize: 12, whiteSpace: "pre-wrap" }}>{msg}</code>
        <div>
          <button type="button" onClick={() => window.location.reload()}>
            Reload the window
          </button>
        </div>
      </div>
    );
  }
}
