# 浩玥工具箱

> 老高 · QQ 846193 · MIT

**纯本地离线**的 Windows 桌面工具箱：证件照制作、排版打印、批量图片处理、文档处理（OCR / 格式转换 / PDF / 水印）与压缩解压。
本仓库现仅保留 **Rust 原生桌面端**（`native/`，单 exe、不依赖 Chromium / Node / WebView），
人像分割、OCR、PDF 渲染与压缩全部在本机完成，不调用任何后端服务或外部 API——照片与文档不出本机，断网可用。

OCR 使用 [RapidOCR](https://github.com/hiroi-sora/RapidOCR-json) 引擎（取自 Umi-OCR），
首次使用时[按需下载](https://github.com/Laogaodhck/haoyuebox/releases/download/ocr-engine-2.1.5/haoyue-ocr-engine-2.1.5.zip)
后离线运行，无内置 Tesseract 回退。

当前版本：**[v2.0.3](https://github.com/Laogaodhck/haoyuebox/releases/tag/v2.0.3)**（2026-12-25）

## 功能

| 模块 | 能力 |
| --- | --- |
| **照片工具** | 证照生成：AI 抠图换底（MODNet）、笔刷修补 / 擦除、白 / 蓝 / 亮蓝 / 红 / 深蓝 / 灰 6 底色 + 自定义、8 种证件规格、300DPI 导出与六寸排版打印 · 图片转换（JPG/PNG/WebP）· 图片压缩（按质量 / 按目标体积）· 图片合成（拼接 / 网格） |
| **排版工具** | 4 步批量排版：模板 → 导入照片 → 预览导出 → 打印；5 种相纸（六寸 / A4 / B5 / A5 / A3）、竖向 / 横向、0–15mm 安全边距、裁切线开关、每张份数（1–99，导入后逐张可调）、已导入照片以缩略图卡片展示、一版放不下自动分页；可从照片工具取当前成品 |
| **批量工具** | 批量重命名（规则编号 + 逐行自定义名、全部 / 照片 / 文档 / 自定义后缀筛选、冲突与非法名状态、两阶段改名安全回退）· 去除水印 · 格式转换 · 体积优化（按质量 / 按目标体积）· 批量打印（A4/B5/A5/A3/Letter/4×6、方向、边距、统一旋转、行内逐张旋转 / 重置、缩略图） |
| **文档工具** | 文字识别（RapidOCR-json：中英 / 仅中文 / 英文，图片与 PDF 逐页，智能排版 / 纯文本，对比度拉伸 + 锐化 + 纠偏增强，可取消，导出 TXT / DOCX / Excel）· PDF 工具（合并 / 拆分三种输出形式 / 压缩 / 旋转 ±90° / 提取指定页 / 导出文本 TXT）· 文档转换（图片→PDF 合并 / 单张 / A4 适印与质量；PDF→PNG/JPG；Word→PDF）· 文档水印（文字 / 图片、九宫格定位、平铺、0–360° 旋转，图片与 PDF 逐页，A4 预览；PDF 文字 / 图片水印支持「保留文字层」矢量叠加与字体子集嵌入）· PDF 阅读器（50–300% 缩放、适应宽度、页面缩略图侧栏、键盘翻页、Ctrl+滚轮）· 文档打印队列（勾选 / 排序 / 移除、页码范围、打印机 / 份数 / 单双面，列队或合并打印） |
| **压缩工具** | 7z / ZIP 压缩（密码、加密文件名仅 7z、等级预设、分卷）· 16 种格式解压（覆盖策略、目标位置策略、多选解压队列）· 压缩包内容浏览 · 压缩包图标关联（HKCU 用户级，`.7z` / `.zip` → `archive.ico`，不改已有系统关联，可恢复） |
| **系统工具** | 功能菜单 · 网络检测（端口连通性 + DNS 解析 + 本机网卡信息）· 打印机（默认打印机、添加打印机向导、系统打印设置、测试页）· 设置（深 / 浅 / 跟随系统主题、界面缩放（自动跟随屏幕 / 手动 90%–130%）、启动回首页、窗口位置与大小记忆、数据目录、导出诊断日志、备份 / 恢复 / 清空设置、检查更新与下载安装）· 软件卸载（已安装程序列表、搜索、卸载、打开安装目录）· 垃圾清理（临时文件等分类扫描、按修改时间过滤、清理） |

通用交互：按屏幕分辨率自动缩放界面（可选手动倍率）、按窗口尺寸自适应布局（窄窗自动折叠侧栏并压缩边距，
参数栏宽度与首页卡片列数随宽度调整）、左侧可折叠导航、参数栏可拖拽调宽、窗口内统一拖放（按当前模块分派文件）、
后台线程执行耗时任务并轮询结果（界面不阻塞）、单实例运行、窗口位置与大小记忆、统一 Toast 提示。

## 使用

### 安装与升级

从 [Releases](https://github.com/Laogaodhck/haoyuebox/releases) 下载（Windows 10/11 64 位），当前版本 **v2.0.3**：

- [`haoyue-toolbox-Setup-2.0.3.exe`](https://github.com/Laogaodhck/haoyuebox/releases/download/v2.0.3/haoyue-toolbox-Setup-2.0.3.exe)：
  NSIS 安装版，可选安装目录、创建桌面快捷方式，装到 `%LOCALAPPDATA%\Programs\浩玥工具箱`（用户级，不写系统目录）
- [`haoyue-toolbox-2.0.3-portable.zip`](https://github.com/Laogaodhck/haoyuebox/releases/download/v2.0.3/haoyue-toolbox-2.0.3-portable.zip)：
  免安装便携包（exe + `models/` + `bin/`）
- [`SHA256SUMS.txt`](https://github.com/Laogaodhck/haoyuebox/releases/download/v2.0.3/SHA256SUMS.txt)：
  发布资产 SHA-256 校验和，下载后可执行 `sha256sum -c SHA256SUMS.txt` 校验完整性

**应用内更新**：设置 → 检查更新，手动触发（联网仅发生在点击后），只匹配
`haoyue-toolbox-Setup-*.exe` 资产并下载后以 `/S` 静默安装；便携包请手动更新。
安装包未签名，Windows SmartScreen 提示时选「更多信息 → 仍要运行」。

**数据与升级**：用户设置、诊断日志与 OCR 引擎存于 `%APPDATA%\浩玥工具箱`，升级与卸载均不清除。
设置文件带版本号与自动迁移（结构升级前先快照备份，损坏时回退默认并保留原文件）；
设置页支持备份 / 恢复设置；覆盖安装或回滚启动时自动备份设置，丢失时可恢复；安装器会静默结束残留旧进程。

**依赖**：7z 随仓库与安装包分发；PDF 渲染使用 Win10/11 自带的 `Windows.Data.Pdf`；
Word → PDF 与 Word 打印调用本机 Microsoft Word / WPS Office；打印走 Windows GDI 静默绘制。

### OCR 引擎（按需下载）

OCR 引擎不打包进安装包，首次使用时按需获取：

- **应用内一键下载（推荐）**：文档工具 → 文字识别 → 点击「下载 OCR 引擎（约 40 MB）」，显示下载 / 解压进度，
  完成后自动装到 `%APPDATA%/浩玥工具箱/ocr-engine/umi-ocr` 并立即加载，之后离线可用、覆盖升级保留。
- **手动离线安装**：下载精简包
  [haoyue-ocr-engine-2.1.5.zip](https://github.com/Laogaodhck/haoyuebox/releases/download/ocr-engine-2.1.5/haoyue-ocr-engine-2.1.5.zip)
  （下载包 25.7 MB，解压后约 40 MB；GitHub 直连慢时可加镜像前缀：`https://gh-proxy.com/` 或 `https://ghproxy.net/`），
  解压后把 `umi-ocr` 整个目录放到 `%APPDATA%/浩玥工具箱/ocr-engine/` 下；
  也可把 `umi-ocr` 放到程序目录 `bin/` 下（开发树为 `native/bin/umi-ocr`）。
- 校验与回滚：应用安装后会核对 `RapidOCR-json.exe`、`models/` 中英模型与字典等 9 个文件；文件缺失时面板会提示重新下载。
- 内网 / 自建镜像：设置环境变量 `HAOYUE_OCR_ENGINE_URL`（指向 zip 直链）与 `HAOYUE_OCR_ENGINE_DIR`（安装目录）。

## 开发

需要 Rust stable（edition 2021）与 Windows 10/11；制作 NSIS 安装包还需 `makensis`（打包脚本会自动查找 PATH、
官方安装目录）。

```bash
cargo check --manifest-path native/Cargo.toml --all-targets
cargo test  --manifest-path native/Cargo.toml --workspace   # haoyue-core 72 项 + haoyue-app 54 项（部分需本机 OCR 引擎 / Office）
cargo run   --manifest-path native/Cargo.toml -p haoyue-app
cargo build --release --manifest-path native/Cargo.toml -p haoyue-app
powershell -ExecutionPolicy Bypass -File native/build-release.ps1   # → release-rust/（便携 zip + 安装包）
```

- 版本号唯一来源为 `native/Cargo.toml` 的 `workspace.package.version`（两个 crate 继承 `version.workspace = true`）。
- 本地 `cargo run` 时，模型读取 `native/assets/models/hivision_modnet.onnx`，7z 使用 `native/bin/7z.exe`，
  OCR 引擎可放入 `native/bin/umi-ocr`（已 gitignore）或在界面内下载。
- 模块划分、资源定位与排查详见 [docs/native-rust.md](docs/native-rust.md)。

### 发布流程

1. 递增 `native/Cargo.toml`（`workspace.package.version`）的版本，在 `CHANGELOG.md` 记录变更
2. `git tag v<version> && git push origin v<version>`
3. GitHub Actions 自动校验标签与版本一致 → 运行核心与应用层单测 → 按需安装 NSIS → 打包并把
   `haoyue-toolbox-Setup-*.exe` 与 `haoyue-toolbox-*-portable.zip` 上传到该 tag 的 Release

CI（`.github/workflows/ci.yml`）在 push / PR 时运行 `cargo fmt --check`、`cargo check --all-targets`、
`cargo clippy --workspace --all-targets -- -D warnings`、`haoyue-core` 与 `haoyue-app` 单测（跳过依赖本机环境的注册表探测用例）；
依赖由 Dependabot 每周巡检（cargo + GitHub Actions）。

## 目录结构

```
├── native/                    # Rust 原生桌面端（Cargo 工作区）
│   ├── Cargo.toml / Cargo.lock # workspace：haoyue-core + haoyue-app
│   ├── haoyue-core/           # 纯算法核心：规格 / 排版 / 抠图 / 美白 / 编辑 / 裁剪 / 去水印 / 编码
│   ├── haoyue-app/            # egui 界面与 Windows 平台能力：GDI 打印、PDF / Word / OCR 桥接、水印、压缩、系统工具
│   ├── assets/                # 图标、MODNet 模型、内嵌 PowerShell 脚本、压缩包图标
│   ├── bin/                   # 随包 7z.exe / 7z.dll（本地可放 umi-ocr，不入库）
│   ├── packaging/             # NSIS 安装包脚本
│   └── build-release.ps1      # 一键打包（→ release-rust/）
├── docs/                      # 原生端架构与排查文档
└── VENDOR.md                  # 第三方库与资产版本登记
```

## 文档

- Rust 原生桌面端（功能、架构、构建、资源与排查）：[docs/native-rust.md](docs/native-rust.md)
- v2.0.0 变更说明（P0/P1/P2 增强、Electron 端移除、验证与发布记录）：[docs/change-note-2026-12-23.md](docs/change-note-2026-12-23.md)
- 版本历史：[CHANGELOG.md](CHANGELOG.md)
- 第三方版本登记：[VENDOR.md](VENDOR.md)

## 技术要点

- **人像分割**：MODNet ONNX 权重 + tract 纯 Rust CPU 推理，配合导向滤波、滞后阈值、连通域等后处理；
  导出写入真实 300DPI 元数据（PNG pHYs / JPEG JFIF）。详见 `native/haoyue-core/src/segment.rs`。
- **PDF 渲染与打印**：PDF 逐页渲染使用 Win10/11 自带 `Windows.Data.Pdf`（WinRT，经内嵌 PowerShell 脚本调用）；
  Word → PDF / 打印走本机 Office / WPS COM；打印通过 GDI 直接绘制内存位图到打印机 DC，支持份数与单双面。
- **PDF 文字水印**：`native/haoyue-app/src/pdf_watermark.rs` 以矢量文字叠加，纯 Rust 的 TrueType 子集化
  （`ttf_subset.rs`）嵌入系统字体，文字可选中可搜索；按水印文本字形覆盖依次挑选系统字体
  （`load_system_font_for`，可用 `HAOYUE_PDF_FONT` 指定），缺字体或缺字时回退栅格重建。
- **压缩**：7z 经参数数组调用、不经 shell；压缩包图标仅接管无关联的 `.7z` / `.zip`（HKCU 用户级，可恢复）。
- **图标与版本资源**：`native/haoyue-app/build.rs` 在构建期把 `assets/icon.ico` 与 VERSIONINFO 嵌入 exe；
  安装器同时安装 `icon.ico` 并为快捷方式显式指定图标，避免桌面 / 任务栏显示系统默认图标。
- **OCR**：RapidOCR-json 独立进程管道一问一答，语言切换自动重启，退出随应用释放；图像增强与版面还原
  在原生端实现（`ocr_enhance.rs`），导出 TXT / DOCX / Excel。

## 许可与致谢

本工具源码以 **MIT** 许可发布。第三方组件（版本登记见 [VENDOR.md](VENDOR.md)）：

- 压缩：[7-Zip](https://www.7-zip.org/)（LGPL，含 BSD 组件）
- OCR：按需下载的 [RapidOCR-json](https://github.com/hiroi-sora/RapidOCR-json) 引擎与 PP-OCR 模型
  （取自 [Umi-OCR](https://github.com/hiroi-sora/Umi-OCR)，MIT）
- 人像模型：`hivision_modnet.onnx` 取自 [HivisionIDPhotos](https://github.com/Zeyi-Lin/HivisionIDPhotos)（Apache-2.0）
- Rust 库：[egui / eframe](https://github.com/emilk/egui)（MIT OR Apache-2.0）、
  [image](https://github.com/image-rs/image)（MIT OR Apache-2.0）、[lopdf](https://github.com/J-F-Liu/lopdf)（MIT）、
  [rfd](https://github.com/PolyMeilex/rfd)（MIT）、[windows-sys](https://github.com/microsoft/windows-rs)（MIT OR Apache-2.0）、
  [tract](https://github.com/sonos/tract)（MIT OR Apache-2.0）、[serde](https://github.com/serde-rs/serde)（MIT OR Apache-2.0）、
  [crc32fast](https://github.com/srijs/rust-crc32fast)（MIT OR Apache-2.0）、[rayon](https://github.com/rayon-rs/rayon)（MIT OR Apache-2.0）

随包运行时本地化至 `native/bin/` 与 `native/assets/` 以满足离线使用。
RapidOCR 引擎不随包分发，由用户首次使用时下载
（[Release 标签 `ocr-engine-2.1.5`](https://github.com/Laogaodhck/haoyuebox/releases/tag/ocr-engine-2.1.5)），
下载包内含 `LICENSE`，著作权归各自作者所有。

## 注意

- 仅支持 Windows 10/11 x64；无 Win7 兼容包与浏览器版。
- 人像分割请使用单人正面照，光线均匀、背景区分度高效果最好；多人物场景按整体人像区域处理。
- 排版模块不做抠图，导入照片按原样 cover 裁切；需要换底请先在照片工具完成。
- 排版份数分两级：第 1 步「每张份数」是统一初值（改动会重置全部已导入照片），第 2 步可在照片预览网格里逐张增减或直接输入（1–99），排版结果、导出与打印都按逐张份数生成。
- OCR 对手写体、艺术字与极低分辨率（短边 < 300px）效果有限；表格按对齐网格推定，无框线且列间留白极小的排版可能被判为段落。
- OCR 引擎仅首次使用时需要联网获取；纯离线环境可手动解压安装（见「OCR 引擎（按需下载）」）。
- Word → PDF / Word 打印依赖本机 Word 或 WPS，PDF 渲染依赖 Windows 10/11 自带组件。
- 导出的 Excel 为纯数据网格，不还原框线样式、合并单元格与公式。

版本变更见 [CHANGELOG.md](CHANGELOG.md)；软件声明：本软件免费使用，仅供学习用途，请勿用于非法用途。
