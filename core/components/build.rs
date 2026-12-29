/*! 由同一份图标索引派生 Rust 常量，不维护第二份资源表。 */
use std::{env, fs, path::PathBuf};

/** 从图标索引生成可按名称引用的 Rust 常量。 */
fn main() {
    /** 组件包相对路径下的图标索引文件。 */
    const DATA: &str = "../../assets/icons/icon_data.rs";
    println!("cargo:rerun-if-changed={DATA}");
    let index = fs::read_to_string(DATA).expect("无法读取图标索引");
    let mut code = String::from("impl MinecraftIcons {\n");
    let mut all = Vec::new();
    let mut prefix = "";
    for line in index.lines().map(str::trim) {
        if line.starts_with("static ") {
            prefix = if line.starts_with("static COLOR_ICONS") {
                "mc-x-"
            } else if line.starts_with("static KEY_ICONS") {
                "mc-"
            } else {
                ""
            };
        }
        if !line.starts_with("IconEntry::") {
            continue;
        }
        let raw = line.split('"').nth(1).expect("图标缺少名称");
        let name = if prefix == "mc-" && !raw.starts_with("key-") {
            format!("mc-key-{raw}")
        } else {
            format!("{prefix}{raw}")
        };
        let mut field = name
            .trim_start_matches("mc-")
            .replace('-', "_")
            .to_ascii_uppercase();
        if field.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            field.insert_str(0, "ICON_");
        }
        code.push_str(&format!("/** 内置图标 {name}。 */\npub const {field}:MinecraftIconName=MinecraftIconName(\"{name}\");\n"));
        all.push(format!("Self::{field}"));
    }
    assert!(!all.is_empty(), "没有找到内置图标");
    code.push_str(&format!(
        "/** 所有内置图标。 */\npub const ALL:&[MinecraftIconName]=&[{}];\n}}",
        all.join(",")
    ));
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("icon_names.rs");
    fs::write(output, code).expect("无法生成内置图标常量");
}
