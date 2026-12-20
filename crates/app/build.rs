use std::path::Path;

const ICON_DIR: &str = "../../assets/icons";
const ICON: &str = "featherdaw.ico";
const RESOURCE: &str = "windows/featherdaw.rc";

fn main() -> Result<(), embed_resource::CompilationResult> {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }

    println!("cargo:rerun-if-changed={RESOURCE}");
    let icon_dir = Path::new(ICON_DIR);
    let icon = icon_dir.join(ICON);
    // Watch the directory when the checkout has no icon yet.
    if !icon.is_file() {
        println!("cargo:rerun-if-changed=../../assets");
        return Ok(());
    }

    println!("cargo:rerun-if-changed={}", icon.display());
    embed_resource::compile_for(
        RESOURCE,
        ["featherdaw"],
        embed_resource::ParamsIncludeDirs([icon_dir]),
    )
    .manifest_required()
}
