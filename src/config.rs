use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

/// Eight hand-tuned palettes from the project's `color-system` skill
/// (`signature-themes.md`), each with light and dark roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Palette {
    /// s1 海盐汽水 — 正午泳池，一颗橘子浮在水面
    SeaSalt,
    /// s2 落日熔金 — 海平线上最后十分钟
    SunsetGold,
    /// s3 雾中鸢尾 — 清晨花瓣上的薄雾
    MistIris,
    /// s4 山野抹茶 — 雨后茶山
    Matcha,
    /// s5 朱砂宣纸 — 宣纸上的一方朱印
    Cinnabar,
    /// s6 午夜霓虹 — 雨夜便利店的招牌
    MidnightNeon,
    /// s7 深海极光 — 极夜里的一道绿光
    #[default]
    DeepAurora,
    /// s8 奶油莓果 — 刚切开的无花果蛋糕
    CreamBerry,
}

impl Palette {
    pub const ALL: [Palette; 8] = [
        Palette::SeaSalt,
        Palette::SunsetGold,
        Palette::MistIris,
        Palette::Matcha,
        Palette::Cinnabar,
        Palette::MidnightNeon,
        Palette::DeepAurora,
        Palette::CreamBerry,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&p| p == self).unwrap_or(0)
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub fn name(self) -> &'static str {
        match self {
            Palette::SeaSalt => "海盐汽水",
            Palette::SunsetGold => "落日熔金",
            Palette::MistIris => "雾中鸢尾",
            Palette::Matcha => "山野抹茶",
            Palette::Cinnabar => "朱砂宣纸",
            Palette::MidnightNeon => "午夜霓虹",
            Palette::DeepAurora => "深海极光",
            Palette::CreamBerry => "奶油莓果",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Palette::SeaSalt => "S1",
            Palette::SunsetGold => "S2",
            Palette::MistIris => "S3",
            Palette::Matcha => "S4",
            Palette::Cinnabar => "S5",
            Palette::MidnightNeon => "S6",
            Palette::DeepAurora => "S7",
            Palette::CreamBerry => "S8",
        }
    }

    pub fn mood(self) -> &'static str {
        match self {
            Palette::SeaSalt => "正午泳池 · 清醒轻盈",
            Palette::SunsetGold => "海平线最后十分钟 · 温暖外向",
            Palette::MistIris => "花瓣薄雾 · 柔和创作",
            Palette::Matcha => "雨后茶山 · 安静专注",
            Palette::Cinnabar => "宣纸朱印 · 沉静克制",
            Palette::MidnightNeon => "雨夜霓虹 · 鲜明潮流",
            Palette::DeepAurora => "极夜绿光 · 理性沉稳",
            Palette::CreamBerry => "无花果蛋糕 · 温润柔和",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SortKey {
    #[default]
    Name,
    Modified,
    Size,
    Type,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ViewMode {
    #[default]
    Single,
    Grid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: ThemeMode,
    pub palette: Palette,
    pub view_mode: ViewMode,
    pub recursive: bool,
    pub sort_key: SortKey,
    pub sort_desc: bool,
    pub slideshow_interval_secs: f32,
    pub thumbnail_size: u32,
    pub show_sidebar: bool,
    pub show_info_panel: bool,
    pub show_status_bar: bool,
    pub last_directory: Option<PathBuf>,
    pub favorites: Vec<PathBuf>,
    pub recent_directories: Vec<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            palette: Palette::default(),
            view_mode: ViewMode::Single,
            recursive: false,
            sort_key: SortKey::Name,
            sort_desc: false,
            slideshow_interval_secs: 3.0,
            thumbnail_size: 180,
            show_sidebar: true,
            show_info_panel: true,
            show_status_bar: true,
            last_directory: None,
            favorites: Vec::new(),
            recent_directories: Vec::new(),
        }
    }
}

/// 用户目录受限时（如安全软件拦截未签名程序写 AppData）使用的便携配置名
const PORTABLE_CONFIG_NAME: &str = "picture_viewer_config.toml";

impl Config {
    pub fn path() -> Option<PathBuf> {
        let base = dirs::config_dir()?;
        Some(base.join("picture_viewer").join("config.toml"))
    }

    /// 候选配置路径，按优先级排列：
    /// 1. `%APPDATA%\picture_viewer\config.toml`（标准位置）
    /// 2. `%LOCALAPPDATA%\picture_viewer\config.toml`
    /// 3. exe 同目录 `picture_viewer_config.toml`（便携/降级位置）
    pub fn candidate_paths() -> Vec<PathBuf> {
        let mut paths = Vec::new();
        if let Some(p) = Self::path() {
            paths.push(p);
        }
        if let Some(base) = dirs::data_local_dir() {
            paths.push(base.join("picture_viewer").join("config.toml"));
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                paths.push(dir.join(PORTABLE_CONFIG_NAME));
            }
        }
        paths
    }

    pub fn is_portable_path(path: &Path) -> bool {
        path.file_name().and_then(|n| n.to_str()) == Some(PORTABLE_CONFIG_NAME)
    }

    /// 读取所有候选位置中修改时间最新且可解析的一份配置。
    pub fn load() -> Self {
        use std::time::SystemTime;
        let mut best: Option<(SystemTime, Self)> = None;
        for path in Self::candidate_paths() {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            match toml::from_str::<Self>(&text) {
                Ok(cfg) => {
                    let mtime = std::fs::metadata(&path)
                        .and_then(|m| m.modified())
                        .unwrap_or(SystemTime::UNIX_EPOCH);
                    let newer = match &best {
                        Some((t, _)) => mtime > *t,
                        None => true,
                    };
                    if newer {
                        best = Some((mtime, cfg));
                    }
                }
                Err(e) => {
                    // 配置损坏时先备份，避免下次启动静默丢失
                    eprintln!(
                        "failed to parse config {} ({e}); backing up",
                        path.display()
                    );
                    let bak = path.with_extension("toml.bak");
                    let _ = std::fs::copy(&path, &bak);
                }
            }
        }
        best.map(|(_, cfg)| cfg).unwrap_or_default()
    }

    /// 依次尝试候选路径，原子写入第一个可写的位置。
    pub fn save(&self) -> Result<PathBuf, String> {
        let Ok(text) = toml::to_string_pretty(self) else {
            return Err("配置序列化失败".into());
        };
        let mut last_err = String::from("没有可写的配置位置");
        for path in Self::candidate_paths() {
            let Some(parent) = path.parent() else {
                continue;
            };
            if let Err(e) = std::fs::create_dir_all(parent) {
                last_err = format!("{}: {e}", parent.display());
                continue;
            }
            // 原子替换，防止写入中断产生半截配置
            let tmp = path.with_extension("toml.tmp");
            match std::fs::write(&tmp, &text).and_then(|_| std::fs::rename(&tmp, &path)) {
                Ok(()) => return Ok(path),
                Err(e) => {
                    let _ = std::fs::remove_file(&tmp);
                    last_err = format!("{}: {e}", path.display());
                }
            }
        }
        Err(last_err)
    }

    pub fn add_recent_dir(&mut self, dir: PathBuf) {
        self.recent_directories.retain(|p| p != &dir);
        self.recent_directories.insert(0, dir);
        self.recent_directories.truncate(12);
    }

    pub fn toggle_favorite(&mut self, path: &PathBuf) -> bool {
        if let Some(pos) = self.favorites.iter().position(|p| p == path) {
            self.favorites.remove(pos);
            false
        } else {
            self.favorites.push(path.clone());
            true
        }
    }

    pub fn is_favorite(&self, path: &PathBuf) -> bool {
        self.favorites.contains(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_path_resolves() {
        let p = Config::path().expect("config dir should resolve");
        eprintln!("CONFIG_PATH = {}", p.display());
        assert!(p.to_string_lossy().contains("picture_viewer"));
    }

    #[test]
    fn config_serializes() {
        let text = toml::to_string_pretty(&Config::default()).expect("serialize config");
        assert!(text.contains("palette"));
        let loaded: Config = toml::from_str(&text).expect("deserialize config");
        assert_eq!(loaded.palette, Palette::DeepAurora);
    }
}
