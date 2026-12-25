import { useState } from "react";
import { api, openExternal, type MailAccount } from "../backend";
import { Alert, Field, FormGrid, Icon, toast } from "../design/kit";
import { MAIL_PRESETS, presetFor } from "../domain/mailPresets";
import { t } from "../i18n";

/** Connect a mailbox with an app password: SMTP to send, IMAP to see replies. */
export function MailSetup({ account, defaultEmail, defaultName, onConnected }: { account: MailAccount | null; defaultEmail: string; defaultName: string; onConnected(): void }) {
  const [a, setA] = useState<MailAccount>(account ?? { email: defaultEmail, name: defaultName, smtpHost: "", smtpPort: 465, imapHost: "", imapPort: 993, username: defaultEmail });
  const [preset, setPreset] = useState(presetFor(a.email)?.id ?? (account ? "custom" : ""));
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const p = MAIL_PRESETS.find((x) => x.id === preset);
  const choose = (id: string) => {
    setPreset(id);
    const x = MAIL_PRESETS.find((m) => m.id === id);
    if (x && id !== "custom") setA({ ...a, smtpHost: x.smtpHost, smtpPort: x.smtpPort, imapHost: x.imapHost, imapPort: x.imapPort });
  };
  const connect = async () => {
    setBusy(true);
    try {
      await api.mailConnect({ ...a, username: a.username || a.email }, password);
      toast(t("Mailbox connected. Test sign-in worked."), "success");
      setPassword("");
      onConnected();
    } catch (e) {
      toast((e as Error).message, "error");
    } finally {
      setBusy(false);
    }
  };
  if (account)
    return (
      <div className="settings-block">
        <p>
          <Icon name="success" /> {t("Connected as {email}", { email: account.email })} <span className="muted small">· {account.smtpHost}</span>
        </p>
        <button className="btn btn-ghost" onClick={() => void api.mailDisconnect().then(onConnected)}>
          {t("Disconnect")}
        </button>
        <p className="caption">{t("Disconnecting removes the password from the system vault and turns sending off.")}</p>
      </div>
    );
  return (
    <div className="settings-block">
      <FormGrid>
        <Field label={t("Your email")}>
          <input
            type="email"
            value={a.email}
            onChange={(e) => {
              const email = e.target.value;
              const guess = presetFor(email);
              setA({ ...a, email, username: email, ...(guess ? { smtpHost: guess.smtpHost, smtpPort: guess.smtpPort, imapHost: guess.imapHost, imapPort: guess.imapPort } : {}) });
              if (guess) setPreset(guess.id);
            }}
          />
        </Field>
        <Field label={t("Name shown to recipients")}>
          <input value={a.name} onChange={(e) => setA({ ...a, name: e.target.value })} />
        </Field>
        <Field label={t("Provider")}>
          <select value={preset} onChange={(e) => choose(e.target.value)}>
            <option value="">{t("Choose…")}</option>
            {MAIL_PRESETS.map((m) => (
              <option key={m.id} value={m.id}>
                {m.id === "custom" ? t("Other") : m.name}
              </option>
            ))}
          </select>
        </Field>
        <Field label={t("App password")} hint={t("Not your usual password: a 16-character password made for this app in your account's security settings.")}>
          <input type="password" value={password} onChange={(e) => setPassword(e.target.value)} autoComplete="off" />
        </Field>
      </FormGrid>
      {p?.note && <Alert tone="warning">{t(p.note)}</Alert>}
      {p?.help && (
        <button className="link small" onClick={() => void openExternal(p.help!)}>
          <Icon name="external" size={14} /> {t("Create an app password for {name}", { name: p.name })}
        </button>
      )}
      {preset === "custom" && (
        <FormGrid>
          <Field label={t("SMTP server")}>
            <input value={a.smtpHost} onChange={(e) => setA({ ...a, smtpHost: e.target.value })} placeholder="smtp.example.com" />
          </Field>
          <Field label={t("SMTP port")}>
            <input type="number" value={a.smtpPort} onChange={(e) => setA({ ...a, smtpPort: Number(e.target.value) })} />
          </Field>
          <Field label={t("IMAP server (to see replies)")}>
            <input value={a.imapHost} onChange={(e) => setA({ ...a, imapHost: e.target.value })} placeholder="imap.example.com" />
          </Field>
          <Field label={t("User name")}>
            <input value={a.username} onChange={(e) => setA({ ...a, username: e.target.value })} />
          </Field>
        </FormGrid>
      )}
      <button className={`btn btn-primary ${busy ? "is-loading" : ""}`} disabled={busy || !a.email || !password || !a.smtpHost} onClick={() => void connect()}>
        {t("Test and connect")}
      </button>
      <p className="caption">{t("The password is stored in Windows Credential Manager. Mail is sent from your own mailbox, so replies come straight to you.")}</p>
    </div>
  );
}
