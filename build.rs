use std::path::PathBuf;

fn find_msvc_rc_dir() -> Option<PathBuf> {
    let root = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&root)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    for dir in versions.iter().rev() {
        let x64 = dir.join("x64");
        if x64.join("rc.exe").exists() {
            return Some(x64);
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "SPV · 简单图片浏览器");
        res.set(
            "FileDescription",
            "简单图片浏览器 — 轻量、精致的 PC 图片浏览器",
        );
        res.set("OriginalFilename", "picture_viewer.exe");
        // 直接指定 SDK 的 rc.exe 目录，避免 winres 通过 reg.exe 查询注册表
        if let Some(dir) = find_msvc_rc_dir() {
            res.set_toolkit_path(&dir.to_string_lossy());
        }
        if let Err(e) = res.compile() {
            println!("cargo:warning=Windows icon resource not embedded: {e}");
        }
    }
}
