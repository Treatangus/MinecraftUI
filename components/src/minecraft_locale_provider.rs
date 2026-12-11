//! 通过声明树继承界面语言与文案目录。

use std::{
    rc::Rc,
    sync::{Arc, OnceLock},
};

use minecraftui_core::{Binding, Component, ComponentContext, Element, Layout, Node, Rect};
use minecraftui_i18n::{Catalog, Locale, Messages, normalize_tag};

use crate::minecraft_app::ShellSlot;

/// 子组件可读取的语言配置。消息优先从最近的目录查找。
#[derive(Clone)]
pub struct MinecraftLocaleSettings {
    language: Rc<str>,
    fallback: Rc<str>,
    rtl: bool,
    catalogs: Rc<Vec<CatalogLayer>>,
}

#[derive(Clone)]
struct CatalogLayer {
    catalog: Arc<Catalog>,
    local_messages: bool,
}

impl Default for MinecraftLocaleSettings {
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
    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn right_to_left(&self) -> bool {
        self.rtl
    }

    pub fn message<'a>(&'a self, key: &'a str) -> &'a str {
        self.lookup(key).unwrap_or(key)
    }

    /// 区分缺失词条和内容恰好与键相同的词条。
    pub fn lookup(&self, key: &str) -> Option<&str> {
        self.lookup_in(key, false)
    }

    fn lookup_in(&self, key: &str, local_messages_only: bool) -> Option<&str> {
        let catalogs = self
            .catalogs
            .iter()
            .filter(|layer| !local_messages_only || layer.local_messages)
            .map(|layer| layer.catalog.as_ref());
        Catalog::resolve(catalogs, &self.language, &self.fallback, key)
    }
}

/// 设置后代的语言、回退语言、文字方向与局部文案。
#[derive(Default)]
pub struct MinecraftLocaleProvider {
    language: Option<Binding<String>>,
    fallback: Option<Binding<String>>,
    rtl: Option<Binding<bool>>,
    catalogs: Vec<CatalogLayer>,
    local_messages: Option<Arc<Catalog>>,
    content: Option<ShellSlot>,
}

impl MinecraftLocaleProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn language(mut self, tag: impl Into<Binding<String>>) -> Self {
        self.language = Some(tag.into());
        self
    }

    pub fn fallback(mut self, tag: impl Into<Binding<String>>) -> Self {
        self.fallback = Some(tag.into());
        self
    }

    pub fn right_to_left(mut self, rtl: impl Into<Binding<bool>>) -> Self {
        self.rtl = Some(rtl.into());
        self
    }

    pub fn messages(mut self, tag: impl AsRef<str>, entries: Messages) -> Self {
        Arc::make_mut(self.local_messages.get_or_insert_with(Arc::default))
            .extend(tag.as_ref(), entries);
        self
    }

    /// 挂载共享的只读词典。无需在声明或切换语言时重新解析资源。
    pub fn catalog(mut self, catalog: Arc<Catalog>) -> Self {
        self.catalogs.push(CatalogLayer {
            catalog,
            local_messages: false,
        });
        self
    }

    pub fn content(mut self, content: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(content));
        self
    }
}

impl Component for MinecraftLocaleProvider {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let mut settings = cx
            .inherited::<MinecraftLocaleSettings>()
            .as_deref()
            .cloned()
            .unwrap_or_default();
        if let Some(language) = &self.language {
            settings.language = Rc::from(normalize_tag(&language.get()).as_ref());
        }
        if let Some(fallback) = &self.fallback {
            settings.fallback = Rc::from(normalize_tag(&fallback.get()).as_ref());
        }
        if let Some(rtl) = &self.rtl {
            settings.rtl = rtl.get();
        }
        if self.local_messages.is_some() || !self.catalogs.is_empty() {
            // 当前作用域优先，只复制目录的共享指针。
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
        let children = self.content.as_ref().map_or_else(Vec::new, |slot| slot());
        let scope = Node::column("locale", Layout::default(), 0.0, children)
            .with_context(Rc::new(settings));
        Element::new(Rect::new(0.0)).with_children(0.0, vec![scope])
    }
}

/// 控件显式文字优先，其次是应用或局部词典，最后使用内置译文。
pub(crate) fn control_message(
    cx: &ComponentContext<'_>,
    value: Option<&Binding<String>>,
    key: &str,
    local_key: &str,
) -> String {
    if let Some(value) = value {
        return value.get();
    }
    let settings = cx.inherited::<MinecraftLocaleSettings>();
    if let Some(message) = settings.as_deref().and_then(|settings| {
        settings
            .lookup(key)
            .or_else(|| settings.lookup_in(local_key, true))
    }) {
        return message.to_owned();
    }
    let language = settings
        .as_deref()
        .map_or(Locale::En.tag(), MinecraftLocaleSettings::language);
    Catalog::resolve(
        std::iter::once(control_catalog()),
        language,
        Locale::En.tag(),
        key,
    )
    .unwrap_or(key)
    .to_owned()
}

fn control_catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        Catalog::from_json(
            include_str!("../locales/en.json"),
            include_str!("../locales/zh-Hans.json"),
        )
        .expect("控件默认文案必须是有效的 JSON 字典")
    })
}
