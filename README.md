<p align="center">
  <img src="assets/banner.png" alt="SPV · 简单图片浏览器" width="100%">
</p>

<h3 align="center">简单、安静、好看的 PC 图片浏览器</h3>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-1.85%2B-dea584?style=flat-square&logo=rust">
  <img alt="egui" src="https://img.shields.io/badge/UI-egui%200.35-4FE0C0?style=flat-square">
  <img alt="Windows" src="https://img.shields.io/badge/Platform-Windows%2010%2F11-0B6F62?style=flat-square&logo=windows">
  <img alt="License" src="https://img.shields.io/badge/License-MIT-8C7CFF?style=flat-square">
</p>

**SPV（Simple Picture Viewer · 简单图片浏览器）** 是一款主要面向 Windows PC 的轻量级图片浏览器。它不追求大而全，只把「打开就看、翻得顺手、看着舒服」这件事做好：纯 Rust 编写，单文件 exe，无后台服务、无联网、无广告，启动即用。

---

## 亮点

| | 功能 | 说明 |
| --- | --- | --- |
| 🖼 | **多格式解码** | JPG / PNG / GIF 动画 / WebP / BMP / TIFF / ICO / TGA / QOI / DDS / EXR / HDR 等 24 种扩展名 |
| ⚡ | **异步解码与缓存** | 缩略图与全尺寸图在后台线程解码，LRU 缓存 + 相邻图片预取，翻页不卡顿 |
| 🎨 | **8 套灵感配色** | 每套均含深色 / 浅色双模式，全部文字对比度 ≥ 4.5:1；`P` 键一键轮换 |
| 🖱 | **符合直觉的滚轮** | 默认滚轮前后切图，`Ctrl + 滚轮` 以鼠标为锚点缩放（上滚放大、下滚缩小） |
| 🔍 | **完整看图操作** | 适应窗口 / 1:1 实际像素 / 拖动平移 / 90° 旋转 / 水平垂直翻转 / 透明棋盘格 |
| 📂 | **两种视图** | 单图沉浸浏览 + 缩略图网格；目录递归、自然排序（img2 排在 img10 前）、文件名筛选 |
| ℹ | **图片信息** | 分辨率、文件大小、修改时间、格式、EXIF（含 ISO）、实时 RGB 直方图 |
| 🛠 | **实用工具** | 幻灯片、全屏、收藏、最近目录、重命名、另存为 / 格式转换、复制图像或路径、资源管理器定位、回收站删除 |
| 🔗 | **Windows 文件关联** | 在「设置 → 文件关联」中一键把常用图片格式关联到 SPV，双击即打开；只写当前用户注册表，无需管理员权限 |
| 🪟 | **原生体验** | Win32 原生文件对话框、拖拽打开、无控制台窗口、内嵌多尺寸应用图标 |

---

## 支持格式

| 类别 | 扩展名 |
| --- | --- |
| 常用 | `.jpg` `.jpeg` `.png` `.gif`（含多帧动画） `.webp` `.bmp` `.tiff` `.ico` |
| 其他 | `.jpe` `.jfif` `.dib` `.tif` `.cur` `.tga` `.pnm` `.pbm` `.pgm` `.ppm` `.pam` `.qoi` `.dds` `.hdr` `.exr` `.ff` |

> AVIF / JXL / HEIC 等格式尚未启用解码器，因此未纳入文件关联，避免关联后无法正常打开。

---

## 八套色彩方案

按 `P` 或在右上角调色板 / 设置窗口中切换，支持「深色 / 浅色 / 跟随系统」。

| 编号 | 名称 | 情绪 |
| --- | --- | --- |
| S1 | 海盐汽水 | 正午泳池 · 清醒轻盈 |
| S2 | 落日熔金 | 海平线最后十分钟 · 温暖外向 |
| S3 | 雾中鸢尾 | 花瓣薄雾 · 柔和创作 |
| S4 | 山野抹茶 | 雨后茶山 · 安静专注 |
| S5 | 朱砂宣纸 | 宣纸朱印 · 沉静克制 |
| S6 | 午夜霓虹 | 雨夜霓虹 · 鲜明潮流 |
| S7 | 深海极光（默认） | 极夜绿光 · 理性沉稳 |
| S8 | 奶油莓果 | 无花果蛋糕 · 温润柔和 |

---

## 快捷键

| 按键 | 功能 |
| --- | --- |
| `Ctrl+O` / `Ctrl+Shift+O` | 打开图片 / 打开文件夹 |
| `←` `→` / `PgUp` `PgDn` / `,` `.` | 上一张 / 下一张 |
| 滚轮 / `Ctrl+滚轮` | 前后切图 / 上滚放大、下滚缩小 |
| `+` `-` / `0` / `1` | 缩放 / 适应窗口 / 实际大小 |
| 拖动 / 双击 | 平移 / 适应与实际大小切换 |
| `R` / `Shift+R` | 顺时针 / 逆时针旋转 90° |
| `H` / `V` / `K` | 水平翻转 / 垂直翻转 / 透明棋盘格 |
| `Space` | 播放 / 暂停幻灯片 |
| `F11` | 全屏切换 |
| `Ctrl+F` / `F2` | 收藏 / 重命名 |
| `Ctrl+C` / `Ctrl+Shift+C` | 复制路径 / 复制图像到剪贴板 |
| `Ctrl+E` / `Delete` | 在资源管理器中定位 / 移至回收站 |
| `Ctrl+B` / `Ctrl+I` / `Ctrl+G` | 侧边栏 / 信息面板 / 网格视图 |
| `Ctrl+T` / `P` | 切换深浅主题 / 轮换配色 |
| `Ctrl+,` / `F10` | 打开设置与文件关联 |
| `F1` / `Esc` | 快捷键帮助 / 关闭弹窗 |

---

## 安装与使用

### 方式一：直接运行

下载 Release 中的 `picture_viewer.exe`，双击启动，或把图片直接拖进窗口。无需安装，无需管理员权限。

首次打开建议按 `Ctrl+,` 进入 **设置 → 文件关联**，点「关联全部格式」。之后在资源管理器中双击图片就会用 SPV 打开。

> 如果某些格式之前已指定给其他程序，Windows 的「默认应用」用户选择（UserChoice）可能优先于注册表关联。此时点设置里的「系统默认应用设置」，把 SPV 设为默认即可。

**还原文件关联**：回到「设置 → 文件关联」点「取消全部关联」；程序只会清理自己写入的 `SPV.<ext>` ProgID，不会动其他软件的关联。

### 方式二：从源码构建

需要 Rust 工具链（1.85+，edition 2024）与 MSVC 构建环境（含 Windows 10 SDK 的 `rc.exe`，用于嵌入应用图标）：

```powershell
git clone <repository-url> spv
cd spv
cargo build --release
```

产物位于 `target\release\picture_viewer.exe`。开发与测试：

```powershell
cargo test
cargo run -- "D:\path\to\photo.jpg"   # 启动时直接打开指定图片
```

---

## 设计与实现

界面沿用项目 `DESIGN.md` 中认可的视觉语言：带主题色调的背景、三段渐变加一处跳色、落日圆与山形记忆点、专业 PC 工具收敛到 8–12px 圆角。所有工具栏图标均由 `src/icons.rs` 在 16×16 网格上用矢量路径绘制，不依赖字体中的象形字符，彻底避免缺字方框（tofu）。

| 模块 | 职责 |
| --- | --- |
| `main.rs` | 入口、GUI 子系统声明、窗口图标与启动参数 |
| `app.rs` | 应用状态、工具栏 / 侧栏 / 信息面板 / 设置与快捷键 |
| `viewer.rs` | 单图视图、缩放平移、滚轮切图与 Ctrl 缩放 |
| `browser.rs` | 目录扫描、扩展名过滤、自然排序 |
| `image_cache.rs` | 后台解码、GIF 动画帧、缩略图与全图 LRU 缓存 |
| `metadata.rs` / `histogram.rs` | EXIF 信息、RGB 直方图、文件大小格式化 |
| `theme.rs` / `icons.rs` | 8 套双模式配色、字体与矢量图标 |
| `file_assoc.rs` | Windows HKCU 文件关联读写与 Shell 刷新 |
| `dialog.rs` / `util.rs` | Win32 文件对话框、剪贴板、回收站与格式导出 |
| `config.rs` | TOML 配置持久化（`%APPDATA%\picture_viewer\config.toml`） |

---

## 许可

MIT License — 自由使用、修改与分发，详见 [LICENSE](LICENSE)。

<p align="center"><sub>Made with Rust &amp; egui · SPV / 简单图片浏览器</sub></p>
