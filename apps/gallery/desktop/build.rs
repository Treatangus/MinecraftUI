/*! 从工作区版本生成 Windows 文件属性。版本资源仅链接到桌面 Gallery。 */
use std::{env, fs, io, path::PathBuf, process::Command};

/** 使用已安装的 Windows SDK，跨平台目标跳过 Windows 专有资源。 */
fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    let target = env::var("TARGET").expect("Cargo 提供目标三元组");
    if !target.ends_with("-windows-msvc") {
        return Ok(());
    }

    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo 提供构建输出目录"));
    let script = out.join("version.rc");
    let resource = out.join("version.res");
    let version = env!("CARGO_PKG_VERSION");
    let display = version.strip_suffix(".0").unwrap_or(version);
    let numbers = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    fs::write(
        &script,
        format!(
            r#"1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEOS 0x40004
FILETYPE 1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "FileDescription", "MinecraftUI Gallery\0"
            VALUE "FileVersion", "{version}\0"
            VALUE "ProductName", "MinecraftUI\0"
            VALUE "ProductVersion", "{display}\0"
            VALUE "OriginalFilename", "minecraftUI.exe\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
        ),
    )?;

    let arch = env::var("CARGO_CFG_TARGET_ARCH").expect("Cargo 提供目标架构");
    let compiler = find_msvc_tools::find_windows_sdk(&arch)
        .and_then(|sdk| {
            sdk.path()
                .map(|dir| dir.join("rc.exe"))
                .find(|p| p.is_file())
        })
        .unwrap_or_else(|| "rc.exe".into());
    let status = Command::new(compiler)
        .args(["/nologo", "/fo"])
        .arg(&resource)
        .arg(&script)
        .status()?;
    if !status.success() {
        return Err(io::Error::other("Windows SDK 无法编译 Gallery 版本资源"));
    }
    println!(
        "cargo:rustc-link-arg-bin=minecraftUI={}",
        resource.display()
    );
    Ok(())
}
