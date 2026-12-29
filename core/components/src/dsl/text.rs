/*! 文案、排版和语言作用域的声明式入口。 */
use super::*;

impl Ui {
    /** 声明语言配置。为范围内的后代组件提供语言设置和消息目录。 */
    #[track_caller]
    pub fn locale_provider(&mut self) -> Builder<'_, MinecraftLocaleProvider> {
        let id = self.identity("locale_provider");
        self.component_with_identity(id, MinecraftLocaleProvider::new())
    }

    /** 声明格式文本。解析 Minecraft 的 § 格式码，应用颜色和文字样式。 */
    #[track_caller]
    pub fn formatted_text(
        &mut self,
        label: impl Into<Binding<String>>,
    ) -> Builder<'_, MinecraftFormattedText> {
        let id = self.identity("formatted_text");
        self.component_with_identity(id, MinecraftFormattedText::new(label))
    }
}

control_properties!(MinecraftLocaleProvider {
    /** 指定子树使用的语言。 */
    language: impl Into<Binding<String>>,
    /** 指定找不到当前语言文案时的回退语言。 */
    fallback: impl Into<Binding<String>>,
    /** 设置子树的书写方向。 */
    right_to_left: impl Into<Binding<bool>>,
    /** 挂载共享的只读词典。 */
    catalog: std::sync::Arc<minecraftui_i18n::Catalog>,
});

content_methods!(MinecraftLocaleProvider {
    /** 用普通组合函数声明内部内容。 */
    content,
});

impl Builder<'_, MinecraftLocaleProvider> {
    /** 将指定语言的消息表提供给当前子树。 */
    pub fn messages(
        self,
        language: impl AsRef<str>,
        messages: std::collections::HashMap<String, String>,
    ) -> Self {
        self.configure(|provider| provider.messages(language, messages))
    }
}

control_properties!(MinecraftFormattedText {
    /** 更新固定或绑定文字。 */
    text: impl Into<Binding<String>>,
    /** 设置逻辑字号，仅接受有限正值。 */
    font_size: f32,
    /** 设置初始颜色和执行 `§r` 后的颜色，格式为 ARGB。 */
    color: u32,
    /** 选择 Java 或基岩版的格式代码模式。 */
    edition: MinecraftFormatEdition,
    /** 停止 `§k` 的动态变化，保留静态混淆效果。 */
    reduced_motion: impl Into<Binding<bool>>,
});
