//! Compiles Lua for plugins (src/lua/shim.c) with gcc: the only C in the client. RCL_CC names another compiler.
use std::{env, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=src/lua");
    println!("cargo:rerun-if-env-changed=RCL_CC");
    let out = env::var("OUT_DIR").unwrap();
    let (obj, lib) = (format!("{out}/lua.o"), format!("{out}/liblua.a"));
    let own = env::var("RCL_CC").ok();
    let found = own.iter().map(|s| &**s).chain(["gcc", "C:/msys64/mingw64/bin/gcc.exe", "C:/mingw64/bin/gcc.exe"]).find(|cc| {
        let mut c = Command::new(cc);
        // gcc finds its own parts beside it
        if let Some(d) = std::path::Path::new(cc).parent().filter(|d| d.is_absolute()) { c.env("PATH", format!("{};{}", d.display(), env::var("PATH").unwrap_or_default())); }
        c.args(["-std=gnu11", "-O2", "-ffunction-sections", "-fdata-sections", "-w", "-c", "src/lua/shim.c", "-o", &obj]).status().is_ok_and(|s| s.success())
    });
    let Some(cc) = found else { panic!("Lua needs a C compiler: install gcc (msys2: pacman -S mingw-w64-x86_64-gcc) or name one in RCL_CC") };
    let ar = std::path::Path::new(cc).with_file_name("ar");
    let _ = std::fs::remove_file(&lib);
    assert!(Command::new(ar).args(["crs", &lib, &obj]).status().is_ok_and(|s| s.success()), "ar failed");
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-lib=static=lua");
}
