//! 继承与局部覆盖界面语言的示例。

use minecraftui::{Component, ComponentContext, Element, Label, MinecraftLocaleSettings, Ui};

use crate::locales::messages;
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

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
    dsl: r#"
struct LocalizedTitle;
impl Component for LocalizedTitle {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let locale = cx.inherited::<MinecraftLocaleSettings>();
        let title = locale.as_deref().map_or("Worlds", |l| l.message("worlds"));
        Label::new(title, 18.0, 0xffffffff_u32).into()
    }
}

ui.minecraft_locale_provider("strings")
    .language("zh-hans")
    .fallback("en")
    .messages("en", [("worlds".into(), "Worlds".into())].into())
    .messages("zh-hans", [("worlds".into(), "世界".into())].into())
    .content(|ui| { ui.component("title", LocalizedTitle); });
"#,
};

fn locale_provider(ui: &mut Ui, _: &Preview) {
    ui.minecraft_locale_provider("locale")
        .messages("en", sample_messages(minecraftui::Locale::En))
        .messages("zh-hans", sample_messages(minecraftui::Locale::ZhHans))
        .content(|ui| {
            ui.component("translated", LocalizedText("sample"));
            ui.minecraft_locale_provider("local_override")
                .language("en")
                .content(|ui| {
                    ui.component("local_text", LocalizedText("sample"));
                });
        });
}

struct LocalizedText(&'static str);

fn sample_messages(locale: minecraftui::Locale) -> std::collections::HashMap<String, String> {
    [(
        "sample".into(),
        messages().message(locale, "welcome_overworld").into(),
    )]
    .into()
}

impl Component for LocalizedText {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let locale = cx.inherited::<MinecraftLocaleSettings>();
        let text = locale
            .as_ref()
            .map_or(self.0, |locale| locale.message(self.0));
        Label::new(text, 17.0, 0xfff4f4f1).into()
    }
}
