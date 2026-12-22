//! Word → PDF：调用本机 Office / WPS 的 COM 接口另存为 PDF。
//!
//! Word 文档的排版（字体、表格、图片、分页）无法用纯 Rust 复刻，
//! 因此把转换交给用户机器上已安装的 Word（或 WPS），没有则明确提示。

use std::path::{Path, PathBuf};
use std::process::Command;

/// 内嵌的转换脚本（运行时写到临时目录执行）。
const SCRIPT: &str = include_str!("../../assets/scripts/word-to-pdf.ps1");
/// 内嵌的打印脚本。
const PRINT_SCRIPT: &str = include_str!("../../assets/scripts/print-doc.ps1");

/// 用本机 Office/WPS 把文档打印到指定打印机。
///
/// 双面由驱动/Word 的默认设置决定（COM 的 `PrintOut` 不接受单双面参数）。
pub fn print_doc(src: &Path, printer: &str, copies: u32) -> Result<(), String> {
    if !src.is_file() {
        return Err("文档不存在".to_owned());
    }
    let dir = temp_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建临时目录失败：{e}"))?;
    let script = dir.join("print-doc.ps1");
    std::fs::write(&script, PRINT_SCRIPT).map_err(|e| format!("写出脚本失败：{e}"))?;

    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
        &script.display().to_string(),
        "-Src",
        &src.display().to_string(),
        "-Printer",
        printer,
        "-Copies",
        &copies.max(1).to_string(),
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd.output().map_err(|e| format!("无法启动打印组件：{e}"))?;
    let _ = std::fs::remove_dir_all(&dir);
    match output.status.code() {
        Some(0) => Ok(()),
        Some(4) => Err("需要先安装 Microsoft Word 或 WPS Office 才能打印此文档".to_owned()),
        _ => Err("文档打印失败（请检查打印机与 Word/WPS 状态）".to_owned()),
    }
}

/// 把 Word 文档（.doc/.docx）转换成 PDF。
pub fn word_to_pdf(src: &Path, out: &Path) -> Result<(), String> {
    if !src.is_file() {
        return Err("Word 文件不存在".to_owned());
    }
    let dir = temp_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建临时目录失败：{e}"))?;
    let script = dir.join("word-to-pdf.ps1");
    std::fs::write(&script, SCRIPT).map_err(|e| format!("写出脚本失败：{e}"))?;

    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
        &script.display().to_string(),
        "-Src",
        &src.display().to_string(),
        "-Out",
        &out.display().to_string(),
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd.output().map_err(|e| format!("无法启动转换组件：{e}"))?;
    let _ = std::fs::remove_dir_all(&dir);

    match output.status.code() {
        Some(0) if out.is_file() => Ok(()),
        Some(4) => Err("需要先安装 Microsoft Word 或 WPS Office 才能转换".to_owned()),
        _ => {
            let err = String::from_utf8_lossy(&output.stderr);
            let msg = err
                .lines()
                .find(|l| l.contains(':') && !l.trim_start().starts_with('+'))
                .unwrap_or("转换失败")
                .trim()
                .to_owned();
            Err(format!("Word 转 PDF 失败：{msg}"))
        }
    }
}

fn temp_dir() -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("haoyue-word-{}-{stamp}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真实转换（需要本机安装 Word/WPS）：先造一个 .docx 再转 PDF。
    #[test]
    #[ignore = "需要本机安装 Microsoft Word 或 WPS"]
    fn 转换docx为pdf() {
        let dir = std::env::temp_dir().join("haoyue-word-test");
        std::fs::create_dir_all(&dir).unwrap();
        let docx = dir.join("t.docx");
        let pdf = dir.join("t.pdf");
        let _ = std::fs::remove_file(&pdf);
        // 用 Word COM 造一个测试文档
        let gen = format!(
            "$a=New-Object -ComObject Word.Application;$a.Visible=$false;$d=$a.Documents.Add();$d.Content.Text='浩玥工具箱';$d.SaveAs([ref]'{}',[ref]16);$d.Close([ref]$false);$a.Quit()",
            docx.display()
        );
        let status = Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &gen])
            .status()
            .unwrap();
        assert!(status.success(), "生成测试 docx 失败");
        word_to_pdf(&docx, &pdf).unwrap();
        let bytes = std::fs::read(&pdf).unwrap();
        assert!(bytes.starts_with(b"%PDF"), "输出应为 PDF");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 不存在文件应报可读错误。
    #[test]
    fn 文件不存在时报错() {
        let err = word_to_pdf(Path::new("C:/not-exist.docx"), Path::new("C:/out.pdf")).unwrap_err();
        assert!(err.contains("不存在"));
    }
}
