# v2.0.0 变更说明 · 2026-12-23

> 适用仓库：`haoyuebox`（浩玥工具箱）
> 发布标签：[`v2.0.0`](https://github.com/Laogaodhck/haoyuebox/releases/tag/v2.0.0)（2026-12-23）
> 提交范围：`10dee81` → `c3e9958`（功能增强、P0/P1/P2 与仓库收敛）→ `472e7f4`（PDF 水印字体选择修复）

本版本是**首个仅保留 Rust 原生桌面端**（`native/`）的正式发布：移除 Electron 端全部内容，补齐 P0/P1/P2 评估项，
并在 GitHub Actions 完成格式、Clippy、单测、打包与 Release 上传的完整流水线。

## 一、P0 / P1 / P2 增强

### P0
- **批量任务并行与进度 / 取消**：批量重命名、去水印、格式转换、体积优化等任务按分块并行（rayon，保持输入顺序），
  界面实时显示已完成进度，支持中途取消。
- **设置版本化与损坏保护**：`settings.json` 增加 `schema_version`（当前 v2），旧结构自动规范化迁移
  （界面缩放、窗口状态、主题等字段带范围钳制）；解析失败回退默认值并保留原文件；迁移前自动快照备份（保留最近 3 份）。
- **版本与打包校验**：版本升至 **2.0.0**；`native/build-release.ps1` 生成 `SHA256SUMS.txt`（LF 换行，兼容 `sha256sum -c`）。

### P1
- **PDF 阅读器**：缩略图后台渲染支持取消；当前页就绪后自动预渲染下一页，命中邻页缓存直接切换。
- **OCR 引擎安装**：校验安装包 9 个关键文件、显示解压进度、支持从本地 zip 导入、解压到临时目录后原子替换安装目录。
- **PDF 能力补齐**：
  - 图片水印支持矢量叠加（图像 XObject + 软蒙版 SMask），保留原页面内容；
  - 新增「提取指定页」（页码范围）与「导出文本（TXT）」（支持按页提取）。
- **PDF 文字水印字体选择**：`load_system_font_for(text)` 依次检查系统字体（黑体 / 楷体 / 仿宋 / 等线 / 微软雅黑 / Arial）
  并优先选择覆盖水印全部字符的字体，可用 `HAOYUE_PDF_FONT` 指定；无可用字体或缺字时回退栅格重建。

### P2
- **系统工具**：新增「软件卸载」（枚举 HKLM 64/32 + HKCU 已安装程序、搜索、卸载、打开安装目录）与
  「垃圾清理」（临时目录 / 崩溃转储 / WER 归档等分类扫描、按修改时间过滤、确认后清理并统计释放空间）；
  清理首页占位文案。
- **体验优化**：单实例运行（重复启动提示已有窗口，`HAOYUE_ALLOW_MULTI=1` 可跳过）；主题支持「跟随系统」；
  界面缩放 90–130%；窗口位置 / 大小 / 最大化状态记忆（延迟防抖保存）。
- **工程质量**：CI 增加 `cargo fmt --all -- --check` 与 `cargo clippy --workspace --all-targets -- -D warnings`；
  视图层补充纯逻辑单测（`elide` / `mix` / `for_label`）；`docs` / `batch` / `photo` 视图任务逻辑拆分至 `*_tasks.rs`。

## 二、Rust 原生端功能范围

- 六模块：照片工具（证照生成 / 图片转换 / 图片压缩含目标体积 / 图片合成）、排版工具（4 步批量排版）、
  批量工具（重命名 / 去水印 / 格式转换 / 体积优化 / 批量打印）、文档工具（OCR / PDF 工具 / 文档转换 / 水印 / PDF 阅读器 / 打印队列）、
  压缩工具（7z / ZIP 压缩解压 / 内容浏览 / 图标关联）、系统工具（功能菜单 / 网络检测 / 打印机 / 设置 / 软件卸载 / 垃圾清理）。
- 本地能力：MODNet 人像分割（纯 Rust tract 推理）、RapidOCR-json 按需下载、WinRT `Windows.Data.Pdf` 渲染、
  Word / WPS COM 转换与打印、GDI 静默打印、纯 Rust TrueType 子集化与 PDF 矢量水印。
- 发布资产：`haoyue-toolbox-Setup-2.0.0.exe`（NSIS 安装版）、`haoyue-toolbox-2.0.0-portable.zip`（便携包）、
  `SHA256SUMS.txt`；OCR 引擎仍按需下载（`haoyue-ocr-engine-2.1.5.zip`）。

## 三、仓库收敛（移除 Electron 端）

- 删除 Electron 全部内容（138 个受跟踪文件）：`electron/`、`js/`、`css/`、`vendor/`、`tools/`、`index.html`、
  `package.json` / `package-lock.json`、ESLint / Prettier 配置、`start.bat` 及 Electron 时代旧文档。
- 原生资源迁移：7-Zip 与 OCR 引擎目录改为 `native/bin/`；图标迁入 `native/assets/`；`assets.rs` 去除旧 Electron 路径回退。
- 配置更新：`ci.yml` / `release.yml` 仅保留 Rust 作业；Dependabot 改为 cargo（`/native`）+ GitHub Actions；
  `.gitignore` / `.gitattributes` 按 Rust 单端重写。
- 文档重写：`README.md`、`VENDOR.md`、`docs/native-rust.md` 同步为 Rust 单端说明，并保留历史 Release 与 Git 历史可查。

## 四、验证与发布记录

| 检查 | 结果 |
|------|------|
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy --workspace --all-targets -- -D warnings` | 通过 |
| `cargo test -p haoyue-core` | 72 passed / 1 ignored（真模型推理手动触发） |
| `cargo test -p haoyue-app -- --skip 状态查询不崩溃` | 47 passed / 2 ignored（需本机 OCR 引擎 / Office）/ 1 filtered |
| 本地 `native/build-release.ps1` | 生成便携包、NSIS 安装包与 `SHA256SUMS.txt`，`sha256sum -c` 通过 |
| GitHub Actions CI（run `51180755897`） | 格式、编译、Clippy、核心与应用层单测全绿 |
| GitHub Actions 发布（run `51180766729`） | 单测、NSIS 安装、打包与 Release 上传成功 |

发布资产（GitHub Release [`v2.0.0`](https://github.com/Laogaodhck/haoyuebox/releases/tag/v2.0.0)）：

| 资产 | 大小 | 说明 |
|------|------|------|
| `haoyue-toolbox-Setup-2.0.0.exe` | 34,000,514 B | NSIS 安装版（Win10/11 x64） |
| `haoyue-toolbox-2.0.0-portable.zip` | 38,753,348 B | 免安装便携包（exe + models + bin） |
| `SHA256SUMS.txt` | 282 B | SHA-256 校验和（`sha256sum -c` 兼容） |

> 发布过程中修复的 CI 环境问题：`windows-latest` 无中文字体时，原 `load_system_font()` 会选中 `arial.ttf`，
> 导致文字水印测试缺字 panic；现按水印文本字形覆盖选择字体（`472e7f4`），无中文字体环境验证回退栅格模式。

## 五、兼容性与注意事项

- **用户数据**：`%APPDATA%\浩玥工具箱`（设置、日志、OCR 引擎）覆盖安装与卸载均保留；首次启动可自动迁移旧品牌目录。
- **仅 Windows 10/11 x64**：无 Win7 兼容包与浏览器版；安装包未做代码签名（SmartScreen 提示选「更多信息 → 仍要运行」）。
- **依赖系统能力**：PDF 渲染需系统 `Windows.Data.Pdf`；Word → PDF / 打印需本机 Word 或 WPS；OCR 引擎首次使用时联机下载或手动安装。
- **旧版 Electron**：不再构建与发布，已安装的旧 Electron 版可继续使用但不再更新。

## 六、文档同步

- `README.md`：补充当前版本与 v2.0.0 资产直链、校验和说明、新功能与字体选择说明、文档索引。
- `docs/native-rust.md`：更新版本链接、PDF 水印字体选择策略、打包产物 `SHA256SUMS.txt`、发布工作流上传清单。
- `CHANGELOG.md`：将 2.0.0 整理为单一正式版本条目（合并 2026-12-22 未发版记录，补充修复与发布信息）。
- `VENDOR.md`：验证入口同步 fmt / clippy 门禁。
