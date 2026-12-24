// What shows instead of a page that failed while drawing itself: a plain message and a way out,
// never a blank screen. The error itself goes to the browser's console for whoever looks into it.

import { Component, type ErrorInfo, type ReactNode } from "react";

/** `message` and `reload` replace the English texts (the public pages pass their language's). */
type Props = { children: ReactNode; message?: string; reload?: string };

export class ErrorBoundary extends Component<Props, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError(): { failed: boolean } {
    return { failed: true };
  }

  componentDidCatch(error: unknown, info: ErrorInfo): void {
    console.error("the dashboard couldn't show this page", error, info.componentStack);
  }

  render(): ReactNode {
    if (!this.state.failed) return this.props.children;
    return (
      <div className="notice notice--error" role="alert">
        <span>{this.props.message ?? "Something went wrong while showing this page. Reload the page to try again."}</span>
        <button type="button" className="link-button" onClick={() => window.location.reload()}>
          {this.props.reload ?? "Reload"}
        </button>
      </div>
    );
  }
}
