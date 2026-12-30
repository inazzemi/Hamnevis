// Embeds the icon, manifest and version details into the Windows program.
fn main() {
    println!("cargo:rerun-if-changed=res");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::env::var("OUT_DIR").unwrap() + "/app.res.o";
    let windres = std::env::var("WINDRES").unwrap_or("x86_64-w64-mingw32-windres".into());
    let ok = std::process::Command::new(&windres).args(["-I", "res", "res/app.rc", "-O", "coff", "-o", &out]).status();
    assert!(ok.is_ok_and(|s| s.success()), "{windres} failed");
    println!("cargo:rustc-link-arg-bins={out}");
}
