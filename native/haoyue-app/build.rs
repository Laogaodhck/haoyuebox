//! 构建脚本：将应用图标与版本信息嵌入 Windows 可执行文件资源。
//!
//! 未嵌入图标资源时，桌面快捷方式、任务栏与资源管理器都会显示系统默认的空白图标。

fn main() {
    // 避免在非 Windows 平台链接资源
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let icon = std::path::Path::new(&manifest_dir)
        .join("..")
        .join("assets")
        .join("icon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");

    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_owned());
    let mut parts = [0u32; 4];
    for (i, seg) in version.split('.').take(4).enumerate() {
        parts[i] = seg.parse().unwrap_or(0);
    }
    let ver_comma = format!("{}, {}, {}, {}", parts[0], parts[1], parts[2], parts[3]);

    let out_dir = std::env::var("OUT_DIR").unwrap_or_else(|_| ".".to_owned());
    let rc_path = std::path::Path::new(&out_dir).join("app-resource.rc");
    let icon_escaped = icon.display().to_string().replace('\\', "\\\\");
    let rc = format!(
        "#pragma code_page(65001)\n\
         1 ICON \"{icon_escaped}\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {ver_comma}\n\
         PRODUCTVERSION {ver_comma}\n\
         FILEFLAGSMASK 0x3fL\n\
         FILEFLAGS 0x0L\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         FILESUBTYPE 0x0L\n\
         BEGIN\n\
           BLOCK \"StringFileInfo\"\n\
           BEGIN\n\
             BLOCK \"080404b0\"\n\
             BEGIN\n\
               VALUE \"CompanyName\", \"老高\"\n\
               VALUE \"FileDescription\", \"浩玥工具箱\"\n\
               VALUE \"FileVersion\", \"{version}\"\n\
               VALUE \"LegalCopyright\", \"MIT License\"\n\
               VALUE \"OriginalFilename\", \"haoyue-toolbox.exe\"\n\
               VALUE \"ProductName\", \"浩玥工具箱\"\n\
               VALUE \"ProductVersion\", \"{version}\"\n\
             END\n\
           END\n\
           BLOCK \"VarFileInfo\"\n\
           BEGIN\n\
             VALUE \"Translation\", 0x804, 1200\n\
           END\n\
         END\n"
    );
    if std::fs::write(&rc_path, rc).is_err() {
        return;
    }

    embed_resource::compile(&rc_path, embed_resource::NONE)
        .manifest_required()
        .expect("嵌入 Windows 图标与版本资源失败");
}
