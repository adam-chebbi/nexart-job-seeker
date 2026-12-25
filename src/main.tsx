import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource-variable/inter";
import "@fontsource-variable/fraunces";
import "./design/index.css";
import "./screens/screens.css";
import App from "./App";
import { api, inTauri } from "./backend";

// Every interface error reaches the Health log (Today → Health).
if (inTauri) {
  window.addEventListener("error", (e) => void api.errorLog("interface", e.message || "Script error", `${e.filename ?? ""}:${e.lineno ?? ""}\n${e.error?.stack ?? ""}`).catch(() => {}));
  window.addEventListener("unhandledrejection", (e) => {
    const r = e.reason as { message?: string; stack?: string } | string;
    void api.errorLog("interface", typeof r === "string" ? r : (r?.message ?? "Unhandled promise rejection"), typeof r === "string" ? "" : (r?.stack ?? "")).catch(() => {});
  });
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
