import { Component, type ErrorInfo, type ReactNode } from "react";
import { interaction } from "../state/session";

export class ErrorBoundary extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    interaction.set({ ...interaction.get(), panel: "settings" });
    console.error("React overlay failed", error, info);
  }

  render() {
    if (this.state.failed) {
      return (
        <section className="loading" role="alert" data-keyboard-owner="true">
          <div>
            <h1>The interface stopped working.</h1>
            <p>Your settings are safe.</p>
            <button onClick={() => location.reload()}>Reload</button>
          </div>
        </section>
      );
    }
    return this.props.children;
  }
}
