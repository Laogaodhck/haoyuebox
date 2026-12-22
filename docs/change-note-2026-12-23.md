# 变更说明 · 2026-12-23

> 适用仓库：`haoyuebox`（浩玥工具箱）
> 变更基准：提交 `10dee81`（feat(native): 新增 Rust 原生桌面端并同步文档与发布流水线）
> 版本状态：**仍为 1.11.4**（未升版本、未提交 git）

本次改动分为两部分：一是原生端 4 项功能增强（图片压缩目标体积、PDF 水印保留文字层、PDF 阅读器增强、应用层单测接入 CI）；二是仓库收敛——**移除 Electron 端全部内容，仅保留 Rust 原生桌面端**。

---

## 一、功能增强

### 1. 图片压缩「目标体积」模式

图片压缩新增按目标文件体积自动调参，在尽量保住画质与分辨率的前提下把单张图片压到指定大小以内。

**行为**
- 压缩方式可选「按质量 / 按目标体积」，目标体积范围 20–20480 KB（默认 500 KB）。
- JPEG：在质量 30–95 之间二分查找满足体积的最高质量；仍超标则按 0.85 倍等比缩小后重试，最多 12 轮，长边下限 64px。
- 极端情况（目标过小）返回尽可能小的结果，并标记「未达目标」，批量处理时在结果汇总中提示未达标数量。
- 支持「最大边长」预限制，先限边再压体积。

**生效入口**
- 原生端：照片工具 → 图片压缩；批量工具 → 体积优化（输出 `{原名}.jpg`）。
- 核心算法：`native/haoyue-core/src/encode.rs` 新增 `encode_to_target()`，返回 `TargetOut { bytes, quality, width, height, fits }`。

**涉及文件**
- `native/haoyue-core/src/encode.rs`：目标体积编码核心及 4 项新增测试。
- `native/haoyue-app/src/views/photo.rs`、`native/haoyue-app/src/views/batch.rs`：压缩方式与目标体积控件、调用逻辑。

> 说明：Electron 端（`js/compress.js`、`index.html`、`tools/test-compress.cjs`）本轮曾同步实现同一能力并通过 41 项单测，随后按要求随 Electron 端整体移除；最终仓库中该功能仅存在于 Rust 原生端。

### 2. PDF 文字水印「保留文字层」模式（原生端）

文档水印的文字水印新增「保留文字层（矢量叠加）」，不再把 PDF 逐页栅格重建，而是把水印文字作为矢量信息叠加到原 PDF 上。

**行为与优势**
- 原图内容不重编码，PDF 体积增量小；水印文字可选中、可搜索、可复制。
- 支持位置（九宫格 / 平铺）、字号、颜色、不透明度、旋转角度，并正确处理页面 `/Rotate` 与继承的 MediaBox。
- 字体来源：系统字体按 `simhei.ttf` → `simkai.ttf` → `simfang.ttf` → `Deng.ttf` → `msyh.ttf` → `arial.ttf` 顺序查找，可用环境变量 `HAOYUE_PDF_FONT` 指定；仅嵌入用到的字符子集。
- **自动回退**：未找到可用字体、目标字体缺字或遇到无法处理的 PDF 时，自动转回原 150 DPI 栅格重建流程；批量结果会提示「N 个 PDF 已回退栅格模式」。
- 默认开启，可在水印面板取消勾选以强制使用原栅格方式。

**涉及文件**
- 新增 `native/haoyue-app/src/ttf_subset.rs`（570 行）：纯 Rust TrueType 解析与最小子集化——表目录、cmap format 4/12、hmtx/loca/glyf、复合字形组件重映射、sfnt 重建、head 校验和修正；2 项单测。
- 新增 `native/haoyue-app/src/pdf_watermark.rs`（494 行）：向 PDF 追加矢量文字水印（Type0 / CIDFontType2 / Identity-H、FontFile2 子集嵌入、ToUnicode CMap、透明度 ExtGState、坐标与旋转换算）；1 项含真实渲染校验的单测。
- `native/haoyue-app/src/views/docs.rs`：水印面板新增复选框、先矢量后栅格的分支与回退计数。
- `native/haoyue-app/src/main.rs`：注册新模块。

### 3. 原生 PDF 阅读器：缩略图侧栏 + 适应宽度

**行为**
- **页面缩略图侧栏**（默认显示，可勾选关闭）：后台线程分批（每批 12 页）以 72 DPI 渲染页面缩略图并缩至长边 120px，经通道回传纹理，不阻塞主界面；点击缩略图跳转到对应页，加载中显示占位。
- **适应宽度**（默认开启）：按当前页实际页面尺寸（含 MediaBox 与 `/Rotate`）和可用内容宽度自动计算缩放，窗口或参数栏尺寸变化时实时适配；手动缩放（按钮、Ctrl+滚轮、键盘）后自动退出该模式，可随时点回；工具栏展示「第 x / y 页 · z%」状态。

**涉及文件**
- `native/haoyue-app/src/pdf.rs`：新增 `page_sizes_pt()`（读取并继承 MediaBox、`/Rotate`，异常时回退 A4 尺寸）。
- `native/haoyue-app/src/views/docs.rs`：阅读器状态扩展（页面尺寸、缩略图缓存与接收通道）及界面布局改造。

### 4. 应用层单测接入 CI

- `.github/workflows/ci.yml` 的 `rust` job 在核心单测后新增：
  ```
  cargo test --manifest-path native/Cargo.toml -p haoyue-app -- --skip 状态查询不崩溃
  ```
- 被跳过的「状态查询不崩溃」会调用 `reg.exe` 查询注册表，在受限环境中会被拦截；常规 Windows 环境可单独运行。
- `.github/workflows/release.yml` 打包前同样执行核心与应用层两套单测。

---

## 二、仓库收敛：移除 Electron 端，仅保留 Rust 原生端

### 删除内容（138 个受跟踪文件，约 6.5 万行）

| 类别 | 内容 |
|------|------|
| Electron 源码 | `electron/`（主进程、预加载、归档/图标/打印等模块） |
| 渲染层 | `js/`（30 个模块）、`css/`、`index.html` |
| 构建与测试 | `tools/`（49 个测试/构建脚本）、`vendor/`（23 个第三方库，含 pdf.js、mammoth 等） |
| 包管理 | `package.json`、`package-lock.json`、`eslint.config.js`、`.prettierignore`、`.prettierrc.json`、`start.bat` |
| 旧文档 | `docs/` 下 9 份 Electron 时代文档（架构总览、评估、缺陷报告、OCR 专项报告、安全兼容性等） |
| 本地残留 | `node_modules/`、`release-build/`、`release-build-win7/`（不入库，本地清理） |

删除后，仓库受跟踪文件仅位于 `native/`、`docs/` 和根目录配置/说明文件。

### 原生资源迁移

| 资源 | 原位置 | 新位置 | 说明 |
|------|--------|--------|------|
| 7-Zip 命令行与库 | `electron/bin/7z.exe`、`7z.dll` | `native/bin/` | 打包时复制到安装目录与便携包的 `bin/` |
| 应用图标 | `assets/icon.ico`、`icon.png` | `native/assets/` | `theme.rs`、`installer.nsi` 同步引用 |
| 本地 OCR 引擎 | `electron/bin/umi-ocr/` | `native/bin/umi-ocr/` | 本地目录，已加入 `.gitignore`；仍支持界面按需下载安装 |

### 运行期资源查找调整（`native/haoyue-app/src/assets.rs`）

- 查找顺序：exe 同级 → exe 下的 `resources/` → 上级目录 → 上上级目录 → 用户数据目录 → 开发树 `native/assets`、`native/bin`。
- 移除了对旧 Electron 路径的回退；7-Zip 固定识别 `bin/7z.exe`，RapidOCR 固定识别 `bin/umi-ocr/RapidOCR-json.exe`。
- 原生端安装包/便携包内的 `bin/`、`models/`、`archive.ico` 结构保持不变，已有用户的安装目录无需调整。

### 打包与安装脚本

- `native/build-release.ps1`：7z 与 OCR 引擎改为从 `native/bin/` 取用，并同时打包 `7z.dll`；去除对旧版 Electron 路径与 electron-builder 缓存的相关描述。
- `native/packaging/installer.nsi`：安装/卸载图标路径改为 `..\assets\icon.ico`。
- 清理 `haoyue-core`、`haoyue-app` 源码注释中对已删除 `js/` 与 Electron 实现的引用（仅注释变动，无逻辑改动）。

### CI / 发布 / 仓库配置

- `ci.yml`：仅保留 `rust` job——`cargo check --all-targets`、`haoyue-core` 单测、`haoyue-app` 单测（跳过注册表探测用例）。
- `release.yml`：仅保留 `rust-windows` job——标签版本校验改读 `native/Cargo.toml`；单元测试后安装 NSIS（未预装时）并执行 `native/build-release.ps1`；支持 tag 推送与 `workflow_dispatch` 补发/仅出 artifact。Electron 构建、Win7 兼容包、浏览器版与 electron-updater 通道不再产出。
- `dependabot.yml`：依赖巡检由 npm 改为 cargo（`/native`），保留 GitHub Actions 巡检。
- `.gitignore` / `.gitattributes`：按 Rust 单端重写（忽略 `native/target/`、`release-rust/` 等；`*.onnx` 标记 binary，`*.ps1` / `*.nsi` 固定 CRLF）。

### 文档

- 重写 `README.md`（Rust 单端说明：安装升级、OCR 按需下载、开发命令、发布流程、目录结构、许可）、`docs/native-rust.md`（平台约束、资源位置、构建测试、CI 与排查）、`VENDOR.md`（Rust 依赖 10 项、7-Zip 26.03、MODNet 模型、RapidOCR 资产登记）。
- `CHANGELOG.md` 顶部新增 `[Unreleased] - 2026-12-23` 条目；`2026-12-22` 的 Unreleased 条目补充 4 项功能增强说明；历史条目保留原样。

---

## 三、兼容性与影响

- **用户数据**：原生端数据目录、设置键与旧版保持一致，已安装用户升级不受影响。
- **旧版 Electron 入口**：不再构建与发布；已安装的 Electron 版可继续使用，但不会再有更新。
- **OCR 引擎**：界面在线下载路径不变（`ocr-engine-2.1.5` 资产）；手动放置目录改为 `bin/umi-ocr/`，原生安装目录/便携包内结构不变。
- **7-Zip**：随安装包分发于 `bin/`（本次补入 `7z.dll`），使用方式不变。
- **版本号来源**：`package.json` 已移除，版本号唯一来源为 `native/Cargo.toml`（工作区继承给两个 crate）。
- **未删除的本地目录**：`.ci-repro/`（内含被其他进程占用的 `app.asar`）本地删除失败，已在 `.git/info/exclude` 忽略，不影响入库与构建。

---

## 四、验证记录（本地）

| 检查 | 结果 |
|------|------|
| `cargo check --manifest-path native/Cargo.toml --all-targets` | 通过，无警告 |
| `cargo test --manifest-path native/Cargo.toml -p haoyue-core` | 72 passed / 1 ignored |
| `cargo test --manifest-path native/Cargo.toml -p haoyue-app -- --skip 状态查询不崩溃` | 35 passed / 2 ignored（需本机 OCR 引擎 / Office）/ 1 filtered |
| YAML 语法校验（`ci.yml`、`release.yml`、`dependabot.yml`） | 解析通过 |
| `native/build-release.ps1` PowerShell 语法检查 | 通过 |
| 原生资源路径抽查 | `native/assets/icon.ico`、`icon.png`、`archive.ico`、`models/hivision_modnet.onnx`、`native/bin/7z.exe`、`7z.dll`、`bin/umi-ocr/RapidOCR-json.exe` 均存在 |

未执行：完整 `build-release.ps1` 打包与 NSIS 编译（耗时且会覆盖现有 `release-rust/` 产物）；原生 GUI 截图复验（阅读器缩略图 / 适应宽度、水印面板、目标体积压缩面板）。

---

## 五、待办与建议

1. **提交与版本**：目前尚未 commit，版本仍为 1.11.4。发版时建议将 `native/Cargo.toml` 的 version 升至 1.12.0（新增功能 + 破坏性仓库调整）后再打 tag。
2. **提交拆分建议**（任选）：
   - 单次提交：`refactor!: 移除 Electron 端，仅保留 Rust 原生端，并补充压缩目标体积 / PDF 矢量水印 / 阅读器增强`
   - 或分两次：先 `feat(native): 压缩目标体积、PDF 水印保留文字层、阅读器缩略图与适应宽度`，再 `refactor!: 移除 Electron 端`。
   - 中文 commit message 建议写入 UTF-8 文件后使用 `git commit -F 文件`，避免 PowerShell 管道编码损失。
3. **发版前复验**：本机运行一次 `native/build-release.ps1`，确认安装包 / 便携包内含 `bin/7z.exe`、`7z.dll`、`archive.ico`、`models/`；实际窗口中目视确认 3 项带界面改动的功能。
4. **CI 首次运行**：推送后确认 windows-latest 上 `haoyue-app` 除跳过用例外的单测全部通过。
5. **清理**：占用解除后可删除本地 `.ci-repro/`；`release-rust/` 待下次打包重新生成。





