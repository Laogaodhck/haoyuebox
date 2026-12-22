# Rust 原生桌面端（native/）

> 版本：1.11.4（与 `package.json`、Electron 版同号）· 平台：Windows 10/11 x64 · 许可：MIT

`native/` 是浩玥工具箱的 **Rust + egui/eframe 0.32** 原生桌面实现：以 Electron 版为功能基线，
用单一 exe 承载界面与算法，不依赖 Chromium、Node 或 WebView。所有照片、文档处理仍在本机完成，
不调用任何后端服务；仅「检查更新」「下载 OCR 引擎」「网络检测」在用户触发时访问网络。

## 1. 功能范围

| 模块 | 能力 |
| --- | --- |
| **首页** | 快捷入口（开始抠图 / 证件排版 / 文档识别）、软件声明、六模块导航卡片；老照片修复 / 软件卸载 / 垃圾清理标注「敬请期待」 |
| **照片工具** | 证照生成（MODNet 抠图、笔刷修补 / 擦除、白 / 蓝 / 亮蓝 / 红 / 深蓝 / 灰 6 底色 + 自定义、8 种证件规格、300DPI 导出与六寸排版打印）· 图片转换（JPG/PNG/WebP，缩略图列表）· 图片压缩 · 图片合成（横向 / 纵向 / 网格） |
| **排版工具** | 4 步批量排版：模板 → 导入照片 → 预览导出 → 打印；8 种证件规格、5 种相纸（六寸 / A4 / B5 / A5 / A3）、竖向 / 横向、0–15mm 安全边距、裁切线开关、每张份数（1–99，导入后逐张可调）、一版放不下自动分页；可从照片工具取当前成品（「使用照片成品」） |
| **批量工具** | 批量重命名（规则编号 + 逐行自定义名、全部 / 照片 / 文档 / 自定义后缀筛选、冲突与非法名状态、两阶段改名安全回退）· 去除水印 · 格式转换 · 体积优化 · 批量打印（纸张 A4/B5/A5/A3/Letter/4×6、方向、边距、统一旋转 0/90/180/270°、行内逐张旋转 / 重置、缩略图） |
| **文档工具** | 文字识别（RapidOCR-json：中英 / 仅中文 / 英文，图片与 PDF 逐页，智能排版 / 纯文本，对比度拉伸 + 锐化 + 纠偏增强，可取消，导出 TXT / DOCX / Excel）· PDF 工具（合并 / 拆分三种输出形式 / 压缩 / 旋转 ±90°）· 文档转换（图片→PDF 合并 / 单张 / A4 适印与质量；PDF→PNG/JPG；Word→PDF）· 文档水印（文字 / 图片、九宫格定位、平铺、0–360° 旋转，图片与 PDF 逐页，A4 预览）· PDF 阅读器（50–300% 缩放、键盘翻页、Ctrl+滚轮）· 文档打印队列（勾选 / 排序 / 移除、页码范围、打印机 / 份数 / 单双面，列队或合并打印） |
| **压缩工具** | 7z / ZIP 压缩（密码、加密文件名仅 7z、等级预设、分卷）· 16 种格式解压（覆盖策略、目标位置策略、多选解压队列）· 压缩包内容浏览 · 压缩包图标关联（`HKCU` 用户级，`.7z` / `.zip` → `archive.ico`，不改已有系统关联，可恢复） |
| **系统工具** | 功能菜单 · 网络检测（端口连通性 + DNS 解析 + 本机网卡信息）· 打印机（默认打印机、添加打印机向导、系统打印设置、测试页）· 设置（深 / 浅主题、启动回首页、数据目录、导出诊断日志、备份 / 恢复 / 清空设置、检查更新与下载安装） |

通用交互：左侧可折叠导航、参数栏可拖拽调宽、窗口内统一拖放（按当前模块分派文件）、
后台线程执行耗时任务并轮询结果（界面不阻塞）、统一 Toast 提示。

相较 Electron 版多出的能力：PDF 旋转 ±90°、设置备份与恢复、导出诊断日志、打开数据目录、
添加打印机向导、批量打印行内逐张旋转。

## 2. 工程结构

```
native/
├── Cargo.toml / Cargo.lock     # workspace：haoyue-core + haoyue-app（版本 1.11.4）
├── haoyue-core/                # 纯算法核心（无 UI、可脱离窗口单测）
│   └── src/
│       ├── specs.rs            # 证件规格模板（8 种，与 js/specs.js 一致）
│       ├── units.rs / dpi.rs   # 毫米 / 像素 / 微米换算，PNG pHYs / JPEG JFIF DPI 写入
│       ├── layout.rs           # 相纸排版、分页、方向与边距
│       ├── compose.rs          # 图片合成（拼接 / 网格）
│       ├── segment.rs          # MODNet ONNX 抠图 + 导向滤波 / 滞后阈值 / 连通域等后处理
│       ├── skin.rs / edit.rs   # 肤色检测美白、笔刷蒙版、撤销栈、换底合成
│       ├── crop.rs             # 规格裁剪与头部自动对齐
│       ├── dewatermark.rs      # 去水印选区 / 蒙版 / 马赛克
│       └── encode.rs           # JPG / PNG / WebP 编码（带 DPI、透明拍平）
├── haoyue-app/                 # egui 界面与 Windows 平台能力
│   ├── src/main.rs             # 入口与窗口参数
│   ├── src/app.rs              # 窗口外壳、导航、路由、全局 Toast、窗口级拖放
│   ├── src/state.rs            # settings.json 读写、旧品牌目录迁移
│   ├── src/theme.rs / views/icons.rs  # 配色、字体、自绘线性图标
│   ├── src/printing.rs         # GDI 静默打印（CreateDCW / StretchDIBits，份数 / 单双面）
│   ├── src/text.rs / text_print.rs    # GDI 文字栅格化、纯文本按 A4 分页打印
│   ├── src/pdf.rs / pdf_render.rs     # PDF 合并 / 拆分 / 旋转 / 压缩；WinRT 逐页渲染
│   ├── src/word.rs / office.rs        # Office/WPS COM 转 PDF 与打印；DOCX / XLSX 最小 OOXML 导出
│   ├── src/ocr.rs / ocr_enhance.rs    # RapidOCR-json 管道、引擎下载安装、图像增强、智能排版
│   ├── src/watermark.rs        # 文字 / 图片水印绘制（旋转、平铺、九宫格）
│   ├── src/archive_icons.rs    # 压缩包图标关联（HKCU）
│   ├── src/assets.rs / diag.rs / task.rs  # 资源定位、诊断日志、后台任务
│   └── src/views/              # home / photo / sheet / batch / docs / archive / system
├── assets/
│   ├── models/hivision_modnet.onnx    # 人像抠图模型（约 24.7 MB，随仓库）
│   ├── scripts/*.ps1                  # 内嵌脚本：PDF 渲染、Word 转换 / 打印
│   └── archive.ico                    # 压缩包图标
├── packaging/installer.nsi     # NSIS 安装包脚本
└── build-release.ps1           # 本地一键打包（cargo build + 便携 zip + NSIS）
```

资源在运行期的查找顺序：exe 同级 → `resources/` → 上级目录 → 上两级 → 用户数据目录 →
开发树（`native/assets` 与仓库根目录，便于 `cargo run` 与共享 Electron 版二进制）。

## 3. 外部组件与系统依赖

| 组件 | 获取方式 | 说明 |
| --- | --- | --- |
| 抠图模型 `hivision_modnet.onnx` | 随仓库与安装包分发 | MODNet 权重（约 24.7 MB），由 tract-onnx 纯 Rust CPU 推理；来源见 [VENDOR.md](../VENDOR.md) |
| 7-Zip `7z.exe` | 打包时取自 `electron/bin/7z.exe` | 与 Electron 版共用同一可执行文件；压缩 / 解压 / 列表解析全部经参数数组调用，不经 shell |
| OCR 引擎 | 应用内按需下载 | 与 Electron 版共用 Release 资产 `haoyue-ocr-engine-2.1.5.zip`（RapidOCR-json），GitHub → `gh-proxy.com` → `ghproxy.net` 镜像回退；解压校验后装到 `%APPDATA%/浩玥工具箱/ocr-engine/umi-ocr`；可用 `HAOYUE_OCR_ENGINE_DIR` / `HAOYUE_OCR_ENGINE_URL` 覆盖。**无内置 Tesseract 回退** |
| PDF 渲染 | 系统自带 `Windows.Data.Pdf`（WinRT） | 通过内嵌 PowerShell 脚本调用，仅需 Windows 10/11，不引入 pdfium/mupdf 二进制 |
| Word → PDF / Word 打印 | 本机 Microsoft Word 或 WPS Office | 经 PowerShell 调用 COM 接口；未安装时界面明确提示 |
| 打印 | Windows GDI | 直接绘制内存位图到打印机 DC，静默无弹窗；支持份数与单双面 |
| 检查更新 | `curl.exe` 访问 GitHub API | 仅匹配 `haoyue-toolbox-Setup-*.exe` 原生资产，下载到临时目录后以 `/S` 安装；便携包不自动更新 |
| 诊断日志 | `%APPDATA%/浩玥工具箱/logs/` | `app-YYYY-MM-DD.log`，按天保留最近 10 份；设置页可合并导出为纯文本 |

## 4. 用户数据

- 数据目录：`%APPDATA%\浩玥工具箱`（卸载与覆盖安装均保留）。
- `settings.json`：主题、启动页、换底色、规格、打印机、导出格式、导航折叠、参数栏宽度等；
  原子写入（临时文件 + 改名）；解析失败回退默认并写回；兼容带 BOM 的旧设置文件。
- 首次启动若检测到旧品牌目录 `%APPDATA%\尊泓工具箱` 且新目录不存在，则整体复制迁移一次（旧目录保留）。
- 设置备份 / 恢复为用户选择的 JSON 文件；安装包卸载仅移除程序目录与快捷方式、注册表卸载项，不删除用户数据。
- OCR 引擎位于 `%APPDATA%\浩玥工具箱\ocr-engine\umi-ocr`（校验 9 个关键文件后视为就绪）。

## 5. 与 Electron 版的差异

| 方面 | Rust 原生端 | Electron 版 |
| --- | --- | --- |
| 运行时 | 单一 `haoyue-toolbox.exe`（egui/eframe） | Electron 45 + Chromium + Node |
| 人像抠图 | MODNet ONNX + 纯 Rust 后处理 | MediaPipe 多分类 tflite + Canvas |
| OCR | 仅 RapidOCR-json 按需下载，无 Tesseract 回退 | RapidOCR（按需下载）优先，未下载回退内置 Tesseract |
| PDF 渲染 | WinRT `Windows.Data.Pdf`（需 Win10/11） | pdf.js（浏览器内核） |
| Word → PDF | 本机 Word / WPS COM 另存为 PDF（支持 `.doc` / `.docx`） | mammoth 转 HTML 后 A4 栅格化重建（仅 `.docx`，简化版式） |
| 浏览器版 | 无（桌面程序） | 支持 `start.bat` / `npm run serve` 局域网访问 |
| Windows 7 | 不支持（Win10/11） | 有 Electron 22 兼容包与独立更新通道 |
| 应用内更新 | 检查 → 下载原生 `haoyue-toolbox-Setup-*.exe` → 静默安装 | electron-updater 增量下载、latest / win7 双通道 |
| 原生端额外能力 | PDF 旋转 ±90°、设置备份恢复、导出诊断日志、打开数据目录、添加打印机向导、批量打印逐张旋转 | — |

两端的安装包资产名互不冲突（原生 `haoyue-toolbox-*`，Electron `haoyue-idphoto-*`），可同时上传到同一个 GitHub Release；
原生端更新器只挑选 `haoyue-toolbox-Setup-*` 资产。

## 6. 构建、测试与打包

需要 Rust stable（edition 2021）与 Windows 10/11；制作安装包需要 NSIS（`makensis`）。

```bash
cargo check --manifest-path native/Cargo.toml --all-targets
cargo test  --manifest-path native/Cargo.toml --workspace
cargo run   --manifest-path native/Cargo.toml -p haoyue-app
cargo build --release --manifest-path native/Cargo.toml -p haoyue-app
powershell -ExecutionPolicy Bypass -File native/build-release.ps1
```

- 测试规模：`haoyue-core` 68 项（另 1 项真模型推理标记 ignored）；`haoyue-app` 35 项
  （33 通过 + 2 项需本机 OCR 引擎 / Office 的 ignored；其中「状态查询不崩溃」会调用 `reg.exe`，
  在限制注册表访问的沙箱内会被拦截，属环境限制）。
- 打包脚本 `native/build-release.ps1` 产物：
  - `release-rust/haoyue-toolbox.exe`
  - `release-rust/haoyue-toolbox-<ver>-portable.zip`（exe + models + bin，本地若存在 `electron/bin/umi-ocr` 会一并打入）
  - `release-rust/haoyue-toolbox-Setup-<ver>.exe`（NSIS 安装包；脚本按 PATH → 官方安装目录 →
    electron-builder 缓存顺序自动查找 `makensis`）
- 版本号：`native/Cargo.toml` 的 `workspace.package.version` 必须与 `package.json` 一致，
  CI 会校验两者；发版时一并递增并更新 `CHANGELOG.md`。
- 本地开发运行 `cargo run` 时，模型读取 `native/assets/models/hivision_modnet.onnx`；7z 回退使用仓库
  `electron/bin/7z.exe`；OCR 引擎可放入 `electron/bin/umi-ocr` 或在界面内下载。

## 7. CI 与发布

- `ci.yml` 的 `rust` job（Ubuntu 上的 Node 测试另算）：`cargo check --all-targets`、
  `cargo test -p haoyue-core`、校验 `package.json` 与 `native/Cargo.toml` 版本一致。
- `release.yml` 的 `rust-windows` job：tag push（`v*`）或手动触发时，校验标签 / package.json /
  Cargo.toml 版本一致 → 核心测试 → 未预装 NSIS 时 `choco install nsis` → 运行 `build-release.ps1`
  → 上传 `haoyue-toolbox-Setup-*.exe` 与 `haoyue-toolbox-*-portable.zip` 到该标签的 Release
  （无标签时上传为构建产物）。与 Electron 的 `windows` job 并行，Release 创建做了并发容错。
- 发布资产名固定为 ASCII：`haoyue-toolbox-Setup-<version>.exe`、`haoyue-toolbox-<version>-portable.zip`。

## 8. 排查要点

- **提示未找到 7z.exe**：安装包/便携包缺少 `bin/7z.exe`，重新打包或重新安装；安全软件误隔离时加信任。
- **OCR 不可用**：文档工具 → 文字识别 → 下载 OCR 引擎（约 40 MB）；内网可用 `HAOYUE_OCR_ENGINE_URL` 指向自建镜像并预置 `HAOYUE_OCR_ENGINE_DIR`。
- **Word 转换 / 打印失败**：需本机安装 Microsoft Word 或 WPS Office。
- **PDF 无法渲染**：需 Windows 10 及以上（依赖系统自带的 `Windows.Data.Pdf`）。
- **界面异常**：设置 → 数据与维护 → 导出诊断日志（`%APPDATA%\浩玥工具箱\logs`），附给维护者排查。
- **SmartScreen 提示**：安装包未做代码签名，选择「更多信息 → 仍要运行」。
