import { useEffect, useState } from "react";
import { api, type Country, type Profile } from "../backend";
import { Alert, Icon, Progress, toast } from "../design/kit";
import { t, tn } from "../i18n";
import { emptyProfile, useStore } from "../store";
import { Mark, Wordmark } from "../ui/brand";
import { AiSetup } from "../ui/AiSetup";
import { AreaPicker } from "../ui/AreaPicker";
import { CvImport } from "../ui/CvImport";
import { MailSetup } from "../ui/MailSetup";
import { ProfileForm } from "../ui/ProfileForm";
import { useData } from "../ui/useData";

const STEPS = ["Welcome", "Country", "Area", "Your CV", "What you look for", "Free AI", "Email", "Respect", "Start"] as const;

const PROMISES = [
  ["own", "I use this app for my own job search, not to resell or share the data."],
  ["optout", "I respect every refusal: people who say no, or ask to be deleted, are never contacted again."],
  ["truth", "My applications stay truthful: I check every sentence the app suggests before sending."],
  ["honest", "I understand no tool can guarantee a job. The app helps me reach the right people, well prepared."],
] as const;

/** First run: a few short steps, each one saved, each one skippable where it is optional. */
export function Onboarding() {
  const { lang, setLang, setProfile } = useStore();
  const [step, setStep] = useState(0);
  const [p, setP] = useState<Profile>(() => ({ ...emptyProfile(), ...useStore.getState().profile }));
  const [promises, setPromises] = useState<Set<string>>(new Set());
  const [startNow, setStartNow] = useState(true);
  const [finishing, setFinishing] = useState(false);
  const { data: sender, reload: reloadSender } = useData(() => api.senderGet());

  useEffect(() => {
    void api.onboardingGet().then((s) => {
      if (s && typeof s.step === "number") setStep(Math.min(s.step as number, STEPS.length - 1));
    });
  }, []);
  useEffect(() => {
    void api.onboardingSave({ step });
    if (step > 1) void api.profileSave(p).catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [step]);

  const canNext = (() => {
    switch (STEPS[step]) {
      case "Country":
        return !!p.country;
      case "Area":
        return p.regions.length > 0;
      case "Your CV":
        return !!p.fullName.trim();
      case "What you look for":
        return p.targetRoles.length > 0;
      case "Respect":
        return promises.size === PROMISES.length;
      default:
        return true;
    }
  })();

  const finish = async () => {
    setFinishing(true);
    try {
      for (const [k, text] of PROMISES) await api.consentRecord(`promise:${k}`, true, text);
      await setProfile(p);
      await api.onboardingFinish(p.country as Country, startNow);
      useStore.setState((s) => ({ info: s.info ? { ...s.info, onboarded: true } : s.info, screen: startNow ? "monitor" : "today" }));
    } catch (e) {
      toast((e as Error).message, "error");
      setFinishing(false);
    }
  };

  const name = STEPS[step];
  return (
    <div className="onboarding">
      <header className="onboarding-head">
        <Wordmark height={20} />
        <button className="btn btn-ghost btn-small" onClick={() => setLang(lang === "fr" ? "en" : "fr")}>
          {lang === "fr" ? "English" : "Français"}
        </button>
      </header>
      <div className="onboarding-body">
        <nav className="onboarding-steps" aria-label={t("Steps")}>
          <Progress value={step} max={STEPS.length - 1} label={t("Setup progress")} />
          <ol>
            {STEPS.map((s, i) => (
              <li key={s} className={i === step ? "on" : i < step ? "done" : ""} aria-current={i === step ? "step" : undefined}>
                {i < step ? <Icon name="check" size={14} /> : <span className="step-n">{i + 1}</span>} {t(s)}
              </li>
            ))}
          </ol>
        </nav>
        <main className="onboarding-main" aria-live="polite">
          {name === "Welcome" && (
            <section>
              <Mark size={48} />
              <h1 className="display">{t("Find the companies that could hire you, and reach them well.")}</h1>
              <p className="lead">{t("Nexart Job Seeker collects companies, recruiters, offers, tenders and news from open and official sources in Tunisia or France, scores them against your CV, and helps you send careful spontaneous applications from your own mailbox.")}</p>
              <ul className="promise-list">
                <li>
                  <Icon name="shield" /> {t("Everything stays on this computer. No account, no cloud.")}
                </li>
                <li>
                  <Icon name="eye" /> {t("You see every source, every step it takes, and can stop anything at any time.")}
                </li>
                <li>
                  <Icon name="ai" /> {t("AI is optional and free: rules do most of the work; free models take over each other when one runs out.")}
                </li>
              </ul>
            </section>
          )}
          {name === "Country" && (
            <section>
              <h1 className="title">{t("Where are you looking?")}</h1>
              <p className="muted">{t("Each country has its own pack of sources. You can switch later.")}</p>
              <div className="country-cards">
                {(
                  [
                    ["TN", "Tunisia", "OpenStreetMap, company websites, Tunisian business news, TUNEPS tenders, and assisted links (Tanitjobs, Keejob, emploi.nat.tn)."],
                    ["FR", "France", "Official company register, France Travail offers, BOAMP tenders, public administration directory, OpenStreetMap and business news."],
                  ] as const
                ).map(([code, label, desc]) => (
                  <button key={code} className="choice country" aria-pressed={p.country === code} onClick={() => setP({ ...p, country: code, regions: p.country === code ? p.regions : [], delegations: p.country === code ? p.delegations : [] })}>
                    <strong>{t(label)}</strong>
                    <span className="muted small">{t(desc)}</span>
                  </button>
                ))}
              </div>
            </section>
          )}
          {name === "Area" && p.country && (
            <section>
              <h1 className="title">{p.country === "TN" ? t("Which governorates?") : t("Which départements?")}</h1>
              <p className="muted">{t("Companies are collected and scored for these areas first. Choose one to narrow down further.")}</p>
              <AreaPicker country={p.country} regions={p.regions} delegations={p.delegations} onChange={(regions, delegations) => setP({ ...p, regions, delegations })} />
            </section>
          )}
          {name === "Your CV" && (
            <section>
              <h1 className="title">{t("Your CV")}</h1>
              <p className="muted">{t("Read on this computer, in French or English. You confirm each field; nothing is sent anywhere.")}</p>
              <CvImport profile={p} onApply={setP} />
              <ProfileForm p={p} set={setP} part="identity" />
            </section>
          )}
          {name === "What you look for" && (
            <section>
              <h1 className="title">{t("What you look for")}</h1>
              <ProfileForm p={p} set={setP} part="targets" />
            </section>
          )}
          {name === "Free AI" && (
            <section>
              <h1 className="title">{t("Connect a free AI (optional)")}</h1>
              <p className="muted">{t("Without AI the app still finds, scores and drafts with rules. With a free provider it also guesses sectors and writes a specific paragraph per company. Add two or three: when one reaches its free limit, the next one answers.")}</p>
              <AiSetup compact />
            </section>
          )}
          {name === "Email" && (
            <section>
              <h1 className="title">{t("Your mailbox (optional now)")}</h1>
              <p className="muted">{t("Applications are sent from your own address with an app password, slowly and within limits you set. Replies arrive in your inbox as usual.")}</p>
              {sender && <MailSetup account={sender.account} defaultEmail={p.email} defaultName={p.fullName} onConnected={reloadSender} />}
            </section>
          )}
          {name === "Respect" && (
            <section>
              <h1 className="title">{t("A few commitments")}</h1>
              <p className="muted">{t("Recruiters are people. These keep your search effective and lawful (GDPR in France, law 2004-63 in Tunisia).")}</p>
              <ul className="promises">
                {PROMISES.map(([k, text]) => (
                  <li key={k}>
                    <label className="check">
                      <input
                        type="checkbox"
                        checked={promises.has(k)}
                        onChange={() => {
                          const s = new Set(promises);
                          if (s.has(k)) s.delete(k);
                          else s.add(k);
                          setPromises(s);
                        }}
                      />
                      <span>{t(text)}</span>
                    </label>
                  </li>
                ))}
              </ul>
            </section>
          )}
          {name === "Start" && (
            <section>
              <h1 className="title">{t("Ready")}</h1>
              <p>{t("The recommended sources for {country} will be turned on: open data and official directories first, then company websites for emails and careers pages.", { country: p.country === "TN" ? t("Tunisia") : t("France") })}</p>
              <p className="muted">{tn(p.regions.length, "{n} area chosen", "{n} areas chosen")} · {tn(p.targetRoles.length, "{n} target role", "{n} target roles")} · {tn(p.skills.length, "{n} skill", "{n} skills")}</p>
              <label className="check">
                <input type="checkbox" checked={startNow} onChange={(e) => setStartNow(e.target.checked)} /> {t("Start collecting now and show me what happens")}
              </label>
              <Alert tone="info">{t("Nothing is ever sent without your approval. You can pause all automation from the menu at any time (Ctrl+Shift+P).")}</Alert>
            </section>
          )}
          <div className="onboarding-nav">
            {step > 0 && (
              <button className="btn btn-ghost" onClick={() => setStep(step - 1)}>
                {t("Back")}
              </button>
            )}
            <span className="spacer" />
            {(name === "Free AI" || name === "Email") && (
              <button className="btn btn-ghost" onClick={() => setStep(step + 1)}>
                {t("Skip for now")}
              </button>
            )}
            {name === "Start" ? (
              <button className={`btn btn-primary btn-large ${finishing ? "is-loading" : ""}`} disabled={finishing} onClick={() => void finish()}>
                {t("Open my dashboard")}
              </button>
            ) : (
              <button className="btn btn-primary" disabled={!canNext} onClick={() => setStep(step + 1)}>
                {step === 0 ? t("Let's start") : t("Continue")}
              </button>
            )}
          </div>
        </main>
      </div>
    </div>
  );
}
