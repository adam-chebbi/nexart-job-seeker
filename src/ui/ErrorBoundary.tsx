import { Component, type ReactNode } from "react";
import { api } from "../backend";
import { t } from "../i18n";

/** If one screen fails, the rest of the app keeps working; data is already saved in the core. */
export class ErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  componentDidCatch(error: Error, info: { componentStack?: string | null }) {
    console.error("Screen failed:", error);
    void api.errorLog("screen", error.message, `${error.stack ?? ""}\n${info.componentStack ?? ""}`).catch(() => {});
  }

  render() {
    if (!this.state.error) return this.props.children;
    return (
      <div className="page">
        <div className="alert alert-error" role="alert">
          <div className="alert-body">
            <h2 className="title">{t("This screen ran into a problem")}</h2>
            <p>{t("Your data is safe: everything is saved in the local database before it is shown.")}</p>
            <p className="caption">
              <code>{this.state.error.message}</code>
            </p>
            <div className="alert-actions">
              <button className="btn btn-primary" onClick={() => this.setState({ error: null })}>
                {t("Try again")}
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }
}
