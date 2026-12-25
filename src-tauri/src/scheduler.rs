//! The heartbeat: runs scheduled collections (one at a time, to be gentle
//! with public servers), sends approved emails at a human pace, checks the
//! inbox for replies, and once a day plans follow-ups and applies retention.

use std::sync::Arc;
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

use crate::db::now_ms;
use crate::{AppCore, compliance, mail, outreach, sources};

const TICK: Duration = Duration::from_secs(15);

pub fn start(app: AppHandle, core: Arc<AppCore>) {
    tauri::async_runtime::spawn(async move {
        // Give the window time to open before any background work.
        tokio::time::sleep(Duration::from_secs(20)).await;
        let mut n: u64 = 0;
        loop {
            if let Err(e) = outreach::tick(&core).await {
                core.db.audit("system", "sender_error", &e);
            }
            if n.is_multiple_of(4) && !core.activity.is_paused() {
                run_due(&core).await;
            }
            if n % 40 == 5 {
                check_inbox(&app, &core).await;
            }
            if n % 240 == 10 {
                daily(&app, &core);
            }
            n = n.wrapping_add(1);
            tokio::time::sleep(TICK).await;
        }
    });
}

/// Starts the next due source in the background, if none is running.
async fn run_due(core: &Arc<AppCore>) {
    if core.running.lock().map(|r| !r.is_empty()).unwrap_or(true) {
        return;
    }
    let now = now_ms();
    let due = sources::list(&core.db).unwrap_or_default().into_iter().find(|s| {
        s.enabled && s.schedule != "off" && !matches!(s.kind.as_str(), "assisted" | "import") && (!s.needs_key || s.has_key) && s.next_run.is_none_or(|t| t <= now)
    });
    if let Some(s) = due {
        spawn_source(core.clone(), s.id, s.name, "Scheduled collection.".into());
    }
}

/// Runs a source as a background task. Returns the task id, or None if it is already running.
pub fn spawn_source(core: Arc<AppCore>, id: String, name: String, why: String) -> Option<u64> {
    {
        let mut running = core.running.lock().ok()?;
        if !running.insert(id.clone()) {
            return None;
        }
    }
    let task = core.activity.start("collect", &format!("Collecting: {name}"), &why);
    let task_id = task.id;
    tauri::async_runtime::spawn(async move {
        let _ = sources::run(&core, &id, task).await;
        if let Ok(mut r) = core.running.lock() {
            r.remove(&id);
        }
    });
    Some(task_id)
}

pub async fn check_inbox(app: &AppHandle, core: &Arc<AppCore>) {
    let Some((account, password)) = mail::saved() else { return };
    if account.imap_host.is_empty() {
        return;
    }
    let sent: i64 = core.db.with(|c| c.query_row("SELECT COUNT(*) FROM messages WHERE status='sent'", [], |r| r.get(0))).unwrap_or(0);
    if sent == 0 {
        return;
    }
    let task = core.activity.start("email", "Checking your inbox for replies", "Read-only: messages stay unread on your server. Replies stop follow-ups; “no thanks” is respected.");
    let fetched = tokio::task::spawn_blocking(move || mail::fetch_recent(&account, &password, 60)).await;
    match fetched {
        Ok(Ok(list)) => match outreach::apply_incoming(&core.db, &list) {
            Ok(r) => {
                for (company, subject) in &r.replies {
                    let _ = app.notification().builder().title(format!("{company} replied")).body(subject).show();
                }
                task.done(format!("{} new repl(ies), {} returned, {} asked not to be contacted.", r.replies.len(), r.bounces, r.opted_out));
            }
            Err(e) => task.fail(e),
        },
        Ok(Err(e)) => task.fail(e),
        Err(e) => task.fail(e.to_string()),
    }
}

fn daily(app: &AppHandle, core: &Arc<AppCore>) {
    let r: compliance::Retention = core.db.get_setting("retention").unwrap_or_default();
    if r.last_run.is_none_or(|t| now_ms() - t > 86_400_000) {
        let _ = compliance::run_retention(&core.db);
    }
    if let Ok(n) = outreach::plan_followups(&core.db)
        && n > 0
    {
        let _ = app.notification().builder().title("Follow-ups ready").body(format!("{n} follow-up(s) are waiting for your review.")).show();
    }
}
