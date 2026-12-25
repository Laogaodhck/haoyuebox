# 更新日志

本项目所有显著变更记录于此。版本号遵循语义化版本（主版本.次版本.修订号）。

## [2.0.4] - 2026-12-25

> 发布：[v2.0.4](https://github.com/Laogaodhck/haoyuebox/releases/tag/v2.0.4) —— 修复含中文安装目录下 OCR 引擎加载失败

### 修复
- **OCR 引擎加载失败（中文安装目录）**：安装到默认目录 `%LOCALAPPDATA%\Programs\浩玥工具箱` 等含中文路径时，
  调用 RapidOCR-json 传入的 `--models=<绝对路径>` 含非 ASCII 字符会使其在初始化阶段直接崩溃退出（0xC0000409），
  界面误报「OCR 引擎加载失败（缺少模型文件或被安全软件隔离）」。改为以引擎目录为工作目录、传相对模型路径
  `--models=models`；启动前校验本语言所需模型与字典文件并给出具体缺失文件名；握手失败时把退出码、引擎输出与
  stderr 写入诊断日志并在提示中区分异常退出 / 退出码 / 通用原因。

## [2.0.3] - 2026-12-25

> 发布：[v2.0.3](https://github.com/Laogaodhck/haoyuebox/releases/tag/v2.0.3) —— 排版工具「已导入照片」改为缩略图卡片

### 改进
- **排版工具「已导入照片」缩略图卡片**：由文字表格改为响应式缩略图卡片网格——每张显示等比缩略图、序号与文件名
  （超长省略、悬停看全名）、逐张份数与移除按钮；磁盘文件与「照片成品」内存图片均支持，窄窗口自动减少列数并纵向滚动。

## [2.0.2] - 2026-12-24

> 发布：[v2.0.2](https://github.com/Laogaodhck/haoyuebox/releases/tag/v2.0.2) —— 界面自动缩放与响应式布局，适配不同屏幕分辨率

### 新增
- **界面自动缩放与响应式布局（适配不同屏幕分辨率）**：
  - 自动缩放：按显示器逻辑分辨率（物理分辨率 ÷ 系统缩放）计算界面倍率，以 1920×1080 为 1.0（小屏 0.9，
    高分屏按比例放大至 1.4×）；设置页新增「自动（跟随屏幕）」选项并可手动选择 90%–130%。运行时分辨率 / DPI
    变化会重新计算缩放并收拢窗口；新装默认窗口大小按显示器可用区域比例给出且不超出屏幕。
  - 响应式布局：窗口变窄时自动折叠侧栏并压缩边距（<1180 紧凑、<960 极窄、<700 矮窗），极窄时隐藏顶部副标题 /
    署名与 PDF 阅读器缩略图侧栏；参数栏宽度按可用宽度收缩并同步拖拽边界；首页卡片网格在 3 / 2 / 1 列间切换。
  - `settings.json` schema 升至 v3（新增 `ui_scale_auto`）：旧配置按 `ui_scale` 是否偏离 1.0 推断自动 / 手动，
    并将已保存窗口尺寸 / 位置换算为与新缩放无关的逻辑点。

## [2.0.1] - 2026-12-23

> 发布：[v2.0.1](https://github.com/Laogaodhck/haoyuebox/releases/tag/v2.0.1) —— 修复安装后应用图标显示

### 修复
- **桌面快捷方式 / exe 显示系统默认图标**：Rust 可执行文件此前未嵌入 `RT_GROUP_ICON` 资源，安装后的桌面快捷方式、
  任务栏与资源管理器只能显示系统空白图标。新增 `native/haoyue-app/build.rs`，构建期经 `embed-resource` 把
  `assets/icon.ico`（7 档尺寸）与 VERSIONINFO（产品名、文件说明、文件 / 产品版本随 `CARGO_PKG_VERSION` 自动生成）
  嵌入 exe；NSIS 安装器补充安装 `icon.ico`、为开始菜单 / 桌面快捷方式显式指定图标，并调用 `SHChangeNotify`
  刷新外壳图标缓存（覆盖安装旧版也能立即更新）；卸载时同步清理 `icon.ico`。

## [2.0.0] - 2026-12-23

> 发布：[v2.0.0](https://github.com/Laogaodhck/haoyuebox/releases/tag/v2.0.0) —— 首个仅保留 Rust 原生桌面端（`native/`）的正式版本，
> 资产：`haoyue-toolbox-Setup-2.0.0.exe`、`haoyue-toolbox-2.0.0-portable.zip`、`SHA256SUMS.txt`。

### 新增
#### Rust 原生桌面端与基础能力
- **Rust 原生桌面端**（`native/`）：`haoyue-core`（纯算法 crate）+ `haoyue-app`（egui/eframe 0.32 界面与 Windows 平台能力），
  单一 `haoyue-toolbox.exe`，无 Chromium / Node 依赖；六模块（照片 / 排版 / 批量 / 文档 / 压缩 / 系统）与既有功能对齐并补齐缺失项
- **照片工具**：证照生成（MODNet 抠图、笔刷修补 / 擦除、6 底色 + 自定义、8 种证件规格、300DPI 导出与六寸排版）、
  图片转换（JPG/PNG/WebP）、图片压缩（按质量 / **按目标体积**，JPEG 在质量 30–95 二分并最多 12 轮等比缩小）、图片合成（拼接 / 网格）
- **排版工具**：4 步批量排版，8 种规格、5 种相纸、竖向 / 横向、0–15mm 安全边距、裁切线开关、每张份数（1–99，逐张可调）、
  自动分页、可从照片工具取当前成品
- **批量工具**：批量重命名（规则编号 + 逐行自定义名、筛选、自然排序、冲突 / 非法名状态、两阶段安全回退）、去除水印、格式转换、
  体积优化、批量打印（A4/B5/A5/A3/Letter/4×6、方向、边距、统一旋转与行内逐张旋转 / 重置、缩略图）
- **文档工具**：文字识别（RapidOCR-json：中英 / 仅中文 / 英文，图片与 PDF 逐页，对比度拉伸 / 锐化 / 纠偏，智能排版 / 纯文本，可取消，
  导出 TXT / DOCX / Excel）· PDF 工具（合并 / 拆分三种输出形式 / 压缩 / 旋转 ±90° / 提取指定页 / 导出文本 TXT）·
  文档转换（图片→PDF 合并 / 单张 / A4 适印与质量；PDF→PNG/JPG；Word→PDF 经本机 Word / WPS COM）·
  文档水印（文字 / 图片、九宫格、平铺、0–360° 旋转、A4 预览；PDF 文字水印支持「保留文字层」矢量叠加与字体子集嵌入，
  **图片水印支持矢量叠加（图像 XObject + SMask）**）· PDF 阅读器（50–300% 缩放、适应宽度、页面缩略图侧栏、键盘翻页、Ctrl+滚轮）·
  文档打印队列（勾选 / 排序 / 移除、页码范围、打印机 / 份数 / 单双面，列队或合并打印）
- **压缩工具**：7z / ZIP 压缩（密码、加密文件名仅 7z、等级预设、分卷）、16 种格式解压（覆盖策略、目标位置策略、多选队列）、
  压缩包内容浏览、压缩包图标关联（HKCU 用户级，`.7z` / `.zip` → `archive.ico`，不覆盖已有系统关联，可恢复）
- **系统工具**：功能菜单、网络检测（端口 + DNS + 网卡信息）、打印机（默认打印机、添加打印机向导、系统打印设置、测试页）、
  设置（主题 / 启动页 / 数据目录 / 导出诊断日志 / 备份恢复 / 检查更新与下载安装）

#### P0 / P1 / P2 增强
- **批量任务并行与进度 / 取消**：批量重命名、去水印、格式转换、体积优化等按分块并行处理（rayon，保持输入顺序），
  进度实时显示并支持中途取消
- **设置版本化与损坏保护**：`settings.json` 增加 `schema_version`（当前 v2），旧结构自动规范化迁移并钳制非法范围；
  解析失败回退默认并保留原文件；迁移前自动快照备份（保留最近 3 份）
- **PDF 阅读器增强**：缩略图后台渲染可取消；当前页就绪后预渲染下一页、命中邻页缓存直接切换
- **OCR 引擎安装增强**：安装包完整性校验（9 个关键文件）、解压进度显示、支持本地 zip 导入、原子替换安装目录
- **系统工具新增「软件卸载」与「垃圾清理」**：枚举已安装程序（HKLM 64/32 + HKCU，跳过系统组件），支持搜索、查看详情、
  卸载与打开安装目录；垃圾清理覆盖临时目录 / 崩溃转储 / WER 归档等分类，按修改时间过滤（0–720 小时），清理前确认并统计释放空间
- **体验优化**：单实例运行（重复启动提示已有窗口，`HAOYUE_ALLOW_MULTI=1` 可跳过）；主题支持「跟随系统」；界面缩放 90–130%；
  窗口位置 / 大小 / 最大化状态记忆（延迟防抖保存）
- **工程与质量**：CI 增加 `cargo fmt --all -- --check` 与 `cargo clippy --workspace --all-targets -- -D warnings`；
  视图层补充纯逻辑单测（`elide` / `mix` / `for_label`）；`docs / batch / photo` 视图任务逻辑拆分至 `*_tasks.rs`

### 变更
- **仓库仅保留 Rust 原生桌面端**：移除 Electron 版全部内容（`js/`、`electron/`、`css/`、`vendor/`、`tools/`、`index.html`、
  `package.json` / `package-lock.json`、ESLint / Prettier 配置、`start.bat` 及 Electron 专用文档，共 138 个受跟踪文件）；
  Electron 构建产物（Win7 兼容包、浏览器版、electron-updater 通道）不再产出
- 原生资源整理：`7z.exe` / `7z.dll` 迁入 `native/bin/`（随包复制到安装目录与便携包 `bin/`）；图标 `icon.ico` / `icon.png`
  迁入 `native/assets/`；本地 OCR 引擎目录改为 `native/bin/umi-ocr`（gitignore）；`assets.rs` 去除旧版 Electron 路径回退
- CI / 发布：`ci.yml` 仅保留 Rust job（fmt / clippy / `cargo check --all-targets` / 核心与应用层单测）；
  `release.yml` 仅保留 `rust-windows` job（标签版本校验读 `native/Cargo.toml`、单测、按需安装 NSIS、打包并上传 Release）；
  Dependabot 从 npm 改为 cargo（`/native`）+ GitHub Actions
- 文档：`README.md`、`VENDOR.md`、`docs/native-rust.md` 重写为仅 Rust 原生端说明；删除 Electron 专属旧文档；
  新增/更新 `docs/change-note-2026-12-23.md`；新增 `native/build-release.ps1` 与 `SHA256SUMS.txt`

### 修复
- 压缩：ZIP 加密不再传入仅 7z 支持的 `-mhe`；解压未覆盖场景加 `-aos`
- 排版：裁切线按 `show_cutlines` 实际绘制；缓存打印机列表避免逐帧枚举
- 文档打印：输出到用户所选打印机（不再统一走系统默认打印）；合并模式经 `printing::print_images`、DOCX 走本机 Office COM；
  页码按文档真实页数过滤
- 批量模块：默认文件后缀包含 gif；覆盖策略按界面勾选生效
- **PDF 文字水印字体选择**：新增 `load_system_font_for(text)` 按水印文本字形覆盖依次挑选系统字体，避免在缺失中文字体的系统
  （精简 / 英文 Windows、CI 运行器）误选 Arial 导致缺字失败；无可用字体或缺字时保持回退栅格模式
- **本地打包校验和**：`SHA256SUMS.txt` 改用 LF 换行（原 PowerShell `Set-Content` 输出 CRLF，导致 GNU `sha256sum -c` 报找不到文件）

### 测试
- 本地：`haoyue-core` 72 passed / 1 ignored（真模型推理手动触发）；`haoyue-app` 共 50 项，
  常规运行 47 passed / 2 ignored（需本机 OCR 引擎 / Office）/ 1 filtered（受限沙箱跳过注册表探测用例）；
  `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过
- 发布：CI（run `51180755897`）全绿；发布工作流（run `51180766729`）成功上传 `Setup-2.0.0.exe`、`2.0.0-portable.zip` 与 `SHA256SUMS.txt`
- 本地打包：`native/build-release.ps1` 生成便携包、NSIS 安装包与 `SHA256SUMS.txt`，`sha256sum -c` 三项通过

## [1.11.4] - 2026-11-27

### 移除
- 移除批量工具 → 结业证打印（Excel 模板导入、逐行校验、套位偏移校准、证书底图预览、逐张确认打印）
- 删除 `js/cert-print.js`、`assets/cert/page-a.jpg` / `page-b.jpg` 预览底图与 `tools/test-cert-print.cjs`
- 同步清理 `index.html` 入口卡片 / 面板 / 脚本引用、`js/app.js` 路由与模块初始化、`js/batch.js` 面板清单、`css/style.css` 相关样式、`tools/check-refs.cjs` 底图校验与 `tools/test-dom.cjs` 断言
- 批量工具菜单 6 → 5 张卡片；渲染层 IIFE 31 → 30 个；`npm test` 32 → 31 套件

### 兼容性
- 仅移除结业证打印，其他模块、IPC 通道与打印链路不变；需要该功能的用户可继续使用 1.11.3

## [1.11.3] - 2026-11-26

### 修复
- 结业证实物尺寸按用户确认修正为 **175×125mm**（16K 纸对折实测）：`PAGE_MM` 改为 `{w:175,h:125}`，`FIELDS_A/FIELDS_B` 全部 x/y/maxW 按 175/185（0.946）与 125/130（0.962）等比缩放
- 字段字号由 12pt 调为 **11.5pt**，随版面收窄同步缩小，仍与实物证书印刷字接近
- 打印纸张改为自定义 **175×125mm**，位图 8px/mm（1400px），仍低于常见驱动 2048px 光栅行宽；预览底图、校准页、预览标题、确认提示同步为 175×125mm
- 按底图重新核对字段落位：第1页发证日期上移贴回横线（110.9 → 107.7mm）；第2页性别右移避开「性別」、省份/街道右移避开「系」「市」、起始年份左移避开「年」、结束月份左移避开「月」；底部发证日期改为「2026 年 07 月 01 日」正确顺序（年 45.4 / 月 59.0 / 日 71.0mm）
- 新增回归断言：页面尺寸 175×125mm、全部字段落在版面内

### 兼容性
- 仅几何尺寸与坐标变化，打印链路（`print:printImage` 单页发送、无边距、逐张确认）与 Excel 模板字段不变
- 旧偏移数据（按打印机名记忆）仍有效，换纸后仍建议先试打校准页微调 1–2mm

## [1.11.2] - 2026-11-26

### 修复
- 依据 `moban` 带尺照片实测，实物为 **16K 纸对折 185×130mm**，此前按 docx 页面 210×148mm（A5）排版偏大：版面、全部字段坐标与字宽按 0.88 等比缩放；字号由 14pt 调回 **12pt**，与实物证书印刷字一致
- 打印纸张由 `A5` 改为自定义 **185×130mm**，避免驱动把超宽内容换行；预览底图、校准页、预览标题同步改为 185×130mm
- 结业证打印光栅密度由 12px/mm（305dpi）降为 8px/mm（203dpi）：部分针式 / 标签打印机驱动的光栅行宽上限约 2048px，2520px 整页会被驱动换行，表现为身份证号 / 发证日期被拆到纸张左右两端
- 第2、3页字段按底图重新校准：姓名、性别、年龄、省/市/街道、起止日期、学校、项目、科目/成绩、发证日期；发证日期底部建议实打后用偏移再微调 1–2mm
- 打印物理尺寸、字段坐标、无边距参数均不变，仅降低位图分辨率
- 新增回归断言：页面尺寸 185×130mm、打印光栅宽度不超过 2048px

## [1.11.1] - 2026-11-26

### 修复
- 结业证预览与打印：证书编号（身份证号）字号 11pt → 14pt，发证日期 12pt → 14pt，与预印证书上的印刷字大小一致
- 两处发证日期（第1页封面、第2页底部）同步调整，并按字号变化反向微调 y 值，保持基线位置不变

### 变更
- 结业证打印由「一次性批量发送」改为「逐张确认」：按钮改为「打印」，首次点击发送第 1 张，之后每次点击发送下一张，状态栏提示当前张号与下一张操作；全部发送后按钮自动复位
- 单张生成、单张发送，避免人数多时一次性生成全部页面造成卡顿；每张打印前可检查并更换预印纸
- 打印进度与学员列表、偏移、打印机绑定：重新导入、切换打印机或调整偏移后自动从第 1 张重新开始

### 兼容性
- 字号调整仅影响字段字号；打印 IPC 仍为 `printImage` 单页调用，A5 横向 / 无边距与字段坐标不变
- 身份证号仍受 52mm 行宽约束，超宽时自动等比缩小

## [1.11.0] - 2026-11-26

### 新增
- 结业证打印新增证书底图预览：导入后每张学员卡片直接叠加实物证书扫描件与导入数据，所见即所得
- 大图预览页：点击卡片查看同一学员的两张 A5（封面 + 第1页 / 第2、3页），支持上一位 / 下一位、Esc 关闭、方向键切换
- 「隐藏底图 / 显示底图」切换：白底模式便于核对字段坐标；预览叠加当前套位偏移，实际打印不打印底图
- 新增底图资源 `assets/cert/page-a.jpg`、`page-b.jpg`（已抹除示例证书编号）

### 兼容性
- 打印链路不变：仍为 A5 横向、无边距、每人 2 张；`pageDataUrl` 输出纯白页，不含底图
- 底图为实物照片，受拍摄角度影响可能存在毫米级透视偏差，已在校验与页面提示中说明

### 测试
- `tools/test-dom.cjs` 新增预览弹层控件断言
- `tools/check-refs.cjs` 新增预览底图存在性与体积校验

### 文档
- README 补充底图预览、白底核对与预览底图说明；架构文档同步 1.11.0

## [1.10.0] - 2026-11-26

### 新增
- Windows 7 / 8 / 8.1 兼容包：新增 `npm run dist:win7`，固定 Electron 22.3.27（最后一个支持 Win7 的版本），产出 `*-win7.exe` 安装版与便携版，输出到独立目录 `release-build-win7/`
- 双更新通道：应用内更新器按 `process.versions.electron` 自动选择通道（≤22 → `win7.yml`，≥23 → `latest.yml`），Win7 用户不会被更新到要求 Win10+ 的主版本
- 发布流水线同时构建、冒烟并上传主版本与 Win7 兼容包

### 变更
- 发布工作流超时 30 → 45 分钟（双构建）

### 兼容性
- 主版本仍为 Electron 45（Windows 10/11 64 位），功能与行为不变
- Win7 兼容包基于 Electron 22 / Chromium 108 / Node 16（已停止维护），需 Windows 7 SP1 及 SHA-2 / UCRT 系统更新；建议离线使用
- Win7 兼容包的 OCR 外部引擎（Umi-OCR）兼容性未保证，内置 Tesseract 回退可用

### 测试
- `tools/test-appupdater.cjs` 新增更新通道断言（22 → win7、23/45 → latest、非法版本回退 latest）
- `tools/check-refs.cjs` 新增 `dist:win7` 构建参数断言（内核 22、独立输出目录、独立通道、产物名隔离）
- 发布流水线对 Win7 兼容包执行同一套 `verify-packaged` E2E

### 文档
- README 增补 Win7 兼容包下载、系统要求与双构建说明；架构文档同步 1.10.0

## [1.9.0] - 2026-11-26

### 新增
- 结业证打印 → 套位偏移校准：打印设置新增横向 / 纵向偏移（0.1mm 步进，±10mm），叠加到全部字段坐标；偏移按打印机名分别记忆（`localStorage`），切换打印机自动载入；新增「重置偏移」与「试打校准页」（A5 横向 10mm 网格 + 中心十字 + 当前偏移，用于与预印纸留白比对）
- 结业证打印 → 逐行数据校验与错误定位：新增身份证号 18 位 + 校验位（ISO 7064 MOD 11-2）、起止日期可解析且起始不晚于结束、年龄 1-120 整数校验；问题行在预览区上方按 Excel 行号列出原因，不参与打印

### 变更
- 结业证模板「填写说明」年龄示例 39 → 30，并补充身份证 / 日期 / 打印校验说明；示例身份证号改为校验位正确的占位值 `11010519491231002X`
- 压缩工具首页移除过期的「更多功能 / 分卷压缩 · 压缩包内容浏览 · 敬请期待」禁用卡（分卷与内容浏览早已在压缩 / 解压面板提供，入口为压缩等级下的「分卷」与解压面板的「浏览内容」）

### 兼容性
- 结业证导入流程与模板字段格式不变；未设置偏移时（0.0mm）字段坐标与 1.8.x 完全一致
- 新增校验会拦下此前可打印但身份证号校验位错误 / 日期倒置 / 年龄异常的行，需修正后重新导入

### 测试
- `tools/test-cert-print.cjs` 断言 45 → 68：新增身份证校验、日期区间、年龄范围、错误清单行号、偏移取整 / 范围 / 按打印机分键
- `tools/test-dom.cjs` 新增校准控件断言；压缩工具菜单卡片 4 → 3，并校验过期「敬请期待」文案已移除

### 文档
- README 新增「结业证打印」小节（字段表、套位与无边距说明）与注意事项；架构文档同步 1.9.0

## [1.8.3] - 2026-11-26

### 修复
- 结业证打印导出模板的示例行不再包含真实学员信息，改为明显的占位数据（张三 / `123456789012345678` / 示例省 / 示例市 / 示例乡镇 等）；测试夹具同步脱敏

### 变更
- 批量工具 → 结业证打印：「导入填写好的模板」按钮改为与「导出 Excel 模板」一致的主按钮样式

### 兼容性
- 仅模板示例内容与按钮样式调整，导入 / 预览 / 打印流程与模板字段格式不变

### 测试
- `tools/test-cert-print.cjs` 断言随示例数据更新；`npm test` 32 套件全绿

### 文档
- CHANGELOG、架构文档同步 1.8.3

## [1.8.2] - 2026-11-26

### 新增
- **结业证打印（批量工具子功能）**：按 `E:\electron-dist\moban` 下 A5 横向（210×148mm）模板实现「导出 Excel 信息模板 → 填写 → 导入 → 可视化预览 → 批量打印」完整链路
  - 模板字段：身份证号、姓名、性别、年龄、省份、市/县、街道/乡镇、起始日期、结束日期、培训学校、项目、发证日期、科目1/成绩1、科目2/成绩2；首行表头可重排，另附「填写说明」工作表
  - 日期支持 `2026-10-14` / `2026/10/14` / `2026年10月14日` / `20261014` 及 Excel 日期序列号；月/日自动补两位
  - 每名学员生成 2 张 A5 横向：第 1 张 = 封面 + 第1页（身份证号 / 发证日期），第 2 张 = 第2、3页（学员信息 + 两组科目成绩）；坐标以模板照片透视校正后实测的实物留白位置为准，docx 用于核对字段与示例值（其文本框位置与实物有偏差，未直接采用）
  - 预览按学员卡片展示两张成品缩略图；打印一次性把所有页合并为一个任务发送，纸张固定 A5 横向、无边距
- 自带 XLSX 读取：内置 ZIP（store / deflate-raw）与 SpreadsheetML 解析，支持 inlineStr / sharedStrings，18 位身份证号保持文本不丢精度（无第三方依赖）

### 兼容性
- 仅新增批量工具第 6 张子功能卡，既有重命名 / 水印 / 格式转换 / 体积优化 / 图片批量打印流程不变
- 打印复用现有 `print:printImage` 桥接（`pageSize: A5` + `landscape`），未新增 IPC 通道；浏览器版可导出 / 导入与预览，打印按钮提示使用桌面版

### 测试
- 新增 `tools/test-cert-print.cjs`（45 条断言）：日期解析（含序列号与非法值）、表头别名、记录规范化与校验、模板工作表结构、A5 版面坐标边界、XLSX 读取（store / deflate-raw、sharedStrings、长编号、非 xlsx 报错）与解压往返
- `tools/test-dom.cjs` 批量工具卡片数 5 → 6，新增结业证面板控件与 `App.certPrint` 断言

### 文档
- README 功能表、目录结构与模块数同步；版本升至 1.8.2

## [1.8.1] - 2026-11-26

### 变更
- **下载后自动加载**：OCR 引擎安装与校验完成后立即预热（新增 `ocr:rapidWarmup` 通道：启动子进程并完成 `OCR init completed.` 握手），面板显示「已加载」，首次识别无需再等启动；加载失败时保留已下载状态并给出可读原因
- **移除 Umi-OCR 服务入口**：OCR 面板删除「Umi-OCR 地址」输入框、「检测 Umi-OCR 连接」按钮与对应状态行，`auto` 模式不再探测本机 HTTP 服务，引擎选择简化为「RapidOCR 优先（未下载时用内置）」；主进程 `electron/umi-ocr.js` 及 `ocr:umiProbe` / `ocr:umiRecognize` 通道删除，`ocr:` 通道由 7 个降为 6 个
- 页面提示文案同步：去掉「请先启动 Umi-OCR，并在『全局设置 → 高级』中允许 HTTP 服务」等引导，改为「下载后自动加载，未下载时使用内置引擎」

### 兼容性
- 旧偏好里保存的 `engine: "umi"` 在加载时自动回退为 `auto`；已保存的服务地址字段被忽略（不再读取）
- RapidOCR 引擎安装目录、校验清单与下载源不变，已下载用户升级后仍直接可用

### 测试
- `tools/test-ocr-umi.cjs` 调整为渲染层适配测试（15 条断言）：四角框转换、按空白切词、按行尾符还原文本、置信度换算、RapidOCR 语言模型选择，以及无桥接时的能力标记与预热返回
- `tools/test-ipc-contract.cjs` 桥接通道数 39 → 38，`ocr:*` 新增 `rapidWarmup`、移除两个 Umi 通道

### 文档
- README 的 OCR 引擎说明、目录结构、致谢与 FAQ 去掉 Umi-OCR 服务入口；架构文档 3.x / 六章同步双引擎与 1.8.0–1.8.1 调整记录

## [1.8.0] - 2026-11-26

### 新增
- **OCR 引擎（RapidOCR，按需下载）**：引擎不随仓库 / 安装包分发。OCR 面板新增「下载 OCR 引擎」按钮：主进程从本项目 Release（标签 `ocr-engine-2.1.5`，精简包约 26 MB）下载，GitHub 直连不可达时自动回退镜像，随后用随包 7z 解压到用户数据目录并校验文件清单（写入 `engine.json`）。支持重复安装短路、下载进度推送、缺文件 / 404 / 超时可读报错；可用 `HAOYUE_OCR_ENGINE_URL` / `HAOYUE_OCR_ENGINE_DIR` 指向内网镜像或离线安装目录
- 引擎运行由主进程管理：启动握手、管道一问一答的串行队列、语言切换重启、识别超时与退出释放；引擎来自 Umi-OCR 的 RapidOCR-json 组件（仅简体中文 + 英文模型），全程本机
- **OCR 支持 Umi-OCR 引擎**：桌面版可接入本机 Umi-OCR 的 HTTP 服务（默认 `http://127.0.0.1:1224`），面板提供「引擎选择 / 服务地址 / 检测连接」；请求由主进程转发，规避渲染层 CSP 与跨源限制，浏览器版仍使用内置引擎
- Umi-OCR 的行级结果（text / 四角 box / score / end）转换为既有版面模型，段落重建、表格还原、复制与 TXT / DOCX / Excel 导出链路保持不变；语言按服务端模型列表映射，排版解析与方向纠正参数按服务端能力自动裁剪
- 默认「RapidOCR 优先」：RapidOCR → 本机 Umi-OCR 服务 → 内置 Tesseract 依次回退；强制 RapidOCR / Umi 模式不可用时给出可操作提示（未下载时引导点击下载，含安全软件误隔离的排查说明）
- **排版工具逐张份数**：第 1 步「每张份数」改为 1–99 可填数字（作为新导入照片的统一初值）；第 2 步导入后新增照片预览网格，逐张显示缩略图、可 ± / 直接输入单独设置份数并移除单张，底部实时汇总「张数 · 合计份数」，排版结果与打印按逐张份数生成

### 测试
- 新增 `tools/test-ocr-engine.cjs`（21 条断言）：用 7z 现造完整 / 缺文件假包，本地 HTTP 服务模拟 Release，覆盖 302 跳转、进度计算、解压校验、marker 写入、重复安装短路、移除、缺文件与 404 报错，以及镜像回退顺序
- 新增 `tools/test-ocr-umi.cjs`（33 条断言）：本机临时 HTTP 服务模拟 Umi-OCR，覆盖参数探测、识别成功 / 无文本 / 错误码 / 连接拒绝，以及模型选择、参数裁剪、四角框转换、按行尾符还原文本
- 新增 `tools/test-rapidocr.cjs`（19 条断言，引擎未安装时自动跳过真跑）：结果码归一与状态结构，以及本机已装引擎时的清单完整性、白图判空、英文文字识别、中英模型切换、并发串行与退出释放

### 文档
- 新增 [docs/architecture-overview.md](docs/architecture-overview.md) 架构与核心逻辑分析（1.7.1 基线快照，文末增补 1.7.2 起的 OCR 演进：三引擎选择、按需下载引擎、桥接与模块增量）
- 新增真实素材评测：[docs/ocr-real-samples.md](docs/ocr-real-samples.md)（样本构成与 GT 约定）与 [docs/ocr-real-report.md](docs/ocr-real-report.md)（自动生成报告）；[docs/ocr-accuracy-optimization.md](docs/ocr-accuracy-optimization.md) 增补抽检基线与六项修复复测
- README 更新 OCR 引擎说明（按需下载）、开发命令（`eval:ocr:real` / `ocr:pack`）、目录结构与文档索引；`VENDOR.md` 登记 RapidOCR-json（版本、来源、Release 资产与重新打包步骤、镜像与覆盖变量）与升级注意事项

### 杂项
- `.gitignore` 增补本地素材与二进制目录（`testdata/ocr-real/`、`7z ico/`、`.screenshots/`、`electron/bin/umi-ocr/`），避免个人信息、临时资源与 40 MB 引擎入库

## [1.7.2] - 2026-11-13

### 新增
- **真实素材评测管线**：新增 `tools/eval-ocr-real.cjs` 与共享指标 `tools/_ocr-metrics.cjs`，对 13 张真实票据 / 表格 / 标签 / 文档 / 场景照跑生产同一条链路；样本与 GT 放本地 `testdata/ocr-real/`（含个人信息，不入库），报告见 `docs/ocr-real-report.md`
- **场景照片兜底**：整页评分极低时不再跑全尺寸通道，改为缩小二值化定位高置信中文词簇，再对原图裁切 2x 重识别；定位失败只过滤低置信乱码行。场景输出强制逐行，并清理行首尾边框 / 箭头等符号

### 修复
- **紧密行距整页并段**：按行宽铺满率区分正文页与票据 / 标签 / 表单，后者保留原始分行；主场景行召回 20.0% → 60.5%
- **彩色文字缺通道**：新增 R / G / 中性通道变体与彩色行 / 区域定向重识别，红色票号与红章遮挡文字恢复可读；变体需文本重合度 ≥0.75 或评分领先 25% 才采纳
- **表格漏检**：画布框线检测优先于词级列聚类，equity-table 由未检出变为 7 列、单元格 45.5%，lab-table 单元格 78.6% → 87.1%
- **小字与小数点丢失**：糊片 + 中小字号启用 2x 放大，小数点按「去点文本一致且点数更多」保守修复；`×`、`℃` 仅在上下文明确时归一，型号 / 编号不受影响

### 测试
- 真实素材复测：主场景 CER 34.0% → 24.2%，总体 CER 159.4% → 30.4%，场景边界 610.1% → 50.9%，单页耗时 11050ms → 8514ms
- OCR 单测扩展至 126 + 88 条断言；竖排中文（Tesseract chi_sim 不支持）明确为边界：保证不输出满屏乱码、耗时受限，不承诺识别

### 文档
- 新增 `docs/ocr-real-samples.md` 与自动报告 `docs/ocr-real-report.md`；`docs/ocr-accuracy-optimization.md` 增补六项缺陷的实施与复测结果

## [1.7.1] - 2026-10-30

### 变更
- **压缩包图标改用专属 ZIP 图标**：`.7z` / `.zip` 图标关联从指向随包 7z.dll 的内置格式图标改为随包分发的 `archive.ico`（直接取用提供的 ZIP 图标源，16/32/48/64/128/256 六档，字节直出、不重采样），两种格式统一显示该图标
- 图标在注册前复制到用户数据目录（`%APPDATA%/浩玥工具箱/archive-icons/`），便携版退出后临时解压目录被清理也不会丢图标
- 已用旧版注册过的机器无需手动恢复：探测到图标路径过期时卡片显示「待更新」，点「注册图标关联」只改写 DefaultIcon，不动备份与打开方式

### 测试
- test-archive-icons 扩展为 34 条断言：ICO 头与尺寸目录、图标文件定位、打包 extraResources 分发、持久副本幂等与字节一致、DefaultIcon 值构建

## [1.7.0] - 2026-10-30

### 新增
- **OCR 倾斜页纠偏通道**：识别前统计页面倾角，|倾角| ≥ 1.2° 时追加一遍纯纠偏重识别；采纳条件为「评分不低于当前 98% 且行 bbox 重叠率更低」，避免"字符更多但排版更乱"被选中。3° 倾斜场景行召回 25% → 100%，CER 4.7% → 1.2%（仅倾斜页多约 0.55s）
- **中文标点与日期间距归一**：中文后的 `:;,!?` 转全角（`日期:` → `日期：`），数字与「年月日」之间的空格去除（`2026 年 10 月` → `2026年10月`）；西文上下文的半角标点保持不动

### 修复
- **表格同格多词被拆成多列 / 串列**：列聚类由"词心到列心距离"改为"行内间隙合并同格词 + 按左右边缘/重叠度聚列"，`项 目`、`9 1,280.50` 不再分列；表格单元格准确率 83.3% → 100%，表格场景 CER 0%
- **数字纠错误改型号与编号**：原规则对"含数字的整串"替换易混字符，把 `A12-38B` 改成 `A12-388`（原始识别本身是对的）；现改为令牌级判定——仅当令牌除 `OoQIl|ZSBGqD` 外无其他字母时才纠错，含真实字母的编号原样保留
- 纠偏通道不再用整页评分单独裁决，避免正确纠偏结果因评分低 0.03% 被丢弃

### 文档
- `docs/ocr-accuracy-optimization.md` 增补本轮 4 项缺陷、纠偏通道参数与实测对比；`docs/ocr-eval-report.md` 由评测工具重新生成（平均 CER 2.7% → 1.6%，字符命中率 97.6% → 98.5%）

## [1.6.1] - 2026-10-30

### 变更
- **Electron 44.8.0 → 45.1.0**：桌面运行时升级到最新稳定版；打印 / 7z / 系统工具 / 更新器等主进程链路回归通过（28 套单测、打包产物 E2E、7z 与批量打印端到端全部通过）

### 修复
- **设置备份可能取到旧「最新一份」**：备份文件名以毫秒时间戳排序，同一毫秒内连续写入时时间戳并列、顺序由随机后缀决定，快速连续备份可能读到旧备份，裁剪也可能误删较新的一份；现时间戳在进程内严格单调递增，字典序恒等于写入顺序，并新增同毫秒连续写入的确定性回归断言

### 工程
- GitHub Actions 升级到 Node 24 运行时版本（checkout / setup-node v7、cache v6、upload-artifact v7），消除 Node 20 弃用注解
- CI 增加 ESLint 门禁（ubuntu + windows 双平台），README 同步流水线描述
- README 重写为简洁版：功能表格化、目录只列骨架、细节外链技术文档

## [1.6.0] - 2026-10-30

### 新增
- **扫描件 / PDF 长任务可取消**：OCR 文字识别、文档加水印、文档转换、PDF 工具（合并 / 拆分 / 压缩）四类长流程新增「取消」按钮。取消采用协作式令牌（`App.task`），在逐文件、逐页边界检查，已完成的页面/文件保留，状态行明确显示「已取消」与已完成数量；不再需要强制关闭窗口
- **运行期控件锁**：任务执行期间文件选择、语言/模式/参数、输出目录、列表排序与清空一律停用，只保留取消按钮可点，避免运行中改参数导致结果与设置不一致
- **诊断日志导出**：系统工具 → 设置 → 数据新增「导出诊断日志」，把最近 10 份运行日志（崩溃、渲染异常、更新失败等）合并为单个 TXT，附版本 / 平台 / 时间头，经保存对话框写到用户指定位置；浏览器版明确置灰（无本地日志）

### 变更
- **文档工具拖放交互统一**：OCR / 加水印 / 转换 / PDF 工具 / PDF 阅读器五页共用 `App.ui.bindFileDrop`，拖入文件到页面任意位置即可导入，统一虚线高亮与文件类型过滤提示（此前仅阅读器支持拖拽）
- **占位项收敛**：移除批量工具「批量加水印」与照片工具「证照打印」两处「敬请期待」卡片及对应占位页——能力已分别由文档加水印与批量打印（图片）覆盖，不再重复占位；保留老照片修复与系统工具卸载/清理占位

### 测试
- test-dom 新增：`App.task` 令牌（通过 / 取消哨兵 / 普通错误不误判）、`App.ui.bindFileDrop` 就绪、四类取消按钮与拖放高亮容器存在、重叠占位项已移除、照片/批量菜单卡片数收敛为 5
- verify-batch / verify-packaged 同步移除已删除占位项的点击路径，改为断言入口不再存在

## [1.5.1] - 2026-10-29

### 修复
- **窄屏（≤860px）文档子页被压扁**：批量打印 / 加水印 / 转换 / PDF 工具 / OCR / 阅读器等使用 `.subpage-inner` 双栏外壳的页面未纳入单列断点，390px 宽时结果区被挤到约 10px，文字逐字竖排；现与其它子页一致改为上下堆叠，预览/结果区在上、操作面板在下
- **窄屏子功能菜单卡片逐字换行**：640px 以下照片 / 批量 / 压缩 / 系统等双列菜单（`.photo-menu` / `.batch-menu` / `.archive-menu`）改为单列，标题与徽章不再逐字竖排
- **窄屏顶栏模块标签竖排**：7 个模块 Tab 在窄窗口下被压缩换行，现改为不换行不收缩、超宽时横向滑动
- **PDF 阅读器空态缩放显示伪值**：未打开文件时以初始基准尺寸（1pt）推算缩放，显示「101000%」之类数值；现空态显示「—」，并禁用 ± 缩放按钮

### 变更
- **首页模块卡片文案同步实装能力**：照片工具补「抠图换底 / 批量压缩」，批量工具补「体积优化 / 批量打印」，文档工具改为「文档打印 · PDF 阅读器 · 合并 / 拆分 / 压缩 · OCR 识别 · 转换与水印」，系统工具标注「软件卸载 / 垃圾清理（开发中）」，不再用「更多功能陆续上线」弱化已交付能力
- **运行模式标记**：浏览器直接打开时首页版本行显示「浏览器版 v1.5.1」（静态 HTML 保持「桌面离线版」供发布校验与打包验证读取）
- **系统工具入口徽章按运行模式降级**：浏览器模式下「网络检测」「添加打印机」由「可用」改为灰色「仅桌面版」（依赖主进程 IPC），不再点进去才发现不可用；设置卡片保持可用

### 测试
- test-dom 新增回归断言：阅读器空态缩放 `—` 与按钮禁用、四张首页卡片文案能力覆盖、浏览器模式版本行标记、系统工具徽章降级（网络/打印机 off、设置可用）

## [1.5.0] - 2026-10-29

### 新增
- **应用内更新器（安装版就地升级）**：新增 `electron/updater.js`（electron-updater 6.x，GitHub Release 为更新源，feed 指向公开仓库 `Laogaodhck/haoyuebox` releases——私有仓库下 GitHub 对 Release 的匿名访问一律 404 且 electron-updater 无 token 能力，仓库须公开更新器才可用），设置 → 关于新增「软件更新」区——「检查更新」手动触发制（不自动检查、不自动下载，联网仅发生在用户点击后，契合纯本地离线产品哲学）；检查 → 用户确认「下载更新」（进度条实时反馈，blockmap 差分下载只拉增量）→ 用户确认「安装并重启」（NSIS 向导式安装、装完自启应用）：
  - **运行模式感知**：桌面安装版启用完整更新流程；便携版（`PORTABLE_EXECUTABLE_DIR` 识别）、开发模式与浏览器版自动降级为「打开发布页」按钮（GitHub Release 页手动下载）——便携版单文件无安装器语境，electron-updater 不支持就地更新
  - **状态机与防抖**：idle → checking → available / noupdate / error → downloading → downloaded；检查/下载并发防重入，失败后可重试，状态经 `app-update:progress` 通道实时推送渲染层
  - **错误中文化分类**：网络不可达 / GitHub API 限速（403）/ Release 缺少 latest.yml 元数据（404）/ 其他错误，均截断至可读长度并落诊断日志
  - **未签名包信任提示**：安装器未经代码签名，Windows SmartScreen 弹「已保护你的电脑」属预期——设置页固定提示「更多信息 → 仍要运行」，引导用户完成安装
  - **产物名 ASCII 化（更新链路前置条件）**：NSIS 安装包 `haoyue-idphoto-Setup-${version}.exe`、便携版 `haoyue-idphoto-${version}-portable.exe`——electron-updater 按 `latest.yml` 记录的文件名到 Release 下载，GitHub 会清洗非 ASCII 资产名，中文产物名会导致元数据与资产名不一致而 404
  - **发布流水线同步**：`.github/workflows/release.yml` 发布步骤补传 `latest.yml` 与 `*.blockmap`（更新检测元数据 + 差分下载索引），产物已 ASCII 化无需重命名直传
- 新增 `tools/test-appupdater.cjs`（28 断言，接入 `npm test`）：envKind 运行模式判定、classifyError 错误分类、shouldPushProgress 进度推送节流（状态切换必推、整数百分比变化才推）、normalizeNotes 多形态更新说明归一，以及检查/下载/安装全链路状态机（无更新、有更新→下载→安装、并发防重入、download 仅 available、install 仅安装版放行、错误收敛与重试、诊断日志落盘）

### 变更
- **品牌更名：尊泓工具箱 → 浩玥工具箱**：产品名、包名（`haoyue-idphoto`）、appId（`com.haoyue.idphoto`）、AUMID、窗口标题、压缩包关联 ProgID 友好名、安装包产物名、快捷方式与卸载显示名全量更名；内部桥名同步回退为 `haoyuePrint` / `haoyueArchive` / `haoyueArchiveIcons` / `haoyueDiag` / `haoyueSystem` / `haoyueApp`，日志前缀 `[haoyue]`，环境变量 `HAOYUE_PHOTO` / `HAOYUE_CHROMIUM` 同步
- **应用图标更换为浩玥 logo**：源图 `assets/src-icon.png` 更换后经 `npm run icons` 重新生成 `icon.ico`（7 尺寸）与 `icon.png`（favicon / 顶栏品牌标）；安装器图标（`setup-icon.ico`）保持不变
- **首页软件声明更新**：改为「本软件免费使用，仅供学习用途，请勿用于非法用途。」；底部署名改为「2026@浩玥」

### 兼容性
- **存量用户数据自动迁移**：
  - localStorage 存储键反向迁移——主键恢复为 `haoyue-idphoto-settings`，尊泓版旧键 `zunhong-toolbox-settings` 在首次加载时只读迁入（v2 迁移框架自动处理，旧键数据不删除）；更早的浩玥 v0.x 数据直接命中主键，走既有 v1→v2 迁移
  - 桌面版 userData 目录随 productName 变化（`%APPDATA%/尊泓工具箱` → `%APPDATA%/浩玥工具箱`），首次以新名启动时若新目录尚未生成而旧目录存在，则整体迁入设置备份 / 版本标记 / 诊断日志 / Local Storage；旧目录保留不动，支持回滚到旧版本
- **appId 变更提示**：新安装包与已安装的尊泓版会被系统视为两个应用并存（覆盖安装不会卸载旧版），升级后需手动卸载「尊泓工具箱」

### 测试
- test-dom 存储键迁移断言同步反转为「尊泓旧键（`zunhong-toolbox-settings`）→ 浩玥主键迁移恢复」；`npm test` 26 套件全部通过

## [1.4.2] - 2026-10-21

### 修复
- **OCR 图像增强从未真正生效**（自 v1.4.0 上线以来）：`enhanceCanvas` 把普通 `{data,width,height}` 对象传给 `ctx.putImageData`，浏览器抛 `TypeError` 后被上层 catch 静默回退原图，导致纠偏、对比度拉伸、锐化、二值化**全部未执行**。现改为 `new ImageData(...)`，并在纠偏改变画布尺寸时同步调整 canvas（否则底部内容被裁掉）。修复后低分辨率场景 CER 从 35.3% 降至 3.5%
- **普通多行正文被误判为表格**：旧判据仅要求 2 行 + 50% 填充率，4 行文本即被当作表格，输出时「按列裁掉」其余文字（表现为长行截断、行召回 100%→75%）。现要求 ≥3 行、列支持率 ≥75%、填充率 ≥70%、每列至少一个稳定对齐边、每行词数不超过列数×1.8+1、相邻列间存在 ≥ 词宽 25% 的稳定间隙
- **单元格重识别会"越改越错"**：旧规则置信度 +3 即采纳，中文短格出现 `摊→难`（置信更高但内容更错）。现仅对数字型单元格启用，且需置信 +10 且 ≥75、字数比 0.8–1.25
- **Tesseract 分页参数跨文件泄漏**：`tessedit_pageseg_mode` 在 worker 上有状态，单元格重识别（PSM 7）与稀疏通道（PSM 11）设置的参数会污染后续页面的基线通道，出现"同图不同结果"。现每次识别显式指定 PSM，单元格重识别后重置
- **`preserve_interword_spaces` 导致表格列丢失**：开启后分词粒度改变（列间空白并入词），破坏基于词级 bbox 的列聚类，实测表格 CER 0%→17.6%、整列消失。已移除该参数

### 改进
- **质量门控多通道识别**：改为「原图直识优先，按症状触发变体」——小字（行高 <18px 或小画布 <24px）触发 2x 放大；低置信（<55）或偏暗（均值 <200）触发灰度增强；暗底/反色（均值 <110）触发二值化 + 极性归一；仍严重劣化（<60 或行数 ≤2）再切 AUTO/稀疏分页。每个变体需评分超过当前 5% 才采纳，避免"多跑反而更差"。实测 8 场景零回归，低分辨率 CER 35.3%→3.5%、命中率 64.7%→96.5%
- **暗底浅字二值化前预取反**：Sauvola 假定暗字亮底，直接在深底图上会整幅判白；现按平均亮度预取反 + 二值化后墨点占比兜底
- **倾斜角细化**：投影像素扫描细化步进 0.5° → 0.25°
- 状态行新增通道使用摘要（「多通道 N 遍、增强通道 N 次、换版式 N 次、放大重识别 N 次、单元格校正 N 格」）

### 界面
- **OCR「清空列表」同时清空识别结果区**：此前只清空已选文件列表，结果文本、统计行与导出按钮状态仍保留，容易误以为清空后仍是上一次的内容。现一键复位全部状态——清空结果文本、字符/行数统计与结构化字段摘要（回到空态提示）、禁用复制与 TXT / DOCX / Excel 导出、释放结构化文档缓存（`lastUnits` / `lastFullText`）、复位文件选择控件与状态行；按钮文案改为「清空列表与结果」以明示影响范围。页面方向作为显示偏好保留不变

### 文档与测试
- 新增 `docs/ocr-accuracy-optimization.md`：7 类失败场景根因、改进流程与参数配置表（含取值依据）、评估指标定义与计算方法、8 类确定性测试样例、优化前后实测对比、未采纳方案记录
- 新增 `tools/eval-ocr.cjs`（`npm run eval:ocr`）：浏览器内合成 8 类场景，计算 CER / 字符命中率 / 精确率 / F1 / 行召回 / 行序 / 单元格准确 / 耗时，支持 `--matrix`（通道配置矩阵）、`--dump`（逐场景文本）、`--write`（输出 `docs/ocr-eval-report.md`）
- test-ocr-enhance 扩至 81 断言（增强档位、极性归一、表格误判防护、置信度与裁剪框字段）；verify-ocr 扩至 28 断言（新增清空联动与 A4 版心方向校验）；README 技术要点与目录结构同步

## [1.4.1] - 2026-10-21

### 新增
- **OCR 结果区改为 A4 固定版心，支持竖向 / 横向切换**：
  - 结果区不再随窗口自由拉伸，改为按 A4 比例的固定纸张版心——竖向 210:297、横向 297:210，白纸黑字、内容超长在版心内滚动；矮窗口分两档（≤880px / ≤740px）自动降宽以保比例，任何尺寸下都不变形
  - 版心上方新增「竖向 / 横向」分段切换（复用 `.pb-tab` 胶囊样式）与尺寸标签（A4 竖向 210 × 297 mm / A4 横向 297 × 210 mm）
  - **方向自动匹配原件**：识别完成后按页面外接宽高比自动选择方向（多页横向占多数则用横向，无结构信息保持竖向），可随时手动覆盖
  - **方向贯通导出**：DOCX 的 `sectPr` 按当前方向输出（横向为 `w:pgSz w:w="16838" w:h="11906" w:orient="landscape"`），结构化与纯文本两条导出路径均生效，避免"版心是横向、导出却是竖向"的割裂
  - 结构化模型新增页面外接尺寸 `doc.page`，`App.ocrEnhance.pageOrientation` 作为唯一判定口径（宽高比 > 1.2 判横向）

### 测试
- test-dom 控件清单补 do-page / do-page-p / do-page-l / do-page-label（450 断言）；test-docs-ocr 补页面方向导出与自动判定（60 断言）；test-ocr-enhance 补页面尺寸与方向（70 断言）；verify-ocr 扩至 24 断言（真实布局测量：竖向 520×735、横向 760×537，比例误差 < 2%）

## [1.4.0] - 2026-10-21

### 新增
- **OCR 文字识别能力全面增强**（图像增强 + 版面还原 + 结构化解析 + 后处理纠错）：
  - **新增图像增强管线 `js/ocr-enhance.js`（App.ocrEnhance，纯逻辑可单测）**：针对模糊 / 倾斜 / 低光照 / 复杂背景四类退化——① 投影剖面方差估计文字倾斜角（粗扫 2° 步进 + 细化 0.5°），剪切变换纠偏（逐列垂直平移、无重采样损失）；② 直方图 2%/98% 百分位对比度拉伸适配低光照；③ 拉普拉斯方差判模糊后做非锐化掩模（unsharp mask）锐化笔画；④ Sauvola 自适应二值化（积分图 O(n)，窗口取短边 20%、下限 31px——窗口过小会使笔画内部标准差趋零、阈值跌破墨值导致镂空）压掉复杂背景与阴影；⑤ 二值图 3×3 孤点去噪。整条管线在 2600×2000（520 万像素）图上约 260ms，资源占用可接受；图像先经智能缩放（小图长边 <1000 放大 2–3 倍提升识别率、超大图限长边 2600px）
  - **识别结果两种输出模式**：智能排版（默认，基于 Tesseract blocks 词级 bbox / 置信度）——词级表格检测（y 聚行、x 聚列、行列支持率门限）命中时输出全角补齐对齐的表格网格，未命中时按行 bbox 重建段落（CJK 无缝连接 / 西文空格连接、行距分段）；纯文本模式做全半角归一、中文间冗余空格压缩、标点空格整理。两种模式均执行数字上下文纠错（O/Q/D→0、I/l→1、Z→2、S→5、B→8、G→6，仅命中含真实数字的字母数字串，纯字母单词如 ZOO/OK 不受影响）
  - **结构化内容解析**：身份证号提取（GB 11643-1999 校验位验证，校验失败时尝试逐位混淆替换、唯一解才纠错）、手机号、日期提取；结果附在结果区 meta 行（「检测到：证件号 1（校验位纠错 1 个）、手机号 2、日期 3」），状态行汇报平均置信度与增强动作（纠偏 / 低光照优化 / 锐化）与表格还原标记
  - **版面保真还原与导出（结构 / 格式与原件一致）**：识别 → 文本 → 导出全链路共用同一份**结构化文档模型**（`buildDoc` → `{blocks:[段落|表格]}`）——① 表格按词级 bbox 聚行列后**逐列推断对齐方式**（x0 / x1 / 中心离散度最小者，容差取词宽中位数 40%，平手按左对齐）并计算**相对列宽**，文本视图按对齐方式补格（右对齐前置、居中两侧分配，全角宽度感知）；② 段落块携带**首行缩进标记**（段首 x0 相对页面左缘偏移 > 1.2·行高）；③ DOCX 导出不再退化为纯文本行——表格输出**真 `w:tbl`**（`tblGrid` 列宽按相对宽度比例分配至 A4 版心 9026 dxa、单元格 `w:jc` 保留左/中/右对齐、六向单线边框），段落输出 `w:ind firstLine=480` 首行缩进；表格为 body 末块时按 OOXML 要求补尾随空段落；④ 用户编辑过文本框后自动回退纯文本段落导出（以人工修改为准，不用旧结构覆盖）；多文件仍按 `===== 名称 =====` 分隔，无结构单元逐行成段
  - **表格结构化 Excel 导出**：新增 `js/xlsx-lite.js`（App.xlsxLite，零依赖最小 SpreadsheetML 生成器）——识别到的每张表格导出为一个工作表（多文件 / 多页即多 sheet，表名取文件标签、非法字符清洗、≤31 字符、重名自动追加序号）：① 行列严格按识别结构写入（`dimension` / `sheetData` 定位到单元格引用如 `C12`）；② 单元格类型区分——纯数字（≤11 位且非 0 开头）写成数值 `<v>`，证件号 / 长编号 / 带千分位内容保持文本，避免 Excel 15 位精度截断；③ 按原表逐列对齐写入 `cellXfs`（左/中/右三档，表头行加粗），列宽按识别到的相对宽度换算为 Excel 字符宽；④ 文本一律 `inlineStr`（无需 sharedStrings），六向不设边框保持干净网格；⑤ 面板按钮「导出 Excel」仅在本次识别检测到表格时启用，文本框被编辑时按原始表格结构导出并提示。实测经 openpyxl 解析：中文表名、3×3 区域、表头加粗、逐列对齐、数值类型与列宽全部一致
  - **面板新控件**：「自动图像增强」复选框（do-enhance，默认开启，增强失败自动回退原图识别）、「结果模式」下拉（do-mode：智能排版 / 纯文本）与「导出 Excel」按钮（do-xlsx，有表格才可用）；首页卡片描述同步
  - **测试**：新增 `tools/test-ocr-enhance.cjs`（65 断言）与 `tools/test-xlsx-lite.cjs`（63 断言），均接入 npm test（套件数 26）；`verify-ocr.cjs` 扩至 17 断言——除「低对比度 + 倾斜 2.5° 退化图经增强链路真机识别」外，新增真实浏览器内的结构化导出校验（表格对齐推断 → 真 `w:tbl` / `tblGrid` / `jc` → DOCX 与 XLSX 均能经 ZipUtil 打出非空包，XLSX 含表头加粗与数值单元格）；test-dom 控件清单补 do-enhance / do-mode / do-xlsx

### 修复
- **修复倾斜估计在强双峰图上失效**：Otsu 在双峰间隙内并列最优时返回间隙下界（暗簇上缘），墨点判定用 `<` 会取不到任何墨点导致倾角恒 0；改为 `<=`

## [1.3.10] - 2026-10-21

### 修复
- **修复测试套件在系统临时端口碰撞下整段假失败**：npm test 门禁实跑发现，机器上无关进程的出站连接恰好占用固定端口 8441 时，`withServer` 虽已自动换端口重试，但 11 个套件（test-dom/test-brush/test-batch-rename/verify-archive/verify-batch/verify-brush/verify-hair/verify-matteview/verify-ocr/verify-sheet/verify-sheet-save）的回调未接实端口参数、页面仍连硬编码端口，服务落到新端口后浏览器端 ECONNREFUSED 假失败。现统一改为回调接收实端口并以此拼 URL（与 verify-print-batch 既有正确写法对齐）
- **修复覆盖安装仍可能弹「尊泓工具箱 无法关闭。请手动关闭它，然后单击重试以继续。」**（v1.3.7 静默强杀修复的客户机实报跟进）：安装器为普通权限运行，旧进程若以管理员身份运行（或属于其他用户会话），`taskkill /F /T` 与 PowerShell `Stop-Process` 均返回「拒绝访问」，4 轮强杀全部无效后仍回落默认弹框。现 assets/installer.nsh 在 4 轮普通强杀失败后、回落默认提示框之前增加**一次提权强杀**：PowerShell `Start-Process -Verb RunAs` 触发一次 UAC 授权，授权后以管理员权限 taskkill 终结旧进程并静默继续安装；安装器本已提权时 RunAs 静默执行不弹框；用户拒绝 UAC 或提权后仍失败才回落原默认提示框（行为不劣于修复前）。检测逻辑提取为内部宏复用

## [1.3.9] - 2026-10-21

### 安全加固
- **IPC 入口白名单补齐**（2026-10-21 全项目安全审查低危项整改）：
  - `print:showProperties` 打印机名先经 `getPrintersAsync()` 枚举白名单校验（与 `system:printTestPage` 同规），渲染层伪造的名称不再直达 `printui.dll` 系统调用
  - `print:readFile` 增加会话级路径白名单：`registerArchiveIpc` 新增可选 `onPaths` 回调，把 `archive:pickPaths`（对话框选择）与 `archive:statPaths`（拖拽）返回的本机路径登记进主进程白名单；`readFile` 校验归一化键（`path.resolve` + Windows 大小写不敏感）通过后才读文件，上限 5000 条超限整体清空。纵深防御：渲染进程即使被攻破（XSS 已被 CSP 大幅压缩），也无法凭空指定任意磁盘路径读取文件
  - `archive:list` 与 compress/extract 同规强制 `path.isAbsolute`，相对路径不再按 CWD 解析

## [1.3.8] - 2026-10-20

### 改进
- **全子功能页面桌面端响应式适配**：此前大屏无任何适配——`main` 锁死 1280px、首页锁死 1080px，1920 及以上分辨率两侧各留 300px+ 空白；窗口最小宽 960px 时 340px 侧栏又偏挤。现按视口分三档：
  - **窄桌面 ≤1120px**（覆盖应用窗口最小宽 960）：双栏侧栏收窄至 300px（步骤页 280px），给画布 / 预览 / 表格让宽；打印机搜索框、重命名输入框同步收窄
  - **标准 1121–1599px**：`main` 上限放宽至 `min(1560px, 100%)`，1440 档近乎铺满利用宽度
  - **宽屏 ≥1600px**（覆盖 1920 及以上）：侧栏加宽至 380px（步骤页 360px）、双栏间距 20px、`main` 顶栏页边距放大、首页菜单改双列网格（6 卡片 3 行）、设置页上限 860px、缩略图网格最小列宽 170px、按钮 / 模块 Tab / 标题字号微调——消除大屏两侧大片留白、观感更舒展
  - 实现：`.subpage` / `.subpage-inner` / `.batch-rename`（340px）与证照 / 排版步骤页（320px）的侧栏宽度与间距提取为 CSS 变量（`--side-col` / `--side-col-step` / `--layout-gap`），按断点只改变量值。Playwright 多分辨率探针（960/1280/1440/1920 × 首页/图片转换/压缩/文档打印/格式转换/设置 共 24 状态）全部零横向溢出

## [1.3.7] - 2026-10-20

### 新增
- **文档工具新增「PDF 阅读器」子功能**：打开本机 PDF 逐页浏览（纯本地，pdf.js 渲染，复用 pdfcore.loadPdf）。支持翻页（上一页/下一页按钮 + 键盘 ←/→/PgUp/PgDn/空格）、缩放（适应宽度 / 适应页面 / 自定义 15 档 25%–400%，支持 Ctrl+滚轮与 ± 按钮）与页码跳转（输入页码回车或点「跳转」直达）。渲染按 devicePixelRatio 放大保证高分屏清晰，单页渲染设 3000 万像素上限防超大页面爆内存；快速翻页竞态经渲染序号丢弃过期帧；换文件/退出时释放 pdf.js 句柄（cleanup）。界面沿用文档工具既有 dw-side/dw-stage 双栏版式与 ghost 按钮风格，入口为文档工具菜单第 6 张卡片（print-open-reader），返回走既有 showOnly 路由（print-batch.js showOnly 纳入 docs-reader）。另支持：**拖拽打开**（PDF 拖到阅读页任意位置即可打开，dragenter/leave 计数高亮不闪烁）；**一键清空**（关闭当前 PDF 回到空态，缩放模式同步复位）；**整本打印**（桌面版逐页渲染 ≈180dpi 后经既有 print:printImage 一次发送，支持单面 / 双面长边 / 双面短边，浏览器模式隐藏打印控件并提示）

### 修复
- **修复覆盖安装弹「尊泓工具箱 无法关闭。请手动关闭它，然后单击重试以继续。」**：覆盖安装前安装器会静默运行旧版卸载程序，机器上存在挂起/无窗口的旧进程（不响应 WM_CLOSE）时旧版卸载连续 5 次失败即弹此框卡住安装；默认运行检测的优雅关闭与强杀对此类进程也可能漏杀。现经 electron-builder `nsis.include`（新增 assets/installer.nsh）定义 `customCheckAppRunning`，在默认检测之前先静默强杀：PowerShell 按安装目录路径精确匹配 Stop-Process（不误杀别处同名便携版）+ `taskkill /F /T` 按映像名兜底（/T 连子进程），最多 4 轮检测-强杀；仍杀不掉回落默认提示框（行为不劣于修复前）。卸载程序同样受益
- **修复「软件版本」显示可能与包版本漂移**：设置→关于 的版本此前从首页硬编码文案正则提取，升级改版漏改 HTML 即显示错版本。现桌面版优先显示主进程真实版本（`app:getUpdateInfo` → `app.getVersion()`），HTML 文案仅浏览器版兜底；升级过的安装额外显示「（自 vX 升级）」

### 改进
- **安装包启用独立安装器图标**：Setup 安装器（含卸载程序）图标从复用应用图标（尊泓回纹标）改为专用「安装包 + 光盘」图标（assets/setup-icon.ico，16–256 七档尺寸；源图 assets/src-setup-icon.png，用户提供的去底版 icon_trimmed.png，经边缘修整：清除低 alpha 棋盘残迹与白晕光边、裁紧留白至 430×430，原图归档于仓库外 E:/GitHub/logo/setup-icon-source.png）。经 nsis.installerIcon/uninstallerIcon 挂载，后续每次打包自动使用；生成已纳入 `npm run icons` 标准管线（make-icons.cjs 同时产出应用图标与安装器图标）。应用本体（尊泓工具箱.exe）图标保持尊泓回纹标不变
- **覆盖安装与版本更新的数据保留与迁移体系**：
  - 安装器显式声明 `deleteAppDataOnUninstall: false`——卸载/覆盖安装绝不清除用户数据（%APPDATA% 下 userData 与程序目录隔离，原靠默认值的隐性依赖转为显式契约）
  - 设置结构版本化（新增 `v` 字段，当前 v2）：新增 `js/settings.js` 迁移框架，逐级迁移（v1 旧数据/浩玥旧键 → v2 规范化）；**迁移前先把原始数据快照备份**到 `userData/backups`（主进程原子写，保留最近 3 份），**迁移失败回滚**——原始数据原样保留、不写任何新值、按默认值继续并落诊断日志；比当前更高版本的数据（降级安装场景）原样保留不向下迁移
  - 版本检测（新增 `electron/update.js`）：启动时比对 `userData/version-marker.json`（原子写 tmp+rename，中断不留半截 JSON；损坏自愈重写），识别 升级/版本回滚/常规/首启 并落诊断日志——更新失败退回旧版不再不可感知；渲染层升级首启自动再备份一次当前设置
  - 数据备份恢复：设置主键缺失（误清空/存储损坏）但存在备份时，启动弹确认框询问恢复（App.ui.confirm），拒绝即删除该备份；备份读取/删除均有文件名白名单与路径穿越防护
  - 新增 preload 桥 `zunhongApp`（app:updateInfo/backupData/readBackup/deleteBackup 四通道，test-ipc-contract 自动覆盖）；新增 `tools/test-update.cjs` 37 断言（版本比较、启动类型判定、原子写、备份全链路、裁剪与穿越拒绝），test-dom 扩展迁移框架断言（414 通过，全套件 25 个直读退出码全绿）
- **压缩/解压支持输出到桌面**：「压缩到」下拉新增「桌面（自动命名）」（输出 `桌面\压缩包.7z`，单项沿用其名称；桌面路径经主进程 `app.getPath('desktop')` 获取，与系统桌面重定向一致），「解压到」下拉新增「桌面同名文件夹」（每个压缩包解压到 `桌面\包名\`）。新增 `archive:desktopPath` IPC 与 preload 桥接 desktopPath（test-ipc-contract 22 通道双向核对通过）；解压表格「解压到」列同步显示「桌面/包名/」文案。test-archive 新增 4 断言、verify-archive 新增 3 断言（65/65 通过）

## [1.3.5] - 2026-10-20

### 改进
- **压缩/解压拖拽框高度设为 200px**：`.drop-zone`（#ac-drop / #ax-drop，仅此两处使用）原无显式高度、由内容撑开仅 50px，作为拖放目标偏小（对照照片上传放置区约 200px）。现设 `min-height: 200px`，实测两处均 200×850，图标与文字经既有 flex 居中；用 min-height 而非 height——窄屏文字换行时框自适应增高不溢出。verify-archive 63/63 通过

## [1.3.4] - 2026-10-20

### 修复
- **修复中文打印机名「默认打印机」徽标永不显示**：windowsDefaultPrinter 经 execFile 调 PowerShell 未指定输出编码，中文 Windows 的 PowerShell 5.1 管道输出走 OEM 代码页（GBK 936），Node 按 UTF-8 解码成乱码，与 Electron 枚举的 Unicode 打印机名永不相等（英文名不受影响，故测试环境从未暴露）。现 `-Command` 前强制 `[Console]::OutputEncoding=[System.Text.Encoding]::UTF8;`（electron/main.js；真机探针证实：无前缀输出 GBK 字节 bb dd c6 d5 解码为乱码，加前缀输出 e6 83 a0 e6 99 ae 正确得「惠普」）
- **修复 7z 进度被文件名中「数字+%」劫持**：parseProgress 取 chunk 内最后一个百分比，而 -bsp1 进度行自带当前文件名（如「100%完成.txt」），含 % 的文件名会让进度跳错（41b51b3 修帧滞留时引入的回归）。现按 \r|\n 切分取最后一个非空段、行首锚定匹配百分比（electron/7z-args.js；test-archive 新增 3 断言）
- **修复打印机属性对话框被 15 秒超时强关**：print:showProperties 的 execFile timeout 到期即 kill 子进程，而 rundll32 托管的属性对话框在用户交互期间常驻，用户设置到一半被强关且 IPC 还回失败态。现改 spawn 不设超时（electron/main.js）
- **修复 PDF 工具合并/拆分、文档转换图片合并的批量静默中止**：runMerge/runSplit 与图片合并分支此前无 per-file try/catch，单个坏文件（损坏/加密 PDF、改扩展名的假 JPEG、0 字节图）的 rejection 直达全局兜底，状态行卡死、结果列表全空、用户无从知道哪个文件失败。现按 runShrink 范式逐文件 try/catch + 失败结果行 + 精确状态行（js/docs-pdf.js、js/docs-convert.js）
- **修复网络检测 DNS 解析测试无超时**：dnsProbe 未设超时（tcpProbe 有 3s），系统解析器挂起时 netProbe IPC 无限期不返回。现补 3s 超时兜底（electron/system.js）
- **修复静态服务监听失败时应用静默变僵尸**：createWindow 失败（极端端口耗尽）只落一条日志，无窗口、无退出、用户面对空白。现 whenReady 链补 .catch：诊断日志 + 弹窗告知 + app.quit()（electron/main.js）
- 次要修复：compress/extract 入口 payload 空值防护；listArchive 取消路径补 cancelled 标记（与 run7z 一致）；js/system.js 三个打印机操作补 IPC 异常 .catch、测试页加在途标志防连点向打印机多发；docs-watermark 预览与主管线统一走 core.loadPdf 并补 pdf.cleanup() 防文档句柄泄漏；「共 N 页」假数据改为「含 PDF N 个」诚实计数（it.pages 从未在选文件时读取，reduce 把图片也按 1 页计入）；docs-convert 删死代码 okN += 0
- **第二轮（P0/P1/P2 全清，详见 docs/bug-report-v1.3.3.md 第八节）**：
  - **修复 Word→PDF 末页垂直拉伸变形**：切片循环末页源高不足一页时被 drawImage 拉满整页 A4 目标高度（561px → 1684px 约 3 倍拉伸，末页文字变扁长），现按源高度等比缩放（js/docs-convert.js）
  - **修复加水印预览竞态与大 PDF 反复全量读盘**：250ms 防抖只延迟不取消，慢渲染后完成会覆盖新预览；且每次预览都对 PDF 全量重读盘（百 MB 扫描件拖一次滑块读一次）。现加 previewGen 代数丢弃过期回调 + pdfCache 同文件缓存，切文件/清空/进面板时释放文档句柄（js/docs-watermark.js）
  - **修复 OCR 异常时按钮永久锁死**：run() 循环后 joinUnits/updateMeta/exportsEnable 若抛错会跳过 disabled=false 复位，按钮永久禁用、running 永 true。现收尾包进 try + finally 复位（js/docs-ocr.js）
  - **修复文档三模块同名输出静默覆盖**：不同文件夹多选同名文件时后写覆盖先写且无提示。pdfcore 新增共享 uniqueOutName()（探测 FSA 目录已有则追加 _1…_99 后缀，批次内同样有效），docs-watermark / docs-convert / docs-pdf 全部写盘点改用（js/pdfcore.js 等三模块）
  - **修复 zip + 分卷组合静默产出错误结果**：buildCompressArgs 对 zip 不追加 -v，若绕过渲染层双保险直达 IPC 会丢分卷参数并返回 {ok:true,size:0,parts:1}，UI 显示「压缩完成（0 B）」。现主进程显式拒绝（electron/archive.js）
  - **修复 7z 失败后残留半成品**：密码错误/磁盘满/致命错误后输出位置残留截断的 .7z 或残缺分卷，与取消路径的清理策略不一致。现失败分支也 removeOutputs()（electron/archive.js）
  - **修复 listArchive 输出累积无上限**：超大/损坏包 -slt 输出可达数百 MB 压垮主进程。现封顶 64MB，超限杀子进程并明确报错（electron/archive.js）
  - **修复压缩/解压无并发哨兵**：渲染层 running 标志只能挡 UI 并发，IPC 可被 devtools 直连——两个 compress 并发会互相 removeOutputs 删掉对方产物。现模块级 archiveBusy 哨兵，第二个任务直接返回「已有压缩/解压任务进行中」（electron/archive.js）
  - **修复 7z 错误信息中文 Windows 乱码且乱码行覆盖中文说明**：随包 7z.exe 若为本地化构建，错误行走 OEM 代码页（GBK），按 UTF-8 解成乱码且优先级高于 exitCodeText。现 stderr 收 Buffer，先试 GBK 解码，UTF-8 含替换符判定乱码弃用、让 exitCodeText 兜底（electron/archive.js）
  - **修复 printImage 回调永不触发即永久泄漏**：webContents.print 回调未到（驱动挂起）时，隐藏窗口、printPages 路由、IPC promise 三者一起泄漏，渲染层按钮永久禁用。现加 60s 看门狗 destroy + 返回「打印超时」（electron/main.js）
  - **修复目录属性判定违反项目约定**：7z-args.js 的 `/\bD/` 改 `/^D/`（当前无行为偏差，规范对齐；electron/7z-args.js）
- **第三轮（advisory 全清，详见 docs/bug-report-v1.3.3.md）**：
  - **修复 print:readFile 同步读盘阻塞主进程事件循环**：原 fs.statSync/readFileSync 同步读最大 200MB 文件，读盘期间窗口无响应、IPC 全排队。现改 fs.promises 异步读（electron/main.js）
  - **修复 preload onProgress 重复绑定**：onProgress(null) 后再 onProgress(cb) 会因「callback===null 才绑定」判断重复注册 ipcRenderer 监听，每个进度事件双触发。现以独立 progressBound 标志保证监听器全局只绑一次（electron/preload.js）
  - **修复取消竞态边缘误报「7z 启动失败」**：cancel 后子进程可能先发 'error'（kill 导致）再 'close'，用户看到的是启动失败而非任务已取消。现 error 分支优先判 killedByUser，按已取消收场（electron/archive.js）
  - **修复对话框父窗口销毁竞态**：pickPaths/saveDialog 用 getWin() 未查 isDestroyed，窗口关闭竞态下把销毁窗口传给 dialog 会抛原生 Error。现对齐 system.js 的 isDestroyed 检查，退回无父窗口对话框（electron/archive.js）
  - **修复 7z 版本备注带出版权行**：check7z 版本号取整行（「7-Zip 26.03 (x64) : Copyright (c) …」），UI 备注冗长。现按整行匹配后在首个 ' :' 处截断，只保留「7-Zip 26.03 (x64)」（electron/archive.js）
- **第四轮（提交前三路独立审查补记：前端 / QA 各 1 项 blocking + 后端 advisory，全部就地修复）**：
  - **修复 pdfToPages 文档句柄泄漏（前端审查 blocking）**：js/docs-pdf.js 的 pdfToPages（runMerge/runShrink 共用）经 core.loadPdf 加载后从不 cleanup，而检测报告 P1-2 行「runMerge/runSplit 补 pdf.cleanup()」的声称只对 runSplit 成立——审查证伪。getDocument 每次解析都拉 worker，合并/压缩整批文档时句柄与 worker 逐个泄漏。现函数体包 try/finally 保证 cleanup
  - js/docs-convert.js runPdfToImages 与 js/docs-ocr.js PDF 分支同样补齐 pdf.cleanup()（前端审查 advisory，报告未声称，与 runSplit 范式对齐）
  - **修复加水印预览 pdfCache 竞态**：loadPdf await 期间新预览使旧回调过期后，旧回调仍无条件覆写 pdfCache——新文件的文档句柄被覆写泄漏、旧文件的文档也无人释放。现加载完成后先判代数，过期即 cleanup 并放弃占缓存（js/docs-watermark.js）
  - 修复 PDF 拆分页码范围无效时状态行谎报「完成：成功 0 项，已输出到…」：补 noSummary 与明确失败状态行（js/docs-pdf.js）
  - App.ui.icon 未知图标名不再静默回退 x，补 console.warn 开发期告警（js/app.js）
  - **修复 test-system.cjs 平台假设（QA 审查 blocking）**：7 处断言跑在真实平台上——CI ubuntu 腿上 printTestPage 首行返回 NOT_WIN，白名单内路径的 ok / spawnCalls 断言全红，且 spawnCalls[0].exe 取空数组元素 TypeError 硬崩套件（exit 2）。win32 前提路径统一切 withPlatform('win32') 假平台（Windows 上为恒等包装，行为零变化；文件内 NOT_WIN 测试早已用同机制切 'linux'）
  - **修复 B8 cancelled 标记无渲染层消费方**（后端审查 advisory）：js/archive.js 内容浏览失败分支补 cancelled 判断，取消按中性「读取已取消」收场，不再显示为红色「读取失败：任务已取消」
  - decodeErrTail 解码策略调整为先判 UTF-8 合法性再试 GBK（后端审查 advisory）：7z UTF-8 构建的合法非 ASCII 错误行不再被 GBK 分支解成乱码采用；中文 Windows 本地化 GBK 输出路径行为不变（electron/archive.js）
  - listArchive 输出上限改按字节累计（后端审查 advisory）：原按 UTF-16 码元计，中文条目 1 字符 3 字节会少算约 3 倍，实际 192MB 级输出才触发 64MB 封顶（electron/archive.js）
  - test-ipc-contract.cjs 主进程文件名单由硬编码 6 个改 electron/ 目录扫描：新增注册模块不再被静默漏检（QA 审查 advisory）
  - test-dom 原 assert(true) 占位（settings 损坏 JSON 容错）改实质断言：quality 保持原值（QA 审查 advisory，与 QA-A1「占位全清」自相矛盾）
  - test-dom 引导错误过滤器收窄：原全局豁免 [zunhong] 前缀会把 stub 还原后的真实诊断错误一起吞掉，现只豁免行为测试窗口内的 intentional 失败路径（QA 审查 advisory）

### 改进
- **file:// 警告条 emoji 图标改 SVG**：⚠️（U+26A0 U+FE0F，强制 emoji 呈现）替换为 Lucide 风格内联 triangle-alert 图标，与全项目描边图标体系统一（js/app.js、css/style.css 补 .warn-banner .icon 间距）
- **交互控件标识统一为 SVG 图标**（advisory A7）：print-batch 的上移/下移/移除、compose 的前移/后移/移除、docs-pdf 的上移/下移均由排版符号文本改为 Lucide 风格内联 SVG——新增共享助手 App.ui.icon（与 file:// 警告图标同一体系，.icon 描边样式），按钮补 aria-label；默认打印机标记在 print.js 与 system.js 统一为「（默认）」文字（option 元素内无法含 SVG）；index.html 两处帮助文本改为文字描述按钮
- **mammoth 输出 sanitize 后进 innerHTML**（advisory A9）：DOCX 转 HTML 虽由 mammoth 白名单生成，但排版容器会先挂进 document.body 再序列化，挂载阶段事件属性即可执行。新增 sanitizeDocxHtml：剥离 on* 事件属性、危险协议 URL（黑名单 javascript/vbscript/livescript/mocha/data（img 的 data:image 除外）/file，http(s) 与相对地址保留）、危险 style 表达式、script/iframe/object 等可执行与外联标签（js/docs-convert.js）
- 清理死代码与文档漂移（advisory A8）：docs-watermark 删未使用的 wmImg.f expando；docs-pdf 删不可达的 split 多文件检查（该模式只保留首个文件，onFilesPicked 已保证）；preload 头注释从「仅暴露打印能力」更新为五组桥接的实际描述
- 文档同步（README）：preload 桥接清单更新为五组（补 zunhongArchiveIcons / zunhongDiag）；测试小节套件数 21→24 并说明 test-system（主进程白名单假件）/ test-ipc-contract（桥接与 IPC 注册契约）/ verify-ocr（真 Tesseract 冒烟）的覆盖定位；verify 端到端清单补 OCR；开发流程新增 v1.3.3 缺陷报告链接（docs/bug-report-v1.3.3.md）
- **第五轮（遗留 backlog 清零，详见 docs/bug-report-v1.3.3.md 第八节）**：
  - **正文排版符号 SVG 化**（backlog ①）：index.html 27 个「← 返回」与 4 个「下一步 →」按钮、3 个「X → Y」转换标签页的导航箭头改内联 SVG（left/right，与首页卡片箭头同描边体系）；print / print-batch / sheet / archive 四个模块状态行与 toast 的「✓ / ⚠」成功失败标识改新增助手 App.ui.statusText（文本走 textContent 防注入 + 末尾 SVG 标识），App.ui.icon 注册表新增 check（对勾）与 alert（三角警示，多 path 数组）；帮助文本「整个文件夹 → 7z 或 ZIP」按既有帮助文本约定改文字描述
  - **electron/archive.js 拆分为引擎层 + IPC 层**（backlog ②）：原 424 行单文件混装 7z 进程机制与 IPC 关注点。新 electron/archive-engine.js（196 行）：resolve7zPath / run7z / check7z / decodeErrTail / cancelActiveJobs / trackChild / untrackChild / statEntry / runExclusive（压缩解压互斥哨兵上移，compress/extract 共用，busy 语义不变）；archive.js（290 行）只留对话框、入参校验、进度回传与 8 条通道注册，引擎函数经 module.exports 再导出保持既有引用面（main.js 仍只用 registerArchiveIpc）
  - **「未找到 7z 引擎」文案给排查路径**（backlog ④）：安全软件（杀毒/防火墙）误隔离随包 7z.exe 是全新安装或更新后「引擎突然没了」的最高频原因，原文案只报结果。引擎层新增 no7zError()：隔离区恢复 + 添加信任 + 重启指引（或安装 7-Zip），check7z / compress / extract / listArchive 四条路径统一改用；完整排查步骤见 docs/security-software-compatibility.md
  - **release.yml 挂 OCR 主链路门禁**（backlog ③）：npm test 只覆盖后处理纯函数，发布链路缺真实 Tesseract 冒烟。测试门禁之后、打包之前新增两步：「安装 Chromium（npx playwright install chromium）」+「OCR 主链路冒烟（node tools/verify-ocr.cjs）」；ms-playwright 浏览器目录纳入 actions/cache（与 electron 缓存同 key 规律，版本随 package-lock 变更失效）

### 测试
- test-archive 新增 3 断言：parseProgress 文件名含「数字+%」不劫持进度、多帧且文件名含 % 时取末帧行首百分比、空输入/纯空白返回 null（107→110）
- test-dom 新增 9 断言：system esc() 五字符转义与空值兜底（XSS 防护函数首次覆盖）、docsPdf _test 钩子（setItemsRef/moveRef/listRef 排序与条目读取）（310→319）
- **第二轮（P0/P1/P2 全清）**：
  - 新建 tools/test-system.cjs（16 断言）：electron/system.js printTestPage 四路径（非 win32 / 空名 / 白名单外 / 白名单内放行且 spawn 参数无注入面）、sysExe System32 解析、netInfo 回环过滤、dnsProbe/tcpProbe；spawn 在 require 前替换为假件，绝不真启动 rundll32。npm test 套件 22→23
  - test-dom 319→350：docs-convert 行为测试 7 断言（坏图合并不葬送整批、p2i 逐页输出、坏 PDF 不中断、状态行如实 1/2）、docs-pdf 行为测试 6 断言（合并坏 PDF 只记失败、拆分按页码范围提取）、uniqueOutName 2 断言、print clampCopies 4 断言、settings 往返/钳制/旧键迁移/损坏容错 7 断言、Cropper 倾斜几何 4 断言（tiltPoint 零倾斜恒等 / 90° 绕中心、minScaleFor 公式与倾斜放大）
  - 测试钩子扩展：js/docs-convert.js _test（setItemsRef/setModeRef/setDirRef/runPdfToImagesRef/runImagesToPdfRef/imageToPageRef）、js/docs-pdf.js _test（runMergeRef/runSplitRef/runShrinkRef/setModeRef/setDirRef）、js/print.js _test（clampCopiesRef）、js/cropper.js _test（tiltPointRef/minScaleForRef）、js/pdfcore.js 导出 uniqueOutName；electron/system.js 导出 printTestPage/sysExe/dnsProbe/tcpProbe
  - 全量门禁：ESLint 0 告警；npm test 23 套件 1057 断言 0 失败（退出码直读 npm test，未经管道中转）
- **第三轮（advisory 全清）**：
  - 新建 tools/test-ipc-contract.cjs（3 断言）：preload 桥接的每个 invoke/send 通道必须有主进程 handle/on 注册——防「桥接名与注册名拼写不一致 / 注册漏挂」类运行时 TypeError（此前无任何覆盖，verify-packaged 只冒烟 7z 一条链路）。npm test 套件 23→24
  - 新建 tools/verify-ocr.cjs（3 断言，挂入 npm run verify）：OCR 主链路真机冒烟——页内 canvas 生成「HELLO 123」图片，经 js/docs-ocr.js 新增的 _test.ocrRef 钩子走真实 Tesseract worker（vendor core wasm + chi_sim/eng 语言包加载 → recognize → cleanText），断言识别文本与置信度（实测一次通过：识别 "HELLO 123"，置信度 91）
  - test-pdfcore 18→26：writeBytes/ensureSubDir/uniqueOutName 由「仅验函数存在」升级为 fs 真实落盘行为断言（os.tmpdir() + 假 FSA 句柄：字节一致性、Blob 入参、子目录创建与幂等、同名防覆盖序号递增）
  - test-print-doc 硬编码「20 通过」改动态计数（实际 23 条，旧文案长期少报 3 条）
  - test-zip / test-server 的 skip 显式化：无解压器 / 无局域网 IP 时记 skip 计数并在汇总行声明，不再用恒真断言冒充通过
  - verify-print-batch / verify-packaged 的 assert(true)（共 5 处）改为对 waitForFunction 返回值的实质断言（超时检测由 throw 承担，行为不变）
  - verify-packaged 新增系统工具 E2E：进入系统工具模块并真实调用 system:netInfo，断言返回网卡数组（system IPC 注册正确性首次有 E2E 覆盖）
  - test-dom 350→366：docsConvert sanitizeRef 8 断言（事件属性 / 危险协议 / 危险标签 / style 表达式剥离，正文与 data:image 内嵌图、http(s) 外链保留）、App.ui.icon 3 断言、排版符号源码级退场扫描 5 文件（print/print-batch/compose/docs-pdf/index.html 零残留）
  - 全量门禁：ESLint 0 告警；npm test 24 套件 1084 断言 0 失败（退出码直读 npm test，未经管道中转）；verify-ocr / verify-print-batch 真机通过
- **第四轮（提交前三路独立审查补记）**：
  - test-dom 366→370：docs-pdf 合并 / pdfToPages cleanup 间谍断言（每个成功解析的 PDF 文档均被释放）、docs-convert p2i cleanup、拆分无效区间返回 noSummary 不谎报完成、App.ui.icon 未知名告警
  - test-system 16→17：新增 dnsProbe 解析器挂起时 3s 超时断言（stub dns.lookup 永不回调，与 tcpProbe 超时对齐）；win32 路径切假平台后 CI 跨平台腿可跑
  - test-archive 110→112：新增真实 7z 含子目录归档的压缩与 l -slt 列表断言——目录条目 isDir 判定（/^D/）对真实输出闭环（原单元测试样本为合成属性串）
- **第五轮（backlog 清零）**：
  - test-dom 370→404：新增 check/alert 图标路径与 alert 多 path 断言、statusText 文本与 SVG 标识断言共 5 条；控件标识符号扫描扩至 7 个文件（补 js/archive.js、js/sheet.js，字符类加 ←→✓⚠）2 条；新增全部 js（26 个）+ index.html 的对勾/警示字符零残留扫描 27 条（注释同样计入——宁可改注释表述，不留扫描盲区）
  - test-archive 112→132：新增「主进程模块结构守卫」20 断言（两层均 ≤320 行、IPC 层引用引擎层、引擎层不碰 ipcMain/dialog 且持有 spawn、引擎层 10 个导出、IPC 层 5 个再导出、no7zError 文案含隔离/信任指引）
  - 全量门禁：ESLint 0 告警；npm test 24 套件 1145 断言 0 失败（退出码直读 npm test，未经管道中转）
  - 更正历史组计数漂移（QA 审查机械核实调用点）：docs-convert 行为测试 8→7、docs-pdf 行为测试 5→6、sanitizeRef 9→8（各处总数均准确）
  - 全量门禁：ESLint 0 告警；npm test 24 套件 1091 断言 0 失败（退出码直读 npm test，未经管道中转）
- 全量门禁：ESLint 0 告警；npm test 22 套件 1038 断言 0 失败（退出码直读 npm test）

## [1.3.3] - 2026-10-19

### 修复
- **修复解压进度「卡住」在历史百分比（如 78%）的问题**：其一，`parseProgress` 原取 chunk 内首个百分比，而 7z 以 `\r` 同行重刷进度、一次 stdout data 事件常携带多帧（如 ` 78% 14 \r 99% 44 - f`），取首帧导致进度滞留旧值，现改为取最后一帧（electron/7z-args.js，test-archive 新增 2 断言）；其二，解压完成 / 失败 / 取消后 `ax-progress` 进度行不收纳，残留最后一帧「解压中（1/1）：xxx — N%」令用户误以为任务卡死（实际产物已完整落盘），现完成时随结果文案一并收纳进度行，新增压缩包入列时同样收纳上一轮残留（js/archive.js，verify-archive 新增 1 断言）

### 新增
- **OCR 文字识别实装**（文档工具子功能，最后一张占位卡片转可用，文档工具五项全部实装）：内置 Tesseract LSTM 离线引擎（vendor/ocr，Apache-2.0，约 17.6 MB——主线程加载器 + 双 wasm 识别内核按 SIMD 支持自适应加载 + 简体中文 / 英文语言包）；识别对象为图片（JPG / PNG / WebP / BMP）与扫描 PDF（经 pdfcore 逐页栅格化，长边 ≤2000px）；语言包三选（中文 + 英文 / 仅中文 / 仅英文），引擎懒加载（首次识别才创建 Worker），切换语言经 reinitialize 复用内核不重建；识别结果集中文本框可编辑，支持一键复制（clipboard 失败回退 execCommand）、导出 TXT、导出 DOCX（最小 OOXML 三件套经 ZipUtil.store 打包，A4 纵向逐行成段，Word / WPS 可直接打开）；blob: Worker 内无法解析相对路径，引擎三路径均转为绝对 URL；Electron CSP 已具备 wasm-unsafe-eval 与 worker blob: 无需变更；全程本机离线
- 新增 js/docs-ocr.js 模块（文本清理 / 结果拼接 / 导出名 / DOCX XML 生成纯逻辑单测）与 tools/test-docs-ocr.cjs 31 断言，测试套件总数 21（test-dom 冒烟更新至 310 断言）
- **修复文档转换 / PDF 工具面板桌面端布局**：两面板外壳与文档加水印同构但漏加 `display:block` 覆盖，被 `.subpage` 双栏网格挤压（内容区仅剩 26px），随 OCR 面板接入一并补上（style.css：#docs-convert / #docs-pdf / #docs-ocr）
- **文档转换实装**（文档工具子功能，原占位卡片转可用）：三个方向——PDF → 图片（pdf.js 逐页渲染，JPG / PNG，1x / 1.5x / 2x 倍率，逐页单图输出）；图片 → PDF（JPG / PNG / WebP 合并为单个 PDF 或逐图单页，按原始尺寸或 A4 居中适印）；Word → PDF（mammoth 转 HTML → foreignObject 栅格化 → A4 分页重建，简化版式）。输出到「转换输出」子目录，不动原文件
- **PDF 工具实装**（文档工具子功能，原占位卡片转可用）：合并（多 PDF 按列表顺序 ↑↓ 调整后重建为单个「合并.pdf」）；拆分提取（页码范围语法「1-3,5,8-」，支持单页 / 区间 / 开口区间 / 中英文分隔，输出「原名-提取.pdf」）；体积压缩（三档强度重编码，完成时显示前后体积对比与缩减百分比，扫描件效果最佳）
- **共享核心 js/pdfcore.js**：文档工具公共管线（页码范围解析 / pdf.js 加载渲染 / canvas 编码 / FSA 子目录写入 / 目录选择统一降级），文档加水印同步重构复用；纯 JS PDF 生成器由 batch-format 内部提升为公开导出；新增 test-pdfcore.cjs 18 断言（页码解析 15 + 导出面 3），测试套件总数 20（test-dom 299 断言）
- **文档工具子功能菜单扩展**：新增「PDF 工具（合并 / 拆分提取 / 体积压缩）」「OCR 文字识别（图片 / 扫描件转可复制文本）」「文档加水印（文字 / 图片水印，平铺与位置可调）」三张「敬请期待」占位卡片；原静态「文档转换」占位页改为动态外壳（与系统工具 SYSTEM_SOON 同构），四项共用一套占位页，标题/要点按入口填充、图标自对应卡片克隆
- **文档加水印实装**（文档工具子功能，原占位卡片转可用）：支持 PDF 与 JPG / PNG / WebP 混合多选；文字水印（内容 / 字号 / 颜色 / 不透明度 / 旋转角 / 九宫格定位或 1–8 列平铺防删除）与图片水印（水印图 / 占短边缩放 / 共用不透明度与定位）；PDF 逐页栅格化（长边 ≤2000px）后经纯 JS 生成器重建，水印无法单独剥离；图片保持原格式（PNG 保留透明通道，JPEG / WebP 质量 0.92）；FSA 写入所选文件夹的「加水印输出」子文件夹，不动原文件；实时预览（防抖）+ 逐文件结果列表；新增 js/docs-watermark.js 模块，纯逻辑（钳制 / 定位 / 平铺坐标 / 绘制冒烟）27 项单元断言（tools/test-docs-watermark.cjs，测试套件总数 19）
- **系统工具模块**：顶部导航与首页新增第七个模块「系统工具」，下设子功能菜单（5 张卡片），其中两项为「敬请期待」占位、三项已实装：
  - **设置**：
    - 外观 · 主题切换：深色（默认）/ 浅色。浅色经 `body[data-theme="light"]` 仅覆盖颜色变量与滚动条（style.css），深色保持无属性默认态；切换即时生效并随设置持久化，启动最早阶段应用避免闪屏
    - 通用 · 启动时进入：首页（默认）/ 上次使用的模块。`showModule` 记录上次模块随偏好持久化，启动恢复经模块名白名单校验，存储脏数据兜底回首页
    - 数据 · 设置记忆占用显示（localStorage，仅存本机）；「恢复全部默认」经统一确认框二次确认后清空 localStorage 并重启
    - 关于 · 软件版本、运行模式（自动识别桌面版 Electron / 浏览器版）、作者与许可
  - **网络检测**：
    - 本机网卡信息：接口名 / IPv4·IPv6 / MAC（过滤回环接口）
    - 网络连通检测：对固定公共 DNS 节点（阿里/DNSPod/114/Google，53 端口）做 TCP 握手延迟测试 + 两个域名经系统解析器解析测试，三态汇总（正常 / 不稳定 / 无法联网）
    - 主进程仅连固定白名单节点，渲染层无输入参与连接目标；不发 HTTP、不上传任何数据；浏览器模式禁用并提示
  - **添加打印机**：
    - 本机打印机列表（复用打印模块枚举 IPC，含默认打印机标记）
    - 一键打开系统「添加打印机」向导（rundll32 printui.dll /il）与系统「打印机和扫描仪」设置页（explorer ms-settings:printers），System32 绝对路径 + 数组参数防注入
    - 打印测试页：打印机名先过本机枚举白名单校验再交 printui.dll /k；浏览器模式禁用并提示
  - **软件卸载 / 垃圾清理（敬请期待）**：两项共用一个占位页外壳，标题/要点按入口动态填充、图标自对应菜单卡片克隆，避免重复 HTML
- 新增 Electron 主进程模块 electron/system.js（system:* 五个白名单 IPC）与渲染层 js/system.js（App.system，面板逻辑 + 浏览器降级），preload 暴露 zunhongSystem 桥接
- 设置持久化扩展（js/settings.js）：照片偏好存储键新增 `theme / startMode / lastModule` 字段，与原规格/底色/输出记忆兼容混存
- test-dom 冒烟断言累计新增 24 条：系统工具入口/控件与可用态 +17，文档工具占位卡片与动态占位页 +7，总计 220 断言

### 文档
- README 功能概览与功能表（七模块：文档工具五项全部可用，系统工具三项可用）、操作流程（文档工具全部实装，仅系统工具软件卸载 / 垃圾清理为占位页；新增 OCR 操作流程）、js/ 与 vendor/ 目录结构注释、技术要点新增 OCR 小节同步

## [1.3.2] - 2026-10-18

### 修复
- **证照生成 · 皮肤美白拖动滑块报「脚本错误」**：美白像素混合函数 `whitenData` 此前只挂在 Matting 的内部测试导出（`_test`）上，未进入公开 API，美白强度大于 0 时 `applyWhiten` 调用抛 TypeError 被全局兜底捕获后弹错。已将 `whitenData` 补入公开导出表（js/segmenter.js），美白功能恢复正常

## [1.3.1] - 2026-10-18

### 新增
- **证照生成 · 人像倾斜校正**：抠图换底步骤新增「人像倾斜校正」滑块（±15°、0.5° 步进）与「回正」按钮，头像拍歪时旋转人像使其摆正，无需重拍
  - 实现为合成管线级旋转（composer.js）：work 与蒙版同用一套「缩放平移 + 绕工作图中心旋转」变换，不重写像素数据——笔刷修补、皮肤美白、撤销快照全部仍工作于原始 work 坐标，倾斜与美白/修补可任意叠加，画质无损
  - brush.js 笔刷落点经逆旋转仿射映射回工作图坐标，倾斜状态下修补/擦除位置精确；脏区局部重绘在倾斜下按区域四角逆映射包围盒增量重绘，拖拽性能不受影响
  - cropper.js 自动对齐（头顶/眼线定位）感知倾斜：特征点先过倾斜映射再求位移；最小缩放按倾斜后内接矩形放大，任意平移位置画框不露底色楔形
  - matteview.js 平移钳制按倾斜后内容包围盒外扩；抠图画布虚线边界随旋转绘制
  - 换新照片自动回正；倾斜不入设置持久化（属于单张照片的校正参数）

### 安全软件兼容性（防误报专项）
- **新增《安全软件兼容性指南》（docs/security-software-compatibility.md）**：国产安全软件（360 安全卫士 / 360 杀毒 / 腾讯电脑管家 / 火绒）误报原理与本项目风险点全面审计——spawn 7z / reg 写 HKCU / powershell CIM / rundll32 / 本地 127.0.0.1 服务逐项定级，代码签名证书选型对比（OV/EV 费用与效果）、各安全软件白名单申诉入口与材料清单、四步兼容性验证测试步骤
- **electron/main.js**：Windows 下设置 `app.setAppUserModelId('com.zunhong.toolbox')`，进程身份与应用绑定（此前任务栏进程无 AUMID，身份模糊不利于安全软件归类）
- **package.json**（build.win）：`requestedExecutionLevel: "asInvoker"` 显式声明不要求管理员提权（提权类软件是主动防御重点盯防对象）；`legalTrademarks: "尊泓工具箱"` 补全 exe 版本资源商标字段
- 确认无加壳/无混淆/无外联/不写 HKLM 等有利项，形成「刻意避开的高危特征」清单供后续功能开发遵守

### 修复（CI 跨平台）
- GitHub Actions Billing 解除后 CI 恢复执行，修复 3 个历史遗留的平台问题，windows + ubuntu 双矩阵全绿：test-zip 非 Windows 解压回归改用 python3 zipfile（Info-ZIP unzip 会改写 UTF-8 中文名）；test-archive 非 Windows 跳过 7z.exe 冒烟、GZ 冒烟只校验内容不假定还原文件名（7z 按 ANSI 代码页写 gzip 头）；7z-args.js normPathKey 固定 `path.win32.resolve`（Windows 运行时行为零变化）

## [1.3.0] - 2026-10-18

### 清理
- 移除遗留的一次性实验 / 探针脚本：tools/_probe-import.cjs、tools/_probe-pager.cjs（临时真机探针）、
  tools/layout-a4.cjs、tools/layout-preview.cjs（版面调研脚本）、tools/shot-responsive.cjs（硬编码本机路径的截图脚本）
- index.html 清理已移除功能（打印机管理，1.2.2 下线）的残留注释
- README 同步菜单重组后的模块地图、功能表与操作流程，移除已下线的打印机管理章节，补压缩包图标关联说明

### 新增
- **压缩包图标关联**：为没装任何压缩软件的电脑解决 .7z / .zip 显示白板图标的问题。压缩工具菜单新增「压缩包图标」卡片，可一键注册 / 恢复：
  - 原理：资源管理器图标由文件关联决定。本程序以用户级（HKCU，无需管理员）注册 ProgID，把 DefaultIcon 指向随包分发的 7z.dll 内置格式图标（索引 0=7z、1=zip，与 7-Zip 官方安装器注册值一致），图标即随包分发、无需系统安装任何软件
  - 安全边界：只写 HKCU\Software\Classes；扩展名已有关联（HKCR 有 ProgID 或存在 UserChoice）时绝不覆盖，只在完全无关联时接管；不注册打开方式，双击行为不变；接管前备份原默认值，可一键精确还原
  - 注册后经 ie4uinit -show 刷新图标缓存，未生效时 F5 或重开资源管理器窗口即可
- electron/archive-icons.js 主进程模块（probe / apply / restore IPC + zunhongArchiveIcons 渲染桥接）

### 修复
- **压缩「所选内容所在目录（自动命名）」模式下，单个压缩包文件（如 report.7z 选 7z 格式）自动命名与源文件同名，清理旧产物步骤会先删除源文件再压缩，导致源文件丢失**。三层防护：
  - 主进程 compress() 在删除旧产物前经 hasInputConflict（electron/7z-args.js，大小写/分隔符归一）校验输出与任一输入相同则拒绝执行
  - 渲染层自动命名与待压缩内容同名时自动追加 _1/_2 后缀（bumpOutName）
  - 同目录自动命名模式下输出已存在时先弹确认框，不再静默覆盖（另存为弹窗模式本有系统确认，行为对齐）
- 内容浏览（7z l）：check7z 引擎检测增加 15s 超时兜底，防异常挂起
- 7z 引擎检测失败后执行按钮不再被任务结束时的恢复逻辑重新启用（engineOk 状态纳入 bridgeOk）
- 浏览器环境下解压面板「内容浏览」按钮未禁用（此前无监听器点击无反应，现在与其它入口一致禁用）
- **批量打印（图片面板）任务异常会永久锁死执行按钮**：runImages 生成页画布与发送打印的整个链路缺异常兜底，任一 drawImage / toDataURL 抛错（坏图、内存不足等）后 printing 标志永远为 true，pb-run / pd-run 从此不可用。已与文档打印路径一致补 try / catch / finally 兜底
- **批量去水印「覆盖原文件」模式不弹确认直接覆盖**：这是全项目唯一不可逆覆盖用户数据的路径，现执行前经统一确认框（App.ui.confirm）二次确认，取消即不处理
- **排版工具清空导入照片后预览不刷新**：预览画布与页码停留在旧排版，需碰任意参数才恢复；现清空后立即重置预览
- **图片压缩从批量工具「体积优化」进入后，返回按钮错落回照片工具菜单**：compress 模块现记录进入来源（photo / batch），返回时回到来源处
- 批量打印图片解码失败路径未释放 blob URL（每张失败图泄漏一个直到清空列表）；文档重复添加时对仍在解析中的条目可能重复触发预解析（新增 parsing 标志去重）
- **批量打印（图片面板）双重边距**：画布生成页时先烤入 5mm 白边，发送时又选 marginType:printableArea 让驱动按可打印区再收缩一次，实际白边约 10mm（UI 标注「约 5mm」）。现画布整页铺满、边距只交给打印驱动，白边回到约 5mm 且图片明显更大
- **排版（layoutBatch）满页时底边距缩水到约 3mm 有裁切风险**：容量按 paper.h − 2×5mm 计算行数，但首行锚点钉在 7mm，满页时底边 = 7 + (h − 10)。首行锚点改回 MARGIN_Y(5mm)，满页底边距恢复 5mm，多页首行位置一致性与分页逻辑不变
- **图片格式转换运行期间不锁控件**：转换中仍可改格式/质量/底色或增删列表（批量打印与压缩均有锁定，此模块漏了）；现与 compress.js 一致补 setControlsLocked

### 性能
- **批量去水印涂抹笔迹 O(n²) 卡顿**：旧实现每次 pointermove 把当前笔迹临时入列并全量重放所有动作重建蒙版（长笔迹时每帧成本随总点数线性增长，二次方累计）。改为 pointerdown 建好蒙版底色、pointermove 只增量绘制新增一段（O(1)/次），提交/取消时整帧重放一次兜底；蒙版色不透明 + 圆头笔帽保证分段绘制与整笔重放视觉等价。顺带修复首笔涂抹时实时反馈不可见（预览叠加条件补上涂抹中状态）

### 调整
- **工具箱菜单重组**：「打印工具」更名为**文档工具**，原两个子功能全部迁出并各归其位：
  - **批量打印（图片）→ 批量工具**：面板整体迁入批量工具视图并纳入其子页体系（返回按钮回批量菜单，进入时自动刷新打印机列表）；原「图片打印 / 文档打印」标签页拆除，图片与文档两个面板各自独立成子功能
  - **文档打印 → 文档工具**（新菜单的首个可用子功能）：原批量打印的文档面板（PDF / DOCX / TXT 列队 / 合并打印）独立为「文档打印」
  - **证照打印（占位）→ 照片工具**：占位页迁入照片工具子页体系，与证照生成同处一个菜单
  - 文档工具新增「文档转换」占位卡（PDF ↔ 图片互转 · Word 转 PDF，开发中）；首页卡片与顶栏标签同步更名
  - 顺带修复：文档打印面板因外壳样式未随迁移调整被塞入 340px 窄列（#print-docs 缺 display:block 覆盖导致面板超高不可滚动）；verify-print-batch（43 断言）与 verify-packaged E2E 已按新导航结构更新

### 安全加固
- **依赖漏洞清零（npm audit 0 vulnerabilities，此前 12 项：11 high + 1 critical）**：
  - electron-builder 25.1.8 → 26.15.3（vulnerabilities 全部位于其构建工具链 @electron/rebuild → node-gyp → tar/cacache；仅构建期使用、不进安装包，但属于真实依赖风险）
  - 新增 overrides 将 app-builder-lib 依赖的 @electron/get 钉到 5.1.0（该包 3.x 引入的 global-agent → sprintf-js 链存在全版本 DoS 漏洞 GHSA-hp3w-g68c-fv3c 且无修复版本，5.x 已移除该依赖）
  - 验证：升级后 `--dir` 打包成功，verify-packaged 打包版 E2E 16 断言全过；npm test 17 套件全绿；lint 0 告警
- **archive-icons IPC 入口白名单**：渲染层传入的 exts 现经 sanitizeExts 过滤（只允许 7z/zip、去点、小写归一），杜绝任意注册表键路径拼接（此前 probeExt 在 applyExt 校验之前就拿原始值拼键路径）
- **系统工具绝对路径解析**：reg / rundll32 / ie4uinit / powershell 一律经 System32 绝对路径调用（sysExe），消除 PATH（或工作目录）被劫持时执行到假冒可执行文件的风险
- **打印属性对话框超时**：print:showProperties 的 rundll32 调用加 15s 超时（此前无超时，rundll32 异常挂起会拖死 IPC promise）
- **日志防伪造**：appendDiag 落盘前把 CR/LF 展平为 ↵，渲染层上报的错误信息无法再伪造多行日志条目干扰排障
- **打印路由 token 改用 crypto.randomUUID**：此前为 Date.now + Math.random（可预测），避免本机其他进程猜中 token 抢读内存中待打印文档

### 测试
- test-archive.cjs 新增 11 条断言：bumpOutName 冲突递增/无扩展名/空输入兜底，hasInputConflict 大小写不敏感/相对段归一/不同名与空输出放行
- test-archive-icons.cjs 新增 20 条断言：图标索引表与官方注册值一致、reg 输出解析、关联决策（ours/userchoice/associated/available）、备份标记编解码、DefaultIcon 值构建、7z.dll 定位；test-dom 同步压缩工具菜单 4 卡片与图标卡片控件断言
- 安全加固补测：sanitizeExts 合法保留/归一/非法剔除/非数组拒绝 5 条断言（共 25 条）

## [1.2.5] - 2026-10-17

### 改进
- 压缩文件 / 解压文件面板：拖拽投放区由「空态提示兼作投放区」升级为内容区上方**常驻的实体拖拽框**（实线边框 + 图标 + 说明文字），已有列表内容时仍可继续拖入追加；拖入时高亮，拖拽链路（webUtils.getPathForFile → archive:statPaths）不变，空态提示文字保留但不再承担投放职责

## [1.2.4] - 2026-10-17

### 新增
- 照片 / 批量 / 打印工具各新增一个「开发中」子功能占位页，点击入口卡可进入查看功能规划：
  - 照片工具「老照片修复」：划痕折痕修复 / 黑白照上色 / 画质增强与放大（规划中）
  - 批量工具「批量加水印」：文字与图片水印、九宫位置预设、单角居中平铺（规划中）
  - 打印工具「证照打印」：原禁用占位卡升级为可进入的规划页，常用规格直出打印 / 六寸排版 / 与证照生成打通（规划中）
- 占位页统一居中卡片样式（虚线边框 + 「功能开发中 · 敬请期待」徽标 + 功能规划清单 + 返回按钮），入口卡带琥珀色「敬请期待」徽章

## [1.2.3] - 2026-10-17

### 新增
- 压缩文件 / 解压文件支持拖拽选择：面板内容区改为虚线拖拽框（拖入高亮）。压缩面板可同时拖入文件与文件夹，解压面板可拖入任意常见格式压缩包（非压缩包自动过滤、仅拖入不可识别内容时提示）；拖入的 File 经 webUtils.getPathForFile 转本机真实路径，主进程新增 archive:statPaths 统一 stat 出元数据，与对话框选择共用同一套去重 / 勾选 / 渲染链路；原有对话框按钮保留，两种方式可混用

### 修复
- E2E 静态服务端口被无关进程的临时连接（CLOSE_WAIT）占住时整条 verify 直接失败 → withServer 自动换下一个端口重试（最多 5 个），实际端口参数化传入测试体

## [1.2.2] - 2026-10-17

### 新增
- 抠图换底新增「皮肤美白」：滑块 0–100 实时调节。皮肤区域来自多分类分割模型的身体皮肤 + 脸部皮肤双通道（取 max 置信），美白算法为白色 Screen 混合 × 置信度门控（高光提亮多、暗部少，肤色饱和度自然收敛、不偏橙），蒙版边缘按置信度羽化无硬边；预览与导出共用同一工作图，回退到二/三分类模型时滑块自动禁用；美白强度作为用户偏好持久化
- 去除水印新增「手动涂抹蒙版」：框选之外新增涂抹 / 擦除两种笔刷工具（笔刷大小 8–120 可调、跟随光标圆圈预览），可手动刷出任意形状的水印蒙版并擦除修正；蒙版按矢量笔迹记录，撤销一步可回退笔迹；处理时蒙版轻微羽化后按比例适配每张图片，模糊 / 像素化 / 纯色 / 周边取色四种方式均支持蒙版路径，「周边取色填充」自动改为沿蒙版边缘 8 方向环采

### 改进
- 去除水印入口由「选择文件夹」改为「选择图片」：showOpenFilePicker 多选图片（可跳过非图片文件），预览第一张、框选 / 蒙版按比例批量应用；输出仍支持「另存 -无水印 副本」（执行时选择一次保存位置，会话内复用）与「覆盖原文件」（经文件句柄直接写回）

### 修复
- 图片合成页面所有控件无响应：合成面板与压缩面板误用同一组 DOM id（cmp-pick/file/count/empty/clear/run/back 共 7 个重复），`getElementById` 只命中先出现的压缩面板 → 合成面板整组改用 `co-` 前缀，重复 id 清零；此前「返回照片工具」「生成并保存」等按钮均因绑定落空而失灵
- 移除打印工具中的「打印机管理」子功能：删除首页入口卡片、管理面板与添加/编辑对话框、js/printer-manager.js、electron/printer-probe.js 及 print:probePrinter IPC（preload 暴露面同步收敛），test/verify 门禁链同步摘除对应套件；打印工具菜单仅保留「批量打印」与「证照打印（敬请期待）」

## [1.2.1] - 2026-10-17

### 工程改进
- 新增打包产物 E2E（verify-packaged）：Playwright _electron 驱动真实 exe，链路「产物启动 → 首页渲染 → 版本一致 → preload 桥接真身 → 压缩工具主进程 7z IPC 冒烟 → 无页面错误」12 断言；无产物时优雅跳过，verify 链扩至 11 套件
- 修复 release.yml 产物路径不一致：electron-builder 输出目录为 release-build/，而发布步骤误传 release/*.exe → 统一为 release-build/*.exe；打包后新增「打包产物 E2E 冒烟」门禁步骤

### 交互改进
- 压缩 / 解压面板的「密码（可选）」输入框改为按键 + 弹窗：点「设置密码… / 输入密码…」弹出密码对话框（支持回车确认、Esc 取消、一键清除），按钮实时显示密码状态（已设置 / 已输入），密码不再明文驻留面板

### 修复（评测报告 docs/assessment-2026-10-17.md 全部 24 项）

P1 功能错误：
- 图片压缩「保持原格式」输出 GIF/BMP 时扩展名错标（实际编码为 JPEG）→ 输出扩展名随实际编码格式走（gif/bmp 自动改 jpg），完成提示注明 GIF 按首帧转静态图
- 排版批量导入失败被静默 / 成功数虚报 / FileReader 出错进度条卡死 → 补 img 与 FileReader 错误处理，按真实成功数计数，全失败明确报错
- 超大照片排版被静默裁切 → layoutBatch 对「照片任一边超出相纸可打印区」返回 null，提示缩小照片或换相纸

P2 健壮性：
- 抠图模型加载失败后本会话永久不可用 → 失败清空缓存，下次自动重试
- 大图处理中最小化窗口界面假死（rAF 暂停）→ document.hidden 时退化为 setTimeout 让渡
- 抠图画布空格平移劫持输入框空格 → 排除 INPUT/SELECT/contentEditable；attach 重复调用叠加监听器 → WeakMap 防重挂载
- 裁剪 setPointerCapture 未捕获异常导致拖拽失效 → 包 try
- 图片合成进行中移除图片触发 TypeError → 合成中锁定列表操作；输出前判空并给可读报错
- 压缩运行中改格式/尺寸导致结果写错行 → 运行中锁定全部列表控件
- 合成位图缓存无上限 → 新增 1 亿像素总预算，超限对新图自动降采样
- 模块初始化链无隔离（一处抛错全页半瘫）→ app.js 逐模块 try/catch + 诊断上报
- 压缩 IPC 输出路径未校验 / 分卷清理可能误删同前缀文件 → 校验绝对路径与 .7z/.zip 扩展名；分卷清理改精确 .NNN 编号匹配
- 7z 任务无取消 / 内容浏览无超时 → 新增「取消任务」按钮（archive:cancel kill 子进程，多包解压中止后续包）；内容浏览 30s 超时兜底；取消压缩后自动清理半成品（残缺包与 .NNN 分卷卷不残留）

P3 代码质量：
- 打印文档 dataURL 未转义拼 HTML → escapeAttr 转义，测试补注入断言
- 压缩单文件下载 Blob MIME 非法（image/*）→ 使用实际编码 MIME
- 排版份数读取无钳制 → 钳制 1–99；画布编码失败给出可读报错
- PNG 双 pHYs 块风险 → 移除全部旧 pHYs 再插入新块，保证单块合规
- 笔刷 sizeWork NaN 静默失效 → brushSize 非法回退默认 30；pointerCount 对未按下的 pointerId 误递减 → 仅回收真实按下过的 id
- 裁剪双指重合除零 → 距离钳制最小 1
- 图片转换兜底命名可能重名 → 复用全局已用名表
- preload onProgress 重复调用叠加监听器 → 单注册回调可替换
- 静态服务器空闲 socket 无超时 → 30s 空闲销毁
- 7z 密码命令行残留风险 → 代码注释记录评估结论（7-Zip 无 stdin 密码通道，离线单用户可接受）

另：首页「桌面离线版」版本标签 v1.0.0 → 与 package.json 同步；check-refs 门禁新增版本一致性断言防再漏。

## [1.2.0] - 2026-10-17

### 新增
- 图片压缩 / 尺寸调整子功能（照片工具）：质量滑杆、最长边等比缩小（只缩不放）、保持原格式或统一转 JPG/WebP，逐张对比压缩前后体积，多张打包 ZIP 输出
- 批量工具「体积优化（图片）」入口，复用压缩管线（文档体积优化经评估暂不做）
- 分卷压缩：7z 格式支持按 1/5/10/50/100 MB 分卷（压缩包.7z.001/002…），完成提示分卷数
- 压缩包内容浏览：`7z l -slt` 技术列表（`-sccUTF-8` 强制 UTF-8 避免中文乱码），对话框展示路径/大小/修改时间与摘要，支持加密包

### 变更
- 首页 4 张「敬请期待」占位卡中 3 张转为可用入口（图片压缩 / 体积优化 / 分卷与浏览）；「证照打印」按排期暂缓开发，占位保留

## [1.1.0] - 2026-10-17

### 新增
- 打印机管理子功能：托管打印机台账（添加/编辑/删除/检索筛选）、系统打印机一键导入、网络/共享打印机 TCP 连通探测与在线状态展示
- 打印机台账导出 / 导入 JSON 备份（防重装或便携迁移导致的 localStorage 丢失）
- 应用统一确认对话框 `App.ui.confirm`（Promise 化），替代原生 `window.confirm`
- 崩溃与异常诊断日志落盘：主进程未捕获异常 / Promise 拒绝 / 渲染进程与子进程退出 / 渲染层脚本错误，写入 `userData/logs/app-YYYY-MM-DD.log`，自动轮转保留最近 10 份

### 变更
- Electron 33 → 44（随附 Node 24）；Electron 36+ 移除 `PrinterInfo.isDefault/status` 后，主进程经 PowerShell CIM 查询默认打印机补回
- vendor 库升级：pdfjs-dist 3.32.2 → 6.4.299（仅 ESM，新增 `pdf-adapter.mjs` 适配器）、mammoth → 1.13.0、MediaPipe tasks-vision → 1.1.1；新增 `VENDOR.md` 版本登记
- 首页「软件声明」更新为纯本地离线口径（仅供尊泓内部用途，联系老高）
- 全量图标替换为尊泓 logo 新版导出集（icon.png / icon.ico / 源图）

### 安全
- 内置静态服务（桌面与浏览器模式）修复路径穿越与同前缀目录碰撞缺陷；新增 Host 白名单（防 DNS rebinding）、NUL 字节与畸形百分号编码拦截、仅放行 GET/HEAD
- 新增内容安全策略（CSP，meta 与响应头双轨一致）：阻止远程内容、内联脚本与框架嵌套

### 工程质量
- 修复两处空 `catch`；接入 ESLint 9（扁平配置）与 Prettier 3，新增 `npm run lint` / `format` 脚本
- 孤立测试资产挂入门禁：`test-print-doc` 入 test 链，`verify-brush` / `verify-output` 入 verify 链；移除误留的他项目实验脚本
- 渲染层 `$` helper 统一为 `App.ui.$`（9 处重复定义收敛为单一来源）
- 首页卡片与子功能入口注册改声明式注册表，新增功能不再需要改三处

### 移除
- `tools/print-load-probe.js`（调研探针，其 `zunhong-print://` 为未启用的死引用）

## [1.0.0] - 2026-10-16

- 首个版本（由「浩玥工具箱」更名为「尊泓工具箱」）：证照生成（AI 抠图换底）、图片转换 / 合成、排版打印、批量打印、批量改名 / 加水印 / 转格式、压缩解压、打印机管理等纯本地离线工具集
