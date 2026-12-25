# Rust 原生桌面端（native/）

> 版本：[2.0.4](https://github.com/Laogaodhck/haoyuebox/releases/tag/v2.0.4) · 平台：Windows 10/11 x64 · 许可：MIT

`native/` 是浩玥工具箱的完整桌面实现：**Rust + egui/eframe 0.32**，用单一 exe 承载界面与算法，
不依赖 Chromium、Node 或 WebView。所有照片、文档处理均在本机完成，不调用任何后端服务；
仅「检查更新」「下载 OCR 引擎」「网络检测」在用户触发时访问网络。

> 仓库现仅保留本 Rust 原生端；早期 Electron 实现已移除（历史版本可在 Git 历史与旧 Release 中查看）。

## 1. 功能范围

| 模块 | 能力 |
| --- | --- |
| **首页** | 快捷入口（开始抠图 / 证件排版 / 文档识别）、软件声明、六模块导航卡片 |
| **照片工具** | 证照生成（MODNet 抠图、笔刷修补 / 擦除、白 / 蓝 / 亮蓝 / 红 / 深蓝 / 灰 6 底色 + 自定义、8 种证件规格、300DPI 导出与六寸排版打印）· 图片转换（JPG/PNG/WebP，缩略图列表）· 图片压缩（按质量 / 按目标体积自动二分质量并等比缩小）· 图片合成（横向 / 纵向 / 网格） |
| **排版工具** | 4 步批量排版：模板 → 导入照片 → 预览导出 → 打印；8 种证件规格、5 种相纸（六寸 / A4 / B5 / A5 / A3）、竖向 / 横向、0–15mm 安全边距、裁切线开关、每张份数（1–99，导入后逐张可调）、已导入照片缩略图卡片（等比预览 / 逐张份数 / 移除，随窗口宽度换列）、一版放不下自动分页；可从照片工具取当前成品（「使用照片成品」） |
| **批量工具** | 批量重命名（规则编号 + 逐行自定义名、全部 / 照片 / 文档 / 自定义后缀筛选、冲突与非法名状态、两阶段改名安全回退）· 去除水印 · 格式转换 · 体积优化（按质量 / 按目标体积）· 批量打印（纸张 A4/B5/A5/A3/Letter/4×6、方向、边距、统一旋转 0/90/180/270°、行内逐张旋转 / 重置、缩略图） |
| **文档工具** | 文字识别（RapidOCR-json：中英 / 仅中文 / 英文，图片与 PDF 逐页，智能排版 / 纯文本，对比度拉伸 + 锐化 + 纠偏增强，可取消，导出 TXT / DOCX / Excel）· PDF 工具（合并 / 拆分三种输出形式 / 压缩 / 旋转 ±90° / 提取指定页 / 导出文本 TXT）· 文档转换（图片→PDF 合并 / 单张 / A4 适印与质量；PDF→PNG/JPG；Word→PDF）· 文档水印（文字 / 图片、九宫格定位、平铺、0–360° 旋转，图片与 PDF 逐页，A4 预览；PDF 文字 / 图片水印可选「保留文字层」矢量叠加（图片水印以图像 XObject + SMask 嵌入），字体自动子集化嵌入，缺字体或缺字时自动回退栅格重建）· PDF 阅读器（50–300% 缩放、适应宽度、页面缩略图侧栏、键盘翻页、Ctrl+滚轮）· 文档打印队列（勾选 / 排序 / 移除、页码范围、打印机 / 份数 / 单双面，列队或合并打印） |
| **压缩工具** | 7z / ZIP 压缩（密码、加密文件名仅 7z、等级预设、分卷）· 16 种格式解压（覆盖策略、目标位置策略、多选解压队列）· 压缩包内容浏览 · 压缩包图标关联（`HKCU` 用户级，`.7z` / `.zip` → `archive.ico`，不改已有系统关联，可恢复） |
| **系统工具** | 功能菜单 · 网络检测（端口连通性 + DNS 解析 + 本机网卡信息）· 打印机（默认打印机、添加打印机向导、系统打印设置、测试页）· 设置（深 / 浅 / 跟随系统主题、界面缩放（自动跟随屏幕 / 手动 90%–130%）、启动回首页、窗口位置与大小记忆、数据目录、导出诊断日志、备份 / 恢复 / 清空设置、检查更新与下载安装）· 软件卸载（已安装程序列表、搜索、卸载、打开安装目录）· 垃圾清理（临时文件等分类扫描、修改时间过滤、清理） |

通用交互：按屏幕逻辑分辨率自动缩放界面（可手动倍率）、按窗口尺寸自适应布局（窄窗自动折叠侧栏并压缩边距 / 隐藏次要文字，
参数栏宽度与首页卡片列数随可用宽度调整）、左侧可折叠导航、参数栏可拖拽调宽、窗口内统一拖放（按当前模块分派文件）、
后台线程执行耗时任务并轮询结果（界面不阻塞）、单实例运行（重复启动时提示已有窗口，`HAOYUE_ALLOW_MULTI=1` 可关闭）、
跟随系统深色模式（1.5 秒轮询）、窗口位置 / 大小 / 最大化状态记忆、统一 Toast 提示。

其他能力：PDF 旋转 ±90°、PDF 按页提取与文本提取、设置版本化迁移与自动备份、导出诊断日志、打开数据目录、
添加打印机向导、批量打印行内逐张旋转、PDF 阅读器缩略图侧栏与适应宽度、软件卸载与垃圾清理。

## 2. 工程结构

```
native/
├── Cargo.toml / Cargo.lock     # workspace：haoyue-core + haoyue-app（版本 2.0.4）
├── haoyue-core/                # 纯算法核心（无 UI、可脱离窗口单测）
│   └── src/
│       ├── specs.rs            # 证件规格模板（8 种）
│       ├── units.rs / dpi.rs   # 毫米 / 像素 / 微米换算，PNG pHYs / JPEG JFIF DPI 写入
│       ├── layout.rs           # 相纸排版、分页、方向与边距
│       ├── compose.rs          # 图片合成（拼接 / 网格）
│       ├── segment.rs          # MODNet ONNX 抠图 + 导向滤波 / 滞后阈值 / 连通域等后处理
│       ├── skin.rs / edit.rs   # 肤色检测美白、笔刷蒙版、撤销栈、换底合成
│       ├── crop.rs             # 规格裁剪与头部自动对齐
│       ├── dewatermark.rs      # 去水印选区 / 蒙版 / 马赛克
│       └── encode.rs           # JPG / PNG / WebP 编码（带 DPI、透明拍平、目标体积模式）
├── haoyue-app/                 # egui 界面与 Windows 平台能力
│   ├── build.rs                # 构建期嵌入应用图标与 VERSIONINFO 版本资源
│   ├── src/main.rs             # 入口、窗口参数、单实例检查（single_instance.rs）
│   ├── src/app.rs              # 窗口外壳、导航、路由、全局 Toast、窗口级拖放、主题、自动缩放与窗口状态轮询
│   ├── src/responsive.rs       # 界面自动缩放、布局断点 / 边距、窗口尺寸适配与参数栏宽度计算
│   ├── src/state.rs            # settings.json 读写、版本化迁移（SCHEMA_VERSION）、旧品牌目录迁移
│   ├── src/theme.rs / views/icons.rs  # 配色（深 / 浅 / 跟随系统）、字体、自绘线性图标
│   ├── src/sysutil.rs          # 已安装软件枚举与卸载、垃圾扫描 / 清理、系统深浅色检测
│   ├── src/printing.rs         # GDI 静默打印（CreateDCW / StretchDIBits，份数 / 单双面）
│   ├── src/text.rs / text_print.rs    # GDI 文字栅格化、纯文本按 A4 分页打印
│   ├── src/pdf.rs / pdf_render.rs     # PDF 合并 / 拆分 / 旋转 / 压缩；WinRT 逐页渲染
│   ├── src/pdf_watermark.rs    # PDF 矢量文字 / 图片水印（字体按文本字形覆盖选择、子集嵌入，保留原图与文字层）
│   ├── src/ttf_subset.rs       # TrueType 字体解析与最小子集化（纯 Rust）
│   ├── src/word.rs / office.rs        # Office/WPS COM 转 PDF 与打印；DOCX / XLSX 最小 OOXML 导出
│   ├── src/ocr.rs / ocr_enhance.rs    # RapidOCR-json 管道、引擎下载安装、图像增强、智能排版
│   ├── src/watermark.rs        # 文字 / 图片水印绘制（旋转、平铺、九宫格）
│   ├── src/archive_icons.rs    # 压缩包图标关联（HKCU）
│   ├── src/assets.rs / diag.rs / task.rs  # 资源定位、诊断日志、后台任务
│   └── src/views/              # home / photo / sheet / batch / docs / archive / system（任务逻辑拆入 *_tasks.rs）
├── assets/
│   ├── models/hivision_modnet.onnx    # 人像抠图模型（约 24.7 MB，随仓库）
│   ├── scripts/*.ps1                  # 内嵌脚本：PDF 渲染、Word 转换 / 打印
│   ├── icon.ico / icon.png            # 应用图标（exe 资源嵌入、窗口、快捷方式与安装包）
│   └── archive.ico                    # 压缩包图标
├── bin/                        # 随包外部二进制（7z.exe / 7z.dll；本地可放 umi-ocr，不入库）
├── packaging/installer.nsi     # NSIS 安装包脚本
└── build-release.ps1           # 本地一键打包（cargo build + 便携 zip + NSIS）
```

资源在运行期的查找顺序：exe 同级 → `resources/` → 上级目录 → 上两级 → 用户数据目录 →
开发树 `native/assets` 与 `native/bin`（便于 `cargo run` 直接调试）。

## 3. 外部组件与系统依赖

| 组件 | 获取方式 | 说明 |
| --- | --- | --- |
| 抠图模型 `hivision_modnet.onnx` | 随仓库与安装包分发 | MODNet 权重（约 24.7 MB），由 tract-onnx 纯 Rust CPU 推理；来源见 [VENDOR.md](../VENDOR.md) |
| 7-Zip `7z.exe` / `7z.dll` | 随仓库 `native/bin/`，打包时复制到 `bin/` | 压缩 / 解压 / 列表解析全部经参数数组调用，不经 shell |
| OCR 引擎 | 应用内按需下载 | Release 资产 `haoyue-ocr-engine-2.1.5.zip`（RapidOCR-json），GitHub → `gh-proxy.com` → `ghproxy.net` 镜像回退；解压校验后装到 `%APPDATA%/浩玥工具箱/ocr-engine/umi-ocr`；也可手动放到 `bin/umi-ocr/`；可用 `HAOYUE_OCR_ENGINE_DIR` / `HAOYUE_OCR_ENGINE_URL` 覆盖。**无内置 Tesseract 回退** |
| PDF 渲染 | 系统自带 `Windows.Data.Pdf`（WinRT） | 通过内嵌 PowerShell 脚本调用，仅需 Windows 10/11，不引入 pdfium/mupdf 二进制 |
| PDF 水印字体 | 系统字体目录 `%WINDIR%\Fonts` | 按 `simhei.ttf` → `simkai.ttf` → `simfang.ttf` → `Deng.ttf` → `msyh.ttf` → `arial.ttf` 依次检查字形覆盖，优先选包含水印全部字符的字体；可用 `HAOYUE_PDF_FONT` 指定；无可用字体或缺字时回退栅格重建 |
| Word → PDF / Word 打印 | 本机 Microsoft Word 或 WPS Office | 经 PowerShell 调用 COM 接口；未安装时界面明确提示 |
| 打印 | Windows GDI | 直接绘制内存位图到打印机 DC，静默无弹窗；支持份数与单双面 |
| 检查更新 | `curl.exe` 访问 GitHub API | 仅匹配 `haoyue-toolbox-Setup-*.exe` 原生资产，下载到临时目录后以 `/S` 安装；便携包不自动更新 |
| 诊断日志 | `%APPDATA%/浩玥工具箱/logs/` | `app-YYYY-MM-DD.log`，按天保留最近 10 份；设置页可合并导出为纯文本 |

## 4. 用户数据

- 数据目录：`%APPDATA%\浩玥工具箱`（卸载与覆盖安装均保留）。
- `settings.json`：主题（深 / 浅 / 跟随系统）、界面缩放（自动跟随屏幕 / 手动倍率）、窗口大小 / 位置 / 最大化（按逻辑点存储）、启动页、换底色、规格、打印机、导出格式、导航折叠、参数栏宽度等；
  原子写入（临时文件 + 改名）；带 `schema_version` 并自动迁移旧版本结构；解析失败回退默认并写回、保留损坏原文件；兼容带 BOM 的旧设置文件。
- 版本迁移或覆盖安装前后自动快照备份设置（保留最近 3 份），设置页可手动备份 / 恢复。
- 首次启动若检测到旧品牌目录 `%APPDATA%\尊泓工具箱` 且新目录不存在，则整体复制迁移一次（旧目录保留）。
- 设置备份 / 恢复为用户选择的 JSON 文件；安装包卸载仅移除程序目录与快捷方式、注册表卸载项，不删除用户数据。
- OCR 引擎位于 `%APPDATA%\浩玥工具箱\ocr-engine\umi-ocr`（校验 9 个关键文件后视为就绪）。

## 5. 平台约束与实现特点

| 方面 | 说明 |
| --- | --- |
| 运行环境 | 单一 `haoyue-toolbox.exe`（egui/eframe），仅 Windows 10/11 x64，无浏览器版与 Win7 兼容包 |
| 人像抠图 | MODNet ONNX + 纯 Rust 后处理 |
| PDF 渲染 | WinRT `Windows.Data.Pdf`（需 Win10/11） |
| Word → PDF | 本机 Word / WPS COM 另存为 PDF（支持 `.doc` / `.docx`） |
| 应用内更新 | 检查 → 下载 `haoyue-toolbox-Setup-*.exe` → 静默安装 |

发布资产名固定为 ASCII：`haoyue-toolbox-Setup-<version>.exe`、`haoyue-toolbox-<version>-portable.zip`；
应用内更新器只挑选 `haoyue-toolbox-Setup-*` 资产。

## 6. 构建、测试与打包

需要 Rust stable（edition 2021）与 Windows 10/11；制作安装包需要 NSIS（`makensis`）。

```bash
cargo check --manifest-path native/Cargo.toml --all-targets
cargo test  --manifest-path native/Cargo.toml --workspace
cargo run   --manifest-path native/Cargo.toml -p haoyue-app
cargo build --release --manifest-path native/Cargo.toml -p haoyue-app
powershell -ExecutionPolicy Bypass -File native/build-release.ps1
```

- 测试规模：`haoyue-core` 72 项（另 1 项真模型推理标记 ignored）；`haoyue-app` 55 项
  （52 通过 + 2 项需本机 OCR 引擎 / Office 的 ignored；其中「状态查询不崩溃」会调用 `reg.exe`，
  在限制注册表访问的沙箱内会被拦截，属环境限制）。
- CI 运行 `haoyue-app` 应用层单测（跳过依赖本机环境的「状态查询不崩溃」用例）。
- 打包脚本 `native/build-release.ps1` 产物：
  - `release-rust/haoyue-toolbox.exe`
  - `release-rust/haoyue-toolbox-<ver>-portable.zip`（exe + models + bin，本地若存在 `native/bin/umi-ocr` 会一并打入）
  - `release-rust/haoyue-toolbox-Setup-<ver>.exe`（NSIS 安装包；脚本按 PATH → 官方安装目录 →
    旧版打包缓存顺序自动查找 `makensis`）
  - `release-rust/SHA256SUMS.txt`（便携包 / 安装包 / 主程序的 SHA-256 校验和，LF 换行，兼容 `sha256sum -c`）
- 版本号：唯一来源为 `native/Cargo.toml` 的 `workspace.package.version`（两个 crate 经 `version.workspace = true` 继承）；
  发版时递增并更新 `CHANGELOG.md`。
- 本地开发运行 `cargo run` 时，模型读取 `native/assets/models/hivision_modnet.onnx`；7z 读取 `native/bin/7z.exe`；
  OCR 引擎可放入 `native/bin/umi-ocr`（不入库）或在界面内下载。

## 7. CI 与发布

- `ci.yml` 的 `rust` job：`cargo fmt --all -- --check`、`cargo check --all-targets`、
  `cargo clippy --workspace --all-targets -- -D warnings`、`cargo test -p haoyue-core`、
  `cargo test -p haoyue-app`（跳过注册表探测用例）。
- `release.yml` 的 `rust-windows` job：tag push（`v*`）或手动触发时，校验标签与 `native/Cargo.toml` 版本一致 →
  核心与应用层单测 → 未预装 NSIS 时 `choco install nsis` → 运行 `build-release.ps1`
  → 上传 `haoyue-toolbox-Setup-*.exe`、`haoyue-toolbox-*-portable.zip` 与 `SHA256SUMS.txt` 到该标签的 Release
  （无标签时上传为构建产物）。
- Dependabot 每周巡检 `native` 的 Cargo 依赖与 GitHub Actions。

## 8. 排查要点

- **提示未找到 7z.exe**：安装包/便携包缺少 `bin/7z.exe`（开发树为 `native/bin/7z.exe`），重新打包或重新安装；安全软件误隔离时加信任。
- **OCR 不可用**：文档工具 → 文字识别 → 下载 OCR 引擎（约 40 MB）；内网可用 `HAOYUE_OCR_ENGINE_URL` 指向自建镜像并预置 `HAOYUE_OCR_ENGINE_DIR`。
  「OCR 引擎加载失败」时先看提示与诊断日志（`logs/app-*.log` 中 `[ocr] OCR 引擎握手失败` 记录退出码与引擎输出）；
  引擎启动统一传相对模型路径 `--models=models`，避免中文安装目录导致 RapidOCR-json 崩溃。
- **Word 转换 / 打印失败**：需本机安装 Microsoft Word 或 WPS Office。
- **PDF 无法渲染**：需 Windows 10 及以上（依赖系统自带的 `Windows.Data.Pdf`）。
- **界面异常**：设置 → 数据与维护 → 导出诊断日志（`%APPDATA%\浩玥工具箱\logs`），附给维护者排查。
- **SmartScreen 提示**：安装包未做代码签名，选择「更多信息 → 仍要运行」。
