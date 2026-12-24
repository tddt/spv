use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use egui::{ColorImage, Context, Key, Modifiers, TextureHandle, TextureOptions, vec2};

use crate::browser::{self, MediaFile};
use crate::config::{Config, Palette, SortKey, ThemeMode, ViewMode};
use crate::dialog;
use crate::file_assoc;
use crate::histogram::Histogram;
use crate::icons::{self, Icon};
use crate::image_cache::{ImageCache, to_color_image};
use crate::metadata::{self, ImageMeta};
use crate::theme::{self, Theme};
use crate::util;
use crate::viewer::{self, FitMode, ViewerState};

struct TextureCache {
    map: HashMap<String, (u64, TextureHandle)>,
    tick: u64,
}

impl TextureCache {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            tick: 0,
        }
    }

    fn get_or_create<F: FnOnce() -> ColorImage>(
        &mut self,
        ctx: &Context,
        key: &str,
        make: F,
    ) -> TextureHandle {
        if let Some((_, handle)) = self.map.get(key) {
            return handle.clone();
        }
        self.tick += 1;
        let image = make();
        let handle = ctx.load_texture(key, image, TextureOptions::LINEAR);
        self.map
            .insert(key.to_string(), (self.tick, handle.clone()));
        if self.map.len() > 10 {
            if let Some(old) = self
                .map
                .iter()
                .min_by_key(|(_, (t, _))| *t)
                .map(|(k, _)| k.clone())
            {
                self.map.remove(&old);
            }
        }
        handle
    }

    fn clear(&mut self) {
        self.map.clear();
    }
}

pub struct ViewerApp {
    config: Config,
    theme: Theme,
    cache: ImageCache,
    textures: TextureCache,
    files: Vec<MediaFile>,
    current_dir: PathBuf,
    index: Option<usize>,
    viewer: ViewerState,
    slideshow: bool,
    slideshow_timer: f32,
    toast: Option<(String, f32, bool)>,
    show_delete_confirm: bool,
    rename_state: Option<(usize, String)>,
    export_state: Option<(usize, String, u8)>,
    show_shortcuts: bool,
    show_palette_menu: bool,
    show_settings: bool,
    show_extra_assoc: bool,
    assoc_state: Vec<(String, bool)>,
    filter_text: String,
    favorites_only: bool,
    grid_thumb_size: u32,
    saved_config: String,
    save_state: u8, // 0=标准位置, 1=便携位置, 2=保存失败
    pending_scroll_to: Option<usize>,
    fonts_ready: bool,
    meta_cache: Option<(PathBuf, Option<(u32, u32)>, ImageMeta)>,
    hist_cache: Option<(PathBuf, usize, Histogram)>,
    want_fullscreen: bool,
    fullscreen: bool,
    system_dark: bool,
    incoming: Option<std::sync::mpsc::Receiver<Vec<PathBuf>>>,
}

impl ViewerApp {
    fn refresh_assoc_state(&mut self) {
        self.assoc_state = file_assoc::ALL_EXTENSIONS
            .iter()
            .map(|ext| ((*ext).to_string(), file_assoc::is_associated(ext)))
            .collect();
    }

    pub fn new(
        startup_args: Vec<String>,
        incoming: Option<std::sync::mpsc::Receiver<Vec<PathBuf>>>,
    ) -> Self {
        let config = Config::load();
        let initial_thumb_size = config.thumbnail_size;
        let system_dark = detect_system_dark();
        let theme = Theme::from_mode(config.theme, config.palette, system_dark);
        let saved_config = toml::to_string(&config).unwrap_or_default();
        let current_dir = config
            .last_directory
            .clone()
            .filter(|p| p.is_dir())
            .unwrap_or_else(|| dirs::picture_dir().unwrap_or_else(|| PathBuf::from(".")));
        let files = browser::scan_directory(
            &current_dir,
            config.recursive,
            config.sort_key,
            config.sort_desc,
        );
        let index = if files.is_empty() { None } else { Some(0) };
        let mut app = Self {
            config,
            theme,
            cache: ImageCache::new(),
            textures: TextureCache::new(),
            files,
            current_dir,
            index,
            viewer: ViewerState::default(),
            slideshow: false,
            slideshow_timer: 0.0,
            toast: None,
            show_delete_confirm: false,
            rename_state: None,
            export_state: None,
            show_shortcuts: false,
            show_palette_menu: false,
            show_settings: false,
            show_extra_assoc: false,
            assoc_state: Vec::new(),
            filter_text: String::new(),
            favorites_only: false,
            grid_thumb_size: initial_thumb_size,
            saved_config,
            save_state: 0,
            pending_scroll_to: None,
            fonts_ready: false,
            meta_cache: None,
            hist_cache: None,
            want_fullscreen: false,
            fullscreen: false,
            system_dark,
            incoming,
        };
        // 文件关联双击图片时 Windows 会把路径作为命令行参数传入
        let initial: Vec<PathBuf> = startup_args.into_iter().map(PathBuf::from).collect();
        if !initial.is_empty() {
            app.open_paths(initial);
        }
        app
    }

    fn notify(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some((msg.into(), 3.6, is_error));
    }

    fn current_file(&self) -> Option<&MediaFile> {
        self.index.and_then(|i| self.files.get(i))
    }

    fn select_index(&mut self, idx: usize) {
        if idx >= self.files.len() {
            return;
        }
        self.index = Some(idx);
        self.viewer.reset_all();
        self.slideshow_timer = 0.0;
        self.pending_scroll_to = Some(idx);
        self.prefetch_neighbors();
    }

    fn prefetch_neighbors(&mut self) {
        let Some(idx) = self.index else { return };
        for step in [-1isize, 1isize, 2isize] {
            let i = idx as isize + step;
            if i >= 0 && (i as usize) < self.files.len() {
                self.cache.request_full(&self.files[i as usize].path);
            }
        }
    }

    fn step(&mut self, delta: isize) {
        if self.files.is_empty() {
            return;
        }
        let Some(idx) = self.index else {
            self.select_index(0);
            return;
        };
        let count = self.files.len() as isize;
        let next = (idx as isize + delta).rem_euclid(count) as usize;
        self.select_index(next);
    }

    fn open_directory(&mut self, dir: PathBuf) {
        if !dir.is_dir() {
            self.notify(format!("目录不存在: {}", dir.display()), true);
            return;
        }
        self.current_dir = dir.clone();
        self.config.last_directory = Some(dir.clone());
        self.config.add_recent_dir(dir);
        self.refresh_files();
        self.index = if self.files.is_empty() { None } else { Some(0) };
        self.viewer.reset_all();
        self.textures.clear();
        self.slideshow = false;
        self.save_config();
    }

    fn refresh_files(&mut self) {
        let keep = self.current_file().map(|f| f.path.clone());
        self.files = browser::scan_directory(
            &self.current_dir,
            self.config.recursive,
            self.config.sort_key,
            self.config.sort_desc,
        );
        self.index = keep
            .and_then(|p| self.files.iter().position(|f| f.path == p))
            .or_else(|| if self.files.is_empty() { None } else { Some(0) });
    }

    fn open_paths(&mut self, mut paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if paths.len() == 1 && paths[0].is_dir() {
            self.open_directory(paths.remove(0));
            return;
        }
        let images: Vec<PathBuf> = paths
            .into_iter()
            .filter(|p| browser::is_supported(p))
            .collect();
        if images.is_empty() {
            self.notify("未找到受支持的图片文件", true);
            return;
        }
        if images.len() == 1 {
            let (dir, files, idx) = browser::open_target(
                images[0].clone(),
                self.config.recursive,
                self.config.sort_key,
                self.config.sort_desc,
            );
            self.current_dir = dir.clone();
            self.files = files;
            self.index = idx;
            self.config.last_directory = Some(dir.clone());
            self.config.add_recent_dir(dir);
        } else {
            let mut files: Vec<MediaFile> = images
                .iter()
                .filter_map(|p| MediaFile::from_path(p.clone()))
                .collect();
            browser::sort_files(&mut files, self.config.sort_key, self.config.sort_desc);
            self.files = files;
            self.index = Some(0);
        }
        self.viewer.reset_all();
        self.textures.clear();
        self.slideshow = false;
        self.save_config();
    }

    fn pick_files(&mut self) {
        if let Some(files) = dialog::pick_image_files(self.config.last_directory.as_deref()) {
            self.open_paths(files);
        }
    }

    fn pick_folder(&mut self) {
        if let Some(dir) = dialog::pick_folder(self.config.last_directory.as_deref()) {
            self.open_directory(dir);
        }
    }

    fn save_config(&mut self) {
        let snapshot = toml::to_string(&self.config).ok();
        match self.config.save() {
            Ok(path) => {
                if let Some(text) = snapshot {
                    self.saved_config = text;
                }
                let state = if Config::is_portable_path(&path) {
                    1
                } else {
                    0
                };
                if state != self.save_state {
                    self.save_state = state;
                    if state == 1 {
                        self.notify("用户配置目录受限，设置已保存到程序目录", false);
                    }
                }
            }
            Err(e) => {
                if self.save_state != 2 {
                    self.save_state = 2;
                    self.notify(format!("设置保存失败：{e}"), true);
                }
            }
        }
    }

    /// eframe 退出时直接 `std::process::exit(0)`，不会执行 `Drop`；
    /// 因此在每帧逻辑末尾比对配置快照，任何改动立即落盘。
    fn sync_config(&mut self) {
        if let Ok(text) = toml::to_string(&self.config) {
            if text != self.saved_config {
                self.save_config();
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &Context) {
        let mut open_files = false;
        let mut open_folder = false;
        let mut prev = false;
        let mut next = false;
        let mut zoom_in = false;
        let mut zoom_out = false;
        let mut fit = false;
        let mut actual = false;
        let mut rot_cw = false;
        let mut rot_ccw = false;
        let mut flip_h = false;
        let mut flip_v = false;
        let mut slideshow = false;
        let mut fullscreen = false;
        let mut favorite = false;
        let mut delete = false;
        let mut copy_image = false;
        let mut copy_path = false;
        let mut reveal = false;
        let mut rename = false;
        let mut toggle_sidebar = false;
        let mut toggle_info = false;
        let mut toggle_grid = false;
        let mut toggle_theme = false;
        let mut next_palette = false;
        let mut toggle_checker = false;
        let mut shortcuts = false;
        let mut settings = false;
        let mut esc = false;
        let mut enter = false;

        ctx.input(|i| {
            let ctrl =
                i.modifiers.contains(Modifiers::CTRL) || i.modifiers.contains(Modifiers::COMMAND);
            if i.key_pressed(Key::O) && ctrl {
                open_files = true;
            }
            if i.key_pressed(Key::O) && i.modifiers.contains(Modifiers::SHIFT) && ctrl {
                open_folder = true;
            }
            if i.key_pressed(Key::ArrowLeft)
                || i.key_pressed(Key::PageUp)
                || i.key_pressed(Key::Comma)
            {
                prev = true;
            }
            if i.key_pressed(Key::ArrowRight)
                || i.key_pressed(Key::PageDown)
                || i.key_pressed(Key::Period)
            {
                next = true;
            }
            if i.key_pressed(Key::Equals) || i.key_pressed(Key::Plus) {
                zoom_in = true;
            }
            if i.key_pressed(Key::Minus) {
                zoom_out = true;
            }
            if i.key_pressed(Key::Num0) {
                fit = true;
            }
            if i.key_pressed(Key::Num1) {
                actual = true;
            }
            if i.key_pressed(Key::R) && i.modifiers.contains(Modifiers::SHIFT) {
                rot_ccw = true;
            }
            if i.key_pressed(Key::R) {
                rot_cw = true;
            }
            if i.key_pressed(Key::H) {
                flip_h = true;
            }
            if i.key_pressed(Key::V) {
                flip_v = true;
            }
            if i.key_pressed(Key::Space) {
                slideshow = true;
            }
            if i.key_pressed(Key::F11) {
                fullscreen = true;
            }
            if i.key_pressed(Key::F) && ctrl {
                favorite = true;
            }
            if i.key_pressed(Key::Delete) {
                delete = true;
            }
            if i.key_pressed(Key::C) && ctrl && i.modifiers.contains(Modifiers::SHIFT) {
                copy_image = true;
            }
            if i.key_pressed(Key::C) && ctrl {
                copy_path = true;
            }
            if i.key_pressed(Key::E) && ctrl {
                reveal = true;
            }
            if i.key_pressed(Key::F2) {
                rename = true;
            }
            if i.key_pressed(Key::B) && ctrl {
                toggle_sidebar = true;
            }
            if i.key_pressed(Key::I) && ctrl {
                toggle_info = true;
            }
            if i.key_pressed(Key::G) && ctrl {
                toggle_grid = true;
            }
            if i.key_pressed(Key::T) && ctrl {
                toggle_theme = true;
            }
            if i.key_pressed(Key::P)
                && i.modifiers.is_none()
                && ctx.memory(|m| m.focused().is_none())
            {
                next_palette = true;
            }
            if i.key_pressed(Key::K) {
                toggle_checker = true;
            }
            if i.key_pressed(Key::F1)
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Text(t) if t == "?"))
            {
                shortcuts = true;
            }
            if (i.key_pressed(Key::Comma) && ctrl) || i.key_pressed(Key::F10) {
                settings = true;
            }
            if i.key_pressed(Key::Escape) {
                esc = true;
            }
            if i.key_pressed(Key::Enter) {
                enter = true;
            }
        });

        if open_files {
            self.pick_files();
        }
        if open_folder {
            self.pick_folder();
        }
        if prev {
            self.step(-1);
        }
        if next {
            self.step(1);
        }
        if fit {
            self.viewer.set_fit();
        }
        if actual {
            let (w, h) = self.current_dims().unwrap_or((1, 1));
            let avail = self.viewer_available_size(ctx);
            self.viewer.set_actual_size(avail, w as f32, h as f32);
        }
        if zoom_in || zoom_out {
            let factor = if zoom_in { 1.25 } else { 0.8 };
            let avail = self.viewer_available_size(ctx);
            let (w, h) = self.current_dims().unwrap_or((1, 1));
            self.viewer
                .zoom_by(factor, vec2(0.0, 0.0), avail, w as f32, h as f32);
        }
        if rot_cw {
            self.viewer.rotation = (self.viewer.rotation + 1) % 4;
        }
        if rot_ccw {
            self.viewer.rotation = (self.viewer.rotation + 3) % 4;
        }
        if flip_h {
            self.viewer.flip_h = !self.viewer.flip_h;
        }
        if flip_v {
            self.viewer.flip_v = !self.viewer.flip_v;
        }
        if slideshow && !self.files.is_empty() {
            self.slideshow = !self.slideshow;
            self.slideshow_timer = 0.0;
            if self.config.view_mode == ViewMode::Grid {
                self.config.view_mode = ViewMode::Single;
            }
        }
        if fullscreen {
            self.want_fullscreen = true;
        }
        if favorite {
            self.toggle_current_favorite();
        }
        if delete {
            self.show_delete_confirm = true;
        }
        if copy_image {
            self.copy_current_image();
        }
        if copy_path {
            self.copy_current_path();
        }
        if reveal {
            self.reveal_current();
        }
        if rename {
            if let Some(f) = self.current_file() {
                self.rename_state = Some((self.index.unwrap(), f.name.clone()));
            }
        }
        if toggle_sidebar {
            self.config.show_sidebar = !self.config.show_sidebar;
            self.save_config();
        }
        if toggle_info {
            self.config.show_info_panel = !self.config.show_info_panel;
            self.save_config();
        }
        if toggle_grid {
            self.config.view_mode = match self.config.view_mode {
                ViewMode::Single => ViewMode::Grid,
                ViewMode::Grid => ViewMode::Single,
            };
            self.save_config();
        }
        if toggle_theme {
            self.config.theme = match self.config.theme {
                ThemeMode::Dark => ThemeMode::Light,
                _ => ThemeMode::Dark,
            };
            self.theme = Theme::from_mode(self.config.theme, self.config.palette, true);
            self.theme.apply(ctx);
            self.save_config();
        }
        if next_palette && self.rename_state.is_none() && self.export_state.is_none() {
            self.config.palette = self.config.palette.next();
            self.notify(
                format!(
                    "配色：{} · {}",
                    self.config.palette.code(),
                    self.config.palette.name()
                ),
                false,
            );
            self.save_config();
        }
        if toggle_checker {
            self.viewer.checkerboard = !self.viewer.checkerboard;
        }
        if shortcuts {
            self.show_shortcuts = true;
        }
        if settings {
            self.show_settings = !self.show_settings;
            self.show_palette_menu = false;
            if self.show_settings {
                self.refresh_assoc_state();
            }
        }
        if esc {
            self.show_delete_confirm = false;
            self.rename_state = None;
            self.export_state = None;
            self.show_shortcuts = false;
            self.show_palette_menu = false;
            self.show_settings = false;
            if self.slideshow {
                self.slideshow = false;
            }
        }
        let _ = enter; // handled by dialogs
    }

    fn viewer_available_size(&self, ctx: &Context) -> egui::Vec2 {
        let screen = ctx.viewport_rect().size();
        let toolbar = 48.0;
        let status = if self.config.show_status_bar {
            28.0
        } else {
            0.0
        };
        let left = if self.config.show_sidebar { 240.0 } else { 0.0 };
        let right = if self.config.show_info_panel {
            276.0
        } else {
            0.0
        };
        vec2(
            (screen.x - left - right - 16.0).max(100.0),
            (screen.y - toolbar - status - 16.0).max(100.0),
        )
    }

    fn current_dims(&self) -> Option<(u32, u32)> {
        let path = &self.current_file()?.path;
        self.cache.full(path).map(|d| (d.width, d.height))
    }

    fn toggle_current_favorite(&mut self) {
        let Some(path) = self.current_file().map(|f| f.path.clone()) else {
            return;
        };
        let added = self.config.toggle_favorite(&path);
        self.notify(
            if added {
                "已加入收藏"
            } else {
                "已取消收藏"
            },
            false,
        );
        self.save_config();
    }

    fn copy_current_path(&mut self) {
        let Some(path) = self
            .current_file()
            .map(|f| f.path.to_string_lossy().into_owned())
        else {
            return;
        };
        match util::copy_text_to_clipboard(&path) {
            Ok(()) => self.notify("已复制文件路径", false),
            Err(e) => self.notify(e, true),
        }
    }

    fn copy_current_image(&mut self) {
        let Some(path) = self.current_file().map(|f| f.path.clone()) else {
            return;
        };
        let Some(decoded) = self.cache.full(&path) else {
            return;
        };
        let frame = &decoded.frames[self
            .viewer
            .frame_index
            .min(decoded.frames.len().saturating_sub(1))];
        match util::copy_image_to_clipboard(&frame.rgba) {
            Ok(()) => self.notify("已复制图片到剪贴板", false),
            Err(e) => self.notify(e, true),
        }
    }

    fn reveal_current(&mut self) {
        let Some(path) = self.current_file().map(|f| f.path.clone()) else {
            return;
        };
        match util::reveal_in_explorer(&path) {
            Ok(()) => self.notify("已在资源管理器中定位", false),
            Err(e) => self.notify(e, true),
        }
    }

    fn delete_current(&mut self) {
        self.show_delete_confirm = false;
        let Some(path) = self.current_file().map(|f| f.path.clone()) else {
            return;
        };
        match util::move_to_trash(&path) {
            Ok(()) => {
                self.cache.invalidate(&path);
                self.textures.clear();
                self.config.favorites.retain(|p| p != &path);
                self.notify("已移至回收站", false);
                self.refresh_files();
                if self.files.is_empty() {
                    self.index = None;
                } else if let Some(i) = self.index {
                    self.index = Some(i.min(self.files.len() - 1));
                }
                self.viewer.reset_all();
            }
            Err(e) => self.notify(e, true),
        }
    }

    fn confirm_rename(&mut self) {
        let Some((idx, new_name)) = self.rename_state.take() else {
            return;
        };
        let Some(file) = self.files.get(idx) else {
            return;
        };
        let new_name = new_name.trim();
        if new_name.is_empty() || new_name == file.name || new_name.contains(['\\', '/', ':']) {
            self.notify("文件名无效或未变化", true);
            return;
        }
        let Some(parent) = file.path.parent() else {
            return;
        };
        let new_path = parent.join(new_name);
        if new_path.exists() {
            self.notify("同名文件已存在", true);
            return;
        }
        match std::fs::rename(&file.path, &new_path) {
            Ok(()) => {
                self.cache.invalidate(&file.path);
                self.textures.clear();
                self.config.favorites.retain(|p| p != &file.path);
                self.refresh_files();
                self.notify("重命名成功", false);
            }
            Err(e) => self.notify(format!("重命名失败: {e}"), true),
        }
    }

    fn confirm_export(&mut self) {
        let Some((idx, format, quality)) = self.export_state.take() else {
            return;
        };
        let Some(file) = self.files.get(idx).cloned() else {
            return;
        };
        let Some(decoded) = self.cache.full(&file.path) else {
            return;
        };
        let frame = &decoded.frames[self
            .viewer
            .frame_index
            .min(decoded.frames.len().saturating_sub(1))];
        let stem = file.path.file_stem().unwrap_or_default().to_string_lossy();
        if let Some(target) = dialog::save_image_file(
            self.config.last_directory.as_deref(),
            &format!("{stem}.{format}"),
            &format,
        ) {
            match util::save_image(&frame.rgba, &target, quality) {
                Ok(()) => self.notify(
                    format!(
                        "已导出到 {}",
                        target.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    false,
                ),
                Err(e) => self.notify(e, true),
            }
        }
    }

    fn draw_toolbar(&mut self, ctx: &Context, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        egui::Panel::top("toolbar")
            .exact_size(56.0)
            .frame(
                egui::Frame::new()
                    .fill(theme.surface)
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .stroke(egui::Stroke::new(1.0, theme.border.gamma_multiply(0.75))),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.horizontal_centered(|ui| {
                    // Brand mark: a viewfinder glyph + plain wordmark, no decorative subtitle.
                    let (mark_area, _) =
                        ui.allocate_exact_size(vec2(28.0, 32.0), egui::Sense::hover());
                    let mark_rect =
                        egui::Rect::from_center_size(mark_area.center(), vec2(22.0, 22.0));
                    icons::paint(ui.painter(), Icon::Brand, mark_rect, theme.primary);
                    ui.label(
                        egui::RichText::new("简单图片浏览器")
                            .size(15.0)
                            .strong()
                            .color(theme.text),
                    );
                    ui.add_space(8.0);
                    ui.separator();

                    if icons::action_button(
                        ui,
                        Some(Icon::Image),
                        Some("打开图片"),
                        "打开图片文件 (Ctrl+O)",
                        false,
                        &theme,
                        32.0,
                    ) {
                        self.pick_files();
                    }
                    if icons::action_button(
                        ui,
                        Some(Icon::Folder),
                        Some("文件夹"),
                        "打开文件夹 (Ctrl+Shift+O)",
                        false,
                        &theme,
                        32.0,
                    ) {
                        self.pick_folder();
                    }
                    ui.separator();

                    let idx_text = match self.index {
                        Some(i) => format!("{} / {}", i + 1, self.files.len()),
                        None => "0 / 0".into(),
                    };
                    ui.label(egui::RichText::new(idx_text).size(12.0).color(theme.muted));
                    if icons::icon_button(ui, Icon::ChevronLeft, "上一张 (←)", false, &theme) {
                        self.step(-1);
                    }
                    if icons::icon_button(ui, Icon::ChevronRight, "下一张 (→)", false, &theme)
                    {
                        self.step(1);
                    }
                    ui.separator();

                    let is_grid = self.config.view_mode == ViewMode::Grid;
                    if icons::action_button(
                        ui,
                        Some(Icon::Grid),
                        Some("网格"),
                        "切换缩略图网格 (Ctrl+G)",
                        is_grid,
                        &theme,
                        32.0,
                    ) {
                        self.config.view_mode = if is_grid {
                            ViewMode::Single
                        } else {
                            ViewMode::Grid
                        };
                        self.save_config();
                    }
                    if icons::action_button(
                        ui,
                        Some(Icon::Fit),
                        Some("适应"),
                        "适应窗口 (0)",
                        self.viewer.fit_mode == FitMode::Fit,
                        &theme,
                        32.0,
                    ) {
                        self.viewer.set_fit();
                    }
                    if icons::action_button(
                        ui,
                        None,
                        Some("1:1"),
                        "实际像素大小 (1)",
                        self.viewer.fit_mode == FitMode::Actual,
                        &theme,
                        32.0,
                    ) {
                        let (w, h) = self.current_dims().unwrap_or((1, 1));
                        let avail = self.viewer_available_size(ctx);
                        self.viewer.set_actual_size(avail, w as f32, h as f32);
                    }
                    ui.separator();
                    if icons::icon_button(
                        ui,
                        Icon::RotateCcw,
                        "逆时针旋转 90° (Shift+R)",
                        false,
                        &theme,
                    ) {
                        self.viewer.rotation = (self.viewer.rotation + 3) % 4;
                    }
                    if icons::icon_button(ui, Icon::RotateCw, "顺时针旋转 90° (R)", false, &theme)
                    {
                        self.viewer.rotation = (self.viewer.rotation + 1) % 4;
                    }
                    if icons::icon_button(
                        ui,
                        Icon::FlipH,
                        "水平翻转 (H)",
                        self.viewer.flip_h,
                        &theme,
                    ) {
                        self.viewer.flip_h = !self.viewer.flip_h;
                    }
                    if icons::icon_button(
                        ui,
                        Icon::FlipV,
                        "垂直翻转 (V)",
                        self.viewer.flip_v,
                        &theme,
                    ) {
                        self.viewer.flip_v = !self.viewer.flip_v;
                    }
                    if icons::icon_button(
                        ui,
                        Icon::Checker,
                        "透明棋盘格 (K)",
                        self.viewer.checkerboard,
                        &theme,
                    ) {
                        self.viewer.checkerboard = !self.viewer.checkerboard;
                    }
                    ui.separator();

                    if icons::action_button(
                        ui,
                        Some(if self.slideshow {
                            Icon::Stop
                        } else {
                            Icon::Play
                        }),
                        Some(if self.slideshow { "停止" } else { "幻灯" }),
                        "幻灯片播放 (Space)",
                        self.slideshow,
                        &theme,
                        32.0,
                    ) {
                        self.slideshow = !self.slideshow;
                        self.slideshow_timer = 0.0;
                        if self.slideshow {
                            self.config.view_mode = ViewMode::Single;
                        }
                    }
                    let fav = self
                        .current_file()
                        .is_some_and(|f| self.config.is_favorite(&f.path));
                    if icons::icon_button(
                        ui,
                        Icon::Star { filled: fav },
                        "收藏 / 取消收藏 (Ctrl+F)",
                        fav,
                        &theme,
                    ) {
                        self.toggle_current_favorite();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let palette_tip = format!(
                            "8 套色彩方案 (P) · 当前：{} {}",
                            theme.palette.code(),
                            theme.palette.name()
                        );
                        if icons::icon_button(
                            ui,
                            Icon::Palette,
                            &palette_tip,
                            self.show_palette_menu,
                            &theme,
                        ) {
                            self.show_palette_menu = !self.show_palette_menu;
                        }
                        if icons::icon_button(
                            ui,
                            Icon::Settings,
                            "设置与文件关联 (Ctrl+,)",
                            self.show_settings,
                            &theme,
                        ) {
                            self.show_settings = !self.show_settings;
                            self.show_palette_menu = false;
                            if self.show_settings {
                                self.refresh_assoc_state();
                            }
                        }
                        if icons::icon_button(ui, Icon::Help, "快捷键帮助 (F1)", false, &theme)
                        {
                            self.show_shortcuts = true;
                        }
                        if icons::icon_button(
                            ui,
                            Icon::Sidebar,
                            "侧边栏 (Ctrl+B)",
                            self.config.show_sidebar,
                            &theme,
                        ) {
                            self.config.show_sidebar = !self.config.show_sidebar;
                            self.save_config();
                        }
                        if icons::icon_button(
                            ui,
                            Icon::Info,
                            "信息面板 (Ctrl+I)",
                            self.config.show_info_panel,
                            &theme,
                        ) {
                            self.config.show_info_panel = !self.config.show_info_panel;
                            self.save_config();
                        }
                        if icons::icon_button(ui, Icon::Fullscreen, "全屏 (F11)", false, &theme) {
                            self.want_fullscreen = true;
                        }
                        if icons::icon_button(
                            ui,
                            if theme.dark { Icon::Sun } else { Icon::Moon },
                            "深色 / 浅色主题 (Ctrl+T)",
                            false,
                            &theme,
                        ) {
                            self.config.theme = if theme.dark {
                                ThemeMode::Light
                            } else {
                                ThemeMode::Dark
                            };
                            self.save_config();
                        }
                    });
                });
            });
    }

    fn draw_sidebar(&mut self, ctx: &Context, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        egui::Panel::left("sidebar")
            .default_size(248.0)
            .min_size(200.0)
            .max_size(380.0)
            .resizable(true)
            .frame(
                egui::Frame::new()
                    .fill(theme.surface)
                    .inner_margin(egui::Margin::same(12))
                    .stroke(egui::Stroke::new(1.0, theme.border.gamma_multiply(0.75))),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("目录与文件").size(14.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icons::icon_button(ui, Icon::Ellipsis, "打开文件夹", false, &theme)
                        {
                            self.pick_folder();
                        }
                    });
                });
                let dir_label = short_path(&self.current_dir);
                ui.label(
                    egui::RichText::new(truncate_str(&dir_label, 42))
                        .size(11.0)
                        .color(theme.muted),
                );
                ui.add_space(12.0);

                // Quick access: favorites & recent directories
                ui.horizontal(|ui| {
                    let fav_active = self.favorites_only;
                    if icons::small_action(
                        ui,
                        Some(Icon::Star { filled: fav_active }),
                        "仅看收藏",
                        "仅显示收藏的图片",
                        fav_active,
                        &theme,
                    ) {
                        self.favorites_only = !self.favorites_only;
                    }
                    if self.favorites_only {
                        ui.label(
                            egui::RichText::new(format!("{}", self.config.favorites.len()))
                                .size(11.0)
                                .color(theme.accent),
                        );
                    }
                });
                if !self.config.recent_directories.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new("最近目录")
                            .size(11.0)
                            .color(theme.muted),
                    );
                    for dir in self
                        .config
                        .recent_directories
                        .iter()
                        .take(5)
                        .cloned()
                        .collect::<Vec<_>>()
                    {
                        let name = dir
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(dir.to_str().unwrap_or(""));
                        let row = ui.add(
                            egui::Button::new(
                                egui::RichText::new(format!("   {}", truncate_str(name, 22)))
                                    .size(12.0),
                            )
                            .frame(false)
                            .corner_radius(6.0),
                        );
                        let arrow = egui::Rect::from_min_size(
                            row.rect.min + vec2(2.0, (row.rect.height() - 12.0) / 2.0),
                            vec2(12.0, 12.0),
                        );
                        icons::paint(ui.painter(), Icon::ChevronRight, arrow, theme.muted);
                        if row.clicked() {
                            self.open_directory(dir);
                        }
                    }
                }
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    let (icon_area, _) =
                        ui.allocate_exact_size(vec2(16.0, 28.0), egui::Sense::hover());
                    icons::paint(
                        ui.painter(),
                        Icon::Search,
                        egui::Rect::from_center_size(icon_area.center(), vec2(14.0, 14.0)),
                        theme.muted,
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.filter_text)
                            .hint_text("筛选文件名…")
                            .font(egui::FontId::proportional(12.0))
                            .desired_width(f32::INFINITY),
                    );
                });
                ui.horizontal(|ui| {
                    let sort_label = match self.config.sort_key {
                        SortKey::Name => "名称",
                        SortKey::Modified => "时间",
                        SortKey::Size => "大小",
                        SortKey::Type => "类型",
                    };
                    if icons::small_action(
                        ui,
                        Some(if self.config.sort_desc {
                            Icon::ArrowDown
                        } else {
                            Icon::ArrowUp
                        }),
                        sort_label,
                        "切换排序方式",
                        false,
                        &theme,
                    ) {
                        self.config.sort_key = match self.config.sort_key {
                            SortKey::Name => SortKey::Modified,
                            SortKey::Modified => SortKey::Size,
                            SortKey::Size => SortKey::Type,
                            SortKey::Type => SortKey::Name,
                        };
                        self.config.sort_desc = false;
                        self.refresh_files();
                        self.save_config();
                    }
                    if icons::small_action(
                        ui,
                        Some(Icon::Check {
                            checked: self.config.recursive,
                        }),
                        "递归",
                        "包含子目录中的图片",
                        self.config.recursive,
                        &theme,
                    ) {
                        self.config.recursive = !self.config.recursive;
                        self.refresh_files();
                        self.save_config();
                    }
                });
                ui.add_space(8.0);
                ui.separator();

                let filter = self.filter_text.to_lowercase();
                let entries: Vec<(usize, MediaFile)> = self
                    .files
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| {
                        (filter.is_empty() || f.name.to_lowercase().contains(&filter))
                            && (!self.favorites_only || self.config.is_favorite(&f.path))
                    })
                    .map(|(i, f)| (i, f.clone()))
                    .collect();

                ui.label(
                    egui::RichText::new(format!("{} 张图片", entries.len()))
                        .size(11.0)
                        .color(theme.muted),
                );
                let scroll = egui::ScrollArea::vertical().auto_shrink([false, false]);
                scroll.show(ui, |ui| {
                    for (idx, file) in entries {
                        let selected = self.index == Some(idx);
                        let (row_rect, row_resp) = ui.allocate_exact_size(
                            vec2(ui.available_width(), 48.0),
                            egui::Sense::click(),
                        );
                        let bg = if selected {
                            theme
                                .primary
                                .gamma_multiply(if theme.dark { 0.22 } else { 0.14 })
                        } else if row_resp.hovered() {
                            theme.elevated
                        } else {
                            egui::Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(row_rect, 8.0, bg);
                        if selected {
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(row_rect.min, vec2(3.0, 48.0)),
                                1.5,
                                theme.primary,
                            );
                        }
                        let thumb_rect = egui::Rect::from_min_max(
                            egui::pos2(row_rect.min.x + 8.0, row_rect.min.y + 6.0),
                            egui::pos2(row_rect.min.x + 44.0, row_rect.min.y + 42.0),
                        );
                        let ts = 40;
                        self.cache.request_thumb(&file.path, ts);
                        if let Some(thumb) = self.cache.thumb(&file.path, ts) {
                            let key = format!("s:{}:{}", file.path.display(), ts);
                            let tex = self.textures.get_or_create(ctx, &key, || (*thumb).clone());
                            paint_thumb(ui, &tex, thumb_rect);
                        } else {
                            ui.painter().rect_filled(thumb_rect, 6.0, theme.elevated);
                        }
                        ui.painter().text(
                            row_rect.min + vec2(52.0, 9.0),
                            egui::Align2::LEFT_TOP,
                            truncate_str(&file.name, 24),
                            egui::FontId::proportional(12.0),
                            theme.text,
                        );
                        ui.painter().text(
                            row_rect.min + vec2(52.0, 28.0),
                            egui::Align2::LEFT_TOP,
                            format!(
                                "{} · {}",
                                file.ext.to_uppercase(),
                                metadata::format_bytes(file.size)
                            ),
                            egui::FontId::proportional(11.0),
                            theme.muted,
                        );
                        if self.config.is_favorite(&file.path) {
                            let star = egui::Rect::from_min_size(
                                egui::pos2(row_rect.max.x - 20.0, row_rect.min.y + 18.0),
                                vec2(12.0, 12.0),
                            );
                            icons::paint(
                                ui.painter(),
                                Icon::Star { filled: true },
                                star,
                                theme.pop,
                            );
                        }
                        if row_resp.clicked() {
                            self.select_index(idx);
                            self.config.view_mode = ViewMode::Single;
                        }
                        if self.pending_scroll_to == Some(idx) {
                            row_resp.scroll_to_me(Some(egui::Align::Center));
                            self.pending_scroll_to = None;
                        }
                    }
                });
            });
    }

    fn draw_info_panel(&mut self, _ctx: &Context, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        egui::Panel::right("info_panel")
            .default_size(284.0)
            .min_size(232.0)
            .max_size(400.0)
            .resizable(true)
            .frame(
                egui::Frame::new()
                    .fill(theme.surface)
                    .inner_margin(egui::Margin::same(12))
                    .stroke(egui::Stroke::new(1.0, theme.border.gamma_multiply(0.75))),
            )
            .show(ui, |ui| {
                ui.label(egui::RichText::new("图片信息").size(14.0).strong());
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                let Some(file) = self.current_file().cloned() else {
                    ui.label(
                        egui::RichText::new("未选择图片")
                            .size(11.0)
                            .color(theme.muted),
                    );
                    return;
                };
                let dims = self.cache.full(&file.path).map(|d| (d.width, d.height));
                let need_refresh = self
                    .meta_cache
                    .as_ref()
                    .is_none_or(|(p, d, _)| p != &file.path || *d != dims);
                if need_refresh {
                    let m = metadata::collect(&file.path, dims);
                    self.meta_cache = Some((file.path.clone(), dims, m));
                }
                let meta = self
                    .meta_cache
                    .as_ref()
                    .map(|(_, _, m)| m.clone())
                    .unwrap_or_default();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, (k, v)) in meta.entries.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(k).size(11.0).color(theme.muted))
                                .on_hover_cursor(egui::CursorIcon::Default);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(egui::RichText::new(truncate_str(v, 30)).size(12.0));
                                },
                            );
                        });
                        if i + 1 < meta.entries.len() {
                            ui.add_space(2.0);
                            ui.painter().line_segment(
                                [
                                    ui.cursor().min,
                                    egui::pos2(
                                        ui.cursor().min.x + ui.available_width(),
                                        ui.cursor().min.y,
                                    ),
                                ],
                                egui::Stroke::new(1.0, theme.border.gamma_multiply(0.55)),
                            );
                            ui.add_space(2.0);
                        }
                    }

                    if let Some(decoded) = self.cache.full(&file.path) {
                        let fidx = self
                            .viewer
                            .frame_index
                            .min(decoded.frames.len().saturating_sub(1));
                        let need_hist = self
                            .hist_cache
                            .as_ref()
                            .is_none_or(|(p, f, _)| p != &file.path || *f != fidx);
                        if need_hist {
                            let h = Histogram::compute(&decoded.frames[fidx].rgba);
                            self.hist_cache = Some((file.path.clone(), fidx, h));
                        }
                        if let Some((_, _, h)) = &self.hist_cache {
                            ui.add_space(16.0);
                            ui.label(
                                egui::RichText::new("RGB 直方图")
                                    .size(11.0)
                                    .color(theme.muted),
                            );
                            ui.add_space(4.0);
                            let (card, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 104.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(card, 8.0, theme.elevated);
                            ui.painter().rect_stroke(
                                card,
                                8.0,
                                egui::Stroke::new(1.0, theme.border),
                                egui::StrokeKind::Inside,
                            );
                            h.paint_in(
                                ui.painter(),
                                card.shrink(8.0),
                                (theme.hist_r, theme.hist_g, theme.hist_b),
                                theme.elevated,
                            );
                        }
                    }

                    ui.add_space(16.0);
                    ui.label(egui::RichText::new("操作").size(12.0).strong());
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if icons::small_action(
                            ui,
                            None,
                            "复制路径",
                            "复制完整文件路径 (Ctrl+C)",
                            false,
                            &theme,
                        ) {
                            self.copy_current_path();
                        }
                        if icons::small_action(
                            ui,
                            None,
                            "复制图像",
                            "复制图像到剪贴板 (Ctrl+Shift+C)",
                            false,
                            &theme,
                        ) {
                            self.copy_current_image();
                        }
                        if icons::small_action(
                            ui,
                            None,
                            "定位文件",
                            "在资源管理器中显示 (Ctrl+E)",
                            false,
                            &theme,
                        ) {
                            self.reveal_current();
                        }
                        if icons::small_action(ui, None, "另存为", "转换格式并导出", false, &theme)
                        {
                            self.export_state = Some((self.index.unwrap_or(0), "png".into(), 92));
                        }
                        if icons::small_action(ui, None, "重命名", "重命名文件 (F2)", false, &theme)
                        {
                            self.rename_state = Some((self.index.unwrap_or(0), file.name.clone()));
                        }
                        if icons::small_action(
                            ui,
                            None,
                            "移至回收站",
                            "可从回收站还原 (Delete)",
                            false,
                            &theme,
                        ) {
                            self.show_delete_confirm = true;
                        }
                    });
                });
            });
    }

    fn draw_central(&mut self, ctx: &Context, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme.bg))
            .show(ui, |ui| {
                if self.files.is_empty() || self.index.is_none() {
                    self.draw_empty_state(ui);
                    return;
                }
                match self.config.view_mode {
                    ViewMode::Grid => self.draw_grid(ctx, ui),
                    ViewMode::Single => self.draw_single(ctx, ui),
                }
            });
    }

    fn draw_empty_state(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        ui.vertical_centered(|ui| {
            ui.add_space(84.0);
            let (area, _) = ui.allocate_exact_size(vec2(96.0, 96.0), egui::Sense::hover());
            icons::paint(
                ui.painter(),
                Icon::Brand,
                area.shrink(12.0),
                theme.primary.gamma_multiply(0.85),
            );
            ui.add_space(20.0);
            ui.label(
                egui::RichText::new("把图片拖进来，或打开一个文件夹")
                    .size(18.0)
                    .strong(),
            );
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "支持 JPG · PNG · GIF 动画 · WebP · BMP · TIFF · ICO · TGA · QOI · EXR · HDR 等",
                )
                .size(12.0)
                .color(theme.muted),
            );
            ui.add_space(24.0);
            ui.horizontal(|ui| {
                let primary = egui::Button::new(
                    egui::RichText::new("打开图片")
                        .size(13.0)
                        .color(theme.on_primary),
                )
                .fill(theme.primary)
                .stroke(egui::Stroke::new(1.0, theme.primary))
                .corner_radius(8.0)
                .min_size(vec2(120.0, 40.0));
                if ui.add(primary).clicked() {
                    self.pick_files();
                }
                ui.add_space(8.0);
                if icons::action_button(
                    ui,
                    Some(Icon::Folder),
                    Some("打开文件夹"),
                    "",
                    false,
                    &theme,
                    40.0,
                ) {
                    self.pick_folder();
                }
            });
            ui.add_space(32.0);
            ui.label(
                egui::RichText::new(
                    "← / → 切换  ·  滚轮切图  ·  Ctrl+滚轮缩放  ·  空格幻灯片  ·  F1 快捷键",
                )
                .size(11.0)
                .color(theme.muted),
            );
        });
    }

    fn draw_grid(&mut self, ctx: &Context, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let ts = self.grid_thumb_size;
        let cell = ts as f32 + 28.0;
        let avail = ui.available_size();
        let cols = ((avail.x / cell).floor() as usize).clamp(1, 12);
        let rows = self.files.len().div_ceil(cols);
        let row_h = ts as f32 + 64.0;
        let pad = 12.0;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                for row in 0..rows {
                    ui.horizontal(|ui| {
                        ui.add_space(4.0);
                        for col in 0..cols {
                            let idx = row * cols + col;
                            if idx >= self.files.len() {
                                break;
                            }
                            let file = self.files[idx].clone();
                            let selected = self.index == Some(idx);
                            let (rect, resp) = ui.allocate_exact_size(
                                vec2(cell - 16.0, row_h),
                                egui::Sense::click(),
                            );
                            let hovered = resp.hovered();
                            let bg = if selected {
                                theme
                                    .primary
                                    .gamma_multiply(if theme.dark { 0.18 } else { 0.12 })
                            } else if hovered {
                                theme.elevated
                            } else {
                                theme.surface
                            };
                            ui.painter().rect_filled(rect, 12.0, bg);
                            ui.painter().rect_stroke(
                                rect,
                                12.0,
                                egui::Stroke::new(
                                    if selected { 2.0 } else { 1.0 },
                                    if selected || hovered {
                                        theme.primary
                                    } else {
                                        theme.border
                                    },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            let thumb_rect = egui::Rect::from_min_max(
                                egui::pos2(rect.min.x + pad, rect.min.y + pad),
                                egui::pos2(rect.max.x - pad, rect.min.y + pad + ts as f32),
                            );
                            ui.painter().rect_filled(thumb_rect, 8.0, theme.bg);
                            self.cache.request_thumb(&file.path, ts);
                            if let Some(thumb) = self.cache.thumb(&file.path, ts) {
                                let key = format!("g:{}:{}", file.path.display(), ts);
                                let tex =
                                    self.textures.get_or_create(ctx, &key, || (*thumb).clone());
                                paint_thumb(ui, &tex, thumb_rect);
                            }
                            if self.config.is_favorite(&file.path) {
                                let star = egui::Rect::from_min_size(
                                    egui::pos2(thumb_rect.max.x - 20.0, thumb_rect.min.y + 6.0),
                                    vec2(14.0, 14.0),
                                );
                                icons::paint(
                                    ui.painter(),
                                    Icon::Star { filled: true },
                                    star,
                                    theme.accent,
                                );
                            }
                            ui.painter().text(
                                rect.min + vec2(12.0, ts as f32 + 20.0),
                                egui::Align2::LEFT_TOP,
                                truncate_str(&file.name, (ts / 9).max(12) as usize),
                                egui::FontId::proportional(12.0),
                                theme.text,
                            );
                            ui.painter().text(
                                rect.min + vec2(12.0, ts as f32 + 40.0),
                                egui::Align2::LEFT_TOP,
                                format!(
                                    "{} · {}",
                                    file.ext.to_uppercase(),
                                    metadata::format_bytes(file.size)
                                ),
                                egui::FontId::proportional(11.0),
                                theme.muted,
                            );
                            if resp.clicked() {
                                self.select_index(idx);
                                self.config.view_mode = ViewMode::Single;
                            }
                        }
                    });
                }
            });
    }

    fn draw_single(&mut self, ctx: &Context, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let Some(file) = self.current_file().cloned() else {
            return;
        };
        let Some(decoded) = self.cache.full(&file.path).as_ref().cloned() else {
            if let Some(err) = self.cache.error(&file.path).map(|s| s.to_string()) {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        let (area, _) =
                            ui.allocate_exact_size(vec2(44.0, 44.0), egui::Sense::hover());
                        icons::paint(ui.painter(), Icon::Warning, area.shrink(8.0), theme.danger);
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("无法打开图片")
                                .size(16.0)
                                .strong()
                                .color(theme.danger),
                        );
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(truncate_str(&file.name, 60)).size(13.0));
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(err).size(11.0).color(theme.muted));
                    });
                });
            } else {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.add(egui::Spinner::new().size(28.0).color(theme.primary));
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("正在解码…")
                                .size(12.0)
                                .color(theme.muted),
                        );
                    });
                });
            }
            return;
        };

        // Animated frame advance
        if decoded.animated {
            let idx = self.viewer.frame_index.min(decoded.frames.len() - 1);
            let delay = decoded.frames[idx].delay;
            self.viewer.frame_elapsed += ctx.input(|i| i.stable_dt.min(0.1));
            if self.viewer.frame_elapsed >= delay.as_secs_f32() {
                self.viewer.frame_elapsed = 0.0;
                self.viewer.frame_index = (idx + 1) % decoded.frames.len();
            }
            ctx.request_repaint_after(delay.max(Duration::from_millis(30)));
        }
        let fidx = self
            .viewer
            .frame_index
            .min(decoded.frames.len().saturating_sub(1));
        let path_for_key = file.path.clone();
        let rot = self.viewer.rotation;
        let fh = self.viewer.flip_h;
        let fv = self.viewer.flip_v;
        let key = format!("f:{}:{rot}:{fh}:{fv}:{fidx}", path_for_key.display());
        let color_img = decoded.frames[fidx].rgba.clone();
        let texture = self.textures.get_or_create(ctx, &key, || {
            let base = to_color_image(&color_img);
            util::transform_color_image(&base, rot, fh, fv)
        });
        let size = texture.size();
        let overlay_open = self.show_settings
            || self.show_palette_menu
            || self.show_shortcuts
            || self.show_delete_confirm
            || self.rename_state.is_some()
            || self.export_state.is_some();
        let out = viewer::show(
            ctx,
            ui,
            &texture,
            size,
            &mut self.viewer,
            &self.theme,
            overlay_open,
        );
        if out.want_prev {
            self.step(-1);
        }
        if out.want_next {
            self.step(1);
        }
        if out.toggle_fit_actual {
            if self.viewer.fit_mode == FitMode::Fit {
                let avail = self.viewer_available_size(ctx);
                self.viewer
                    .set_actual_size(avail, size[0] as f32, size[1] as f32);
            } else {
                self.viewer.set_fit();
            }
        }
        if out.interacted && self.slideshow {
            self.slideshow_timer = 0.0;
        }
    }

    fn draw_status_bar(&mut self, ctx: &Context, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        egui::Panel::bottom("status")
            .exact_size(32.0)
            .frame(
                egui::Frame::new()
                    .fill(theme.surface)
                    .inner_margin(egui::Margin::symmetric(12, 6))
                    .stroke(egui::Stroke::new(1.0, theme.border.gamma_multiply(0.75))),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(file) = self.current_file() {
                        ui.label(
                            egui::RichText::new(truncate_str(&file.name, 48))
                                .size(12.0)
                                .strong(),
                        );
                        ui.separator();
                        let dims = self
                            .current_dims()
                            .map(|(w, h)| format!("{w} × {h}"))
                            .unwrap_or_else(|| "…".into());
                        ui.label(
                            egui::RichText::new(format!(
                                "{dims}  ·  {}  ·  {}",
                                file.ext.to_uppercase(),
                                metadata::format_bytes(file.size)
                            ))
                            .size(12.0)
                            .color(theme.muted),
                        );
                        if let Some(decoded) = self.cache.full(&file.path) {
                            if decoded.animated {
                                ui.label(
                                    egui::RichText::new(format!("GIF {} 帧", decoded.frames.len()))
                                        .size(12.0)
                                        .color(theme.accent),
                                );
                            }
                        }
                        let avail = self.viewer_available_size(ctx);
                        let (w, h) = self.current_dims().unwrap_or((1, 1));
                        let zoom = self.viewer.zoom_percent(avail, w as f32, h as f32);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.slideshow {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "幻灯片 {:.0}s",
                                        self.config.slideshow_interval_secs
                                    ))
                                    .size(12.0)
                                    .color(theme.accent),
                                );
                            }
                            ui.label(
                                egui::RichText::new(format!("{zoom:.0}%"))
                                    .size(12.0)
                                    .color(theme.muted),
                            );
                            ui.label(
                                egui::RichText::new(format!("旋转 {}°", self.viewer.rotation * 90))
                                    .size(12.0)
                                    .color(theme.muted),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} / {}",
                                    self.index.map(|i| i + 1).unwrap_or(0),
                                    self.files.len()
                                ))
                                .size(12.0)
                                .color(theme.muted),
                            );
                        });
                    } else {
                        ui.label(
                            egui::RichText::new("就绪  ·  拖入图片开始浏览")
                                .size(12.0)
                                .color(theme.muted),
                        );
                    }
                });
            });
    }

    fn draw_palette_menu(&mut self, ctx: &Context, theme: &Theme) {
        if !self.show_palette_menu {
            return;
        }
        let selected = self.config.palette;
        let mode = self.config.theme;
        let system_dark = self.system_dark;
        egui::Window::new("色彩方案")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .frame(dialog_frame(theme))
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("color-system · 八套灵感色卡，深浅双模式")
                        .size(11.0)
                        .color(theme.muted),
                );
                ui.add_space(8.0);
                for p in Palette::ALL {
                    let preview = Theme::from_mode(mode, p, system_dark);
                    let is_sel = p == selected;
                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(332.0, 44.0), egui::Sense::click());
                    let bg = if is_sel {
                        preview
                            .primary
                            .gamma_multiply(if preview.dark { 0.22 } else { 0.14 })
                    } else if resp.hovered() {
                        theme.elevated
                    } else {
                        theme.surface
                    };
                    ui.painter().rect_filled(rect, 8.0, bg);
                    ui.painter().rect_stroke(
                        rect,
                        8.0,
                        egui::Stroke::new(
                            1.0,
                            if is_sel {
                                preview.primary
                            } else {
                                theme.border
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    if is_sel {
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(
                                rect.min + vec2(0.0, 6.0),
                                vec2(3.0, rect.height() - 12.0),
                            ),
                            1.5,
                            preview.primary,
                        );
                    }
                    let mut x = rect.min.x + 12.0;
                    let sw = 18.0;
                    let sh = 16.0;
                    let sy = rect.center().y - sh / 2.0;
                    for color in [preview.bg, preview.surface, preview.primary, preview.pop] {
                        let sw_rect = egui::Rect::from_min_size(egui::pos2(x, sy), vec2(sw, sh));
                        ui.painter().rect_filled(sw_rect, 4.0, color);
                        ui.painter().rect_stroke(
                            sw_rect,
                            4.0,
                            egui::Stroke::new(1.0, theme.border),
                            egui::StrokeKind::Inside,
                        );
                        x += sw + 4.0;
                    }
                    x += 8.0;
                    ui.painter().text(
                        egui::pos2(x, rect.min.y + 9.0),
                        egui::Align2::LEFT_TOP,
                        format!("{}  {}", p.code(), p.name()),
                        egui::FontId::proportional(12.0),
                        if is_sel { preview.primary } else { theme.text },
                    );
                    ui.painter().text(
                        egui::pos2(x, rect.min.y + 26.0),
                        egui::Align2::LEFT_TOP,
                        p.mood(),
                        egui::FontId::proportional(10.0),
                        theme.muted,
                    );
                    if resp.clicked() {
                        self.config.palette = p;
                        self.save_config();
                        self.show_palette_menu = false;
                    }
                }
                ui.add_space(10.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("明暗模式")
                            .size(11.0)
                            .color(theme.muted),
                    );
                    for (m, label) in [
                        (ThemeMode::Dark, "深色"),
                        (ThemeMode::Light, "浅色"),
                        (ThemeMode::System, "跟随系统"),
                    ] {
                        if dialog_button(ui, label, mode == m, theme) {
                            self.config.theme = m;
                            self.save_config();
                        }
                    }
                });
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if dialog_button(ui, "关闭", true, theme) {
                        self.show_palette_menu = false;
                    }
                });
            });
    }

    fn draw_settings(&mut self, ctx: &Context, theme: &Theme) {
        if !self.show_settings {
            return;
        }
        let mode = self.config.theme;
        let selected = self.config.palette;
        let system_dark = self.system_dark;
        let assoc_map: HashMap<String, bool> = self.assoc_state.iter().cloned().collect();
        let assoc_count = assoc_map.values().filter(|v| **v).count();
        let exe_path = file_assoc::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "未知".into());
        let overrides = file_assoc::has_user_choice_overrides();
        let mut toggle_ext: Option<(String, bool)> = None;
        let mut all_action: Option<bool> = None;
        let mut open_default_apps = false;

        let viewport = ctx.viewport_rect();
        let win_w = (viewport.width() - 48.0).clamp(360.0, 560.0);
        let win_h = (viewport.height() - 48.0).clamp(380.0, 780.0);
        egui::Window::new("设置")
            .collapsible(false)
            .resizable(false)
            .fixed_size(vec2(win_w, win_h))
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .frame(dialog_frame(theme))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("外观、浏览偏好与 Windows 文件关联")
                        .size(11.0)
                        .color(theme.muted),
                );
                ui.add_space(6.0);

                // ── 外观 ──────────────────────────────────────────
                ui.label(egui::RichText::new("外观").size(13.0).strong());
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("8 套灵感色卡 · 按 P 快速轮换")
                        .size(11.0)
                        .color(theme.muted),
                );
                ui.add_space(6.0);
                for row in 0..4 {
                    ui.horizontal(|ui| {
                        for col in 0..2 {
                            let p = Palette::ALL[row + col * 4];
                            let preview = Theme::from_mode(mode, p, system_dark);
                            let is_sel = p == selected;
                            let (rect, resp) =
                                ui.allocate_exact_size(vec2(248.0, 34.0), egui::Sense::click());
                            let bg = if is_sel {
                                preview
                                    .primary
                                    .gamma_multiply(if preview.dark { 0.22 } else { 0.14 })
                            } else if resp.hovered() {
                                theme.elevated
                            } else {
                                theme.surface
                            };
                            ui.painter().rect_filled(rect, 8.0, bg);
                            ui.painter().rect_stroke(
                                rect,
                                8.0,
                                egui::Stroke::new(
                                    1.0,
                                    if is_sel { preview.primary } else { theme.border },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            let mut x = rect.min.x + 10.0;
                            for color in [preview.bg, preview.surface, preview.primary, preview.pop]
                            {
                                let sw = egui::Rect::from_min_size(
                                    egui::pos2(x, rect.center().y - 7.0),
                                    vec2(14.0, 14.0),
                                );
                                ui.painter().rect_filled(sw, 3.0, color);
                                ui.painter().rect_stroke(
                                    sw,
                                    3.0,
                                    egui::Stroke::new(1.0, theme.border),
                                    egui::StrokeKind::Inside,
                                );
                                x += 17.0;
                            }
                            ui.painter().text(
                                egui::pos2(x + 6.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{} {}", p.code(), p.name()),
                                egui::FontId::proportional(12.0),
                                if is_sel { preview.primary } else { theme.text },
                            );
                            if resp.clicked() {
                                self.config.palette = p;
                                self.save_config();
                            }
                        }
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("明暗模式")
                            .size(11.0)
                            .color(theme.muted),
                    );
                    for (m, label) in [
                        (ThemeMode::Dark, "深色"),
                        (ThemeMode::Light, "浅色"),
                        (ThemeMode::System, "跟随系统"),
                    ] {
                        if dialog_button(ui, label, mode == m, theme) {
                            self.config.theme = m;
                            self.save_config();
                        }
                    }
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("缩略图")
                            .size(11.0)
                            .color(theme.muted),
                    );
                    if ui
                        .add(
                            egui::Slider::new(&mut self.grid_thumb_size, 96..=320)
                                .show_value(false)
                                .step_by(4.0),
                        )
                        .changed()
                    {
                        self.config.thumbnail_size = self.grid_thumb_size;
                        self.save_config();
                    }
                });
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(10.0);

                // ── 浏览 ──────────────────────────────────────────
                ui.label(egui::RichText::new("浏览").size(13.0).strong());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("幻灯片间隔")
                            .size(11.0)
                            .color(theme.muted),
                    );
                    if ui
                        .add(
                            egui::Slider::new(&mut self.config.slideshow_interval_secs, 1.0..=10.0)
                                .suffix(" 秒"),
                        )
                        .changed()
                    {
                        self.save_config();
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if icons::small_action(
                        ui,
                        Some(Icon::Check {
                            checked: self.config.show_sidebar,
                        }),
                        "显示侧边栏",
                        "",
                        self.config.show_sidebar,
                        theme,
                    ) {
                        self.config.show_sidebar = !self.config.show_sidebar;
                        self.save_config();
                    }
                    if icons::small_action(
                        ui,
                        Some(Icon::Check {
                            checked: self.config.show_info_panel,
                        }),
                        "显示信息面板",
                        "",
                        self.config.show_info_panel,
                        theme,
                    ) {
                        self.config.show_info_panel = !self.config.show_info_panel;
                        self.save_config();
                    }
                    if icons::small_action(
                        ui,
                        Some(Icon::Check {
                            checked: self.config.show_status_bar,
                        }),
                        "显示状态栏",
                        "",
                        self.config.show_status_bar,
                        theme,
                    ) {
                        self.config.show_status_bar = !self.config.show_status_bar;
                        self.save_config();
                    }
                });
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(10.0);

                // ── 文件关联 ──────────────────────────────────────
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("文件关联（Windows）")
                            .size(13.0)
                            .strong(),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "已关联 {assoc_count} / {} 种格式",
                            file_assoc::ALL_EXTENSIONS.len()
                        ))
                        .size(11.0)
                        .color(if assoc_count > 0 {
                            theme.success
                        } else {
                            theme.muted
                        }),
                    );
                });
                ui.add_space(5.0);
                ui.label(
                    egui::RichText::new(
                        "关联后双击图片即可用 SPV 打开；仅修改当前用户注册表，无需管理员权限。",
                    )
                    .size(11.0)
                    .color(theme.muted),
                );
                ui.label(
                    egui::RichText::new(truncate_str(&exe_path, 68))
                        .size(10.0)
                        .color(theme.muted),
                )
                .on_hover_text(&exe_path);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if dialog_button(ui, "关联全部格式", true, theme) {
                        all_action = Some(true);
                    }
                    ui.add_space(6.0);
                    if dialog_button(ui, "取消全部关联", false, theme) {
                        all_action = Some(false);
                    }
                    ui.add_space(6.0);
                    if dialog_button(ui, "系统默认应用设置", false, theme) {
                        open_default_apps = true;
                    }
                });
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("常用格式")
                        .size(11.0)
                        .color(theme.muted),
                );
                ui.add_space(4.0);
                for row in 0..2 {
                    ui.horizontal(|ui| {
                        for col in 0..4 {
                            let ext = file_assoc::COMMON_EXTENSIONS[row * 4 + col];
                            let on = assoc_map.get(ext).copied().unwrap_or(false);
                            if icons::small_action(
                                ui,
                                Some(Icon::Check { checked: on }),
                                &format!(".{}", ext.to_uppercase()),
                                if on { "点击取消关联" } else { "点击关联" },
                                on,
                                theme,
                            ) {
                                toggle_ext = Some((ext.to_string(), !on));
                            }
                        }
                    });
                }
                ui.add_space(8.0);
                if ui
                    .add(egui::Button::new(
                        egui::RichText::new(if self.show_extra_assoc {
                            "收起更多格式".to_string()
                        } else {
                            format!("更多格式（{} 种）", file_assoc::EXTRA_EXTENSIONS.len())
                        })
                        .size(11.0)
                        .color(theme.accent),
                    )
                    .frame(false)
                    .corner_radius(6.0))
                    .clicked()
                {
                    self.show_extra_assoc = !self.show_extra_assoc;
                }
                if self.show_extra_assoc {
                    ui.add_space(4.0);
                    for row in 0..file_assoc::EXTRA_EXTENSIONS.len().div_ceil(4) {
                        ui.horizontal(|ui| {
                            for col in 0..4 {
                                let idx = row * 4 + col;
                                if idx >= file_assoc::EXTRA_EXTENSIONS.len() {
                                    break;
                                }
                                let ext = file_assoc::EXTRA_EXTENSIONS[idx];
                                let on = assoc_map.get(ext).copied().unwrap_or(false);
                                if icons::small_action(
                                    ui,
                                    Some(Icon::Check { checked: on }),
                                    &format!(".{}", ext.to_uppercase()),
                                    if on { "点击取消关联" } else { "点击关联" },
                                    on,
                                    theme,
                                ) {
                                    toggle_ext = Some((ext.to_string(), !on));
                                }
                            }
                        });
                    }
                }
                if overrides {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(
                            "部分格式在系统「默认应用」中指定了其他程序；若双击未用 SPV 打开，请点上方「系统默认应用设置」确认。",
                        )
                        .size(10.0)
                        .color(theme.pop),
                    );
                }
                    });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if dialog_button(ui, "关闭", true, theme) {
                        self.show_settings = false;
                    }
                });
            });

        if let Some((ext, enable)) = toggle_ext {
            match file_assoc::set_associated(&ext, enable) {
                Ok(()) => {
                    if let Some(entry) = self.assoc_state.iter_mut().find(|(e, _)| *e == ext) {
                        entry.1 = enable;
                    }
                    self.notify(
                        format!(
                            ".{} {}",
                            ext.to_uppercase(),
                            if enable {
                                "已关联"
                            } else {
                                "已取消关联"
                            }
                        ),
                        false,
                    );
                }
                Err(e) => self.notify(e, true),
            }
        }
        if let Some(enable) = all_action {
            match file_assoc::set_all(enable) {
                Ok(_) => {
                    self.refresh_assoc_state();
                    self.notify(
                        if enable {
                            "已关联全部 24 种图片格式"
                        } else {
                            "已取消全部文件关联"
                        },
                        false,
                    );
                }
                Err(e) => self.notify(e, true),
            }
        }
        if open_default_apps {
            if let Err(e) = file_assoc::open_default_apps_settings() {
                self.notify(e, true);
            }
        }
    }

    fn draw_dialogs(&mut self, ctx: &Context) {
        let theme = self.theme.clone();
        self.draw_palette_menu(ctx, &theme);
        self.draw_settings(ctx, &theme);

        if self.show_delete_confirm {
            egui::Window::new("移至回收站")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .frame(dialog_frame(&theme))
                .show(ctx, |ui| {
                    let name = self.current_file().map(|f| f.name.as_str()).unwrap_or("");
                    ui.label(
                        egui::RichText::new(format!("确定把「{name}」移至回收站吗？")).size(13.0),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("可从 Windows 回收站还原。")
                            .size(11.0)
                            .color(theme.muted),
                    );
                    ui.add_space(16.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("移至回收站")
                                        .size(12.0)
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(theme.danger)
                                .stroke(egui::Stroke::new(1.0, theme.danger))
                                .corner_radius(8.0)
                                .min_size(vec2(100.0, 34.0)),
                            )
                            .clicked()
                        {
                            self.delete_current();
                        }
                        ui.add_space(8.0);
                        if ui
                            .add(
                                egui::Button::new("取消")
                                    .corner_radius(8.0)
                                    .min_size(vec2(72.0, 34.0)),
                            )
                            .clicked()
                        {
                            self.show_delete_confirm = false;
                        }
                    });
                });
        }

        if let Some((idx, ref mut name)) = self.rename_state {
            let mut commit = false;
            let mut cancel = false;
            egui::Window::new("重命名")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .frame(dialog_frame(&theme))
                .show(ctx, |ui| {
                    ui.label(
                        egui::RichText::new("输入新文件名（含扩展名）")
                            .size(11.0)
                            .color(theme.muted),
                    );
                    let resp = ui.add(egui::TextEdit::singleline(name).desired_width(280.0));
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        commit = true;
                    }
                    if ui.input(|i| i.key_pressed(Key::Escape)) {
                        cancel = true;
                    }
                    ui.add_space(16.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if dialog_button(ui, "确定", true, &theme) {
                            commit = true;
                        }
                        ui.add_space(8.0);
                        if dialog_button(ui, "取消", false, &theme) {
                            cancel = true;
                        }
                    });
                    resp.request_focus();
                });
            if cancel {
                self.rename_state = None;
            } else if commit {
                self.rename_state = Some((idx, name.clone()));
                self.confirm_rename();
            }
        }

        if let Some((idx, ref mut format, ref mut quality)) = self.export_state {
            let mut commit = false;
            let mut cancel = false;
            egui::Window::new("另存为 / 格式转换")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .frame(dialog_frame(&theme))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("格式");
                        egui::ComboBox::from_id_salt("export_format")
                            .selected_text(format.to_uppercase())
                            .show_ui(ui, |ui| {
                                for (label, exts) in export_formats() {
                                    ui.selectable_value(format, exts[0].to_string(), label);
                                }
                            });
                    });
                    if format == "jpg" || format == "jpeg" || format == "webp" {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("JPEG 质量");
                            ui.add(egui::Slider::new(quality, 40..=100));
                        });
                    }
                    ui.add_space(16.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if dialog_button(ui, "选择保存位置…", true, &theme) {
                            commit = true;
                        }
                        ui.add_space(8.0);
                        if dialog_button(ui, "取消", false, &theme) {
                            cancel = true;
                        }
                    });
                });
            if cancel {
                self.export_state = None;
            } else if commit {
                self.export_state = Some((idx, format.clone(), *quality));
                self.confirm_export();
            }
        }

        if self.show_shortcuts {
            egui::Window::new("快捷键")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .frame(dialog_frame(&theme))
                .show(ctx, |ui| {
                    let rows = [
                        ("Ctrl+O / Ctrl+Shift+O", "打开图片 / 打开文件夹"),
                        ("← → / PgUp PgDn / , .", "上一张 / 下一张"),
                        ("滚轮 / Ctrl+滚轮", "上一张下一张 / 上滚放大下滚缩小"),
                        ("+ - / 0 / 1", "缩放 / 适应窗口 / 实际大小"),
                        ("拖动 / 双击", "平移 / 适应与实际大小切换"),
                        ("R / Shift+R", "顺时针 / 逆时针旋转 90°"),
                        ("H / V / K", "水平翻转 / 垂直翻转 / 棋盘格"),
                        ("Space", "播放 / 暂停幻灯片"),
                        ("F11", "全屏切换"),
                        ("Ctrl+F / F2", "收藏 / 重命名"),
                        ("Ctrl+C / Ctrl+Shift+C", "复制路径 / 复制图像"),
                        ("Ctrl+E / Delete", "定位文件 / 移至回收站"),
                        ("Ctrl+B / Ctrl+I / Ctrl+G", "侧栏 / 信息面板 / 网格"),
                        ("P / Ctrl+T / F1 / Esc", "切换配色 / 明暗 / 帮助 / 关闭"),
                        ("Ctrl+, / F10", "打开设置与文件关联"),
                    ];
                    egui::Grid::new("shortcuts_grid")
                        .num_columns(2)
                        .spacing(vec2(16.0, 7.0))
                        .show(ui, |ui| {
                            for (k, v) in rows {
                                ui.label(egui::RichText::new(k).size(11.0).color(theme.accent));
                                ui.label(egui::RichText::new(v).size(11.0));
                                ui.end_row();
                            }
                        });
                    ui.add_space(16.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if dialog_button(ui, "知道了", true, &theme) {
                            self.show_shortcuts = false;
                        }
                    });
                });
        }
    }

    fn draw_toast(&mut self, ctx: &Context) {
        let Some(toast) = self.toast.as_mut() else {
            return;
        };
        toast.1 -= ctx.input(|i| i.stable_dt.min(0.1));
        if toast.1 <= 0.0 {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(120));
        let theme = self.theme.clone();
        let color = if toast.2 { theme.danger } else { theme.success };
        let msg = toast.0.clone();
        egui::Area::new(egui::Id::new("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -44.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let frame = egui::Frame::new()
                    .fill(theme.elevated)
                    .stroke(egui::Stroke::new(1.0, color))
                    .corner_radius(10.0)
                    .inner_margin(egui::Margin::symmetric(14, 8));
                frame.show(ui, |ui| {
                    ui.label(egui::RichText::new(msg).size(12.0).color(color));
                });
            });
    }
}

fn dialog_button(ui: &mut egui::Ui, label: &str, primary: bool, theme: &Theme) -> bool {
    let btn = egui::Button::new(egui::RichText::new(label).size(12.0).color(if primary {
        theme.on_primary
    } else {
        theme.text
    }))
    .fill(if primary {
        theme.primary
    } else {
        theme.elevated
    })
    .stroke(egui::Stroke::new(
        1.0,
        if primary { theme.primary } else { theme.border },
    ))
    .corner_radius(8.0)
    .min_size(vec2(84.0, 34.0));
    ui.add(btn).clicked()
}

fn dialog_frame(theme: &Theme) -> egui::Frame {
    egui::Frame::new()
        .fill(theme.surface)
        .stroke(egui::Stroke::new(1.0, theme.border))
        .corner_radius(12.0)
        .inner_margin(egui::Margin::same(16))
        .shadow(egui::epaint::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: egui::Color32::from_black_alpha(80),
        })
}

fn detect_system_dark() -> bool {
    #[cfg(target_os = "windows")]
    {
        return file_assoc::system_uses_dark_theme();
    }
    #[cfg(not(target_os = "windows"))]
    {
        true
    }
}

fn short_path(path: &Path) -> String {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    let parent = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if parent.is_empty() {
        path.to_string_lossy().into_owned()
    } else {
        format!("{parent}\\{name}")
    }
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = chars[..max_chars.saturating_sub(1)].iter().collect();
        out.push('…');
        out
    }
}

fn paint_thumb(ui: &mut egui::Ui, tex: &TextureHandle, rect: egui::Rect) {
    let [tw, th] = tex.size();
    if tw == 0 || th == 0 {
        return;
    }
    let scale = (rect.width() / tw as f32).min(rect.height() / th as f32);
    let size = vec2(tw as f32 * scale, th as f32 * scale);
    let target = egui::Rect::from_center_size(rect.center(), size);
    ui.painter().image(
        tex.id(),
        target,
        egui::Rect::from_two_pos(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
}

impl Drop for ViewerApp {
    fn drop(&mut self) {
        let _ = self.config.save();
    }
}

fn export_formats() -> Vec<(&'static str, &'static [&'static str])> {
    vec![
        ("PNG (*.png)", &["png"]),
        ("JPEG (*.jpg)", &["jpg", "jpeg"]),
        ("WebP (*.webp)", &["webp"]),
        ("BMP (*.bmp)", &["bmp"]),
        ("TIFF (*.tiff)", &["tiff", "tif"]),
    ]
}

impl eframe::App for ViewerApp {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        crate::single_instance::register_context(ctx);
        if !self.fonts_ready {
            theme::setup_fonts(ctx);
            self.fonts_ready = true;
        }
        self.theme = Theme::from_mode(self.config.theme, self.config.palette, self.system_dark);
        self.theme.apply(ctx);

        if self.cache.poll() {
            ctx.request_repaint();
        }
        self.handle_shortcuts(ctx);
        if self.want_fullscreen {
            self.want_fullscreen = false;
            self.fullscreen = !self.fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
        }

        // Slideshow
        if self.slideshow && !self.files.is_empty() {
            self.slideshow_timer += ctx.input(|i| i.stable_dt.min(0.1));
            if self.slideshow_timer >= self.config.slideshow_interval_secs {
                self.slideshow_timer = 0.0;
                self.step(1);
            }
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        // 后续启动（双击关联图片）转发过来的文件路径
        if let Some(rx) = &self.incoming {
            let mut forwarded = Vec::new();
            while let Ok(paths) = rx.try_recv() {
                forwarded.extend(paths);
            }
            if !forwarded.is_empty() {
                self.open_paths(forwarded);
            }
        }

        // Dropped files
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.as_deref().map(Path::to_path_buf))
                .collect()
        });
        if !dropped.is_empty() {
            self.open_paths(dropped);
        }

        // Preload current image
        let current_path = self.current_file().map(|f| f.path.clone());
        if let Some(path) = current_path {
            self.cache.request_full(&path);
        }
        self.sync_config();
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        let _ = self.config.save();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.config.save();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.draw_toolbar(&ctx, ui);
        if self.config.show_sidebar {
            self.draw_sidebar(&ctx, ui);
        }
        if self.config.show_info_panel {
            self.draw_info_panel(&ctx, ui);
        }
        if self.config.show_status_bar {
            self.draw_status_bar(&ctx, ui);
        }
        self.draw_central(&ctx, ui);
        self.draw_dialogs(&ctx);
        self.draw_toast(&ctx);
    }
}
