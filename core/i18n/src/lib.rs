/*! 界面语言选择、应用文案查询和格式化。 */

use std::{borrow::Cow, collections::HashMap};
/** 提供内置语言和翻译条目的查询。 */
mod language;
pub use language::LanguageTag;

/** 单个语言下由稳定消息键索引的译文表。 */
pub type Messages = HashMap<String, String>;

/** 随框架提供的基础界面语言和格式规则。应用可另外注册语言标签。 */
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    /** 英文，默认回退语言。 */
    #[default]
    En,
    /** 简体中文。 */
    ZhHans,
}

impl Locale {
    /** 将系统或应用的语言标签匹配到当前支持的界面语言。 */
    pub fn from_tag(tag: &str) -> Self {
        if prefers_simplified_chinese(&normalize_tag(tag)) {
            Self::ZhHans
        } else {
            Self::En
        }
    }

    /** 返回本语言对应的规范化目录标签。 */
    pub const fn tag(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::ZhHans => "zh-hans",
        }
    }

    /** 将非负整数格式化为三位一组的十进制文字。 */
    pub fn number(self, value: u32) -> String {
        /* 当前两种语言都使用十进制数字，每三位用逗号分组。 */
        let digits = value.to_string();
        let mut output = String::with_capacity(digits.len() + digits.len() / 3);
        for (index, digit) in digits.chars().enumerate() {
            if index > 0 && (digits.len() - index).is_multiple_of(3) {
                output.push(',');
            }
            output.push(digit);
        }
        output
    }

    /** 为已经换算成百分数的整数添加百分号，不重复乘以一百。 */
    pub fn percent(self, percent: u8) -> String {
        format!("{}%", self.number(u32::from(percent)))
    }

    /** 按当前语言选择数量类别，英语的一使用单数形式。 */
    pub fn plural(self, count: u32) -> Plural {
        if self == Self::En && count == 1 {
            Plural::One
        } else {
            Plural::Other
        }
    }
}

/** 选择内置语言词形时使用的数量类别。 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plural {
    /** 需要单数词形的数量。 */
    One,
    /** 其余数量和无需区分单复数的语言。 */
    Other,
}

/** 按规范化语言标签组织的可合并消息目录。 */
#[derive(Clone, Default)]
pub struct Catalog(/** 由语言标签索引的各语言消息表。 */ HashMap<String, Messages>);

impl Catalog {
    /** 从 UTF-8 JSON 加载文案，以稳定的消息键索引各语言文本。 */
    pub fn from_json(en: &str, zh_hans: &str) -> serde_json::Result<Self> {
        let mut catalog = Self::default();
        catalog.extend_json(Locale::En.tag(), en)?;
        catalog.extend_json(Locale::ZhHans.tag(), zh_hans)?;
        Ok(catalog)
    }

    /** 将文件中的词条合并到指定语言，后添加的同名词条优先。 */
    pub fn extend_json(&mut self, tag: &str, source: &str) -> serde_json::Result<()> {
        self.extend(tag, serde_json::from_str(source)?);
        Ok(())
    }

    /** 合并指定语言的词条，后加入的同名键覆盖原译文。 */
    pub fn extend(&mut self, tag: &str, messages: Messages) {
        self.0
            .entry(normalize_tag(tag).into_owned())
            .or_default()
            .extend(messages);
    }

    /** 先查当前语言，再查英文。两个目录都缺失时显示消息键。 */
    pub fn message<'text>(&'text self, locale: Locale, key: &'text str) -> &'text str {
        Self::resolve(std::iter::once(self), locale.tag(), Locale::En.tag(), key).unwrap_or(key)
    }

    /** 按首选语言、逐级短标签和配置回退查找，同一语言内靠前的目录优先。 */
    pub fn resolve<'a>(
        catalogs: impl Iterator<Item = &'a Catalog> + Clone,
        language: &str,
        fallback: &str,
        key: &str,
    ) -> Option<&'a str> {
        let language = normalize_tag(language);
        let fallback = normalize_tag(fallback);
        Self::find(catalogs.clone(), &language, key).or_else(|| {
            if fallback == language {
                None
            } else {
                Self::find(catalogs, &fallback, key)
            }
        })
    }

    /** 按语言标签由具体到通用逐级查询，同级优先使用靠前的目录。 */
    fn find<'a>(
        catalogs: impl Iterator<Item = &'a Catalog> + Clone,
        language: &str,
        key: &str,
    ) -> Option<&'a str> {
        let lookup = |tag: &str| {
            catalogs
                .clone()
                .find_map(|catalog| catalog.0.get(tag)?.get(key).map(String::as_str))
        };
        let simplified = prefers_simplified_chinese(language);
        let mut tag = language;
        while !tag.is_empty() {
            if let Some(message) = lookup(tag) {
                return Some(message);
            }
            if tag == "zh" && simplified {
                return lookup(Locale::ZhHans.tag());
            }
            tag = tag.rsplit_once('-').map_or("", |(parent, _)| parent);
        }
        None
    }

    /** 对原文执行一次命名参数替换，保留未匹配的占位符。 */
    pub fn format(&self, locale: Locale, key: &str, arguments: &[(&str, &str)]) -> String {
        let mut rest = self.message(locale, key);
        let mut output = String::with_capacity(rest.len());
        while let Some((prefix, placeholder)) = rest.split_once('{') {
            /* 遇到未闭合的占位符时保留剩余原文。 */
            let Some((name, following)) = placeholder.split_once('}') else {
                break;
            };
            output.push_str(prefix);
            if let Some((_, value)) = arguments.iter().find(|(arg, _)| *arg == name) {
                output.push_str(value);
            } else {
                output.push('{');
                output.push_str(name);
                output.push('}');
            }
            rest = following;
        }
        output.push_str(rest);
        output
    }
}

/** 统一应用标签、系统标签和 POSIX 语言环境的写法。 */
pub fn normalize_tag(tag: &str) -> Cow<'_, str> {
    let tag = tag.trim().split(['.', '@']).next().unwrap_or_default();
    if tag.is_empty()
        || tag.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
    {
        return Cow::Borrowed(tag);
    }
    let mut normalized = String::with_capacity(tag.len());
    for part in tag.split(['-', '_']).filter(|part| !part.is_empty()) {
        if !normalized.is_empty() {
            normalized.push('-');
        }
        normalized.extend(part.chars().map(|character| character.to_ascii_lowercase()));
    }
    Cow::Owned(normalized)
}

/** 识别使用简体字形的中文标签及其地区变体。 */
fn prefers_simplified_chinese(tag: &str) -> bool {
    let mut subtags = tag.split('-');
    if subtags.next() != Some("zh") {
        return false;
    }
    /* 书写系统优先于地区。缺少书写系统时按中文地区匹配。 */
    match subtags.clone().next() {
        Some("hans") => true,
        Some("hant") => false,
        _ => !subtags.any(|region| matches!(region, "tw" | "hk" | "mo")),
    }
}
