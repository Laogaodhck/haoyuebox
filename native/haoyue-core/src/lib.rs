//! 浩玥工具箱纯算法核心。
//!
//! 与 Electron 版 `js/` 下的纯函数模块一一对应，可脱离 UI 单元测试：
//! - [`specs`] 证件照规格模板
//! - [`dpi`] 导出图片的物理分辨率（PNG pHYs / JPEG JFIF）
//! - [`units`] 毫米/像素/微米换算
//! - [`layout`] 相纸排版引擎（六寸/A4/B5/A5/A3）
//! - [`compose`] 图片合成布局（拼接 / 网格）
//! - [`segment`] 人像抠图（MODNet ONNX + 导滤精修）
//! - [`skin`] 肤色检测与皮肤美白
//! - [`edit`] 蒙版笔刷、撤销栈与人像合成
//! - [`crop`] 规格裁剪与智能对齐
//! - [`dewatermark`] 批量去水印区域处理
//! - [`encode`] 图片编码保存（JPG/PNG + DPI）

pub mod compose;
pub mod crop;
pub mod dewatermark;
pub mod dpi;
pub mod edit;
pub mod encode;
pub mod layout;
pub mod segment;
pub mod skin;
pub mod specs;
pub mod units;
