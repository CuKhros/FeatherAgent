//! 插件注册表（§4.4 / §8）：安装、启用/停用、清单持久化。
//!
//! 清单落 `data/plugins/registry.json`，插件目录落 `data/plugins/<name>/`。
//! 安装时的内容哈希（BLAKE3）与签名字段按 §4.4 预留。

use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::proto::types::{PluginManifest, SettingsSchema, TuiCommand};
use crate::proto::Codec;
use crate::runtime::plugin::PluginSpec;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub category: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub blake3: String,
    /// 签名位预留；为空表示未签名
    #[serde(default)]
    pub signature: Option<String>,
    /// 插件自述的设置项（`plugin.json` 的 `manifest.settings`），内核原样转述给前端。
    #[serde(default)]
    pub settings: Option<SettingsSchema>,
    /// 插件自述的 TUI 命令（`manifest.tui_commands`），仅供 TUI 发现与转发。
    #[serde(default)]
    pub tui_commands: Vec<TuiCommand>,
}

fn yes() -> bool {
    true
}

/// 清理插件声明的 TUI 命令：去掉前导 `/`、限制命令名字符集、同名去重。
/// 非法声明被丢弃而不是让整个插件安装失败；TUI 只转发合法命令。
fn clean_commands(commands: Vec<TuiCommand>) -> Vec<TuiCommand> {
    let mut out: Vec<TuiCommand> = Vec::new();
    for mut c in commands {
        c.name = c.name.trim().trim_start_matches('/').trim().to_string();
        if c.name.is_empty()
            || !c
                .name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        {
            continue;
        }
        if out.iter().any(|x| x.name == c.name) {
            continue;
        }
        c.usage = c.usage.trim().to_string();
        c.description = c.description.trim().to_string();
        out.push(c);
    }
    out
}

/// 读取插件目录里 `plugin.json` 的声明（设置项 + TUI 命令）；解析失败返回空。
fn read_declaration(dir: &Path) -> (Option<SettingsSchema>, Vec<TuiCommand>) {
    let Some(v) = std::fs::read(dir.join("plugin.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    else {
        return (None, Vec::new());
    };
    let Some(m) = v.get("manifest") else {
        return (None, Vec::new());
    };
    let settings = m
        .get("settings")
        .cloned()
        .and_then(|s| serde_json::from_value(s).ok());
    let commands = m
        .get("tui_commands")
        .cloned()
        .and_then(|s| serde_json::from_value(s).ok())
        .map(clean_commands)
        .unwrap_or_default();
    (settings, commands)
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct RegistryFile {
    #[serde(default)]
    plugins: Vec<Entry>,
}

pub struct Registry {
    path: PathBuf,
    dir: PathBuf,
    inner: Mutex<RegistryFile>,
}

impl Registry {
    pub fn load(dir: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join("registry.json");
        let file = if path.exists() {
            serde_json::from_slice(&std::fs::read(&path)?).unwrap_or_default()
        } else {
            RegistryFile::default()
        };
        Ok(Self {
            path,
            dir: dir.to_path_buf(),
            inner: Mutex::new(file),
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn save(&self, f: &RegistryFile) -> std::io::Result<()> {
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(f).unwrap())?;
        crate::util::replace_file(&tmp, &self.path)?;
        Ok(())
    }

    pub fn list(&self) -> Vec<Entry> {
        self.inner.lock().plugins.clone()
    }

    /// 安装：从目录读取 `manifest.json`（可选 `plugin.json`），登记并计算 BLAKE3。
    pub fn install(&self, source: &Path) -> std::io::Result<Entry> {
        let manifest_path = source.join("plugin.json");
        let mut entry = Entry {
            name: source
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "plugin".into()),
            program: source.to_string_lossy().into_owned(),
            args: Vec::new(),
            category: "tool".into(),
            enabled: true,
            blake3: String::new(),
            signature: None,
            settings: None,
            tui_commands: Vec::new(),
        };
        if manifest_path.exists() {
            let v: Value = serde_json::from_slice(&std::fs::read(&manifest_path)?)?;
            if let Some(m) = v
                .get("manifest")
                .and_then(|m| serde_json::from_value::<PluginManifest>(m.clone()).ok())
            {
                entry.name = m.name;
                entry.category = m.category;
                entry.settings = m.settings;
                entry.tui_commands = clean_commands(m.tui_commands);
            }
            if let Some(p) = v.get("program").and_then(|p| p.as_str()) {
                #[allow(unused_mut)]
                let mut prog = source.join(p);
                #[cfg(windows)]
                {
                    // 清单里的 program 不带扩展名；Windows 包内实际是 .exe
                    if !prog.exists() {
                        let cand = prog.with_extension("exe");
                        if cand.exists() {
                            prog = cand;
                        }
                    }
                }
                entry.program = prog.to_string_lossy().into_owned();
            }
            if let Some(a) = v.get("args").and_then(|a| a.as_array()) {
                entry.args = a
                    .iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect();
            }
            // 可选：内置插件首次登记时是否默认启用；缺省 true 保持旧行为。
            if let Some(on) = v.get("enabled").and_then(|x| x.as_bool()) {
                entry.enabled = on;
            }
            entry.signature = v
                .get("signature")
                .and_then(|s| s.as_str())
                .map(|s| s.to_string());
        }
        // 内容哈希：对可执行文件
        if let Ok(bytes) = std::fs::read(&entry.program) {
            entry.blake3 = blake3::hash(&bytes).to_hex().to_string();
        }
        let mut f = self.inner.lock();
        f.plugins.retain(|p| p.name != entry.name);
        f.plugins.push(entry.clone());
        self.save(&f)?;
        Ok(entry)
    }

    pub fn enable(&self, name: &str, on: bool) -> Option<Entry> {
        let mut f = self.inner.lock();
        let mut found = None;
        for p in f.plugins.iter_mut() {
            if p.name == name {
                p.enabled = on;
                found = Some(p.clone());
            }
        }
        let _ = self.save(&f);
        found
    }

    pub fn specs(&self) -> Vec<PluginSpec> {
        self.inner
            .lock()
            .plugins
            .iter()
            .filter(|p| p.enabled)
            .map(|p| PluginSpec {
                name: p.name.clone(),
                program: PathBuf::from(&p.program),
                args: p.args.clone(),
                codec: Codec::MsgPack,
            })
            .collect()
    }

    /// 扫描内置插件目录：每个子目录若含 `plugin.json` 且未登记，则自动安装。
    /// 已登记的条目若缺少设置声明（旧版本安装的插件），从 `plugin.json` 补齐后落盘。
    pub fn scan_builtin(&self, dir: &Path) -> std::io::Result<Vec<Entry>> {
        let mut installed = Vec::new();
        let existing: Vec<Entry> = self.list();
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                if !p.is_dir() || !p.join("plugin.json").exists() {
                    continue;
                }
                let name = p
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if let Some(cur) = existing.iter().find(|n| n.name == name) {
                    let (settings, commands) = read_declaration(&p);
                    let settings = if cur.settings.is_none() {
                        settings
                    } else {
                        None
                    };
                    if settings.is_some() || cur.tui_commands != commands {
                        self.update_declaration(&name, settings, Some(commands));
                    }
                    continue;
                }
                eprintln!("[init] 登记内置插件 {name}（首次启动可能被杀毒软件扫描，耗时较长）");
                if let Ok(entry) = self.install(&p) {
                    installed.push(entry);
                }
            }
        }
        Ok(installed)
    }

    /// 更新某个插件的声明（设置项 / TUI 命令）；两者都可单独更新，无变化时不写盘。
    pub fn update_declaration(
        &self,
        name: &str,
        settings: Option<SettingsSchema>,
        commands: Option<Vec<TuiCommand>>,
    ) {
        let mut f = self.inner.lock();
        let mut changed = false;
        for p in f.plugins.iter_mut() {
            if p.name != name {
                continue;
            }
            if let Some(s) = &settings {
                if p.settings.as_ref() != Some(s) {
                    p.settings = Some(s.clone());
                    changed = true;
                }
            }
            if let Some(c) = &commands {
                if &p.tui_commands != c {
                    p.tui_commands = c.clone();
                    changed = true;
                }
            }
        }
        if changed {
            let _ = self.save(&f);
        }
    }

    /// 兼容旧调用：只更新设置声明。
    pub fn update_settings(&self, name: &str, settings: SettingsSchema) {
        self.update_declaration(name, Some(settings), None);
    }

    /// 已启用插件的 TUI 命令集合（命令名 → 插件名 + 用法说明）。
    pub fn tui_commands(&self) -> Vec<(String, String, TuiCommand)> {
        let mut out = Vec::new();
        for p in self.inner.lock().plugins.iter().filter(|p| p.enabled) {
            for c in &p.tui_commands {
                out.push((p.name.clone(), c.name.clone(), c.clone()));
            }
        }
        out.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        out
    }

    pub fn find(&self, name: &str) -> Option<Entry> {
        self.inner
            .lock()
            .plugins
            .iter()
            .find(|p| p.name == name)
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_and_toggle() {
        let d = tempfile::tempdir().unwrap();
        let reg = Registry::load(d.path()).unwrap();
        let exe = d.path().join("fake");
        std::fs::write(&exe, b"#!/bin/sh\nexit 0\n").unwrap();
        let src = d.path().join("plug");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("plugin.json"),
            serde_json::json!({
                "manifest": {"name": "p1", "version": "0.1", "api": ">=1.0 <2.0", "category": "tool"},
                "program": "../fake"
            })
            .to_string(),
        )
        .unwrap();
        let e = reg.install(&src).unwrap();
        assert_eq!(e.name, "p1");
        assert!(!e.blake3.is_empty());
        assert!(reg.enable("p1", false).is_some());
        assert!(reg.specs().is_empty());
    }
}
