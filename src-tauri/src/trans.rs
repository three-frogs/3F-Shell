//! 传输队列：顺序执行的上传 / 下载任务，进度以事件推送前端。

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::{mpsc, Mutex};

use crate::ssh::{download_path, upload_path, SshManager};

#[derive(Clone, Serialize)]
pub struct TransferTask {
    pub id: String,
    pub session_id: String,
    pub name: String,
    /// "up" | "down"
    pub dir: String,
    pub remote: String,
    pub local: String,
    pub total: u64,
    pub done: u64,
    /// pending | running | done | error | canceled
    pub status: String,
    pub speed: u64,
    pub error: String,
    pub started: i64,
}

pub enum Job {
    Upload {
        task_id: String,
        session_id: String,
        local: PathBuf,
        remote_dir: String,
        label: String,
    },
    Download {
        task_id: String,
        session_id: String,
        remote: String,
        local_dir: PathBuf,
        label: String,
    },
}

pub struct TransferManager {
    pub tasks: Arc<Mutex<Vec<TransferTask>>>,
    tx: mpsc::UnboundedSender<Job>,
}

impl TransferManager {
    pub fn new(app: AppHandle, ssh: Arc<SshManager>) -> Self {
        let tasks = Arc::new(Mutex::new(Vec::<TransferTask>::new()));
        let (tx, mut rx) = mpsc::unbounded_channel::<Job>();
        let tasks2 = tasks.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(job) = rx.recv().await {
                run_job(&app, &ssh, &tasks2, job).await;
            }
        });
        Self { tasks, tx }
    }

    pub fn enqueue(&self, job: Job) {
        let _ = self.tx.send(job);
    }
}

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

async fn emit_list(app: &AppHandle, tasks: &Arc<Mutex<Vec<TransferTask>>>) {
    let list = tasks.lock().await.clone();
    let _ = app.emit("transfer:update", &list);
}

async fn set_status(tasks: &Arc<Mutex<Vec<TransferTask>>>, id: &str, status: &str, error: &str) {
    let mut guard = tasks.lock().await;
    if let Some(t) = guard.iter_mut().find(|t| t.id == id) {
        t.status = status.to_string();
        t.error = error.to_string();
        if status != "running" {
            t.speed = 0;
        }
    }
}

async fn run_job(app: &AppHandle, ssh: &Arc<SshManager>, tasks: &Arc<Mutex<Vec<TransferTask>>>, job: Job) {
    let (task_id, session_id) = match &job {
        Job::Upload { task_id, session_id, .. } => (task_id.clone(), session_id.clone()),
        Job::Download { task_id, session_id, .. } => (task_id.clone(), session_id.clone()),
    };

    // 登记任务（pending 状态）
    {
        let mut guard = tasks.lock().await;
        let (name, dir, remote, local, label) = match &job {
            Job::Upload { local, remote_dir, label, .. } => (
                label.clone(),
                "up".to_string(),
                remote_dir.clone(),
                local.to_string_lossy().to_string(),
                label.clone(),
            ),
            Job::Download { remote, local_dir, label, .. } => (
                label.clone(),
                "down".to_string(),
                remote.clone(),
                local_dir.to_string_lossy().to_string(),
                label.clone(),
            ),
        };
        let _ = name;
        guard.push(TransferTask {
            id: task_id.clone(),
            session_id: session_id.clone(),
            name: label,
            dir,
            remote,
            local,
            total: 0,
            done: 0,
            status: "pending".into(),
            speed: 0,
            error: String::new(),
            started: now_ts(),
        });
    }
    emit_list(app, tasks).await;

    let sftp = match ssh.sftp(&session_id).await {
        Ok(s) => s,
        Err(e) => {
            set_status(tasks, &task_id, "error", &e).await;
            emit_list(app, tasks).await;
            return;
        }
    };
    ssh.clear_cancel(&task_id).await;
    set_status(tasks, &task_id, "running", "").await;
    emit_list(app, tasks).await;

    // 进度回调：节流 150ms 推送，并计算瞬时速率
    let last_emit = AtomicU64::new(0);
    let last_bytes = AtomicU64::new(0);
    let t0 = Instant::now();
    let app2 = app.clone();
    let tasks2 = tasks.clone();
    let tid = task_id.clone();
    let progress = move |done: u64, total: u64| {
        let elapsed = t0.elapsed().as_millis() as u64;
        let prev = last_emit.load(Ordering::Relaxed);
        if elapsed.saturating_sub(prev) < 150 && done < total {
            // 仅更新字节数（不推送事件），保证结束时能立即完成
            if let Ok(mut g) = tasks2.try_lock() {
                if let Some(t) = g.iter_mut().find(|t| t.id == tid) {
                    t.done = done;
                    t.total = total;
                }
            }
            return;
        }
        last_emit.store(elapsed, Ordering::Relaxed);
        let prev_bytes = last_bytes.swap(done, Ordering::Relaxed);
        let speed = if elapsed > 0 {
            (done.saturating_sub(prev_bytes)) * 1000 / elapsed.max(1)
        } else {
            0
        };
        let app3 = app2.clone();
        let tasks3 = tasks2.clone();
        let tid2 = tid.clone();
        tauri::async_runtime::spawn(async move {
            {
                let mut g = tasks3.lock().await;
                if let Some(t) = g.iter_mut().find(|t| t.id == tid2) {
                    t.done = done;
                    t.total = total;
                    if t.status == "running" {
                        t.speed = speed;
                    }
                }
            }
            emit_list(&app3, &tasks3).await;
        });
    };

    let result = match &job {
        Job::Upload { local, remote_dir, .. } => {
            let name = local
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let remote_path = if remote_dir == "/" {
                format!("/{name}")
            } else {
                format!("{remote_dir}/{name}")
            };
            upload_path(&sftp, local, &remote_path, ssh, &task_id, &progress).await
        }
        Job::Download { remote, local_dir, .. } => {
            let name = remote.rsplit('/').next().unwrap_or(remote).to_string();
            let local_path = local_dir.join(&name);
            download_path(&sftp, remote, &local_path, ssh, &task_id, &progress).await
        }
    };

    match result {
        Ok(total_done) => {
            {
                let mut g = tasks.lock().await;
                if let Some(t) = g.iter_mut().find(|t| t.id == task_id) {
                    t.done = total_done.max(t.done);
                    t.total = t.total.max(t.done);
                }
            }
            set_status(tasks, &task_id, "done", "").await;
        }
        Err(e) => {
            let st = if ssh.is_cancelled(&task_id).await || e.contains("已取消") {
                "canceled"
            } else {
                "error"
            };
            set_status(tasks, &task_id, st, &e).await;
        }
    }
    ssh.clear_cancel(&task_id).await;
    emit_list(app, tasks).await;
}