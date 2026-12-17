//! Ugradjuje ikonicu u MW315.exe (Windows resurs), preko windres-a iz llvm-mingw.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/ikona/ikona.rc");
    println!("cargo:rerun-if-changed=assets/ikona/ikona.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:warning=ikonica se ugradjuje samo uz GNU/llvm-mingw alate; MSVC build ostaje bez nje");
        return;
    }
    // WINDRES moze da se zada u .cargo/config.toml ([env]); inace se trazi u PATH-u.
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    let izlaz = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("ikona.o");
    let status = Command::new(&windres)
        .current_dir("assets/ikona")
        .args(["ikona.rc", "-O", "coff", "-o"])
        .arg(&izlaz)
        .status();
    match status {
        Ok(s) if s.success() => {}
        _ => {
            println!("cargo:warning=windres ({windres}) nije dostupan; program se pravi bez ikonice");
            return;
        }
    }
    println!("cargo:rustc-link-arg-bins={}", izlaz.display());
}
