import { useEffect, useState } from "react";
import { Shell } from "./screens/Shell";
import { Onboarding } from "./screens/Onboarding";
import { useStore } from "./store";
import { Alert } from "./design/kit";
import { applyLang, getLang, t } from "./i18n";

applyLang(getLang());

export default function App() {
  const { info, boot, lang } = useStore();
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    boot().catch((e: Error) => setError(e.message));
  }, [boot]);
  if (error)
    return (
      <div className="page">
        <Alert tone="error" title={t("The app could not start")}>
          {error}
        </Alert>
      </div>
    );
  if (!info) return null;
  return <div key={lang} style={{ height: "100%" }}>{info.onboarded ? <Shell /> : <Onboarding />}</div>;
}
