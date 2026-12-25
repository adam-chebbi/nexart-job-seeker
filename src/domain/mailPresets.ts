// SMTP/IMAP presets for providers that accept an app password.
export interface MailPreset {
  id: string;
  name: string;
  smtpHost: string;
  smtpPort: number;
  imapHost: string;
  imapPort: number;
  domains: string[];
  /** Where to create the app password. */
  help?: string;
  /** Shown as a warning (English, translated by t()). */
  note?: string;
}

export const MAIL_PRESETS: MailPreset[] = [
  { id: "gmail", name: "Gmail", smtpHost: "smtp.gmail.com", smtpPort: 465, imapHost: "imap.gmail.com", imapPort: 993, domains: ["gmail.com", "googlemail.com"], help: "https://myaccount.google.com/apppasswords", note: "Turn on 2-step verification first, then create an app password." },
  { id: "yahoo", name: "Yahoo Mail", smtpHost: "smtp.mail.yahoo.com", smtpPort: 465, imapHost: "imap.mail.yahoo.com", imapPort: 993, domains: ["yahoo.com", "yahoo.fr", "ymail.com"], help: "https://login.yahoo.com/account/security" },
  { id: "icloud", name: "iCloud Mail", smtpHost: "smtp.mail.me.com", smtpPort: 587, imapHost: "imap.mail.me.com", imapPort: 993, domains: ["icloud.com", "me.com", "mac.com"], help: "https://account.apple.com" },
  { id: "zoho", name: "Zoho Mail", smtpHost: "smtp.zoho.com", smtpPort: 465, imapHost: "imap.zoho.com", imapPort: 993, domains: ["zoho.com", "zohomail.com"], help: "https://accounts.zoho.com/home#security/app_password" },
  { id: "ovh", name: "OVH", smtpHost: "ssl0.ovh.net", smtpPort: 465, imapHost: "ssl0.ovh.net", imapPort: 993, domains: [] },
  { id: "orange", name: "Orange", smtpHost: "smtp.orange.fr", smtpPort: 465, imapHost: "imap.orange.fr", imapPort: 993, domains: ["orange.fr", "wanadoo.fr"] },
  { id: "free", name: "Free", smtpHost: "smtp.free.fr", smtpPort: 465, imapHost: "imap.free.fr", imapPort: 993, domains: ["free.fr"] },
  { id: "gmx", name: "GMX", smtpHost: "mail.gmx.com", smtpPort: 465, imapHost: "imap.gmx.com", imapPort: 993, domains: ["gmx.com", "gmx.fr", "gmx.net"] },
  { id: "laposte", name: "La Poste", smtpHost: "smtp.laposte.net", smtpPort: 465, imapHost: "imap.laposte.net", imapPort: 993, domains: ["laposte.net"] },
  { id: "outlook", name: "Outlook.com", smtpHost: "smtp-mail.outlook.com", smtpPort: 587, imapHost: "outlook.office365.com", imapPort: 993, domains: ["outlook.com", "hotmail.com", "hotmail.fr", "live.com", "live.fr"], note: "Microsoft is retiring app passwords for personal accounts. If sign-in fails, use Gmail or another provider." },
  { id: "custom", name: "Other", smtpHost: "", smtpPort: 465, imapHost: "", imapPort: 993, domains: [] },
];

export function presetFor(email: string): MailPreset | undefined {
  const domain = email.split("@")[1]?.toLowerCase().trim();
  return domain ? MAIL_PRESETS.find((p) => p.domains.includes(domain)) : undefined;
}
