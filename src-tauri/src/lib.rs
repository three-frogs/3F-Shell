//! 3F-Shell · Tauri 后端入口：命令注册与状态管理。

mod ssh;
mod store;
mod trans;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::{mpsc, Mutex};

use ssh::{ShellCmd, SshManager};
use store::Account;
use trans::{Job, TransferManager, TransferTask};

pub struct AppState {
    pub ssh: Arc<SshManager>,
    pub shells: Arc<Mutex<HashMap<String, mpsc::UnboundedSender<ShellCmd>>>>,
    pub trans: TransferManager,
}

#[derive(Serialize)]
pub struct SessionInfo {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub latency_ms: u128,
}

#[derive(Deserialize)]
pub struct ConnectReq {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: Option<String>,
    pub key: Option<String>,
    pub group: Option<String>,
    #[serde(default)]
    pub remember: bool,
}

#[derive(Serialize)]
pub struct DirListResp {
    pub path: String,
    pub entries: Vec<ssh::FileEntry>,
}

#[derive(Clone, Serialize)]
struct TermData {
    id: String,
    /// base64 编码的原始字节（保证 ANSI 序列与多字节字符不被破坏）
    data: String,
}

#[derive(Clone, Serialize)]
struct TermClosed {
    id: String,
}

/// 远端 shell 的当前工作目录（OSC 7 上报），用于文件区跟随 `cd`。
#[derive(Clone, Serialize)]
struct TermCwd {
    id: String,
    path: String,
}

// ---------------- 账号 / 分组 / 最近会话 ----------------

#[tauri::command]
fn account_list() -> Vec<Account> {
    store::load_accounts()
}

#[tauri::command]
fn account_save(account: Account) -> Result<Vec<Account>, String> {
    if account.host.trim().is_empty() {
        return Err("主机地址不能为空".into());
    }
    let mut list = store::load_accounts();
    let name = if account.name.trim().is_empty() {
        account.host.clone()
    } else {
        account.name.clone()
    };
    let mut acc = account;
    acc.name = name;
    match list
        .iter()
        .position(|a| a.host == acc.host && a.port == acc.port && a.user == acc.user)
    {
        Some(i) => list[i] = acc,
        None => list.push(acc),
    }
    store::save_accounts(&list);
    Ok(list)
}

#[tauri::command]
fn account_delete(host: String, port: u16, user: String) -> Vec<Account> {
    let mut list = store::load_accounts();
    list.retain(|a| !(a.host == host && a.port == port && a.user == user));
    store::save_accounts(&list);
    list
}

#[tauri::command]
fn account_move(host: String, port: u16, user: String, group: String) -> Vec<Account> {
    let mut list = store::load_accounts();
    if let Some(a) = list
        .iter_mut()
        .find(|a| a.host == host && a.port == port && a.user == user)
    {
        a.group = group;
    }
    store::save_accounts(&list);
    list
}

#[tauri::command]
fn group_list() -> Vec<String> {
    store::merged_groups(&store::load_accounts())
}

#[tauri::command]
fn group_create(name: String) -> Result<Vec<String>, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("分组名不能为空".into());
    }
    let accounts = store::load_accounts();
    let mut groups = store::merged_groups(&accounts);
    if groups.contains(&name) {
        return Err("分组已存在".into());
    }
    groups.push(name);
    store::save_groups(&groups);
    Ok(groups)
}

#[tauri::command]
fn group_rename(old: String, new: String) -> Result<Vec<String>, String> {
    let new = new.trim().to_string();
    if new.is_empty() {
        return Err("分组名不能为空".into());
    }
    let mut accounts = store::load_accounts();
    let mut groups = store::merged_groups(&accounts);
    if groups.contains(&new) && new != old {
        return Err("分组名已存在".into());
    }
    for a in accounts.iter_mut() {
        if a.group == old {
            a.group = new.clone();
        }
    }
    if let Some(slot) = groups.iter_mut().find(|g| **g == old) {
        *slot = new;
    }
    store::save_accounts(&accounts);
    store::save_groups(&groups);
    Ok(groups)
}

#[tauri::command]
fn group_delete(name: String) -> Result<Vec<String>, String> {
    let mut accounts = store::load_accounts();
    for a in accounts.iter_mut() {
        if a.group == name {
            a.group.clear();
        }
    }
    let mut groups = store::merged_groups(&accounts);
    groups.retain(|g| *g != name);
    store::save_accounts(&accounts);
    store::save_groups(&groups);
    Ok(groups)
}

#[tauri::command]
fn recent_list() -> Vec<serde_json::Value> {
    store::load_recent()
        .into_iter()
        .map(|r| {
            serde_json::json!({
                "name": r.name,
                "host": r.host,
                "port": r.port,
                "user": r.user,
                "time": store::recent_display_time(&r.time, r.ts),
            })
        })
        .collect()
}

#[tauri::command]
fn recent_clear() {
    store::save_recent(&[]);
}

// ---------------- 连接 / 终端 ----------------

#[tauri::command]
async fn ssh_connect(app: AppHandle, state: State<'_, AppState>, req: ConnectReq) -> Result<SessionInfo, String> {
    let host = req.host.trim().to_string();
    let user = if req.user.trim().is_empty() {
        "root".to_string()
    } else {
        req.user.trim().to_string()
    };
    let t0 = Instant::now();
    let id = state
        .ssh
        .connect(
            host.clone(),
            req.port,
            user.clone(),
            req.password.clone(),
            req.key.clone(),
        )
        .await?;
    let latency = t0.elapsed().as_millis();

    // 打开交互式 shell 并驱动输出
    let channel = state.ssh.open_shell(&id, 140, 44).await?;
    let (ctx, crx) = mpsc::unbounded_channel::<ShellCmd>();
    state.shells.lock().await.insert(id.clone(), ctx.clone());

    let app2 = app.clone();
    let sid = id.clone();
    let shells2 = state.shells.clone();
    let app_cwd = app.clone();
    let sid_cwd = sid.clone();
    tauri::async_runtime::spawn(async move {
        let app3 = app2.clone();
        let sid2 = sid.clone();
        ssh::run_shell(
            channel,
            crx,
            move |bytes| {
                let _ = app3.emit(
                    "term:data",
                    TermData {
                        id: sid2.clone(),
                        data: base64::engine::general_purpose::STANDARD.encode(bytes),
                    },
                );
            },
            move |path| {
                let _ = app_cwd.emit(
                    "term:cwd",
                    TermCwd {
                        id: sid_cwd.clone(),
                        path: path.to_string(),
                    },
                );
            },
        )
        .await;
        shells2.lock().await.remove(&sid);
        let _ = app2.emit("term:closed", TermClosed { id: sid });
    });

    // 注入 OSC 7 钩子：切换目录后把远端 cwd 上报给前端（仅 bash / zsh）
    let hook = match state.ssh.exec(&id, "printf %s \"$SHELL\"").await {
        Ok(s) => ssh::shell_hook(s.trim()),
        Err(_) => None,
    };
    if let Some(rest) = hook {
        let tx = ctx.clone();
        tauri::async_runtime::spawn(async move {
            // 先关回显，后续注入内容不会在终端里留下命令历史
            if tx.send(ShellCmd::Input(b"stty -echo 2>/dev/null\n".to_vec())).is_err() {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(180)).await;
            let _ = tx.send(ShellCmd::Input(rest.into_bytes()));
        });
    }

    // 记住本次连接
    if req.remember {
        let mut list = store::load_recent();
        store::touch_recent(&mut list, &req.name, &host, req.port, &user);
        store::save_recent(&list);
    }

    Ok(SessionInfo {
        id,
        name: if req.name.trim().is_empty() {
            format!("{user}@{host}")
        } else {
            req.name.clone()
        },
        host,
        port: req.port,
        user,
        latency_ms: latency,
    })
}

#[tauri::command]
async fn ssh_disconnect(state: State<'_, AppState>, id: String) -> Result<(), String> {
    if let Some(tx) = state.shells.lock().await.remove(&id) {
        let _ = tx.send(ShellCmd::Close);
    }
    state.ssh.disconnect(&id).await;
    Ok(())
}

#[tauri::command]
async fn ssh_input(state: State<'_, AppState>, id: String, data: String) -> Result<(), String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|e| format!("输入解码失败：{e}"))?;
    let guard = state.shells.lock().await;
    let tx = guard.get(&id).ok_or("终端会话不存在")?;
    tx.send(ShellCmd::Input(bytes)).map_err(|e| e.to_string())
}

#[tauri::command]
async fn ssh_resize(state: State<'_, AppState>, id: String, cols: u32, rows: u32) -> Result<(), String> {
    let guard = state.shells.lock().await;
    if let Some(tx) = guard.get(&id) {
        let _ = tx.send(ShellCmd::Resize(cols, rows));
    }
    Ok(())
}

// ---------------- 文件系统 ----------------

#[tauri::command]
async fn dir_list(state: State<'_, AppState>, id: String, path: String) -> Result<DirListResp, String> {
    let (real, entries) = state.ssh.list(&id, &path).await?;
    Ok(DirListResp { path: real, entries })
}

#[tauri::command]
async fn fs_mkdir(state: State<'_, AppState>, id: String, path: String) -> Result<(), String> {
    state.ssh.mkdir(&id, &path).await
}

#[tauri::command]
async fn fs_rename(state: State<'_, AppState>, id: String, from: String, to: String) -> Result<(), String> {
    state.ssh.rename(&id, &from, &to).await
}

#[tauri::command]
async fn fs_delete(state: State<'_, AppState>, id: String, path: String) -> Result<(), String> {
    state.ssh.remove_entry(&id, &path).await
}

#[tauri::command]
async fn sys_info(state: State<'_, AppState>, id: String) -> Result<ssh::SysInfo, String> {
    state.ssh.sysinfo(&id).await
}

#[tauri::command]
async fn pwd_home(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let out = state.ssh.exec(&id, "pwd").await?;
    Ok(out.lines().next().unwrap_or("/").trim().to_string())
}

#[tauri::command]
async fn open_remote(state: State<'_, AppState>, id: String, path: String) -> Result<(), String> {
    let sftp = state.ssh.sftp(&id).await?;
    let name = path.rsplit('/').next().unwrap_or("file").to_string();
    let dir = std::env::temp_dir().join("3f-shell-open");
    let _ = std::fs::create_dir_all(&dir);
    let local = dir.join(&name);
    let mgr = state.ssh.clone();
    let progress = |_d: u64, _t: u64| {};
    ssh::download_file(&sftp, &path, &local, &mgr, "__open__", &progress).await?;
    opener::open(&local).map_err(|e| format!("打开文件失败：{e}"))?;
    Ok(())
}

// ---------------- 传输 ----------------

#[tauri::command]
async fn transfer_upload(
    state: State<'_, AppState>,
    id: String,
    paths: Vec<String>,
    remote_dir: String,
) -> Result<(), String> {
    for p in paths {
        let local = std::path::PathBuf::from(&p);
        let label = local
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| p.clone());
        state.trans.enqueue(Job::Upload {
            task_id: uuid::Uuid::new_v4().simple().to_string(),
            session_id: id.clone(),
            local,
            remote_dir: remote_dir.clone(),
            label,
        });
    }
    Ok(())
}

#[tauri::command]
async fn transfer_download(
    state: State<'_, AppState>,
    id: String,
    paths: Vec<String>,
    local_dir: String,
) -> Result<(), String> {
    let target = if local_dir.trim().is_empty() {
        default_download_dir()
    } else {
        local_dir
    };
    for p in paths {
        let label = p.rsplit('/').next().unwrap_or(&p).to_string();
        state.trans.enqueue(Job::Download {
            task_id: uuid::Uuid::new_v4().simple().to_string(),
            session_id: id.clone(),
            remote: p,
            local_dir: std::path::PathBuf::from(&target),
            label,
        });
    }
    Ok(())
}

#[tauri::command]
async fn transfer_list(state: State<'_, AppState>) -> Result<Vec<TransferTask>, String> {
    Ok(state.trans.tasks.lock().await.clone())
}

#[tauri::command]
async fn transfer_cancel(state: State<'_, AppState>, task_id: String) -> Result<(), String> {
    state.ssh.cancel_transfer(&task_id).await;
    Ok(())
}

#[tauri::command]
async fn transfer_clear_finished(state: State<'_, AppState>) -> Result<Vec<TransferTask>, String> {
    {
        let mut g = state.trans.tasks.lock().await;
        g.retain(|t| t.status == "running" || t.status == "pending");
    }
    Ok(state.trans.tasks.lock().await.clone())
}

fn default_download_dir() -> String {
    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into());
    let dir = std::path::PathBuf::from(home).join("Downloads");
    dir.to_string_lossy().to_string()
}

// ---------------- 原生对话框 ----------------

#[tauri::command]
async fn pick_files() -> Vec<String> {
    tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .pick_files()
            .unwrap_or_default()
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect()
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
async fn pick_dir() -> Option<String> {
    tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .pick_folder()
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .unwrap_or(None)
}

#[tauri::command]
async fn pick_key() -> Option<String> {
    tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("选择私钥文件")
            .pick_file()
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .unwrap_or(None)
}

#[tauri::command]
fn app_info() -> serde_json::Value {
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "download_dir": default_download_dir(),
    })
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let ssh = Arc::new(SshManager::new());
            let trans = TransferManager::new(app.handle().clone(), ssh.clone());
            app.manage(AppState {
                ssh,
                shells: Arc::new(Mutex::new(HashMap::new())),
                trans,
            });

            // 窗口图标（任务栏 / 标题栏）
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_title("3F-Shell · SSH 远程客户端");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            account_list,
            account_save,
            account_delete,
            account_move,
            group_list,
            group_create,
            group_rename,
            group_delete,
            recent_list,
            recent_clear,
            ssh_connect,
            ssh_disconnect,
            ssh_input,
            ssh_resize,
            dir_list,
            fs_mkdir,
            fs_rename,
            fs_delete,
            sys_info,
            pwd_home,
            open_remote,
            transfer_upload,
            transfer_download,
            transfer_list,
            transfer_cancel,
            transfer_clear_finished,
            pick_files,
            pick_dir,
            pick_key,
            app_info
        ])
        .run(tauri::generate_context!())
        .expect("启动 3F-Shell 失败");
}