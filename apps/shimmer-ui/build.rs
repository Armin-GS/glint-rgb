include!("../../tools/link_icon.rs");

fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("../../ui/main.slint", config).unwrap();
    link_icon();
}
