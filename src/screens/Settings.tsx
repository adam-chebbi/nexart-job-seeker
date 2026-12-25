import { useEffect, useState } from "react";
import { api, type Profile } from "../backend";
import { Alert, Field, Icon, PageHead, Tabs, confirmAction, toast } from "../design/kit";
import { t } from "../i18n";
import { useStore } from "../store";
import { setTheme, useTheme } from "../ui/brand";
import { AiSetup } from "../ui/AiSetup";
import { AreaPicker } from "../ui/AreaPicker";
import { CvImport } from "../ui/CvImport";
import { MailSetup } from "../ui/MailSetup";
import { ProfileForm } from "../ui/ProfileForm";
import { useData } from "../ui/useData";
import { UpdateSettings } from "../ui/UpdatePopup";

type Tab = "profile" | "ai" | "email" | "app";

export function SettingsScreen() {
  const { arg } = useStore();
  const [tab, setTab] = useState<Tab>((["profile", "ai", "email", "app"].includes(arg ?? "") ? arg : "profile") as Tab);
  return (
    <div className="page">
      <PageHead title={t("Profile, AI and email")} />
      <Tabs
        items={[
          { id: "profile", label: t("My profile") },
          { id: "ai", label: t("AI providers") },
          { id: "email", label: t("Email") },
          { id: "app", label: t("App") },
        ]}
        value={tab}
        onChange={(v) => setTab(v as Tab)}
        label={t("Settings")}
      />
      {tab === "profile" && <ProfileTab />}
      {tab === "ai" && <AiSetup />}
      {tab === "email" && <EmailTab />}
      {tab === "app" && <AppTab />}
    </div>
  );
}

function ProfileTab() {
  const { profile, setProfile } = useStore();
  const [p, setP] = useState<Profile>(profile);
  const dirty = JSON.stringify(p) !== JSON.stringify(profile);
  const save = async () => {
    await setProfile(p);
    toast(t("Profile saved. Companies and offers are scored again."), "success");
  };
  return (
    <>
      <section>
        <h2 className="section-h">{t("CV")}</h2>
        <CvImport profile={p} onApply={setP} />
      </section>
      <section>
        <h2 className="section-h">{t("About you")}</h2>
        <ProfileForm p={p} set={setP} part="identity" />
      </section>
      <section>
        <h2 className="section-h">{t("What you look for")}</h2>
        <ProfileForm p={p} set={setP} part="targets" />
      </section>
      {p.country && (
        <section>
          <h2 className="section-h">{p.country === "TN" ? t("Governorates") : t("Départements")}</h2>
          <AreaPicker country={p.country} regions={p.regions} delegations={p.delegations} onChange={(regions, delegations) => setP({ ...p, regions, delegations })} />
        </section>
      )}
      <div className="sticky-actions">
        <button className="btn btn-primary" disabled={!dirty} onClick={() => void save()}>
          {t("Save my profile")}
        </button>
        {dirty && <span className="muted small">{t("Unsaved changes")}</span>}
      </div>
    </>
  );
}

function EmailTab() {
  const { profile } = useStore();
  const { data, reload } = useData(() => api.senderGet());
  if (!data) return null;
  return <MailSetup account={data.account} defaultEmail={profile.email} defaultName={profile.fullName} onConnected={reload} />;
}

function AppTab() {
  const theme = useTheme();
  const { lang, setLang, info } = useStore();
  const [keep, setKeep] = useState(() => localStorage.getItem("nexart-js:keep") !== "0");
  useEffect(() => {
    localStorage.setItem("nexart-js:keep", keep ? "1" : "0");
    void api.traySet(keep, [t("Open Nexart Job Seeker"), t("Pause or resume automation"), t("Quit")]).catch(() => {});
  }, [keep, lang]);
  const wipe = async () => {
    const typed = window.prompt(t("This deletes every company, contact, message and your profile. Type DELETE to confirm."));
    if (typed !== "DELETE") return;
    if (!(await confirmAction({ title: t("Delete everything?"), body: t("Companies, contacts, messages, your profile and your CV are deleted. Kept: AI settings and keys, the opt-out list (people who asked not to be contacted) and the audit log. This cannot be undone."), confirm: t("Delete everything"), tone: "danger" }))) return;
    await api.deleteEverything(typed);
    location.reload();
  };
  return (
    <>
      <div className="settings-block">
        <Field label={t("Theme")}>
          <select value={theme} onChange={(e) => setTheme(e.target.value as "dark" | "light")}>
            <option value="dark">{t("Dark")}</option>
            <option value="light">{t("Light")}</option>
          </select>
        </Field>
        <Field label={t("Language")}>
          <select value={lang} onChange={(e) => setLang(e.target.value as "fr" | "en")}>
            <option value="fr">Français</option>
            <option value="en">English</option>
          </select>
        </Field>
        <label className="switch">
          <input type="checkbox" checked={keep} onChange={(e) => setKeep(e.target.checked)} />
          <span>{t("Keep working in the tray when the window is closed")}</span>
        </label>
        <p className="caption">{t("Scheduled collection and sending continue in the background; the tray icon pauses or quits.")}</p>
      </div>
      <div className="settings-block">
        <p>
          {t("Your data folder")}: <code className="small">{info?.dataDir}</code>
        </p>
        <button className="btn" onClick={() => void api.revealData()}>
          <Icon name="files" /> {t("Open the folder")}
        </button>
        <p className="caption">{t("Version {v}. Everything stays on this computer: one SQLite file, your CV, and keys in the system vault.", { v: info?.version ?? "" })}</p>
      </div>
      <UpdateSettings version={info?.version ?? ""} />
      <Alert tone="error" title={t("Delete everything")} action={<button className="btn btn-danger btn-small" onClick={() => void wipe()}>{t("Delete…")}</button>}>
        {t("For a fresh start, or when your search is over.")}
      </Alert>
    </>
  );
}
