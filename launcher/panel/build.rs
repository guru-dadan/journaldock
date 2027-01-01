fn main() {
    let system = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if system != "windows" && system != "macos" {
        return;
    }

    let style = slint_build::CompilerConfiguration::new()
        .with_edition((1, 19))
        .with_style("fluent".into());
    if let Err(error) = slint_build::compile_with_config("ui/panel.slint", style) {
        panic!("{error}");
    }

    if system == "windows" {
        println!("cargo:rerun-if-changed=../../assets/icon.ico");
        if let Err(error) = winresource::WindowsResource::new()
            .set_icon("../../assets/icon.ico")
            .set("ProductName", "JournalDock")
            .set("FileDescription", "JournalDock")
            .compile()
        {
            panic!("{error}");
        }
    }
}
