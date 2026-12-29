/*! 独立消息描述。构造时不绑定语言，传给控件时使用其最近的语言环境。 */
use crate::MinecraftLocaleSettings;
use minecraftui_i18n::LanguageTag;
use minecraftui_runtime::{Binding, Composition};
use std::rc::Rc;

/** 可在业务模块中定义常量的类型化消息键。 */
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MessageKey(/** 用于本地化查找的静态消息键。 */ &'static str);

impl MessageKey {
    /** 键名可包含应用命名空间。 */
    pub const fn new(key: &'static str) -> Self {
        Self(key)
    }
}

impl From<MessageKey> for String {
    /** 将输入转换为 String，保留原值的类型语义。 */
    fn from(key: MessageKey) -> Self {
        key.0.to_owned()
    }
}

/** 可参与本地化替换的文本、数字或百分比。 */
#[derive(Clone)]
enum Argument {
    /** 按普通文字插入模板。 */
    Text(/** 替换占位符的动态文字。 */ Binding<String>),
    /** 使用当前语言的数字格式。 */
    Number(/** 按当前语言格式化的整数。 */ Binding<i64>),
    /** 使用当前语言的百分比格式。 */
    Percent(/** 按当前语言显示的百分数值。 */ Binding<i64>),
}

/** 可复用的命名参数、计数与语言键。保留未填入的占位符，参数文本不做二次替换。 */
#[derive(Clone)]
pub struct Message {
    /** 用于关联数据的业务键。 */
    key: String,
    /** 当前项目数量。 */
    count: Option<Binding<u32>>,
    /** 本地化消息中的替换参数。 */
    arguments: Vec<(String, Argument)>,
}

/** 以字符串或 MessageKey 引用一个词条。 */
pub fn tr(key: impl Into<String>) -> Message {
    Message {
        key: key.into(),
        count: None,
        arguments: Vec::new(),
    }
}

impl Message {
    /** 将命名占位符绑定到普通文案。 */
    pub fn arg(mut self, name: impl Into<String>, value: impl Into<Binding<String>>) -> Self {
        self.arguments
            .push((name.into(), Argument::Text(value.into())));
        self
    }

    /** 绑定按当前语种分组的整数。 */
    pub fn number(mut self, name: impl Into<String>, value: impl Into<Binding<i64>>) -> Self {
        self.arguments
            .push((name.into(), Argument::Number(value.into())));
        self
    }

    /** 绑定百分数，数值 75 代表百分之七十五。 */
    pub fn percent(mut self, name: impl Into<String>, value: impl Into<Binding<i64>>) -> Self {
        self.arguments
            .push((name.into(), Argument::Percent(value.into())));
        self
    }

    /** 用计数选择复数形式，同时填入 count。 */
    pub fn count(mut self, value: impl Into<Binding<u32>>) -> Self {
        self.count = Some(value.into());
        self
    }

    /** 显式指定语言作用域，适用于在没有声明上下文的环境中生成文本。 */
    pub fn resolve(&self, settings: &MinecraftLocaleSettings) -> String {
        let count = self.count.as_ref().map(Binding::get);
        let mut remaining = settings.template(&self.key, count).unwrap_or(&self.key);
        if self.arguments.is_empty() && count.is_none() {
            return remaining.to_owned();
        }
        let language = LanguageTag::new(settings.language());
        let mut output = String::with_capacity(remaining.len());
        while let Some((prefix, after)) = remaining.split_once('{') {
            let Some((name, rest)) = after.split_once('}') else {
                break;
            };
            output.push_str(prefix);
            if let Some((_, value)) = self
                .arguments
                .iter()
                .rev()
                .find(|(argument, _)| argument == name)
            {
                let text = match value {
                    Argument::Text(text) => text.get(),
                    Argument::Number(number) => language.integer(number.get()),
                    Argument::Percent(percent) => language.percent(percent.get()),
                };
                output.push_str(&text);
            } else if name == "count"
                && let Some(number) = count
            {
                output.push_str(&language.integer(number.into()));
            } else {
                output.push('{');
                output.push_str(name);
                output.push('}');
            }
            remaining = rest;
        }
        output.push_str(remaining);
        output
    }

    /** 由当前祖先配置和响应式参数产生实际控件文案。 */
    pub fn bind(self, settings: Rc<MinecraftLocaleSettings>) -> Binding<String> {
        Binding::from_reader(move || self.resolve(&settings))
    }
}

impl From<Message> for Binding<String> {
    /** 将输入转换为 Binding，保留原值的类型语义。 */
    fn from(message: Message) -> Self {
        message.bind(Composition::ambient::<MinecraftLocaleSettings>().unwrap_or_default())
    }
}
