//! Your mailbox: send applications over SMTP with an app password, and read
//! replies over IMAP (read-only: nothing is marked as read or deleted).
//! The password stays in the system vault.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{SmtpTransport, Transport};
use mail_parser::MessageParser;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde::{Deserialize, Serialize};

const VAULT_ENTRY: &str = "mail-account";
const TIMEOUT: Duration = Duration::from_secs(40);
const MAX_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub email: String,
    #[serde(default)]
    pub name: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    #[serde(default)]
    pub imap_host: String,
    #[serde(default = "imap_port")]
    pub imap_port: u16,
    pub username: String,
}

fn imap_port() -> u16 {
    993
}

#[derive(Serialize, Deserialize)]
struct Stored {
    account: Account,
    password: String,
}

fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(crate::ai::VAULT_SERVICE, VAULT_ENTRY).map_err(|e| e.to_string())
}

pub fn saved() -> Option<(Account, String)> {
    let raw = entry().ok()?.get_password().ok()?;
    let s: Stored = serde_json::from_str(&raw).ok()?;
    Some((s.account, s.password))
}

pub fn save(account: &Account, password: &str) -> Result<(), String> {
    let raw = serde_json::to_string(&Stored { account: account.clone(), password: password.to_string() }).map_err(|e| e.to_string())?;
    entry()?.set_password(&raw).map_err(|e| format!("The system vault refused the password: {e}"))
}

pub fn forget() -> Result<(), String> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

pub fn check(a: &Account) -> Result<(), String> {
    let host_ok = |h: &str| !h.is_empty() && h.len() < 254 && h.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    if crate::normalize::clean_email(&a.email).is_none() {
        return Err("Enter a valid email address.".into());
    }
    if !host_ok(&a.smtp_host) || (!a.imap_host.is_empty() && !host_ok(&a.imap_host)) {
        return Err("Server names look like smtp.example.com.".into());
    }
    if a.username.trim().is_empty() {
        return Err("Enter the user name (usually your email address).".into());
    }
    Ok(())
}

pub struct Outgoing {
    pub to: String,
    pub to_name: String,
    pub subject: String,
    pub body: String,
    pub attachment: Option<(String, Vec<u8>)>,
    pub in_reply_to: Option<String>,
    pub message_id: String,
}

#[derive(Debug)]
pub struct SendError {
    pub message: String,
    /// The address or the message was refused for good (bad address, 5xx).
    pub permanent: bool,
    /// The login was refused: stop sending until the user fixes it.
    pub auth: bool,
}

fn transport(a: &Account, password: &str) -> Result<SmtpTransport, String> {
    let b = if a.smtp_port == 465 { SmtpTransport::relay(&a.smtp_host) } else { SmtpTransport::starttls_relay(&a.smtp_host) }.map_err(|e| e.to_string())?;
    Ok(b.port(a.smtp_port).credentials(Credentials::new(a.username.trim().to_string(), password.to_string())).timeout(Some(TIMEOUT)).build())
}

pub fn build(a: &Account, out: &Outgoing) -> Result<lettre::Message, String> {
    let from: Mailbox = if a.name.trim().is_empty() { a.email.parse() } else { format!("{} <{}>", a.name.trim().replace(['<', '>', '"'], ""), a.email).parse() }.map_err(|_| "Your own address is not valid.".to_string())?;
    let to_text = if out.to_name.trim().is_empty() { out.to.trim().to_string() } else { format!("{} <{}>", out.to_name.trim().replace(['<', '>', '"', ','], ""), out.to.trim()) };
    let to: Mailbox = to_text.parse().or_else(|_| out.to.trim().parse()).map_err(|_| format!("“{}” is not a valid address.", out.to))?;
    if out.body.trim().is_empty() {
        return Err("The message is empty.".into());
    }
    let mut b = lettre::Message::builder().from(from).to(to).subject(out.subject.trim()).message_id(Some(out.message_id.clone()));
    if let Some(id) = out.in_reply_to.as_deref().filter(|s| !s.is_empty()) {
        b = b.in_reply_to(id.to_string()).references(id.to_string());
    }
    let text = SinglePart::builder().header(ContentType::TEXT_PLAIN).body(out.body.clone());
    match &out.attachment {
        Some((name, bytes)) => {
            let mime = if name.to_lowercase().ends_with(".pdf") { "application/pdf" } else if name.to_lowercase().ends_with(".docx") { "application/vnd.openxmlformats-officedocument.wordprocessingml.document" } else { "application/octet-stream" };
            let att = Attachment::new(name.clone()).body(bytes.clone(), ContentType::parse(mime).map_err(|e| e.to_string())?);
            b.multipart(MultiPart::mixed().singlepart(text).singlepart(att)).map_err(|e| e.to_string())
        }
        None => b.singlepart(text).map_err(|e| e.to_string()),
    }
}

pub fn send(a: &Account, password: &str, out: &Outgoing) -> Result<(), SendError> {
    let msg = build(a, out).map_err(|m| SendError { message: m, permanent: true, auth: false })?;
    let t = transport(a, password).map_err(|m| SendError { message: m, permanent: false, auth: false })?;
    t.send(&msg).map(|_| ()).map_err(|e| {
        let text = e.to_string();
        let lower = text.to_lowercase();
        let auth = lower.contains("535") || lower.contains("534") || lower.contains("authentication") || lower.contains("credentials");
        SendError { permanent: e.is_permanent() && !auth, auth, message: if auth { "The mail server refused the login. Use an app password and check the user name.".into() } else { format!("Not sent: {text}") } }
    })
}

/// Logs in to the sending server (and the reading server if set) without sending.
pub fn test(a: &Account, password: &str) -> Result<(), String> {
    let ok = transport(a, password)?.test_connection().map_err(|e| format!("The sending server refused: {e}"))?;
    if !ok {
        return Err("The sending server did not accept the connection.".into());
    }
    if !a.imap_host.is_empty() {
        let mut client = imap::Client::new(tls(&a.imap_host, a.imap_port)?);
        client.read_greeting().map_err(|e| format!("The reading server did not answer: {e}"))?;
        let mut s = login(client, a, password)?;
        let _ = s.logout();
    }
    Ok(())
}

// ---------- reading replies (IMAP, read-only) ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Incoming {
    pub from_email: String,
    pub from_name: String,
    pub subject: String,
    pub date: i64,
    pub text: String,
    pub in_reply_to: String,
}

fn tls(host: &str, port: u16) -> Result<StreamOwned<ClientConnection, TcpStream>, String> {
    let roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_string()).map_err(|_| format!("{host} is not a valid server name."))?;
    let conn = ClientConnection::new(Arc::new(config), name).map_err(|e| e.to_string())?;
    let addr = (host, port).to_socket_addrs().map_err(|e| format!("Could not find {host}: {e}"))?.next().ok_or(format!("Could not find {host}."))?;
    let sock = TcpStream::connect_timeout(&addr, Duration::from_secs(15)).map_err(|e| format!("Could not reach {host}:{port}: {e}"))?;
    sock.set_read_timeout(Some(TIMEOUT)).map_err(|e| e.to_string())?;
    sock.set_write_timeout(Some(TIMEOUT)).map_err(|e| e.to_string())?;
    Ok(StreamOwned::new(conn, sock))
}

fn login<T: Read + Write>(client: imap::Client<T>, a: &Account, password: &str) -> Result<imap::Session<T>, String> {
    client.login(a.username.trim(), password).map_err(|(e, _)| format!("The reading server refused the login: {e}. Use an app password and check that IMAP is on."))
}

pub fn parse(raw: &[u8]) -> Option<Incoming> {
    let m = MessageParser::default().parse(raw)?;
    let from = m.from().and_then(|f| f.first());
    let text = m.body_text(0).map(|t| t.into_owned()).or_else(|| m.body_html(0).map(|h| mail_parser::html_to_text(&h).to_string())).unwrap_or_default();
    Some(Incoming {
        from_email: from.and_then(|f| f.address()).unwrap_or_default().to_lowercase(),
        from_name: from.and_then(|f| f.name()).unwrap_or_default().to_string(),
        subject: m.subject().unwrap_or_default().to_string(),
        date: m.date().map(|d| d.to_timestamp() * 1000).unwrap_or(0),
        text: text.chars().take(8000).collect(),
        in_reply_to: m.in_reply_to().and_then(|l| l.first()).unwrap_or_default().to_string(),
    })
}

pub fn fetch_recent(a: &Account, password: &str, limit: u32) -> Result<Vec<Incoming>, String> {
    if a.imap_host.is_empty() {
        return Ok(vec![]);
    }
    let mut client = imap::Client::new(tls(&a.imap_host, a.imap_port)?);
    client.read_greeting().map_err(|e| format!("The reading server did not answer: {e}"))?;
    let mut s = login(client, a, password)?;
    let mb = s.examine("INBOX").map_err(|e| format!("Could not open the inbox: {e}"))?;
    let mut out = Vec::new();
    if mb.exists > 0 {
        let first = mb.exists.saturating_sub(limit.saturating_sub(1)).max(1);
        let fetches = s.fetch(format!("{first}:{}", mb.exists), format!("(UID BODY.PEEK[]<0.{MAX_BYTES}>)")).map_err(|e| format!("Could not read the messages: {e}"))?;
        for f in fetches.iter() {
            if let Some(m) = f.body().and_then(parse) {
                out.push(m);
            }
        }
    }
    let _ = s.logout();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account() -> Account {
        Account { email: "me@monmail.tn".into(), name: "Amira Ben".into(), smtp_host: "smtp.example.tn".into(), smtp_port: 465, imap_host: "imap.example.tn".into(), imap_port: 993, username: "me@monmail.tn".into() }
    }

    #[test]
    fn builds_an_application_with_the_cv() {
        let out = Outgoing { to: "rh@acme.tn".into(), to_name: "Service RH".into(), subject: "Candidature spontanée".into(), body: "Bonjour,\n…".into(), attachment: Some(("CV.pdf".into(), b"%PDF-1.4".to_vec())), in_reply_to: None, message_id: "<abc@example.tn>".into() };
        let raw = String::from_utf8(build(&account(), &out).unwrap().formatted()).unwrap();
        assert!(raw.contains("\"Amira Ben\" <me@monmail.tn>"), "{raw}");
        assert!(raw.contains("\"Service RH\" <rh@acme.tn>"));
        assert!(raw.contains("application/pdf"));
        assert!(raw.contains("Message-ID: <abc@example.tn>"));
        let mut follow = out;
        follow.attachment = None;
        follow.in_reply_to = Some("<abc@example.tn>".into());
        follow.message_id = "<def@example.tn>".into();
        let raw = String::from_utf8(build(&account(), &follow).unwrap().formatted()).unwrap();
        assert!(raw.contains("In-Reply-To: <abc@example.tn>"));
    }

    #[test]
    fn reads_a_reply() {
        let raw = b"From: Sara <sara@acme.tn>\r\nSubject: Re: Candidature\r\nIn-Reply-To: <abc@example.tn>\r\nDate: Tue, 22 Dec 2026 09:30:00 +0100\r\n\r\nMerci, pouvez-vous venir mardi ?\r\n";
        let m = parse(raw).unwrap();
        assert_eq!(m.from_email, "sara@acme.tn");
        assert!(m.in_reply_to.contains("abc@example.tn"));
        assert!(check(&account()).is_ok());
    }
}
