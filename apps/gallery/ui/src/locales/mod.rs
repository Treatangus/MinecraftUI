use std::sync::{Arc, OnceLock};

use minecraftui::{Binding, Catalog, Locale, Signal};

pub(super) fn shared_catalog() -> &'static Arc<Catalog> {
    // 页面与控件说明共享目录，切换语言时复用已解析的词条。
    static CATALOG: OnceLock<Arc<Catalog>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let mut catalog = Catalog::from_json(
            include_str!("../../locales/en.json"),
            include_str!("../../locales/zh-Hans.json"),
        )
        .expect("Gallery 界面文案必须是有效的 JSON 字典");
        for (locale, source) in [
            (Locale::En, include_str!("../../locales/components.en.json")),
            (
                Locale::ZhHans,
                include_str!("../../locales/components.zh-Hans.json"),
            ),
        ] {
            catalog
                .extend_json(locale.tag(), source)
                .expect("Gallery 控件说明必须是有效的 JSON 字典");
        }
        Arc::new(catalog)
    })
}

pub fn messages() -> &'static Catalog {
    shared_catalog()
}

pub fn label(locale: &Signal<Locale>, key: &'static str) -> Binding<String> {
    let locale = locale.clone();
    Binding::derive(move || messages().message(locale.get(), key).to_owned())
}

pub fn level(locale: &Signal<Locale>, key: &'static str, value: &Signal<u8>) -> Binding<String> {
    let locale = locale.clone();
    let value = value.clone();
    // 语言和数值都参与绑定，任意一项变化都会更新说明文字。
    Binding::derive(move || {
        let locale = locale.get();
        messages().format(locale, key, &[("level", &locale.percent(value.get()))])
    })
}
