/*! Gallery 的响应式导航、共享状态和分类入口。 */

/** 用同一个函数名建立编译入口和源码引用。示例更名后旧的目录项会在测试中报错。 */
macro_rules! sample {
    ($group:ident::$name:ident) => {
        crate::examples::Example {
            file: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/src/examples/",
                stringify!($group),
                ".rs"
            )),
            function: Some(concat!("pub fn ", stringify!($name), "(")),
            #[cfg(test)]
            run: Some(crate::examples::$group::$name),
        }
    };
}

/** 组件目录为导航、总览和详情页提供同一份索引。 */
mod catalog;
/** 同页对照操作结果、调用代码和 View 实现，示例源码直接参与 Gallery 构建。 */
mod combinations;
/** 图标总览的筛选和网格。 */
mod icons;
/** 由 Gallery 根节点承载的演示覆盖层和共用状态。 */
mod layers;
/** 组件总览、图标总览、独立示例和 Rust DSL 文档页。 */
mod page;
/** 按侧边栏的控件分类组织展示页。 */
mod pages;
/** Gallery 的顶栏、侧边导航和响应式布局。 */
mod shell;
/** 各平台侧栏与组件总览共用的组件顺序。 */
mod sidebar;
/** 展示应用的主侧栏设置，由导航区与设置页共享。 */
mod sidebar_settings;

use std::{cell::Cell, rc::Rc};

use minecraftui::{
    Application, Binding, Insets, Locale, MinecraftPopQueue, Navigator, Signal, TextMetrics,
};

use crate::{
    GalleryNavigation,
    locales::{label, shared_catalog},
};
use layers::Feedback;
use sidebar_settings::SidebarAppearance;

/** 带文字的导航栏宽度上限。 */
const MAX_LABELLED_NAV: f32 = 230.0;
/** 切换到宽屏布局的视口宽度阈值。 */
const WIDE: f32 = 600.0;
/** 带文字的导航栏所需最小宽度。 */
const MIN_LABELLED_NAV: f32 = 172.0;
/** 展示内容与页面边缘的间距。 */
const PAGE_PADDING: f32 = 12.0;
/** 主内容区两侧内边距的总宽度，滚动条位于右边距内，无需单独扣除。 */
const MAIN_INSETS: f32 = 2.0 * PAGE_PADDING;
/** 为组件展示内容保留的最小宽度。 */
const MIN_CONTENT: f32 = 224.0;
/** 展示页顶部操作栏的高度。 */
const TOP_HEIGHT: f32 = 52.0;
/** 组件总览页的导航标识。 */
const OVERVIEW: &str = "component_overview";

/** 记录系统语言和用户对显示语言的显式选择。 */
#[derive(Clone, Copy, Default)]
struct LanguagePreference {
    /** 最近一次宿主报告的系统语言。 */
    system: Locale,
    /** 用户指定的界面语言，空值表示跟随系统。 */
    selected: Option<Locale>,
}

/** 同一窗口内供目录、示例和覆盖层共享的 Gallery 状态。 */
#[derive(Clone)]
pub(super) struct Preview {
    /** 根据用户选项和系统语言确定的有效语言。 */
    pub locale: Signal<Locale>,
    /** 检查器仅进入显式开启功能的构建。 */
    #[cfg(feature = "inspector")]
    pub inspector: minecraftui::Inspector,
    /** 测量导航文本和选择布局时使用的字号倍率。 */
    pub font_scale: Signal<f32>,
    /** 与实际渲染器共用的文字度量服务。 */
    text_metrics: Rc<TextMetrics>,
    /** 用户语言偏好和最近一次系统语言。 */
    language_preference: Rc<Cell<LanguagePreference>>,
    /** 窗口是否允许播放交互音。 */
    pub enabled: Signal<bool>,
    /** 窗口主音量百分比，范围为零到一百。 */
    pub volume: Signal<u8>,
    /** 分段滑块当前值，按二十五为步长。 */
    pub intensity: Signal<u8>,
    /** 演示弹窗、抽屉、遮罩与确认状态。 */
    feedback: Feedback,
    /** 整个窗口的逻辑宽高。 */
    viewport_size: Signal<(f32, f32)>,
    /** 顶栏为系统栏与屏幕缺口预留的逻辑边距。 */
    toolbar_insets: Signal<Insets>,
    /** 当前是否禁用可切换状态的示例。 */
    locked: Signal<bool>,
    /** 从侧栏切换根页，从示例和总览进入子页。 */
    nav: Navigator<String>,
    /** 用户对侧栏紧凑模式的显式偏好。 */
    compact: Signal<Option<bool>>,
    /** 窄屏是否临时展示全宽导航。 */
    navigation_only: Signal<bool>,
    /** 不影响内容路由的导航栏外观设置。 */
    sidebar_appearance: SidebarAppearance,
    /** 同一配置下共享的侧栏尺寸测量缓存。 */
    sidebar_measurement: Rc<sidebar::WidthCache>,
    /** 侧栏独立保留的滚动距离。 */
    sidebar_scroll: Signal<f32>,
    /** 本窗口的短时消息队列。 */
    pop: MinecraftPopQueue,
    /** 组合控件示例与源码阅读的导航偏好。 */
    browser: combinations::Browser,
}

impl Preview {
    /** 建立一个独立窗口的初始语言、展示选项和导航状态。 */
    pub(super) fn new() -> Self {
        let locale = Signal::new(Locale::En);
        Self {
            #[cfg(feature = "inspector")]
            inspector: minecraftui::Inspector::new().locale(&locale),
            locale,
            font_scale: Signal::new(1.0),
            text_metrics: minecraftui::text_metrics(),
            language_preference: Rc::default(),
            enabled: Signal::new(true),
            volume: Signal::new(65),
            intensity: Signal::new(50),
            feedback: Feedback::new(),
            viewport_size: Signal::new((0.0, 0.0)),
            toolbar_insets: Signal::new(Insets::default()),
            locked: Signal::new(false),
            nav: Navigator::new(OVERVIEW.into()),
            compact: Signal::new(None),
            navigation_only: Signal::new(false),
            sidebar_appearance: SidebarAppearance::default(),
            sidebar_measurement: Rc::default(),
            sidebar_scroll: Signal::new(0.0),
            pop: MinecraftPopQueue::default(),
            browser: combinations::Browser::default(),
        }
    }

    /** 同步逻辑尺寸与安全边距，宽度改变时结束临时全宽导航。 */
    pub(super) fn resize(&self, width: f32, height: f32, toolbar_insets: Insets) {
        if width != self.viewport_size.peek().0 {
            self.navigation_only.set(false);
        }
        self.viewport_size.set((width, height));
        self.toolbar_insets.set(toolbar_insets);
    }

    /** 读取示例加载层当前是否可见，不建立渲染依赖。 */
    pub(super) fn mask_visible(&self) -> bool {
        self.feedback.mask.peek()
    }

    /** 结束本次加载层演示。 */
    pub(super) fn close_mask(&self) {
        self.feedback.mask.set(false);
    }

    /** 提供随当前界面语言更新的本地化文案。 */
    fn text(&self, key: &'static str) -> Binding<String> {
        label(&self.locale, key)
    }

    /** 用宿主语言更新跟随系统模式，保留用户已选的语言。 */
    pub(super) fn set_system_locale(&self, tag: &str) {
        let mut preference = self.language_preference.get();
        preference.system = Locale::from_tag(tag);
        self.update_language(preference);
    }

    /** 切换用户选择，空值表示恢复跟随系统。 */
    fn select_language(&self, selected: Option<Locale>) {
        let mut preference = self.language_preference.get();
        preference.selected = selected;
        self.update_language(preference);
    }

    /** 合并系统语言与用户偏好并通知依赖文字的视图。 */
    fn update_language(&self, preference: LanguagePreference) {
        self.language_preference.set(preference);
        self.locale
            .set(preference.selected.unwrap_or(preference.system));
    }

    /** 从侧栏选择顶级页面时丢弃旧历史。 */
    fn navigate(&self, id: &str) {
        self.navigation_only.set(false);
        self.nav.reset(id.to_owned());
    }

    /** 从总览或组合示例进入详情，返回时沿用原条目的滚动和登记值。 */
    fn detail(&self, id: &str) {
        self.navigation_only.set(false);
        self.nav.push(id.to_owned());
    }

    /** 页面外部的滚动容器也绑定到当前条目的独立状态。 */
    fn content_scroll(&self) -> Signal<f32> {
        self.nav.state().signal("gallery/offset", 0.0)
    }

    /** 只有已注册的明确路由才能参与跨进程恢复。 */
    fn valid_route(page: &str) -> bool {
        matches!(
            page,
            OVERVIEW | page::ICON_OVERVIEW | combinations::ID | sidebar_settings::ID
        ) || catalog::find(page).is_some()
    }

    /** 收集可恢复的路由、尺寸偏好、滚动位置和组合示例。 */
    pub(super) fn navigation_snapshot(&self) -> GalleryNavigation {
        /* 空标签表示跟随系统。旧版有值的标签仍按明确的语言选择恢复。 */
        let language = self
            .language_preference
            .get()
            .selected
            .map_or("", Locale::tag);
        GalleryNavigation {
            ui_state: None,
            page: self.nav.current(),
            history: self.nav.snapshot(|page| Some(page.clone())),
            language: language.to_owned(),
            compact_sidebar: self.compact.peek(),
            sidebar_appearance: self.sidebar_appearance.snapshot(),
            sidebar_scroll: self.sidebar_scroll.peek(),
            content_scroll: self.content_scroll().peek(),
            examples_disabled: self.locked.peek(),
            example: self.browser.selected_id().to_owned(),
            compact_example: self.browser.compact.peek(),
            from_example: self.nav.previous().as_deref() == Some(combinations::ID),
        }
    }

    /** 恢复可识别的路由和偏好，失效页面回到总览。 */
    pub(super) fn restore_navigation(&self, state: GalleryNavigation) {
        self.navigation_only.set(false);
        let page = match state.page.as_str() {
            /* 恢复旧版保存的组件页位置。 */
            "MinecraftTextarea" => "MinecraftTextArea",
            "MinecraftAppbarButton" => "MinecraftAppBarButton",
            "MinecraftAppbarIcon" => "MinecraftAppBarIcon",
            "MinecraftAppbar" => "MinecraftAppBar",
            "MinecraftRow" => "MinecraftGridRow",
            "MinecraftCol" => "MinecraftGridColumn",
            "MinecraftSettingItem" => "SettingsExamples",
            "MinecraftThemeProvider" => "OreUiTheme",
            "MinecraftTcode" => "MinecraftFormattedText",
            page => page,
        };
        let valid_page = Self::valid_route(page);
        self.select_language(
            (!state.language.is_empty()).then(|| Locale::from_tag(&state.language)),
        );
        self.compact.set(state.compact_sidebar);
        self.sidebar_appearance.restore(&state.sidebar_appearance);
        self.locked.set(state.examples_disabled);
        let from_example = self.browser.restore(page, &state);
        self.sidebar_scroll
            .set(valid_scroll_offset(state.sidebar_scroll));
        if valid_page {
            let restored = state.history.as_deref().is_some_and(|text| {
                self.nav
                    .restore_history(text, |key| Self::valid_route(key).then(|| key.to_owned()))
                    && self.nav.current() == page
            });
            if !restored {
                if from_example {
                    self.navigate(combinations::ID);
                    self.detail(page);
                } else {
                    self.navigate(page);
                }
                if let Some(snapshot) = &state.ui_state {
                    self.nav.state().restore_pending(snapshot);
                }
            }
            self.content_scroll()
                .set(valid_scroll_offset(state.content_scroll));
        } else {
            /* 旧版主页的滚动位置不适用于组件总览。 */
            self.navigate(OVERVIEW);
        }
    }

    /** 判断是否能同时保留有文字的导航栏与可读的最小正文宽度。 */
    fn can_show_both(&self, width: f32) -> bool {
        width >= MIN_LABELLED_NAV + MAIN_INSETS + MIN_CONTENT * self.font_scale.get().max(1.0)
    }

    /** 宽屏切换紧凑侧栏，窄屏切换全宽导航页。 */
    fn toggle_sidebar(&self, width: f32) {
        if self.can_show_both(width) {
            self.compact.set(Some(!self.sidebar_compact(width)));
        } else {
            /* 竖屏临时展开导航区，选项激活后恢复紧凑图文栏。 */
            self.navigation_only.set(!self.navigation_only.peek());
        }
    }

    /** 根据显式设置、可用宽度和临时导航状态选择紧凑样式。 */
    fn sidebar_compact(&self, width: f32) -> bool {
        if self.navigation_only.get() {
            return false;
        }
        !self.can_show_both(width) || self.compact.get().unwrap_or(width < WIDE)
    }

    /** 空间不足时用顶栏菜单打开完整导航，保留示例正文的最小可读宽度。 */
    fn compact_width(&self, viewport_width: f32) -> f32 {
        let preferred = self.sidebar_measurement.width(self, true);
        let minimum = (MIN_CONTENT * self.font_scale.get().max(1.)).max(254.);
        if viewport_width - preferred - MAIN_INSETS < minimum {
            0.
        } else {
            preferred
        }
    }

    /** 计算当前导航占用的逻辑宽度，同时为正文保留可用空间。 */
    fn sidebar_width(&self, viewport_width: f32) -> f32 {
        if self.navigation_only.get() {
            viewport_width
        } else {
            let compact = self.sidebar_compact(viewport_width);
            if compact {
                return self.compact_width(viewport_width);
            }
            self.sidebar_measurement
                .width(self, false)
                .clamp(MIN_LABELLED_NAV, MAX_LABELLED_NAV)
                .min(viewport_width - MAIN_INSETS - MIN_CONTENT * self.font_scale.get().max(1.0))
        }
    }

    /** 返回示例的可用逻辑宽度，打开临时全宽导航时仍保留原排版。 */
    fn example_width(&self) -> f32 {
        let (width, _) = self.viewport_size.get();
        /* 侧栏临时铺满屏幕时仍按返回正文后的可用宽度排版。 */
        let side_width = if self.navigation_only.get() {
            self.compact_width(width)
        } else {
            self.sidebar_width(width)
        };
        (width - side_width - MAIN_INSETS).max(1.0)
    }

    /** 为可禁用的示例提供共享状态绑定。 */
    fn disabled(&self) -> Binding<bool> {
        (&self.locked).into()
    }
}

/** 把保存的滚动偏移限制在有效范围。 */
fn valid_scroll_offset(offset: f32) -> f32 {
    if offset.is_finite() {
        offset.max(0.0)
    } else {
        0.0
    }
}

/** 应用提供展示资源和页面声明，窗口服务与文字度量由框架注入。 */
pub(super) fn window(preview: &Preview) -> Application {
    let mut assets = minecraftui::AssetRegistry::new();
    assets
        .register_image(
            "gallery:pack",
            include_bytes!("showcase/images/avatar-demo.png"),
        )
        .expect("内置资源包图标");
    let preview = preview.clone();
    Application::with_assets(assets, move |ui| {
        let locale = preview.locale.clone();
        let preview = preview.clone();
        ui.locale_provider()
            .language(Binding::derive(move || locale.get().tag().to_owned()))
            .catalog(shared_catalog().clone())
            .content(move |ui| {
                let viewport = ui.viewport();
                let safe = ui.safe_area();
                preview.resize(
                    viewport.width,
                    viewport.height,
                    Insets::new(safe.left, safe.top, safe.right, 0.),
                );
                preview.font_scale.set(ui.font_size(1.));
                layers::layers(ui, &preview);
            });
    })
}
