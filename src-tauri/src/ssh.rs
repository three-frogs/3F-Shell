//! SSH / SFTP 核心：连接、目录、传输、系统信息、交互式 shell。
//!
//! 与原 egui 版保持一致的行为，仅把「会话持有方式」改为可在异步命令间共享：
//! `SftpSession` 的全部方法都是 `&self`，因此用 `Arc<SftpSession>` 共享，
//! 传输过程中仍可并发浏览目录（不再整段持有全局锁）。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::SystemTime;

use async_trait::async_trait;
use russh::client::{self, Handle};
use russh::keys::key::PublicKey;
use russh::{Channel, ChannelMsg, Disconnect};
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::OpenFlags;
use serde::Serialize;
use tokio::sync::Mutex;

pub struct SshHandler;

#[async_trait]
impl client::Handler for SshHandler {
    type Error = russh::Error;

    async fn check_server_key(&mut self, _key: &PublicKey) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

/// 已建立的远程会话。
pub struct Conn {
    pub handle: Handle<SshHandler>,
    pub sftp: Arc<SftpSession>,
}

/// 目录项（前端文件列表）。
#[derive(Clone, Serialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size: Option<u64>,
    pub perms: Option<String>,
    pub mtime: Option<String>,
}

/// 结构化系统信息（前端柱状图直接消费）。
#[derive(Clone, Serialize, Default)]
pub struct SysInfo {
    pub host: String,
    pub os: String,
    pub kernel: String,
    pub arch: String,
    pub uptime: String,
    pub cpu_pct: f32,
    pub cpu_text: String,
    pub mem_pct: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disk_pct: f32,
    pub disk_used: String,
    pub disk_total: String,
    pub disk_mount: String,
}

#[derive(Default)]
pub struct SshManager {
    conns: Mutex<HashMap<String, Conn>>,
    /// 传输取消标记（按任务 ID）
    cancel: Mutex<std::collections::HashSet<String>>,
}

impl SshManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn connect(
        &self,
        host: String,
        port: u16,
        user: String,
        password: Option<String>,
        key_path: Option<String>,
    ) -> Result<String, String> {
        let config = client::Config {
            inactivity_timeout: None,
            keepalive_interval: Some(std::time::Duration::from_secs(30)),
            keepalive_max: 3,
            ..<_>::default()
        };
        let mut session = client::connect(Arc::new(config), (host.as_str(), port), SshHandler)
            .await
            .map_err(|e| format!("无法连接到 {host}:{port}：{e}"))?;

        let authed = if let Some(pwd) = password.filter(|p| !p.is_empty()) {
            session
                .authenticate_password(&user, pwd)
                .await
                .map_err(|e| format!("密码认证出错：{e}"))?
        } else if let Some(key) = key_path.filter(|k| !k.is_empty()) {
            let key_pair = russh::keys::load_secret_key(key, None)
                .map_err(|e| format!("读取私钥失败：{e}"))?;
            session
                .authenticate_publickey(&user, Arc::new(key_pair))
                .await
                .map_err(|e| format!("密钥认证出错：{e}"))?
        } else {
            return Err("请提供密码或私钥".into());
        };
        if !authed {
            return Err("认证失败：用户名 / 密码（或密钥）不正确".into());
        }

        let channel = session
            .channel_open_session()
            .await
            .map_err(|e| format!("打开会话通道失败：{e}"))?;
        channel
            .request_subsystem(true, "sftp")
            .await
            .map_err(|e| format!("请求 SFTP 子系统失败：{e}"))?;
        let sftp = SftpSession::new(channel.into_stream())
            .await
            .map_err(|e| format!("初始化 SFTP 失败：{e}"))?;

        let id = uuid::Uuid::new_v4().simple().to_string();
        self.conns.lock().await.insert(
            id.clone(),
            Conn {
                handle: session,
                sftp: Arc::new(sftp),
            },
        );
        Ok(id)
    }

    pub async fn disconnect(&self, id: &str) {
        if let Some(conn) = self.conns.lock().await.remove(id) {
            let _ = conn
                .handle
                .disconnect(Disconnect::ByApplication, "", "en")
                .await;
        }
    }

    pub async fn has(&self, id: &str) -> bool {
        self.conns.lock().await.contains_key(id)
    }

    /// 取出 SFTP 会话（Arc，可跨 await 独立使用）。
    pub async fn sftp(&self, id: &str) -> Result<Arc<SftpSession>, String> {
        self.conns
            .lock()
            .await
            .get(id)
            .map(|c| c.sftp.clone())
            .ok_or_else(|| "会话不存在或已断开".to_string())
    }

    pub async fn list(&self, id: &str, path: &str) -> Result<(String, Vec<FileEntry>), String> {
        let sftp = self.sftp(id).await?;
        let canonical = sftp
            .canonicalize(path)
            .await
            .map_err(|e| format!("解析路径失败：{e}"))?;
        let mut out = Vec::new();
        let dir = sftp
            .read_dir(&canonical)
            .await
            .map_err(|e| format!("读取目录失败：{e}"))?;
        for entry in dir {
            let name = entry.file_name();
            if name == "." || name == ".." {
                continue;
            }
            let attr = entry.metadata();
            let full = if canonical == "/" {
                format!("/{name}")
            } else {
                format!("{canonical}/{name}")
            };
            out.push(FileEntry {
                name,
                path: full,
                is_dir: attr.is_dir(),
                is_symlink: attr.is_symlink(),
                size: attr.size,
                perms: format_perms(attr.permissions),
                mtime: attr.mtime.map(fmt_unix_ts),
            });
        }
        out.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok((canonical, out))
    }

    pub async fn mkdir(&self, id: &str, path: &str) -> Result<(), String> {
        self.sftp(id)
            .await?
            .create_dir(path)
            .await
            .map_err(|e| format!("创建目录失败：{e}"))
    }

    pub async fn rename(&self, id: &str, from: &str, to: &str) -> Result<(), String> {
        self.sftp(id)
            .await?
            .rename(from, to)
            .await
            .map_err(|e| format!("重命名失败：{e}"))
    }

    pub async fn remove_entry(&self, id: &str, path: &str) -> Result<(), String> {
        let sftp = self.sftp(id).await?;
        remove_recursive(sftp.as_ref(), path).await
    }

    pub async fn sysinfo(&self, id: &str) -> Result<SysInfo, String> {
        let text = self.exec(id, SYSINFO_CMD).await?;
        Ok(parse_sysinfo(&text))
    }

    /// 在独立通道执行只读命令并收集 stdout/stderr。
    pub async fn exec(&self, id: &str, cmd: &str) -> Result<String, String> {
        use tokio::io::AsyncReadExt;
        let channel = {
            let guard = self.conns.lock().await;
            let conn = guard.get(id).ok_or("会话不存在或已断开")?;
            conn.handle
                .channel_open_session()
                .await
                .map_err(|e| format!("打开通道失败：{e}"))?
        };
        channel
            .exec(true, cmd)
            .await
            .map_err(|e| format!("执行命令失败：{e}"))?;
        let mut stream = channel.into_stream();
        let mut buf = Vec::new();
        let mut tmp = [0u8; 4096];
        loop {
            let n = stream
                .read(&mut tmp)
                .await
                .map_err(|e| format!("读取输出失败：{e}"))?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&tmp[..n]);
        }
        Ok(String::from_utf8_lossy(&buf).to_string())
    }

    /// 打开交互式 shell（PTY）。
    pub async fn open_shell(&self, id: &str, cols: u32, rows: u32) -> Result<Channel<client::Msg>, String> {
        let guard = self.conns.lock().await;
        let conn = guard.get(id).ok_or("会话不存在或已断开")?;
        let channel = conn
            .handle
            .channel_open_session()
            .await
            .map_err(|e| format!("打开 shell 通道失败：{e}"))?;
        channel
            .request_pty(
                true,
                "xterm-256color",
                cols,
                rows,
                0,
                0,
                &[
                    (russh::Pty::ISIG, 1),
                    (russh::Pty::ICANON, 1),
                    (russh::Pty::ECHO, 1),
                ],
            )
            .await
            .map_err(|e| format!("请求 PTY 失败：{e}"))?;
        channel
            .request_shell(true)
            .await
            .map_err(|e| format!("启动 shell 失败：{e}"))?;
        Ok(channel)
    }

    pub async fn cancel_transfer(&self, task_id: &str) {
        self.cancel.lock().await.insert(task_id.to_string());
    }

    pub async fn is_cancelled(&self, task_id: &str) -> bool {
        self.cancel.lock().await.contains(task_id)
    }

    pub async fn clear_cancel(&self, task_id: &str) {
        self.cancel.lock().await.remove(task_id);
    }
}

/// 系统信息采集命令（与原版一致）。
pub const SYSINFO_CMD: &str = concat!(
    "echo '@@主机名'; hostname;",
    "echo '@@系统'; ( . /etc/os-release 2>/dev/null && echo \"$PRETTY_NAME\" );",
    "echo '@@内核'; uname -r;",
    "echo '@@架构'; uname -m;",
    "echo '@@运行时间'; ( uptime -p 2>/dev/null || uptime );",
    "echo '@@CPU'; ( top -bn1 2>/dev/null | grep -E '%Cpu|Cpu\\(s\\)' | head -1 );",
    "echo '@@内存'; ( free -m 2>/dev/null || free ) | grep -iE 'Mem:|内存:' | head -1;",
    "echo '@@硬盘'; df -h 2>/dev/null | grep -E '^/dev/|overlay' | grep -vE 'tmpfs|udev|loop' | head -1",
);

async fn remove_recursive(sftp: &SftpSession, path: &str) -> Result<(), String> {
    let attr = sftp
        .symlink_metadata(path)
        .await
        .map_err(|e| format!("获取目标信息失败：{e}"))?;
    if attr.is_dir() {
        let entries = sftp
            .read_dir(path)
            .await
            .map_err(|e| format!("读取目录失败：{e}"))?;
        for entry in entries {
            let name = entry.file_name();
            if name == "." || name == ".." {
                continue;
            }
            let child = if path == "/" {
                format!("/{name}")
            } else {
                format!("{path}/{name}")
            };
            Box::pin(remove_recursive(sftp, &child)).await?;
        }
        sftp.remove_dir(path)
            .await
            .map_err(|e| format!("删除目录失败：{e}"))?;
    } else {
        sftp.remove_file(path)
            .await
            .map_err(|e| format!("删除文件失败：{e}"))?;
    }
    Ok(())
}

/// 单文件上传（供传输队列调用）。`progress(已传, 总量)`。
pub async fn upload_file(
    sftp: &SftpSession,
    local: &std::path::Path,
    remote_path: &str,
    mgr: &SshManager,
    task_id: &str,
    progress: &(dyn Fn(u64, u64) + Send + Sync),
) -> Result<u64, String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let size = tokio::fs::metadata(local)
        .await
        .map_err(|e| format!("读取本地信息失败：{e}"))?
        .len();
    let mut file = tokio::fs::File::open(local)
        .await
        .map_err(|e| format!("打开本地文件失败：{e}"))?;
    let mut remote = sftp
        .open_with_flags(
            remote_path,
            OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
        )
        .await
        .map_err(|e| format!("创建远端文件失败：{e}"))?;
    let mut total = 0u64;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        if mgr.is_cancelled(task_id).await {
            return Err("已取消".into());
        }
        let n = file
            .read(&mut buf)
            .await
            .map_err(|e| format!("读取本地文件失败：{e}"))?;
        if n == 0 {
            break;
        }
        remote
            .write_all(&buf[..n])
            .await
            .map_err(|e| format!("写入远端失败：{e}"))?;
        total += n as u64;
        progress(total, size);
    }
    remote.flush().await.map_err(|e| format!("刷新失败：{e}"))?;
    Ok(total)
}

/// 递归上传目录（远端不存在则创建）。
pub async fn upload_path(
    sftp: &SftpSession,
    local: &std::path::Path,
    remote_path: &str,
    mgr: &SshManager,
    task_id: &str,
    progress: &(dyn Fn(u64, u64) + Send + Sync),
) -> Result<u64, String> {
    let meta = tokio::fs::metadata(local)
        .await
        .map_err(|e| format!("读取本地信息失败：{e}"))?;
    if meta.is_dir() {
        if sftp.symlink_metadata(remote_path).await.is_err() {
            sftp.create_dir(remote_path)
                .await
                .map_err(|e| format!("创建远端目录失败：{e}"))?;
        }
        let mut total = 0;
        let mut rd = tokio::fs::read_dir(local)
            .await
            .map_err(|e| format!("读取本地目录失败：{e}"))?;
        while let Ok(Some(de)) = rd.next_entry().await {
            if mgr.is_cancelled(task_id).await {
                return Err("已取消".into());
            }
            let child_remote = if remote_path == "/" {
                format!("/{}", de.file_name().to_string_lossy())
            } else {
                format!("{remote_path}/{}", de.file_name().to_string_lossy())
            };
            total += Box::pin(upload_path(sftp, &de.path(), &child_remote, mgr, task_id, progress)).await?;
        }
        Ok(total)
    } else {
        upload_file(sftp, local, remote_path, mgr, task_id, progress).await
    }
}

/// 单文件下载。
pub async fn download_file(
    sftp: &SftpSession,
    remote: &str,
    local: &std::path::Path,
    mgr: &SshManager,
    task_id: &str,
    progress: &(dyn Fn(u64, u64) + Send + Sync),
) -> Result<u64, String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let attr = sftp
        .symlink_metadata(remote)
        .await
        .map_err(|e| format!("获取远端信息失败：{e}"))?;
    let size = attr.len();
    let mut rf = sftp
        .open(remote)
        .await
        .map_err(|e| format!("打开远端文件失败：{e}"))?;
    if let Some(parent) = local.parent() {
        let _ = tokio::fs::create_dir_all(parent).await;
    }
    let mut out = tokio::fs::File::create(local)
        .await
        .map_err(|e| format!("创建本地文件失败：{e}"))?;
    let mut total = 0u64;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        if mgr.is_cancelled(task_id).await {
            return Err("已取消".into());
        }
        let n = rf
            .read(&mut buf)
            .await
            .map_err(|e| format!("读取远端失败：{e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])
            .await
            .map_err(|e| format!("写入本地失败：{e}"))?;
        total += n as u64;
        progress(total, size);
    }
    out.flush().await.map_err(|e| format!("刷新失败：{e}"))?;
    Ok(total)
}

/// 递归下载目录。
pub async fn download_path(
    sftp: &SftpSession,
    remote: &str,
    local: &std::path::Path,
    mgr: &SshManager,
    task_id: &str,
    progress: &(dyn Fn(u64, u64) + Send + Sync),
) -> Result<u64, String> {
    let attr = sftp
        .symlink_metadata(remote)
        .await
        .map_err(|e| format!("获取远端信息失败：{e}"))?;
    if attr.is_dir() {
        tokio::fs::create_dir_all(local)
            .await
            .map_err(|e| format!("创建本地目录失败：{e}"))?;
        let mut total = 0;
        let entries = sftp
            .read_dir(remote)
            .await
            .map_err(|e| format!("读取远端目录失败：{e}"))?;
        for entry in entries {
            let name = entry.file_name();
            if name == "." || name == ".." {
                continue;
            }
            if mgr.is_cancelled(task_id).await {
                return Err("已取消".into());
            }
            let child_remote = if remote == "/" {
                format!("/{name}")
            } else {
                format!("{remote}/{name}")
            };
            total += Box::pin(download_path(
                sftp,
                &child_remote,
                &local.join(&name),
                mgr,
                task_id,
                progress,
            ))
            .await?;
        }
        Ok(total)
    } else {
        download_file(sftp, remote, local, mgr, task_id, progress).await
    }
}

/// 权限位 -> `rwxr-xr-x`
fn format_perms(mode: Option<u32>) -> Option<String> {
    let mode = mode?;
    let mut s = String::with_capacity(9);
    for (bit, ch) in [
        (0o400, 'r'),
        (0o200, 'w'),
        (0o100, 'x'),
        (0o040, 'r'),
        (0o020, 'w'),
        (0o010, 'x'),
        (0o004, 'r'),
        (0o002, 'w'),
        (0o001, 'x'),
    ] {
        s.push(if mode & bit != 0 { ch } else { '-' });
    }
    Some(s)
}

/// Unix 时间戳 -> 本地 `MM-DD HH:MM`
fn fmt_unix_ts(ts: u32) -> String {
    let dt = chrono::DateTime::<chrono::Local>::from(
        SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(ts as u64),
    );
    dt.format("%m-%d %H:%M").to_string()
}

/// 解析 `@@标记` 分段输出为结构化指标。
pub fn parse_sysinfo(text: &str) -> SysInfo {
    let mut info = SysInfo::default();
    let mut current = String::new();
    for line in text.lines() {
        if let Some(key) = line.strip_prefix("@@") {
            current = key.trim().to_string();
            continue;
        }
        let v = line.trim();
        if v.is_empty() {
            continue;
        }
        match current.as_str() {
            "主机名" => info.host = v.to_string(),
            "系统" => info.os = v.to_string(),
            "内核" => info.kernel = v.to_string(),
            "架构" => info.arch = v.to_string(),
            "运行时间" => info.uptime = v.replace("up ", ""),
            "CPU" => {
                if let Some(pct) = cpu_pct(v) {
                    info.cpu_pct = pct;
                    info.cpu_text = format!("{pct:.0}%");
                } else {
                    info.cpu_text = v.to_string();
                }
            }
            "内存" => {
                let toks: Vec<&str> = v.split_whitespace().collect();
                if toks.len() >= 3 {
                    let total: u64 = toks[1].parse().unwrap_or(0);
                    let used: u64 = toks[2].parse().unwrap_or(0);
                    info.mem_total = total;
                    info.mem_used = used;
                    if total > 0 {
                        info.mem_pct = (used as f32 / total as f32 * 100.0).min(100.0);
                    }
                }
            }
            "硬盘" => {
                let toks: Vec<&str> = v.split_whitespace().collect();
                if toks.len() >= 6 {
                    info.disk_total = toks[1].to_string();
                    info.disk_used = toks[2].to_string();
                    info.disk_mount = toks[5].to_string();
                    info.disk_pct = toks[4].trim_end_matches('%').parse().unwrap_or(0.0);
                }
            }
            _ => {}
        }
        current.clear();
    }
    info
}

fn cpu_pct(line: &str) -> Option<f32> {
    let marker = if line.contains("id,") { "id," } else { " id" };
    let pos = line.find(marker)?;
    let before = &line[..pos];
    let bytes = before.as_bytes();
    let mut end = bytes.len();
    while end > 0 && (bytes[end - 1] == b' ' || bytes[end - 1] == b',') {
        end -= 1;
    }
    let mut start = end;
    while start > 0 && (bytes[start - 1].is_ascii_digit() || bytes[start - 1] == b'.') {
        start -= 1;
    }
    let idle: f32 = before[start..end].trim().parse().ok()?;
    Some((100.0 - idle).max(0.0))
}

/// 供 shell 会话使用的命令枚举。
pub enum ShellCmd {
    Input(Vec<u8>),
    /// 写入初始化脚本，并吞掉它在终端里的回显（用户看不到这段命令）
    SilentInit(String),
    Resize(u32, u32),
    Close,
}

/// 交互式 shell 的目录上报钩子（OSC 7）。
///
/// 登录后向 shell 注入一段 `PROMPT_COMMAND` / `precmd` 钩子，每次提示符出现时
/// 输出 `ESC ] 7 ; file://host/path ST`，后端解析后即可让文件区跟随 `cd`。
/// 注入文本的回显由 [`EchoFilter`] 从字节流里剔除，终端里不会出现脚本文本。
/// 只对 bash / zsh 生效，其他 shell 返回 `None`（不做任何注入）。
pub fn shell_hook(shell_path: &str) -> Option<String> {
    let name = shell_path
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim_start_matches('-')
        .to_string();
    let register = match name.as_str() {
        "bash" => r#"PROMPT_COMMAND="__3f_osc7${PROMPT_COMMAND:+;$PROMPT_COMMAND}""#,
        "zsh" => r#"precmd_functions+=(__3f_osc7)"#,
        _ => return None,
    };
    Some(format!(
        "__3f_osc7() {{ printf '\\033]7;file://%s%s\\033\\\\' \"${{HOSTNAME:-localhost}}\" \"${{PWD:-/}}\"; }}\n{register}\n"
    ))
}

/// 吞掉注入脚本的回显。
///
/// shell 会把我们写进去的每一行原样回显（可能带 `\r`、可能被切分到多个数据块），
/// 这里按字节比对待回显文本并把命中的部分丢掉；一旦实际输出与预期不符（例如 pty
/// 关掉了回显，或者 shell 做了其他处理），立刻停止拦截并原样放行，不做任何猜测。
struct EchoFilter {
    want: Vec<u8>,
    matched: usize,
    pending: Vec<u8>,
    active: bool,
    started: std::time::Instant,
}

impl EchoFilter {
    fn idle() -> Self {
        Self {
            want: Vec::new(),
            matched: 0,
            pending: Vec::new(),
            active: false,
            started: std::time::Instant::now(),
        }
    }

    fn arm(script: &str) -> Self {
        Self {
            want: script.as_bytes().to_vec(),
            matched: 0,
            pending: Vec::new(),
            active: !script.is_empty(),
            started: std::time::Instant::now(),
        }
    }

    fn push(&mut self, data: &[u8], out: &mut Vec<u8>) {
        if !self.active {
            out.extend_from_slice(data);
            return;
        }
        self.pending.extend_from_slice(data);
        let mut i = 0;
        while i < self.pending.len() && self.matched < self.want.len() {
            let b = self.pending[i];
            let expect = self.want[self.matched];
            // readline 重绘可能插入终端控制序列，忽略
            if b == 0x1b {
                i = skip_escape(&self.pending, i);
                continue;
            }
            if expect == b'\n' {
                // 期望换行：接受 \n（可能带前置 \r）
                if b == b'\r' {
                    i += 1;
                    continue;
                }
                if b == b'\n' {
                    self.matched += 1;
                    i += 1;
                    continue;
                }
                self.active = false;
                out.extend_from_slice(&self.pending);
                self.pending.clear();
                return;
            }
            // 行宽折行产生的换行/回车不算内容差异
            if b == b'\r' || b == b'\n' {
                i += 1;
                continue;
            }
            if b == expect {
                self.matched += 1;
                i += 1;
            } else {
                // 与预期不符，说明不是注入脚本的回显：原样放行
                self.active = false;
                out.extend_from_slice(&self.pending);
                self.pending.clear();
                return;
            }
        }
        if self.matched >= self.want.len() {
            // 回显已全部命中并被丢弃；脚本执行完可能多出一个空行，一并去掉
            let mut tail = &self.pending[i..];
            if tail.starts_with(b"\r\n") {
                tail = &tail[2..];
            } else if tail.starts_with(b"\n") {
                tail = &tail[1..];
            }
            out.extend_from_slice(tail);
            self.active = false;
            self.pending.clear();
        } else if self.started.elapsed() > std::time::Duration::from_secs(3)
            || self.pending.len() > 8192
        {
            // 迟迟等不到完整回显，放行，避免把终端输出卡住
            self.active = false;
            out.extend_from_slice(&self.pending);
            self.pending.clear();
        } else {
            self.pending.drain(..i);
        }
    }
}

/// 跳过 `i` 处的一个终端控制序列，返回其后第一个字节的下标。
fn skip_escape(bytes: &[u8], i: usize) -> usize {
    let n = bytes.len();
    if i + 1 >= n {
        return n;
    }
    match bytes[i + 1] {
        b'[' => {
            let mut j = i + 2;
            while j < n {
                if (0x40..=0x7e).contains(&bytes[j]) {
                    return j + 1;
                }
                j += 1;
            }
            n
        }
        b']' => {
            let mut j = i + 2;
            while j < n {
                if bytes[j] == 0x07 {
                    return j + 1;
                }
                if bytes[j] == 0x1b && j + 1 < n && bytes[j + 1] == b'\\' {
                    return j + 2;
                }
                j += 1;
            }
            n
        }
        _ => (i + 2).min(n),
    }
}

/// OSC 7 目录上报扫描器：从终端字节流里提取远端当前工作目录。
///
/// 序列可能在任意位置被切断，因此保留未消费的尾部字节等下一批数据。
pub struct Osc7Scanner {
    buf: Vec<u8>,
}

impl Default for Osc7Scanner {
    fn default() -> Self {
        Self::new()
    }
}

impl Osc7Scanner {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    /// 输入新数据，若凑齐一条完整序列则返回其中的绝对路径。
    pub fn feed(&mut self, data: &[u8]) -> Option<String> {
        const TAG: &[u8] = b"\x1b]7;";
        self.buf.extend_from_slice(data);
        if self.buf.len() > 16 * 1024 {
            let cut = self.buf.len() - 16 * 1024;
            self.buf.drain(..cut);
        }
        let start = self.buf.windows(TAG.len()).position(|w| w == TAG)?;
        let body = &self.buf[start + TAG.len()..];
        let mut end: Option<(usize, usize)> = None;
        let mut i = 0;
        while i < body.len() {
            if body[i] == 0x07 {
                end = Some((i, 1));
                break;
            }
            if body[i] == 0x1b && i + 1 < body.len() && body[i + 1] == b'\\' {
                end = Some((i, 2));
                break;
            }
            i += 1;
        }
        let (end, term) = end?;
        let raw = String::from_utf8_lossy(&body[..end]).to_string();
        let consumed = start + TAG.len() + end + term;
        self.buf.drain(..consumed);
        parse_osc7(&raw)
    }
}

/// `file://host/path` -> `/path`
fn parse_osc7(raw: &str) -> Option<String> {
    let rest = raw.strip_prefix("file://")?;
    let slash = rest.find('/')?;
    Some(percent_decode(&rest[slash..]))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// 驱动一个 shell 通道：把远端输出通过回调送出，把命令写回远端。
///
/// 用 `select!` 同时等待远端输出与前端命令，输入无需等待轮询周期，
/// 尺寸变化也能即时下发到 PTY。输出同时喂给 OSC 7 扫描器，识别到目录变化
/// 时通过 `on_cwd` 回调上报。
pub async fn run_shell<F, G>(
    mut channel: Channel<client::Msg>,
    mut rx: tokio::sync::mpsc::UnboundedReceiver<ShellCmd>,
    on_data: F,
    on_cwd: G,
) where
    F: Fn(&[u8]),
    G: Fn(&str),
{
    use tokio::io::AsyncWriteExt;
    let mut scanner = Osc7Scanner::new();
    let mut echo = EchoFilter::idle();
    loop {
        tokio::select! {
            biased;
            cmd = rx.recv() => match cmd {
                Some(ShellCmd::Input(bytes)) => {
                    let mut w = channel.make_writer();
                    if w.write_all(&bytes).await.is_err() {
                        return;
                    }
                    let _ = w.flush().await;
                }
                Some(ShellCmd::SilentInit(script)) => {
                    echo = EchoFilter::arm(&script);
                    let mut w = channel.make_writer();
                    if w.write_all(script.as_bytes()).await.is_err() {
                        return;
                    }
                    let _ = w.flush().await;
                }
                Some(ShellCmd::Resize(cols, rows)) => {
                    let _ = channel.window_change(cols, rows, 0, 0).await;
                }
                Some(ShellCmd::Close) | None => {
                    let _ = channel.eof().await;
                    let _ = channel.close().await;
                    return;
                }
            },
            msg = channel.wait() => match msg {
                Some(ChannelMsg::Data { data }) => {
                    let mut out = Vec::with_capacity(data.len());
                    echo.push(&data, &mut out);
                    if let Some(p) = scanner.feed(&data) {
                        on_cwd(&p);
                    }
                    if !out.is_empty() {
                        on_data(&out);
                    }
                }
                Some(ChannelMsg::ExtendedData { data, .. }) => on_data(&data),
                Some(ChannelMsg::Eof) | None => {
                    let _ = channel.eof().await;
                    return;
                }
                Some(_) => {}
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osc7_basic() {
        let mut s = Osc7Scanner::new();
        let data = b"\x1b]7;file://host/home/dev\x07dev@host:~$ ";
        assert_eq!(s.feed(data).as_deref(), Some("/home/dev"));
    }

    #[test]
    fn osc7_split_across_chunks_with_percent_escape() {
        let mut s = Osc7Scanner::new();
        // 序列被切成两批，且路径含 %20
        assert_eq!(s.feed(b"\x1b]7;file://h/var/www/my").as_deref(), None);
        assert_eq!(
            s.feed(b"%20dir\x1b\\$ ").as_deref(),
            Some("/var/www/my dir")
        );
    }

    #[test]
    fn osc7_ignores_plain_output() {
        let mut s = Osc7Scanner::new();
        assert_eq!(s.feed(b"total 12\ndrwxr-xr-x 2 root root\n").as_deref(), None);
    }

    #[test]
    fn hook_generated_for_bash_and_zsh_only() {
        let bash = shell_hook("/bin/bash").expect("bash 应注入钩子");
        assert!(bash.contains("PROMPT_COMMAND=\"__3f_osc7"));
        assert!(bash.contains(r"printf '\033]7;file://%s%s\033\\'"));
        assert!(!bash.contains("stty"), "不应再发送 stty 命令");

        let zsh = shell_hook("/usr/bin/zsh").expect("zsh 应注入钩子");
        assert!(zsh.contains("precmd_functions+=(__3f_osc7)"));

        assert!(shell_hook("/usr/bin/fish").is_none());
        assert!(shell_hook("/bin/sh").is_none());
    }

    #[test]
    fn echo_filter_swallows_full_echo() {
        let script = "a\nbb\n";
        let mut f = EchoFilter::arm(script);
        let mut out = Vec::new();
        // shell 回显时用 \r\n
        f.push(b"a\r\nbb\r\neric@host:~$ ", &mut out);
        assert_eq!(String::from_utf8_lossy(&out), "eric@host:~$ ");
    }

    #[test]
    fn echo_filter_handles_split_chunks() {
        let script = "a\nbb\n";
        let mut f = EchoFilter::arm(script);
        let mut out = Vec::new();
        f.push(b"a\r", &mut out);
        f.push(b"\nb", &mut out);
        f.push(b"b\r\nprompt$ ", &mut out);
        assert_eq!(String::from_utf8_lossy(&out), "prompt$ ");
    }

    #[test]
    fn echo_filter_tolerates_wrap_and_escape() {
        let script = "__3f_osc7() { printf x; }\nPROMPT_COMMAND=\"__3f_osc7\"\n";
        let mut f = EchoFilter::arm(script);
        let mut out = Vec::new();
        // 折行插入的 \r\n，以及 readline 重绘的 CSI 序列
        f.push(
            b"__3f_osc7() { pri\r\nntf x; }\r\nPROMPT_COM\x1b[KMAND=\"__3f_osc7\"\r\n$ ",
            &mut out,
        );
        assert_eq!(String::from_utf8_lossy(&out), "$ ");
    }

    #[test]
    fn echo_filter_passes_through_on_mismatch() {
        let mut f = EchoFilter::arm("a\nbb\n");
        let mut out = Vec::new();
        f.push(b"Last login: Mon\r\n$ ", &mut out);
        assert_eq!(String::from_utf8_lossy(&out), "Last login: Mon\r\n$ ");
        // 失配后回到直通
        f.push(b"more", &mut out);
        assert!(String::from_utf8_lossy(&out).ends_with("more"));
    }
}