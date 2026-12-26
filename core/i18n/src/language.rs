/*! 开放语言标签、首选顺序与消息格式。Gallery 自带语种由应用选择，应用词典不限于这两个标签。 */
use super::{Catalog, Messages, normalize_tag};

/** 规范化后的 BCP 47 风格标签。不限制应用注册的语言集合。 */
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LanguageTag(/** 规范化后用于语言匹配和目录查询的标签。 */ String);

impl LanguageTag {
    /** 将系统和应用输入规范成小写连字符形式。 */
    pub fn new(tag: impl AsRef<str>) -> Self {
        Self(normalize_tag(tag.as_ref()).into_owned())
    }
    /** 读取字典索引用的标签。 */
    pub fn as_str(&self) -> &str {
        &self.0
    }
    /** 取得不包含地区或文字系统的主要语言段。 */
    fn primary(&self) -> &str {
        self.0.split('-').next().unwrap_or_default()
    }

    /** 显式书写系统优先于语言默认方向。应用仍可在组件树中覆盖方向。 */
    pub fn is_rtl(&self) -> bool {
        if let Some(script) = self.0.split('-').nth(1).filter(|part| part.len() == 4) {
            return matches!(
                script,
                "arab" | "hebr" | "thaa" | "syrc" | "nkoo" | "adlm" | "rohg"
            );
        }
        matches!(
            self.primary(),
            "ar" | "fa" | "he" | "ur" | "yi" | "ps" | "sd" | "dv" | "ug" | "ckb"
        )
    }

    /** 整数计数消息后缀。未单独配置规则的语言使用 one/other。 */
    pub fn category(&self, count: u64) -> &'static str {
        match self.primary() {
            "zh" | "ja" | "ko" | "vi" | "th" | "id" => "other",
            "fr" if count <= 1 => "one",
            "ru" | "uk" | "be" => match (count % 10, count % 100) {
                (1, k) if k != 11 => "one",
                (2..=4, k) if !(12..=14).contains(&k) => "few",
                _ => "many",
            },
            "ar" => match count {
                0 => "zero",
                1 => "one",
                2 => "two",
                _ => match count % 100 {
                    3..=10 => "few",
                    11..=99 => "many",
                    _ => "other",
                },
            },
            _ if count == 1 => "one",
            _ => "other",
        }
    }

    /** 格式化有符号十进制整数，负值按绝对值分组。 */
    pub fn integer(&self, value: i64) -> String {
        let separator = match self.primary() {
            "fr" => '\u{202f}',
            "de" | "it" | "pt" => '.',
            "ru" | "uk" => '\u{a0}',
            _ => ',',
        };
        let digits = value.unsigned_abs().to_string();
        let mut result = String::new();
        if value.is_negative() {
            result.push('-')
        }
        for (offset, digit) in digits.chars().enumerate() {
            if offset > 0 && (digits.len() - offset).is_multiple_of(3) {
                result.push(separator);
            }
            result.push(digit);
        }
        result
    }

    /** 参数按百分数本身传入，示例 75 显示为 75%。 */
    pub fn percent(&self, percent: i64) -> String {
        let suffix = if matches!(self.primary(), "fr" | "de" | "ru") {
            "\u{a0}%"
        } else {
            "%"
        };
        format!("{}{suffix}", self.integer(percent))
    }
}

impl AsRef<str> for LanguageTag {
    /** 借用规范化标签，避免查询时重新分配字符串。 */
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl Catalog {
    /** 按命名空间注册词条，避免组件和应用使用同名键时冲突。 */
    pub fn extend_namespace(&mut self, tag: &str, namespace: &str, entries: Messages) {
        let prefix = namespace.trim_end_matches('.');
        if prefix.is_empty() {
            self.extend(tag, entries);
            return;
        }
        self.extend(
            tag,
            entries
                .into_iter()
                .map(|(key, value)| (format!("{prefix}.{key}"), value))
                .collect(),
        );
    }

    /** 按系统优先顺序选择已注册语种。传入固定标签时先采用该标签。 */
    pub fn select_language(
        &self,
        fixed: Option<&str>,
        system: &[&str],
        fallback: &str,
    ) -> LanguageTag {
        if let Some(tag) = fixed.filter(|tag| !tag.trim().is_empty()) {
            return LanguageTag::new(tag);
        }
        for preference in system {
            let full = normalize_tag(preference);
            let mut tag = full.as_ref();
            while !tag.is_empty() {
                if self.0.contains_key(tag) {
                    return LanguageTag::new(tag);
                }
                if tag == "zh"
                    && super::prefers_simplified_chinese(&full)
                    && self.0.contains_key("zh-hans")
                {
                    return LanguageTag::new("zh-hans");
                }
                tag = tag.rsplit_once('-').map_or("", |(parent, _)| parent);
            }
        }
        LanguageTag::new(fallback)
    }
}
