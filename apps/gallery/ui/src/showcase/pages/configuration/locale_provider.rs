/*! 继承与局部覆盖界面语言的示例。 */

use minecraftui::{Ui, tr};

use crate::locales::messages;
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 语言环境页的属性和预览入口。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftLocaleProvider",
    group: Group::Configuration,
    icon: "cloud-sync",
    supports_disabling: false,
    render: locale_provider,
    properties: &[
        "language",
        "fallback",
        "messages",
        "catalog",
        "right_to_left",
        "content",
    ],
    events: &[],
    example: sample!(configuration::locale_provider),
};

/** 对比继承界面语言和局部切换语言的结果。 */
fn locale_provider(ui: &mut Ui, _: &Preview) {
    ui.locale_provider()
        .messages("en", sample_messages(minecraftui::Locale::En))
        .messages("zh-hans", sample_messages(minecraftui::Locale::ZhHans))
        .content(|ui| {
            ui.text(tr("sample"));
            ui.locale_provider().language("en").content(|ui| {
                ui.text(tr("sample"));
            });
        });
}

/** 生成用于比较不同语言环境的消息。 */
fn sample_messages(locale: minecraftui::Locale) -> std::collections::HashMap<String, String> {
    [(
        "sample".into(),
        messages().message(locale, "welcome_overworld").into(),
    )]
    .into()
}
