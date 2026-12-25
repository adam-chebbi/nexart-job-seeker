//! The activity bus: everything the app does on its own is a visible task.
//!
//! Each task has a plain title, the step it is on, a progress value, and a
//! "why" sentence that explains the step in words a job seeker understands
//! ("Waiting 3 s between pages: the site asks robots to go slowly").
//! The interface receives every change as an `activity` event, can cancel any
//! task, and can pause all automation at once.

use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

use crate::db::now_ms;

const KEEP: usize = 300;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Running,
    Waiting,
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: u64,
    /// collect, enrich, classify, ai, email, browser, monitor, export, compliance
    pub kind: String,
    pub title: String,
    pub step: String,
    pub why: String,
    /// 0..=1, or None when the length is unknown.
    pub progress: Option<f32>,
    pub status: Status,
    pub started: i64,
    pub ended: Option<i64>,
    /// Lines of detail, newest last (bounded).
    pub log: Vec<String>,
    pub tokens: i64,
    pub result: Option<String>,
}

#[derive(Default)]
struct Inner {
    tasks: VecDeque<Task>,
    cancel: BTreeMap<u64, Arc<AtomicBool>>,
}

pub struct Activity {
    inner: Mutex<Inner>,
    next: AtomicU64,
    /// "Pause all automation": collection, enrichment, sending stop at the next step.
    pub paused: AtomicBool,
    app: Mutex<Option<AppHandle>>,
}

impl Default for Activity {
    fn default() -> Self {
        Self::new()
    }
}

impl Activity {
    pub fn new() -> Self {
        Self { inner: Mutex::new(Inner::default()), next: AtomicU64::new(1), paused: AtomicBool::new(false), app: Mutex::new(None) }
    }

    pub fn attach(&self, app: AppHandle) {
        if let Ok(mut a) = self.app.lock() {
            *a = Some(app);
        }
    }

    fn emit(&self, task: &Task) {
        if let Ok(a) = self.app.lock()
            && let Some(app) = a.as_ref()
        {
            let _ = app.emit("activity", task);
        }
    }

    /// Starts a task and returns its handle.
    pub fn start(self: &Arc<Self>, kind: &str, title: &str, why: &str) -> TaskHandle {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        let task = Task {
            id,
            kind: kind.into(),
            title: title.into(),
            step: String::new(),
            why: why.into(),
            progress: None,
            status: Status::Running,
            started: now_ms(),
            ended: None,
            log: Vec::new(),
            tokens: 0,
            result: None,
        };
        if let Ok(mut inner) = self.inner.lock() {
            inner.tasks.push_back(task.clone());
            while inner.tasks.len() > KEEP {
                if let Some(old) = inner.tasks.pop_front() {
                    inner.cancel.remove(&old.id);
                }
            }
            inner.cancel.insert(id, cancel.clone());
        }
        self.emit(&task);
        TaskHandle { id, bus: self.clone(), cancel }
    }

    fn update(&self, id: u64, f: impl FnOnce(&mut Task)) {
        let snapshot = {
            let Ok(mut inner) = self.inner.lock() else { return };
            let Some(t) = inner.tasks.iter_mut().rev().find(|t| t.id == id) else { return };
            f(t);
            t.clone()
        };
        self.emit(&snapshot);
    }

    pub fn list(&self) -> Vec<Task> {
        self.inner.lock().map(|i| i.tasks.iter().rev().cloned().collect()).unwrap_or_default()
    }

    pub fn cancel(&self, id: u64) {
        if let Ok(inner) = self.inner.lock()
            && let Some(c) = inner.cancel.get(&id)
        {
            c.store(true, Ordering::Relaxed);
        }
    }

    pub fn cancel_all(&self) {
        if let Ok(inner) = self.inner.lock() {
            for c in inner.cancel.values() {
                c.store(true, Ordering::Relaxed);
            }
        }
    }

    pub fn clear_finished(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.tasks.retain(|t| matches!(t.status, Status::Running | Status::Waiting));
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }
}

/// A running task. Dropping it without `done`/`fail` marks it cancelled or done.
pub struct TaskHandle {
    pub id: u64,
    bus: Arc<Activity>,
    cancel: Arc<AtomicBool>,
}

impl TaskHandle {
    /// The step being worked on and why, in plain words.
    pub fn step(&self, step: impl Into<String>, why: impl Into<String>) {
        let (step, why) = (step.into(), why.into());
        self.bus.update(self.id, |t| {
            t.status = Status::Running;
            t.log.push(step.clone());
            if t.log.len() > 60 {
                t.log.remove(0);
            }
            t.step = step;
            if !why.is_empty() {
                t.why = why;
            }
        });
    }

    pub fn progress(&self, done: usize, total: usize) {
        let p = if total == 0 { None } else { Some((done as f32 / total as f32).clamp(0.0, 1.0)) };
        self.bus.update(self.id, |t| t.progress = p);
    }

    pub fn log(&self, line: impl Into<String>) {
        let line = line.into();
        self.bus.update(self.id, |t| {
            t.log.push(line);
            if t.log.len() > 60 {
                t.log.remove(0);
            }
        });
    }

    pub fn waiting(&self, why: impl Into<String>) {
        let why = why.into();
        self.bus.update(self.id, |t| {
            t.status = Status::Waiting;
            t.why = why;
        });
    }

    pub fn tokens(&self, n: i64) {
        self.bus.update(self.id, |t| t.tokens += n);
    }

    /// True when the user cancelled this task or paused all automation.
    pub fn stopped(&self) -> bool {
        self.cancel.load(Ordering::Relaxed) || self.bus.is_paused()
    }

    pub fn done(self, result: impl Into<String>) {
        let result = result.into();
        self.bus.update(self.id, |t| {
            t.status = Status::Done;
            t.progress = Some(1.0);
            t.ended = Some(now_ms());
            t.result = Some(result);
        });
    }

    pub fn fail(self, why: impl Into<String>) {
        let why = why.into();
        let cancelled = self.stopped();
        self.bus.update(self.id, |t| {
            t.status = if cancelled { Status::Cancelled } else { Status::Failed };
            t.ended = Some(now_ms());
            t.result = Some(why);
        });
    }

    /// Sleeps in small slices so a cancel takes effect quickly. Returns false if stopped.
    pub async fn sleep(&self, ms: u64) -> bool {
        let mut left = ms;
        while left > 0 {
            if self.stopped() {
                return false;
            }
            let slice = left.min(250);
            tokio::time::sleep(std::time::Duration::from_millis(slice)).await;
            left -= slice;
        }
        !self.stopped()
    }
}

impl Drop for TaskHandle {
    fn drop(&mut self) {
        // A task that ends without done/fail (an early return) is closed here.
        let stopped = self.stopped();
        self.bus.update(self.id, |t| {
            if matches!(t.status, Status::Running | Status::Waiting) {
                t.status = if stopped { Status::Cancelled } else { Status::Done };
                t.ended = Some(now_ms());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tasks_report_and_cancel() {
        let bus = Arc::new(Activity::new());
        let t = bus.start("collect", "Collect", "because");
        t.step("Page 1", "Polite pause");
        t.progress(1, 4);
        assert_eq!(bus.list()[0].progress, Some(0.25));
        bus.cancel(t.id);
        assert!(t.stopped());
        t.fail("stopped");
        assert_eq!(bus.list()[0].status, Status::Cancelled);
    }
}
