//! 把 src/app.ico 作为 Win32 图标资源链接进 exe，供资源管理器/快捷方式/任务栏使用。
//! 仅依赖构建 GNU 工具链时已有的 windres（与链接器 gcc 同目录）。

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=src/app.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env != "gnu" {
        println!("cargo:warning=非 GNU 目标，跳过 exe 图标资源嵌入");
        return;
    }
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR 未设置"));
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR 未设置"));
    let icon = manifest.join("src").join("app.ico");
    let icon_rc = icon.to_string_lossy().replace('\\', "/");
    let rc_path = out_dir.join("clevohelper-icon.rc");
    std::fs::write(&rc_path, format!("1 ICON \"{icon_rc}\"\n")).expect("写入图标资源脚本失败");
    let obj = out_dir.join("clevohelper-icon.o");

    let windres = std::env::var_os("WINDRES")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let on_path = Command::new("windres.exe")
                .arg("--version")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if on_path {
                PathBuf::from("windres.exe")
            } else {
                PathBuf::from(r"C:\msys64\mingw64\bin\windres.exe")
            }
        });
    let status = Command::new(&windres)
        .arg(&rc_path)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&obj)
        .status()
        .unwrap_or_else(|e| panic!("无法运行 windres（{}）：{e}", windres.display()));
    assert!(status.success(), "windres 编译图标资源失败：{status}");
    println!("cargo:rustc-link-arg={}", obj.display());
}
