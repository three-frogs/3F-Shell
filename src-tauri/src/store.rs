//! 本地数据持久化：账号 / 分组 / 最近会话。
//!
//! 兼容旧 egui 版的数据格式（exe 同目录 accounts.tsv / recent.tsv / groups.tsv），
//! 新版本数据目录改为 `%APPDATA%\3F-Shell`（安装到 Program Files 后仍可写），
//! 首次启动若旧文件存在则自动迁移。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, Default, Debug)]
pub struct Account {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub group: String,
}

fn default_port() -> u16 {
    22
}

#[derive(Clone, Serialize, Deserialize, Default, Debug)]
pub struct RecentSession {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    /// 展示用时间：今天 HH:MM / 昨天 HH:MM / MM-DD HH:MM
    pub time: String,
    /// 排序用时间戳
    #[serde(default)]
    pub ts: i64,
}

fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("3F-Shell");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 取数据文件路径；新目录缺少该文件但旧目录有时，自动复制迁移。
fn file_path(name: &str) -> PathBuf {
    let new = data_dir().join(name);
    if !new.exists() {
        let legacy = exe_dir().join(name);
        if legacy.exists() {
            let _ = std::fs::copy(&legacy, &new);
        }
    }
    new
}

fn read_lines(name: &str) -> Vec<String> {
    std::fs::read_to_string(file_path(name))
        .map(|t| {
            t.lines()
                .map(|l| l.trim_end_matches('\r').to_string())
                .filter(|l| !l.trim().is_empty())
                .collect()
        })
        .unwrap_or_default()
}

pub fn load_accounts() -> Vec<Account> {
    read_lines("accounts.tsv")
        .iter()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 2 {
                return None;
            }
            Some(Account {
                name: cols[0].to_string(),
                host: cols[1].to_string(),
                port: cols.get(2).and_then(|s| s.parse().ok()).unwrap_or(22),
                user: cols.get(3).map(|s| s.to_string()).unwrap_or_default(),
                password: cols.get(4).map(|s| s.to_string()).unwrap_or_default(),
                key: cols.get(5).map(|s| s.to_string()).unwrap_or_default(),
                group: cols.get(6).map(|s| s.to_string()).unwrap_or_default(),
            })
        })
        .collect()
}

pub fn save_accounts(accounts: &[Account]) {
    let mut out = String::new();
    for a in accounts {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            a.name, a.host, a.port, a.user, a.password, a.key, a.group
        ));
    }
    let _ = std::fs::write(file_path("accounts.tsv"), out);
}

pub fn load_groups() -> Vec<String> {
    read_lines("groups.tsv")
}

pub fn save_groups(groups: &[String]) {
    let mut out = String::new();
    for g in groups {
        out.push_str(g);
        out.push('\n');
    }
    let _ = std::fs::write(file_path("groups.tsv"), out);
}

/// 分组列表 = 文件中的分组 ∪ 账号里出现过的分组（兼容旧数据）
pub fn merged_groups(accounts: &[Account]) -> Vec<String> {
    let mut out = load_groups();
    for a in accounts {
        if !a.group.is_empty() && !out.contains(&a.group) {
            out.push(a.group.clone());
        }
    }
    out
}

pub fn load_recent() -> Vec<RecentSession> {
    let mut list: Vec<RecentSession> = read_lines("recent.tsv")
        .iter()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 4 {
                return None;
            }
            Some(RecentSession {
                name: cols[0].to_string(),
                host: cols[1].to_string(),
                port: cols[2].parse().unwrap_or(22),
                user: cols[3].to_string(),
                ts: cols.get(4).and_then(|s| s.parse().ok()).unwrap_or(0),
                time: cols.get(5).map(|s| s.to_string()).unwrap_or_default(),
            })
        })
        .collect();
    list.sort_by(|a, b| b.ts.cmp(&a.ts));
    list.truncate(8);
    list
}

pub fn save_recent(list: &[RecentSession]) {
    let mut out = String::new();
    for r in list {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\n",
            r.name, r.host, r.port, r.user, r.ts, r.time
        ));
    }
    let _ = std::fs::write(file_path("recent.tsv"), out);
}

/// 记录一次成功连接（同名同主机去重，时间置顶）。
pub fn touch_recent(list: &mut Vec<RecentSession>, name: &str, host: &str, port: u16, user: &str) {
    let now = chrono::Local::now();
    let ts = now.timestamp();
    let time = now.format("%m-%d %H:%M").to_string();
    list.retain(|r| !(r.host == host && r.port == port && r.user == user));
    list.insert(
        0,
        RecentSession {
            name: name.to_string(),
            host: host.to_string(),
            port,
            user: user.to_string(),
            time,
            ts,
        },
    );
    list.truncate(8);
}

/// 把存储的 `MM-DD HH:MM` 转换成「今天 / 昨天 / 日期」展示。
pub fn recent_display_time(stored: &str, ts: i64) -> String {
    if stored.is_empty() {
        return String::new();
    }
    let today = chrono::Local::now().date_naive();
    let date = chrono::DateTime::from_timestamp(ts, 0)
        .map(|d| d.with_timezone(&chrono::Local).date_naive());
    match date {
        Some(d) if d == today => format!("今天 {}", &stored[6.min(stored.len())..]),
        Some(d) if d == today.pred_opt().unwrap_or(today) => {
            format!("昨天 {}", &stored[6.min(stored.len())..])
        }
        _ => stored.to_string(),
    }
}