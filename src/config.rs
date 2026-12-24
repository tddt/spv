use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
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

impl Config {
    pub fn path() -> Option<PathBuf> {
        let base = dirs::config_dir()?;
        Some(base.join("picture_viewer").join("config.toml"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        toml::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else { return };
        let Some(parent) = path.parent() else { return };
        if let Err(e) = std::fs::create_dir_all(parent) {
            eprintln!("failed to create config dir: {e}");
            return;
        }
        match toml::to_string_pretty(self) {
            Ok(text) => {
                if let Err(e) = std::fs::write(&path, text) {
                    eprintln!("failed to save config: {e}");
                }
            }
            Err(e) => eprintln!("failed to serialize config: {e}"),
        }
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
