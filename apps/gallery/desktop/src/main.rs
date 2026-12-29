/*! Gallery 桌面入口，原生窗口和文件选择由框架接管。 */
use minecraftui_gallery::Gallery;

/** 创建桌面版 Gallery 应用并进入窗口事件循环。 */
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let argument = std::env::args_os().nth(1);
    match argument.as_deref().and_then(|value| value.to_str()) {
        Some("--version" | "-V") => {
            println!("MinecraftUI {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Some("--licenses") => {
            print!("{}", minecraftui::NOTO_LICENSE);
            println!("\n{}", minecraftui::MCUI_ICON_LICENSE);
            return Ok(());
        }
        _ => {}
    }
    let gallery = Gallery::new();
    /* 环境变量可覆盖操作系统的首选界面语言。 */
    let language = std::env::var("MINECRAFTUI_LANG")
        .ok()
        .filter(|tag| !tag.trim().is_empty())
        .or_else(minecraftui::system_language);
    if let Some(language) = language {
        gallery.state.set_locale(&language);
    }
    gallery.window.run("minecraftUI")
}
