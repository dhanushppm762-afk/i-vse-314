// Links the prebuilt icon, manifest and version info, so no resource compiler is needed.
// After changing anything in res/, rebuild it: windres moddeck.rc -O coff -o moddeck.res.o
fn main() {
    println!("cargo:rerun-if-changed=res/moddeck.res.o");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-arg-bins={dir}/res/moddeck.res.o");
    }
}
