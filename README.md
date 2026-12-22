# 浩玥工具箱

> 老高 · QQ 846193 · MIT

**纯本地离线**的桌面工具箱：证件照制作、排版打印、批量图片处理、文档处理（OCR / 格式转换 / PDF / 水印）与压缩解压。
人像分割、OCR、PDF 渲染与压缩全部在本机完成（Canvas + MediaPipe WASM + RapidOCR / Tesseract + pdf.js + 内置 7z），
不调用任何后端服务或外部 API——照片与文档不出本机，断网可用。OCR 默认使用
[RapidOCR](https://github.com/hiroi-sora/RapidOCR-json) 引擎（取自 Umi-OCR，
[按需下载](https://github.com/Laogaodhck/haoyuebox/releases/download/ocr-engine-2.1.5/haoyue-ocr-engine-2.1.5.zip)
后离线运行），Electron 版未下载时自动回退内置 Tesseract（Rust 原生端仅使用 RapidOCR）。
桌面端提供两套实现：**Electron 版**（`electron/` + `js/`，另有 Win7 兼容包与浏览器版）与
**Rust 原生版**（`native/`，单一 exe、无 Chromium，功能与 Electron 版对齐，并补充若干原生能力）。

## 功能

以下为两套桌面端共同具备的能力（部分能力的实现机制不同，见「Rust 原生桌面版」）：

| 模块 | 能力 |
| --- | --- |
| **照片工具** | 证照生成：AI 抠图换底、笔刷修补、8 种证件规格、300DPI 导出与六寸排版 · 图片转换（JPG/PNG/WebP）· 图片压缩 · 图片合成（拼接 / 网格） |
| **排版工具** | 4 步批量排版打印：模板 → 导入与预览 → 导出 → 打印；6 寸 / A4 / B5 / A5 / A3 相纸，间距固定 2.4mm、裁切线可开关；导入后逐张预览照片并单独设置份数（1–99），一版放不下自动分页 |
| **批量工具** | 批量重命名（规则编号 + 自定义名、冲突检测）· 去除水印 · 格式转换 · 体积优化 · 批量打印（图片） |
| **文档工具** | 文档打印（PDF/TXT/DOCX，单双面）· 文档转换（PDF↔图片、Word→PDF）· PDF 工具（合并 / 拆分 / 压缩）· PDF 阅读器 · OCR 文字识别 · 文档加水印 |
| **压缩工具** | 7z / ZIP 压缩（密码、加密文件名、四档等级、分卷）· 16 种格式解压 · 压缩包内容浏览 · 压缩包图标关联 |
| **系统工具** | 网络检测 · 添加打印机（向导 / 测试页）· 设置（主题、启动页、备份恢复、诊断日志导出） |

Electron 版横向能力（原生端对应能力与差异见 [docs/native-rust.md](docs/native-rust.md)）：

- **长任务可取消**：OCR、文档加水印、文档转换、PDF 工具运行中可随时取消；已完成的文件与页面保留，运行期参数控件自动锁定，避免中途改设置导致结果不一致。
- **文档五页统一拖放**：OCR / 加水印 / 转换 / PDF 工具 / 阅读器均可把文件拖到页面任意位置导入，统一虚线高亮与类型过滤提示。
- **诊断日志导出**：系统工具 → 设置 → 数据，把最近 10 份运行日志合并导出为 TXT（纯文本、不含照片或文件内容）。

开发中（首页标注「敬请期待」）：老照片修复、软件卸载、垃圾清理。

## 使用

### Electron 桌面版（推荐）

从 [Releases](https://github.com/Laogaodhck/haoyuebox/releases) 下载安装：

- `haoyue-idphoto-Setup-<版本>.exe`：NSIS 安装版，可选安装目录、创建桌面快捷方式（Windows 10/11 64 位）
- `haoyue-idphoto-<版本>-portable.exe`：免安装单文件便携版（Windows 10/11 64 位）
- `haoyue-idphoto-Setup-<版本>-win7.exe`：Windows 7 / 8 / 8.1 兼容安装版（Electron 22，独立更新通道）
- `haoyue-idphoto-<版本>-portable-win7.exe`：Windows 7 / 8 / 8.1 兼容便携版

**系统要求**：主版本需 Windows 10/11 64 位；Win7 兼容包支持 Windows 7 SP1 / 8.1 64 位（建议先安装
KB4474419 SHA-2 与 KB2999226 UCRT 更新）。Win7 兼容包基于已停止维护的 Electron 22，仅建议用于无法升级系统的机器，
请保持离线使用；其更新走独立 `win7` 通道，不会被更新到不支持 Win7 的主版本。

**应用内更新**：设置 → 关于 → 「检查更新」，手动触发（联网仅发生在点击后）。安装版可检查 → 下载（进度条）→ 安装并重启；
便携版与浏览器版降级为「打开发布页」手动下载。安装包未签名，Windows SmartScreen 提示时选「更多信息 → 仍要运行」。

### Rust 原生桌面版（native/）

Windows 10/11 x64 的独立原生实现（Rust + egui/eframe 0.32），单一 exe、不依赖 Chromium / Node。
功能与 Electron 版对齐（照片 / 排版 / 批量 / 文档 / 压缩 / 系统六模块，含 PDF 阅读器、文档打印队列、水印、
拖放与列表缩略图等），并额外提供 PDF 旋转 ±90°、设置备份与恢复、导出诊断日志、打开数据目录、
添加打印机向导、批量打印行内逐张旋转。

- **产物**（`release-rust/`，由 `native/build-release.ps1` 或发布流水线生成）：
  `haoyue-toolbox-Setup-<版本>.exe`（NSIS 安装版，装到 `%LOCALAPPDATA%\Programs\浩玥工具箱`，用户级不写系统目录）
  与 `haoyue-toolbox-<版本>-portable.zip`（便携包：exe + `models/` + `bin/`）。
  新版本由发布流水线随同一 Release 上传，资产名为 `haoyue-toolbox-*`（与 Electron 版 `haoyue-idphoto-*` 区分）。
- **依赖**：7z 随包；OCR 引擎按需下载（共用同一 RapidOCR-json 精简包）；PDF 渲染使用 Win10/11 自带的
  `Windows.Data.Pdf`；Word → PDF 与 Word 打印调用本机 Microsoft Word / WPS Office。
- **数据**：设置（`settings.json`）、诊断日志与 OCR 引擎存于 `%APPDATA%/浩玥工具箱`，卸载保留；
  设置页支持备份 / 恢复设置与导出诊断日志。
- **更新**：设置 → 检查更新，只匹配 `haoyue-toolbox-Setup-*.exe` 原生资产并下载安装；便携包请手动更新。
- 开发、架构与两端差异详见 [docs/native-rust.md](docs/native-rust.md)。

### OCR 引擎（可选下载）

OCR 引擎不打包进安装包，首次使用时按需获取；Electron 版未下载时自动回退内置 Tesseract，
Rust 原生端仅使用该引擎（未安装时在面板中提示下载）。

- **应用内一键下载（推荐）**：文档工具 → OCR → 点击「下载 OCR 引擎（约 40 MB）」，显示下载 / 解压进度，
  完成后自动装到 `%APPDATA%/浩玥工具箱/ocr-engine/umi-ocr` 并立即加载，之后离线可用、覆盖升级保留。
- **手动离线安装**：下载精简包
  [haoyue-ocr-engine-2.1.5.zip](https://github.com/Laogaodhck/haoyuebox/releases/download/ocr-engine-2.1.5/haoyue-ocr-engine-2.1.5.zip)
  （下载包 25.7 MB，解压后约 40 MB；GitHub 直连慢时可加镜像前缀：`https://gh-proxy.com/` 或 `https://ghproxy.net/`），
  解压后把 `umi-ocr` 整个目录放到 `%APPDATA%/浩玥工具箱/ocr-engine/` 下（即存在 `ocr-engine/umi-ocr/RapidOCR-json.exe`）。
- 校验与回滚：应用安装后会核对 `RapidOCR-json.exe`、`models/` 中英模型与字典等 9 个文件；文件缺失时面板会提示重新下载。
  升级引擎版本时旧目录会被替换，无需手动清理。
- 内网 / 自建镜像：设置环境变量 `HAOYUE_OCR_ENGINE_URL`（指向 zip 直链）与 `HAOYUE_OCR_ENGINE_DIR`（安装目录）。

**数据与升级**：用户设置存于 `%APPDATA%/浩玥工具箱`，与程序目录隔离，升级与卸载均不清除（`deleteAppDataOnUninstall: false`）；
升级 / 回滚启动时自动备份设置，丢失时可弹窗恢复；覆盖安装前安装器会静默结束残留旧进程。

### 结业证打印（已移除）

1.11.4 起已移除该功能；旧版可继续使用 1.11.3。

### 浏览器版

```bash
start.bat          # 或 npm run serve（需本机 Node.js）
```

浏览器打开 `http://localhost:8410/`，同一局域网内手机也可访问。

浏览器版无打印、7z 压缩解压与系统工具（依赖主进程 IPC），对应面板会提示改用桌面版；
直接双击 `index.html`（file:// 协议）无法加载本地 WASM 模型。

## 开发

```bash
npm install
npm start        # 启动 Electron 窗口（内置随机端口静态服务）
npm run dist     # 打包 Windows 安装版 + 便携版 → release-build/
npm run dist:win7 # Win7 兼容包（Electron 22.3.27，独立更新通道 win7）→ release-build-win7/
npm run dist:all  # 主版本 + Win7 兼容包

> Win7 兼容包与主版本使用同一套源码：`dist:win7` 通过 `--config.electronVersion=22.3.27` 固定内核，
> 输出到独立目录并使用 `win7` 更新通道；应用内更新器按 `process.versions.electron` 主版本自动选择通道
>（≤22 → `win7.yml`，≥23 → `latest.yml`）。
npm test         # 31 套件：纯算法 / 静态服务 / jsdom 冒烟 / OCR 引擎安装与识别（无需浏览器）
npm run verify   # Playwright 端到端（需 Chromium；部分项需 fixtures/photo.jpg）
npm run lint     # ESLint
npm run eval:ocr # OCR 精度评测（8 类合成场景 CER / 命中率 / 耗时）
npm run eval:ocr:real # 真实素材抽检（需本地 testdata/ocr-real/，含个人信息不入库）
npm run ocr:pack # 生成 OCR 引擎精简包（维护者用，上传到 Release 供按需下载）
```

需要 Node.js 22+（发布打包固定 Node 22，CI 单测用 Node 24）。`npm run verify` 的本地资源均不入库：

- Chromium：`npx playwright install chromium`，或用 `HAOYUE_CHROMIUM=<chrome.exe>` 指定本机浏览器
- 测试照片：`fixtures/photo.jpg` 或 `HAOYUE_PHOTO=<路径>`（仓库不收录真人照片）

### Rust 原生端开发

需要 Rust stable 与 Windows 10/11；制作 NSIS 安装包还需 `makensis`（打包脚本会自动查找 PATH、
官方安装目录与 electron-builder 缓存）。

```bash
cargo check --manifest-path native/Cargo.toml --all-targets
cargo test  --manifest-path native/Cargo.toml --workspace   # haoyue-core 68 项 + haoyue-app 35 项（部分需本机 OCR 引擎 / Office）
cargo run   --manifest-path native/Cargo.toml -p haoyue-app
cargo build --release --manifest-path native/Cargo.toml -p haoyue-app
powershell -ExecutionPolicy Bypass -File native/build-release.ps1   # → release-rust/（便携 zip + 安装包）
```

版本号以 `package.json` 与 `native/Cargo.toml`（`workspace.package.version`）为准，两者必须一致（CI 校验）。
本地若存在 `electron/bin/umi-ocr`，打包脚本会一并打进便携包；否则由应用内按需下载。
模块划分、资源定位与两端差异见 [docs/native-rust.md](docs/native-rust.md)。

### 发布流程

1. 同步递增 `package.json` 与 `native/Cargo.toml`（`workspace.package.version`）的版本，在 `CHANGELOG.md` 记录变更
2. `git tag v<version> && git push origin v<version>`
3. GitHub Actions 自动：Electron 门禁（`npm test` → OCR 冒烟 → 打包 → 打包产物 E2E → Win7 兼容包）与
   Rust 原生端（核心测试 → 打包）并行执行，产物上传到同一 Release（Electron `haoyue-idphoto-*`、原生 `haoyue-toolbox-*`，
   另含 `latest.yml` / `win7.yml` 与 blockmap）

CI（`.github/workflows/ci.yml`）在 push / PR 时跑语法扫描、ESLint、`npm test`，并跑 Rust `cargo check`、
`haoyue-core` 单测与 `package.json` / `native/Cargo.toml` 版本一致性检查；依赖由 Dependabot 每周巡检。

## 目录结构

```
├── index.html            # 单页入口（七模块 + 子功能菜单）
├── js/                   # 渲染层（IIFE 模块挂 window.App，30 个）
│   ├── app.js            # 核心状态机、模块路由、取消令牌、拖放助手
│   ├── segmenter.js      # 人像分割与蒙版增强
│   ├── docs-*.js         # 文档工具：打印 / 转换 / PDF / 阅读器 / 水印 / OCR
│   ├── ocr-enhance.js    # OCR 图像增强与版面还原
│   ├── ocr-umi.js        # OCR 引擎适配：按需下载的 RapidOCR
│   └── ...               # 排版、批量、压缩、设置等
├── electron/             # 主进程：窗口、静态服务、打印 / 7z / OCR 引擎 / 系统工具 / 备份 / 更新 IPC
│   ├── rapidocr.js       # RapidOCR 子进程（启动握手 / 串行队列 / 语言切换 / 退出释放）
│   ├── ocr-engine.js     # OCR 引擎按需下载与安装（Release 精简包 → 用户数据目录）
│   └── bin/              # 随包 7z（打包时映射到 resources/bin；OCR 引擎不随包）
├── native/               # Rust 原生桌面端（Cargo 工作区：haoyue-core 纯算法 + haoyue-app egui 界面）
│   ├── haoyue-core/      # 规格 / 排版 / 抠图 / 美白 / 编辑 / 裁剪 / 去水印 / 编码（可脱离 UI 单测）
│   ├── haoyue-app/       # 界面与平台能力：GDI 打印、PDF / Word / OCR 桥接、水印、压缩、系统工具
│   ├── assets/           # hivision_modnet.onnx、内嵌 PowerShell 脚本、压缩包图标
│   ├── packaging/        # NSIS 安装包脚本
│   └── build-release.ps1 # 原生端一键打包（→ release-rust/）
├── vendor/               # 离线运行时：MediaPipe、pdf.js、mammoth、Tesseract 与语言包
├── assets/               # 图标、NSIS 安装器钩子
├── tools/                # 测试与验收脚本（test-* / verify-* / eval-*）
└── docs/                 # OCR 精度 / 增强、架构、安全兼容性、Rust 原生端等技术文档
```

## 文档

- 架构与核心逻辑（Electron 版）：[docs/architecture-overview.md](docs/architecture-overview.md)
- Rust 原生桌面端（功能、架构、构建与两端差异）：[docs/native-rust.md](docs/native-rust.md)
- OCR 增强与精度：[docs/ocr-enhancement.md](docs/ocr-enhancement.md)、[docs/ocr-accuracy-optimization.md](docs/ocr-accuracy-optimization.md)
- OCR 评测：合成评测报告 [docs/ocr-eval-report.md](docs/ocr-eval-report.md)、真实素材抽检约定与报告 [docs/ocr-real-samples.md](docs/ocr-real-samples.md) / [docs/ocr-real-report.md](docs/ocr-real-report.md)
- 安全软件兼容（随包 7z / OCR 引擎被隔离的排查）：[docs/security-software-compatibility.md](docs/security-software-compatibility.md)
- 第三方版本登记：[VENDOR.md](VENDOR.md)

## 技术要点

- **人像分割**：MediaPipe 六分类模型 + 分块精修、导向滤波、滞后阈值、发丝混色净化与间隙透底，
  导出写入真实 300DPI 元数据（PNG pHYs / JPEG JFIF）。详见 `js/segmenter.js`。
- **OCR**：桌面版默认使用 RapidOCR（Umi-OCR 的 RapidOCR-json 组件，简体中文 + 英文模型）。
  引擎不随安装包分发：首次在面板点击「下载 OCR 引擎」时拉取 Release 精简包
  [haoyue-ocr-engine-2.1.5.zip](https://github.com/Laogaodhck/haoyuebox/releases/download/ocr-engine-2.1.5/haoyue-ocr-engine-2.1.5.zip)
  （25.7 MB，解压后约 40 MB；自动按 GitHub → `gh-proxy.com` → `ghproxy.net` 镜像回退），
  解压到用户数据目录并校验，装好后立即预热加载；主进程拉子进程、管道一问一答并串行排队，
  语言切换自动重启，退出随应用释放。引擎不可用时回退内置 Tesseract LSTM 引擎
  （浏览器版仅此一种）。Tesseract 分支先原图直识，再按质量信号启用
  纠偏 / 放大 / 增强 / 二值化 / 备用分页模式；词级 bbox 重建段落与表格（同格词合并、按边缘聚列），
  导出 DOCX（真表格 + 缩进）与 Excel（每表一个工作表）。RapidOCR 结果同样转换为版面模型，
  表格与 DOCX / Excel 导出链路不变。
  详见 [docs/ocr-enhancement.md](docs/ocr-enhancement.md) 与 [docs/ocr-accuracy-optimization.md](docs/ocr-accuracy-optimization.md)。
- **Rust 原生端**：`native/` 是功能对齐的 egui/eframe 实现（单 exe、无 Chromium）；抠图用 MODNet ONNX +
  tract 纯 Rust 推理，PDF 渲染用 Win10/11 自带 `Windows.Data.Pdf`，Word → PDF / 打印走本机 Office/WPS COM，
  打印走 GDI 静默绘制，OCR 共用同一份按需下载的 RapidOCR-json 精简包。详见 [docs/native-rust.md](docs/native-rust.md)。
- **安全边界**：`contextIsolation` + `sandbox` + CSP；`preload.js` 仅暴露白名单 IPC，渲染层无 Node 能力；
  7z 经 `spawn` 数组传参不经 shell，用户输入无注入风险；压缩包图标仅接管无关联的 .7z / .zip。

## 许可与致谢

本工具源码以 **MIT** 许可发布。第三方组件（版本登记见 [VENDOR.md](VENDOR.md)）：

- 人像分割：[Google MediaPipe](https://ai.google.dev/edge/mediapipe/solutions/vision/image_segmenter)（Apache-2.0）
- 压缩：[7-Zip](https://www.7-zip.org/)（LGPL，含 BSD 组件）
- 文档渲染：[pdf.js](https://mozilla.github.io/pdf.js/)（Apache-2.0）、[mammoth.js](https://github.com/mwilliamson/mammoth.js)（BSD-2-Clause）
- OCR：[tesseract.js](https://github.com/naptha/tesseract.js)（Apache-2.0）与 Tesseract 语言包；
  按需下载的 [RapidOCR-json](https://github.com/hiroi-sora/RapidOCR-json) 引擎与 PP-OCR 模型
  （取自 [Umi-OCR](https://github.com/hiroi-sora/Umi-OCR)，MIT）
- Rust 原生端库：[egui / eframe](https://github.com/emilk/egui)（MIT OR Apache-2.0）、
  [image](https://github.com/image-rs/image)（MIT OR Apache-2.0）、[lopdf](https://github.com/J-F-Liu/lopdf)（MIT）、
  [rfd](https://github.com/PolyMeilex/rfd)（MIT）、[windows-sys](https://github.com/microsoft/windows-rs)（MIT OR Apache-2.0）、
  [tract](https://github.com/sonos/tract)（MIT OR Apache-2.0）；原生端人像模型 `hivision_modnet.onnx`
  取自 [HivisionIDPhotos](https://github.com/Zeyi-Lin/HivisionIDPhotos)（Apache-2.0）

随包运行时均本地化至 `vendor/` / `electron/bin/` / `native/assets/` 以满足离线使用。
RapidOCR 引擎不随包分发，由用户首次使用时下载
（[Release 标签 `ocr-engine-2.1.5`](https://github.com/Laogaodhck/haoyuebox/releases/tag/ocr-engine-2.1.5)），
下载包内含 `LICENSE`，著作权归各自作者所有。

## 注意

- 人像分割请使用单人正面照，光线均匀、背景区分度高效果最好；多人物场景按整体人像区域处理。
- 排版模块不做抠图，导入照片按原样 cover 裁切；需要换底请先在照片工具完成。
- 排版份数分两级：第 1 步「每张份数」是统一初值（改动会重置全部已导入照片），第 2 步可在照片预览网格里逐张增减或直接输入（1–99），排版结果、导出与打印都按逐张份数生成。
- OCR 对手写体、艺术字与极低分辨率（短边 < 300px）效果有限；表格按对齐网格推定，无框线且列间留白极小的排版可能被判为段落。
- OCR 引擎（下载包 25.7 MB）仅首次使用时需要联网获取；纯离线环境可手动解压安装（见「OCR 引擎（可选下载）」），或改用内置 Tesseract。
- 结业证打印已在 1.11.4 移除；如需继续使用请回退 1.11.3（结业证为预印本，打印前务必先试打校准页）。
- Rust 原生端仅提供 Windows 10/11 x64 桌面版（无 Win7 兼容包与浏览器版）；Word → PDF / Word 打印依赖本机 Word 或 WPS，
  PDF 渲染依赖 Windows 10/11 自带组件。
- 导出的 Excel 为纯数据网格，不还原框线样式、合并单元格与公式。

版本变更见 [CHANGELOG.md](CHANGELOG.md)；软件声明：本软件免费使用，仅供学习用途，请勿用于非法用途。
