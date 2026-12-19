//! Gallery 的响应式导航、共享状态和分类入口。

mod catalog;
mod icons;
mod layers;
mod page;
mod pages;
mod shell;
mod sidebar;
mod sidebar_settings;

use std::{cell::Cell, rc::Rc};

use minecraftui::{
    Binding, Insets, Locale, MinecraftFilePicker, MinecraftPopQueue, Scene, Signal, TextMetrics, Ui,
};

use crate::{
    GalleryNavigation,
    locales::{label, shared_catalog},
};
use layers::Feedback;
use sidebar_settings::SidebarAppearance;

const MAX_LABELLED_NAV: f32 = 230.0;
const WIDE: f32 = 600.0;
const MIN_LABELLED_NAV: f32 = 172.0;
const PAGE_PADDING: f32 = 12.0;
// 完整滚动条覆盖在右侧页边距内，正文和侧栏折叠断点只扣两侧页边距。
const MAIN_INSETS: f32 = 2.0 * PAGE_PADDING;
const MIN_CONTENT: f32 = 224.0;
const TOP_HEIGHT: f32 = 52.0;
const OVERVIEW: &str = "component_overview";

#[derive(Clone, Copy, Default)]
struct LanguagePreference {
    system: Locale,
    selected: Option<Locale>,
}

#[derive(Clone)]
pub(super) struct Preview {
    pub locale: Signal<Locale>,
    pub font_scale: Signal<f32>,
    text_metrics: Rc<TextMetrics>,
    language_preference: Rc<Cell<LanguagePreference>>,
    pub enabled: Signal<bool>,
    pub volume: Signal<u8>,
    pub intensity: Signal<u8>,
    pub picker: MinecraftFilePicker,
    feedback: Feedback,
    viewport_size: Signal<(f32, f32)>,
    toolbar_insets: Signal<Insets>,
    locked: Signal<bool>,
    page: Signal<String>,
    compact: Signal<Option<bool>>,
    navigation_only: Signal<bool>,
    sidebar_appearance: SidebarAppearance,
    sidebar_measurement: Rc<sidebar::WidthCache>,
    sidebar_scroll: Signal<f32>,
    scroll: Signal<f32>,
    pop: MinecraftPopQueue,
}

impl Preview {
    pub fn new() -> Self {
        Self {
            locale: Signal::new(Locale::En),
            font_scale: Signal::new(1.0),
            text_metrics: minecraftui_skia::text_metrics(),
            language_preference: Rc::default(),
            enabled: Signal::new(true),
            volume: Signal::new(65),
            intensity: Signal::new(50),
            picker: MinecraftFilePicker::default(),
            feedback: Feedback::new(),
            viewport_size: Signal::new((0.0, 0.0)),
            toolbar_insets: Signal::new(Insets::default()),
            locked: Signal::new(false),
            page: Signal::new(OVERVIEW.into()),
            compact: Signal::new(None),
            navigation_only: Signal::new(false),
            sidebar_appearance: SidebarAppearance::default(),
            sidebar_measurement: Rc::default(),
            sidebar_scroll: Signal::new(0.0),
            scroll: Signal::new(0.0),
            pop: MinecraftPopQueue::default(),
        }
    }

    pub fn resize(&self, width: f32, height: f32, toolbar_insets: Insets) {
        if width != self.viewport_size.peek().0 {
            self.navigation_only.set(false);
        }
        self.viewport_size.set((width, height));
        self.toolbar_insets.set(toolbar_insets);
    }

    pub fn mask_visible(&self) -> bool {
        self.feedback.mask.peek()
    }

    pub fn close_mask(&self) {
        self.feedback.mask.set(false);
    }

    pub fn close_navigation(&self) -> bool {
        self.navigation_only.set(false)
    }

    fn viewport(&self) -> Binding<(f32, f32)> {
        let size = self.viewport_size.clone();
        Binding::derive(move || size.get())
    }

    fn text(&self, key: &'static str) -> Binding<String> {
        label(&self.locale, key)
    }

    /// 用宿主语言更新跟随系统模式，保留用户已选的语言。
    pub(super) fn set_system_locale(&self, tag: &str) {
        let mut preference = self.language_preference.get();
        preference.system = Locale::from_tag(tag);
        self.update_language(preference);
    }

    fn select_language(&self, selected: Option<Locale>) {
        let mut preference = self.language_preference.get();
        preference.selected = selected;
        self.update_language(preference);
    }

    fn update_language(&self, preference: LanguagePreference) {
        self.language_preference.set(preference);
        self.locale
            .set(preference.selected.unwrap_or(preference.system));
    }

    fn navigate(&self, id: &str) {
        self.navigation_only.set(false);
        self.page.set(id.to_owned());
        self.scroll.set(0.0);
    }

    pub fn navigation_snapshot(&self) -> GalleryNavigation {
        // 空标签表示跟随系统。旧版有值的标签仍按明确的语言选择恢复。
        let language = self
            .language_preference
            .get()
            .selected
            .map_or("", Locale::tag);
        GalleryNavigation {
            page: self.page.peek(),
            language: language.to_owned(),
            compact_sidebar: self.compact.peek(),
            sidebar_appearance: self.sidebar_appearance.snapshot(),
            sidebar_scroll: self.sidebar_scroll.peek(),
            content_scroll: self.scroll.peek(),
            examples_disabled: self.locked.peek(),
        }
    }

    pub fn restore_navigation(&self, state: GalleryNavigation) {
        let page = match state.page.as_str() {
            // 恢复旧版保存的组件页位置。
            "MinecraftThemeProvider" => "OreUiTheme",
            "MinecraftTcode" => "MinecraftFormattedText",
            page => page,
        };
        let valid_page = matches!(page, OVERVIEW | page::ICON_OVERVIEW | sidebar_settings::ID)
            || catalog::find(page).is_some();
        self.select_language(
            (!state.language.is_empty()).then(|| Locale::from_tag(&state.language)),
        );
        self.compact.set(state.compact_sidebar);
        self.sidebar_appearance.restore(&state.sidebar_appearance);
        self.locked.set(state.examples_disabled);
        self.sidebar_scroll
            .set(valid_scroll_offset(state.sidebar_scroll));
        if valid_page {
            self.page.set(page.to_owned());
            self.scroll.set(valid_scroll_offset(state.content_scroll));
        } else {
            // 旧版主页的滚动位置不适用于组件总览。
            self.navigate(OVERVIEW);
        }
    }

    fn can_show_both(&self, width: f32) -> bool {
        width >= MIN_LABELLED_NAV + MAIN_INSETS + MIN_CONTENT * self.font_scale.get().max(1.0)
    }

    fn toggle_sidebar(&self, width: f32) {
        if self.can_show_both(width) {
            self.compact.set(Some(!self.sidebar_compact(width)));
        } else {
            // 竖屏临时展开导航区，选项激活后恢复紧凑图文栏。
            self.navigation_only.set(!self.navigation_only.peek());
        }
    }

    fn sidebar_compact(&self, width: f32) -> bool {
        if self.navigation_only.get() {
            return false;
        }
        !self.can_show_both(width) || self.compact.get().unwrap_or(width < WIDE)
    }

    fn sidebar_width(&self, viewport_width: f32) -> f32 {
        if self.navigation_only.get() {
            viewport_width
        } else {
            let compact = self.sidebar_compact(viewport_width);
            let preferred = self.sidebar_measurement.width(self, compact);
            if compact {
                return preferred.min(viewport_width);
            }
            preferred
                .clamp(MIN_LABELLED_NAV, MAX_LABELLED_NAV)
                .min(viewport_width - MAIN_INSETS - MIN_CONTENT * self.font_scale.get().max(1.0))
        }
    }

    fn example_width(&self) -> f32 {
        let (width, _) = self.viewport_size.get();
        // 侧栏临时铺满屏幕时仍按返回正文后的可用宽度排版。
        let side_width = if self.navigation_only.get() {
            self.sidebar_measurement.width(self, true)
        } else {
            self.sidebar_width(width)
        };
        (width - side_width - MAIN_INSETS).max(1.0)
    }

    fn disabled(&self) -> Binding<bool> {
        let locked = self.locked.clone();
        Binding::derive(move || locked.get())
    }
}

fn valid_scroll_offset(offset: f32) -> f32 {
    if offset.is_finite() {
        offset.max(0.0)
    } else {
        0.0
    }
}

pub(super) fn mount(preview: &Preview) -> Scene {
    let mut ui = Ui::new();
    let locale = preview.locale.clone();
    let text_metrics = preview.text_metrics.clone();
    let preview = preview.clone();
    ui.minecraft_locale_provider("gallery_locale")
        .language(Binding::derive(move || locale.get().tag().to_owned()))
        .catalog(shared_catalog().clone())
        .content(move |ui| layers::layers(ui, &preview));
    ui.mount_with_context(text_metrics)
}
