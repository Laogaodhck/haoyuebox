# 第三方库与资产版本登记

本仓库仅保留 Rust 原生桌面端（`native/`）。Rust 依赖经 Cargo 按 `native/Cargo.lock` 版本从 crates.io
拉取源码编译，不随包分发预编译二进制；随包分发的第三方资产与二进制登记如下。

## Rust 依赖（native/）

`native/Cargo.lock` 锁定完整依赖树（约 540 个包条目，含平台条件传递依赖）。以下是
`native/haoyue-core/Cargo.toml` 与 `native/haoyue-app/Cargo.toml` 的直接依赖：

| 库 | 版本 | 用途 | 许可 |
|---|---|---|---|
| [eframe](https://github.com/emilk/egui) / [egui](https://github.com/emilk/egui) | 0.32.3 | 原生窗口与即时模式界面 | MIT OR Apache-2.0 |
| [image](https://github.com/image-rs/image) | 0.25.10 | 图片解码 / 编码 / 缩放（启用 webp） | MIT OR Apache-2.0 |
| [lopdf](https://github.com/J-F-Liu/lopdf) | 0.35.0 | PDF 合并 / 拆分 / 旋转 / 压缩重编码与矢量水印 | MIT |
| [rfd](https://github.com/PolyMeilex/rfd) | 0.18.0 | Windows 原生文件选择 / 保存对话框 | MIT |
| [serde](https://github.com/serde-rs/serde) / [serde_json](https://github.com/serde-rs/json) | 1.0.230 / 1.0.157 | 设置与 OCR 结果 JSON | MIT OR Apache-2.0 |
| [windows-sys](https://github.com/microsoft/windows-rs) | 0.61.2 | Win32 API：GDI 打印 / 文字绘制 / 打印设置 | MIT OR Apache-2.0 |
| [crc32fast](https://github.com/srijs/rust-crc32fast) | 1.5.6 | OOXML(ZIP) 导出校验 | MIT OR Apache-2.0 |
| [rayon](https://github.com/rayon-rs/rayon) | 1.12.0 | 批量图像并行处理 | MIT OR Apache-2.0 |
| [tract-onnx](https://github.com/sonos/tract) | 0.23.12 | 纯 Rust CPU 推理 ONNX 抠图模型（无外部 DLL） | MIT OR Apache-2.0 |
| [embed-resource](https://github.com/nabijaczleweli/rust-embed-resource) | 3.0.12（构建依赖） | 构建期把 `icon.ico` 与版本信息编译为资源嵌入 exe | MIT |

## 随包二进制与资产（native/）

| 资产 | 版本 | 本地文件 | 来源 | 许可 | 更新日期 |
|---|---|---|---|---|---|
| [7-Zip](https://www.7-zip.org/) | 26.03 | `native/bin/7z.exe`、`native/bin/7z.dll` | 7-Zip 官方 Windows 发布包 | LGPL-2.1+（含 BSD-3-Clause / unRAR 组件） | 2026-12-23（迁入 native/bin） |
| hivision_modnet（MODNet ONNX 权重） | 24.7 MB（25,888,609 字节） | `native/assets/models/hivision_modnet.onnx` | [HivisionIDPhotos](https://github.com/Zeyi-Lin/HivisionIDPhotos)（`hivision_modnet` 抠图权重） | Apache-2.0 | 2026-12-22 |
| [RapidOCR-json](https://github.com/hiroi-sora/RapidOCR-json)（经 Umi-OCR 2.1.5 发布包） | Umi-OCR v2.1.5（引擎 v1.1.0） | Release 附件 `haoyue-ocr-engine-2.1.5.zip` → 用户数据目录 `ocr-engine/umi-ocr`；仓库不含二进制（本地可放在 `native/bin/umi-ocr/`，不入库） | `Umi-OCR_Rapid_v2.1.5.7z` 中 `UmiOCR-data/plugins/win7_x64_RapidOCR-json` | MIT（Umi-OCR）/ Apache-2.0（PP-OCR 模型） | 2026-11-14 |

### 7-Zip

- 压缩 / 解压 / 列表解析全部经参数数组调用（`Command::new(exe).args(...)`），不经 shell，不存在命令注入面；
- `7z.exe` 与 `7z.dll` 成对随包复制到安装目录 / 便携包的 `bin/`，开发树直接读取 `native/bin/`；
- 列表输出固定带 `-sccUTF-8`（避免控制台代码页乱码）；升级时替换两文件并在本表与 `CHANGELOG.md` 记录版本。

### hivision_modnet.onnx

- 随仓库与安装包 / 便携包分发，由 tract 在同一进程内纯 CPU 推理，不调用外部服务；
- 模型输入（1×3×H×W，长边 512，`(x/255-0.5)/0.5` 归一化）与 `native/haoyue-core/src/segment.rs`
  的后处理假设绑定，升级或替换时须同步核对；
- PDF 逐页渲染使用 Windows 10/11 自带的 `Windows.Data.Pdf`（WinRT），Word 转换 / 打印调用本机已安装的
  Microsoft Word 或 WPS Office，打印使用系统 GDI——均为操作系统 / 用户环境能力，不随本项目分发；
- `native/assets/scripts/*.ps1` 为本项目自写脚本（经 `include_str!` 内嵌到 exe，运行时写临时目录执行）。

### RapidOCR-json（Umi-OCR 2.1.5 提取，按需下载）

- 只从发布包取 `RapidOCR-json.exe` 与 `models/` 下 6 个文件（解压后约 40 MB），**exe 为独立进程、
  无需附带 DLL / Python 运行时**；其余语言模型未取，`models/configs.txt` 同步裁剪为中英两块；
- **不随仓库 / 安装包分发**：精简 zip（约 26 MB）上传到本项目 Release 标签 `ocr-engine-2.1.5` 的附件
  `haoyue-ocr-engine-2.1.5.zip`；应用在 OCR 面板按需下载（GitHub 直连失败时自动回退
  `gh-proxy.com` / `ghproxy.net` 镜像），解压到 `%APPDATA%/浩玥工具箱/ocr-engine/umi-ocr` 并写入
  `engine.json`，可用 `HAOYUE_OCR_ENGINE_URL` / `HAOYUE_OCR_ENGINE_DIR` 覆盖下载源与安装目录；
- 下载包必须包含 `RapidOCR-json.exe`、`LICENSE`、`models/` 下 det/cls/中英 rec 与字典，
  缺任一项应用会拒绝安装（校验清单见 `native/haoyue-app/src/ocr.rs`）；
- `--det/--cls/--rec/--keys` 只传**文件名**，由 `--models` 目录解析（传绝对路径会拼成
  `models/绝对路径` 而启动失败）；语言由 rec + keys 决定，切换语言必须重启进程；
- 启动成功的标志是 stdout 出现 `OCR init completed.`，识别时 stdin 写一行
  `{"image_base64":"…"}`、stdout 读一行 JSON（100 成功 / 101 无文字 / 其余错误）；
- 升级引擎版本时同步改 `native/haoyue-app/src/ocr.rs` 的 `ENGINE_VERSION` / `ENGINE_ASSET` /
  `ENGINE_RELEASE_TAG`（决定资产名与下载地址），并新建同名 Release 标签；
  安全软件可能误隔离已安装的 exe，缺文件时面板会提示重新下载。

## 验证入口

- `cargo test --manifest-path native/Cargo.toml --workspace`：`haoyue-core`（纯算法）与
  `haoyue-app`（导出、水印、排版、批处理、字体子集、PDF 矢量水印等）测试；
- CI 还执行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo check --all-targets` 与 `haoyue-app` 应用层单测（跳过依赖本机注册表的用例）。
