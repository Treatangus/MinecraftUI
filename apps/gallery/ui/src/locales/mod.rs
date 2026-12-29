/*! 共享 Gallery 的语言目录，派生跟随偏好和数值更新的文案。 */
use std::sync::{Arc, OnceLock};

use minecraftui::{Binding, Catalog, Locale, Signal};

/** 合并页面文案和组件说明。只在首次使用时解析 JSON。 */
pub(super) fn shared_catalog() -> &'static Arc<Catalog> {
    /** 页面与控件说明共享的翻译目录，切换语言时复用已解析的词条。 */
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

/** 借用 Gallery 共享的双语目录，不复制词条。 */
pub(super) fn messages() -> &'static Catalog {
    shared_catalog()
}

/** 绑定当前语言下的页面文案，随语言信号更新。 */
pub(super) fn label(locale: &Signal<Locale>, key: &'static str) -> Binding<String> {
    let locale = locale.clone();
    Binding::derive(move || messages().message(locale.get(), key).to_owned())
}

/** 把百分比写入当前语言的音量说明，并跟踪语言和数值。 */
pub(super) fn level(
    locale: &Signal<Locale>,
    key: &'static str,
    value: &Signal<u8>,
) -> Binding<String> {
    let locale = locale.clone();
    let value = value.clone();
    /* 语言和数值都参与绑定，任意一项变化都会更新说明文字。 */
    Binding::derive(move || {
        let locale = locale.get();
        messages().format(locale, key, &[("level", &locale.percent(value.get()))])
    })
}
