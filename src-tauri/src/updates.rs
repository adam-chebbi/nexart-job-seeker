//! Self-update from GitHub releases. The release workflow publishes
//! `latest.json` signed with the key whose public half is in tauri.conf.json;
//! an update whose signature does not match is refused.
//!
//! 20 s after start and then every 6 hours the core checks and sends
//! "update-available" to the interface, which installs after a visible,
//! cancellable countdown (automatic mode, the default, when nothing is
//! running) or asks first.

use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

use crate::AppCore;
use crate::db::{Db, now_ms};
use crate::health;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

pub fn auto_enabled(core: &AppCore) -> bool {
    core.db.get_setting::<bool>("updates.auto").unwrap_or(true)
}

pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let found = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| format!("Could not check for updates: {e}"))?;
    Ok(found.map(|u| UpdateInfo { version: u.version.clone(), current: u.current_version.clone(), notes: u.body.clone(), date: u.date.map(|d| d.to_string()) }))
}

/// Downloads, verifies the signature, installs and restarts. The database and
/// the CV live in the data folder and are not touched.
pub async fn install(app: AppHandle) -> Result<(), String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?.ok_or("Nexart Job Seeker is up to date.")?;
    update.download_and_install(|_, _| {}, || {}).await.map_err(|e| format!("The update was not installed: {e}"))?;
    app.restart();
}

/// Keeps the last check's outcome for the Health screen.
pub fn record(db: &Db, r: &Result<Option<UpdateInfo>, String>) {
    let state = match r {
        Ok(found) => health::UpdateState { at: now_ms(), ok: true, latest: found.as_ref().map(|u| u.version.clone()), error: None },
        Err(e) => health::UpdateState { at: now_ms(), ok: false, latest: None, error: Some(e.clone()) },
    };
    health::record_update(db, state);
}

pub fn start(app: AppHandle, core: Arc<AppCore>) {
    // A development build must never replace itself with a release.
    if cfg!(debug_assertions) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            let r = check(&app).await;
            record(&core.db, &r);
            if let Ok(Some(info)) = r {
                let _ = app.emit("update-available", info);
            }
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
}
