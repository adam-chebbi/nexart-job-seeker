// Starting templates for spontaneous applications. {{var}} placeholders are
// filled by src-tauri/src/outreach.rs (render). Short, specific, respectful:
// recruiters read on phones, and a template that sounds mass-mailed hurts.
import type { Campaign } from "../backend";

export const TEMPLATE_VARS = ["greeting", "company", "city", "sector", "role", "job_title", "my_name", "my_phone", "my_email", "my_headline", "skills", "years", "why"] as const;

const FR: Omit<Campaign, "id" | "status" | "created" | "counts" | "name"> = {
  lang: "fr",
  subject: "Candidature spontanée – {{role}} – {{my_name}}",
  body: `{{greeting}}

Je me permets de vous adresser ma candidature spontanée pour un poste de {{role}} au sein de {{company}}.

{{why}}

{{my_headline}}, avec {{years}} ans d'expérience, je maîtrise notamment : {{skills}}. Vous trouverez mon CV en pièce jointe.

Je serais ravi(e) d'échanger quelques minutes avec vous, à votre convenance.

Bien cordialement,
{{my_name}}
{{my_phone}}`,
  followupDays: 8,
  followupBody: `{{greeting}}

Je me permets de revenir vers vous au sujet de ma candidature spontanée envoyée la semaine dernière. Je reste très intéressé(e) par {{company}} et disponible pour un court échange.

Bien cordialement,
{{my_name}}`,
  attachCv: true,
  personalize: "rules",
};

const EN: typeof FR = {
  lang: "en",
  subject: "Application – {{role}} – {{my_name}}",
  body: `{{greeting}}

I am writing to offer my application for a {{role}} position at {{company}}.

{{why}}

{{my_headline}} with {{years}} years of experience, I work with {{skills}}. My CV is attached.

I would be glad to talk for a few minutes whenever it suits you.

Kind regards,
{{my_name}}
{{my_phone}}`,
  followupDays: 8,
  followupBody: `{{greeting}}

I am following up on the application I sent last week. I remain very interested in {{company}} and available for a short call.

Kind regards,
{{my_name}}`,
  attachCv: true,
  personalize: "rules",
};

export function starterCampaign(lang: "fr" | "en", name: string): Campaign {
  return { ...(lang === "fr" ? FR : EN), id: 0, name, status: "active", created: 0, counts: {} };
}
