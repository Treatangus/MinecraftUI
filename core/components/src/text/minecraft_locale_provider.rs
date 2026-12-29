/*! 通过声明树继承界面语言与文案目录。 */

use std::{
    rc::Rc,
    sync::{Arc, OnceLock},
};

use minecraftui_i18n::{Catalog, Locale, Messages, normalize_tag};
use minecraftui_runtime::{Binding, Component, ComponentContext, Element, Layout, Node, Rect};

/** 子组件可读取的语言配置。消息优先从最近的目录查找。 */
#[derive(Clone)]
pub struct MinecraftLocaleSettings {
    /** 当前子树的语言配置。 */
    language: Rc<str>,
    /** 缺少可用内容时的回退值。 */
    fallback: Rc<str>,
    /** 是否按从右到左的方向排列。 */
    rtl: bool,
    /** 按语言保存的词典层。 */
    catalogs: Rc<Vec<CatalogLayer>>,
}

/** 将局部词典连接到外层语言配置。 */
#[derive(Clone)]
struct CatalogLayer {
    /** 当前作用域使用的消息目录。 */
    catalog: Arc<Catalog>,
    /** 是否优先使用当前节点的局部词典。 */
    local_messages: bool,
}

impl Default for MinecraftLocaleSettings {
    /** 返回首次声明使用的默认配置。 */
    fn default() -> Self {
        Self {
            language: Rc::from(Locale::En.tag()),
            fallback: Rc::from(Locale::En.tag()),
            rtl: false,
            catalogs: Rc::default(),
        }
    }
}

impl MinecraftLocaleSettings {
    /** 指定子树使用的语言。 */
    pub fn language(&self) -> &str {
        &self.language
    }

    /** 设置子树的书写方向。 */
    pub fn right_to_left(&self) -> bool {
        self.rtl
    }

    /** 在当前语言和回退语言中查找消息。 */
    pub fn message<'a>(&'a self, key: &'a str) -> &'a str {
        self.lookup(key).unwrap_or(key)
    }

    /** 区分缺失词条和内容恰好与键相同的词条。 */
    pub fn lookup(&self, key: &str) -> Option<&str> {
        self.lookup_in(key, false)
    }

    /** 优先检查当前语言的复数和普通形式，再检查配置的回退语言。 */
    pub(crate) fn template(&self, key: &str, count: Option<u32>) -> Option<&str> {
        let catalogs = self.catalogs.iter().map(|layer| layer.catalog.as_ref());
        for language in [&self.language, &self.fallback] {
            let lookup = |name: &str| Catalog::resolve(catalogs.clone(), language, language, name);
            if let Some(number) = count {
                let category = minecraftui_i18n::LanguageTag::new(language).category(number.into());
                if let Some(value) =
                    lookup(&format!("{key}.{category}")).or_else(|| lookup(&format!("{key}.other")))
                {
                    return Some(value);
                }
            }
            if let Some(value) = lookup(key) {
                return Some(value);
            }
        }
        None
    }

    /** 在指定语言的当前词典层查找文案。 */
    fn lookup_in(&self, key: &str, local_messages_only: bool) -> Option<&str> {
        let catalogs = self
            .catalogs
            .iter()
            .filter(|layer| !local_messages_only || layer.local_messages)
            .map(|layer| layer.catalog.as_ref());
        Catalog::resolve(catalogs, &self.language, &self.fallback, key)
    }
}

/** 设置后代的语言、回退语言、文字方向与局部文案。 */
#[derive(Default)]
pub struct MinecraftLocaleProvider {
    /** 当前子树的语言配置。 */
    language: Option<Binding<String>>,
    /** 缺少可用内容时的回退值。 */
    fallback: Option<Binding<String>>,
    /** 是否按从右到左的方向排列。 */
    rtl: Option<Binding<bool>>,
    /** 按语言保存的词典层。 */
    catalogs: Vec<CatalogLayer>,
    /** 局部覆盖的本地化文案。 */
    local_messages: Option<Arc<Catalog>>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
}

impl MinecraftLocaleProvider {
    /** 创建语言配置。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 指定子树使用的语言。 */
    pub fn language(mut self, tag: impl Into<Binding<String>>) -> Self {
        self.language = Some(tag.into());
        self
    }

    /** 指定找不到当前语言文案时的回退语言。 */
    pub fn fallback(mut self, tag: impl Into<Binding<String>>) -> Self {
        self.fallback = Some(tag.into());
        self
    }

    /** 设置子树的书写方向。 */
    pub fn right_to_left(mut self, rtl: impl Into<Binding<bool>>) -> Self {
        self.rtl = Some(rtl.into());
        self
    }

    /** 将指定语言的消息表提供给当前子树。 */
    pub fn messages(mut self, tag: impl AsRef<str>, entries: Messages) -> Self {
        Arc::make_mut(self.local_messages.get_or_insert_with(Arc::default))
            .extend(tag.as_ref(), entries);
        self
    }

    /** 挂载共享的只读词典。无需在声明或切换语言时重新解析资源。 */
    pub fn catalog(mut self, catalog: Arc<Catalog>) -> Self {
        self.catalogs.push(CatalogLayer {
            catalog,
            local_messages: false,
        });
        self
    }

    /** 用普通组合函数声明内部内容。 */
    pub fn content(mut self, content: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(content));
        self
    }
}

impl Component for MinecraftLocaleProvider {
    /** 将语言配置的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let mut settings = context
            .inherited::<MinecraftLocaleSettings>()
            .as_deref()
            .cloned()
            .unwrap_or_default();
        if let Some(language) = &self.language {
            let language = minecraftui_i18n::LanguageTag::new(language.get());
            settings.rtl = language.is_rtl();
            settings.language = Rc::from(language.as_str());
        }
        if let Some(fallback) = &self.fallback {
            settings.fallback = Rc::from(normalize_tag(&fallback.get()).as_ref());
        }
        if let Some(rtl) = &self.rtl {
            settings.rtl = rtl.get();
        }
        if self.local_messages.is_some() || !self.catalogs.is_empty() {
            /* 当前作用域优先，只复制目录的共享指针。 */
            let mut catalogs = Vec::with_capacity(
                usize::from(self.local_messages.is_some())
                    + self.catalogs.len()
                    + settings.catalogs.len(),
            );
            catalogs.extend(self.local_messages.iter().map(|catalog| CatalogLayer {
                catalog: catalog.clone(),
                local_messages: true,
            }));
            catalogs.extend(self.catalogs.iter().rev().cloned());
            catalogs.extend(settings.catalogs.iter().cloned());
            settings.catalogs = Rc::new(catalogs);
        }
        let settings = Rc::new(settings);
        let direction = Rc::new(if settings.rtl {
            minecraftui_runtime::LayoutDirection::Rtl
        } else {
            minecraftui_runtime::LayoutDirection::Ltr
        });
        let children = minecraftui_runtime::Composition::within(direction.clone(), || {
            minecraftui_runtime::Composition::within(settings.clone(), || {
                self.content
                    .as_ref()
                    .map_or_else(Vec::new, |compose| compose())
            })
        });
        let scope = Node::column("locale", Layout::default(), 0.0, children)
            .with_context(direction)
            .with_context(settings);
        Element::new(Rect::new(0.0)).with_children(0.0, vec![scope])
    }
}

/** 控件显式文字优先，其次是应用或局部词典，最后使用内置译文。 */
pub(crate) fn control_message(
    context: &ComponentContext<'_>,
    value: Option<&Binding<String>>,
    key: &str,
    local_key: &str,
) -> String {
    if let Some(value) = value {
        return value.get();
    }
    let settings = context
        .inherited::<MinecraftLocaleSettings>()
        .unwrap_or_default();
    /* 每种语言内部从局部目录查到内置控件词典，最后才允许查询回退语言。 */
    for tag in [
        settings.language(),
        settings.fallback.as_ref(),
        Locale::En.tag(),
    ] {
        for layer in settings.catalogs.iter() {
            let catalog = std::iter::once(layer.catalog.as_ref());
            if let Some(message) = Catalog::resolve(catalog.clone(), tag, tag, key).or_else(|| {
                layer
                    .local_messages
                    .then(|| Catalog::resolve(catalog, tag, tag, local_key))
                    .flatten()
            }) {
                return message.to_owned();
            }
        }
        if let Some(message) = Catalog::resolve(std::iter::once(control_catalog()), tag, tag, key) {
            return message.to_owned();
        }
    }
    key.to_owned()
}

/** 获取控件内置消息的翻译目录。 */
fn control_catalog() -> &'static Catalog {
    /** 首次访问时初始化的控件翻译目录。 */
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        Catalog::from_json(
            include_str!("../../locales/en.json"),
            include_str!("../../locales/zh-Hans.json"),
        )
        .expect("控件默认文案必须是有效的 JSON 字典")
    })
}
