/*! 组件目录为导航、总览和详情页提供同一份索引。 */

use minecraftui::{Locale, Ui};

use crate::locales::messages;

use super::{Preview, pages::*};

/** 组件在导航目录中的功能分类。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Group {
    /** 基础展示与操作控件。 */
    Basic,
    /** 卡片及其内容控件。 */
    Cards,
    /** 输入、选择与表单校验控件。 */
    Forms,
    /** 页面切换与导航控件。 */
    Navigation,
    /** 内容排列、分区与自适应容器。 */
    Layout,
    /** 表格和数据展示控件。 */
    Data,
    /** 对话框、抽屉和其他覆盖层。 */
    Overlays,
    /** 进度、提醒及加载反馈控件。 */
    Feedback,
    /** 主题、语言和环境设置。 */
    Configuration,
}

impl Group {
    /** 展示目录中各分组的排列顺序。 */
    pub(super) const ALL: [Self; 9] = [
        Self::Basic,
        Self::Cards,
        Self::Forms,
        Self::Navigation,
        Self::Layout,
        Self::Data,
        Self::Overlays,
        Self::Feedback,
        Self::Configuration,
    ];

    /** 返回该分类的本地化资源键。 */
    pub(super) const fn key(self) -> &'static str {
        match self {
            Self::Basic => "group_basic",
            Self::Cards => "group_cards",
            Self::Forms => "group_forms",
            Self::Navigation => "group_navigation",
            Self::Layout => "group_layout",
            Self::Data => "group_data",
            Self::Overlays => "group_overlays",
            Self::Feedback => "group_feedback",
            Self::Configuration => "group_configuration",
        }
    }
}

/** 目录、示例渲染与文档站共同使用的页面登记项。 */
pub(super) struct ComponentPage {
    /** 框架类型名，同时用作稳定页面标识。 */
    pub name: &'static str,
    /** 页面所在的导航分类。 */
    pub group: Group,
    /** 目录使用的内置图标名。 */
    pub icon: &'static str,
    /** 页面是否允许整体切换示例控件的可用状态。 */
    pub supports_disabling: bool,
    /** 构建当前示例和交互状态的界面函数。 */
    pub render: fn(&mut Ui, &Preview),
    /** 展示页列出的主要配置方法。 */
    pub properties: &'static [&'static str],
    /** 展示页列出的回调及参数类型。 */
    pub events: &'static [&'static str],
    /** 参与编译并向文档导出源码的最小示例。 */
    pub example: crate::examples::Example,
}

impl ComponentPage {
    /** 读取指定语言的组件名称。 */
    pub(super) fn label(&self, locale: Locale) -> &str {
        messages().message(locale, self.name)
    }

    /** 读取当前组件的用途说明。 */
    pub(super) fn description(&self, locale: Locale) -> String {
        self.message(locale, "description")
    }

    /** 读取当前组件的用法提示。 */
    pub(super) fn usage(&self, locale: Locale) -> String {
        self.message(locale, "usage")
    }

    /** 按组件类型名与条目后缀查询本地化文案。 */
    fn message(&self, locale: Locale, suffix: &str) -> String {
        messages()
            .message(locale, &format!("{}.{suffix}", self.name))
            .to_owned()
    }
}

/** 按稳定类型名查找组件详情页。 */
pub(super) fn find(name: &str) -> Option<&'static ComponentPage> {
    PAGES.iter().find(|page| page.name == name)
}

/** 遍历指定分组中的全部组件页面。 */
pub(super) fn pages(group: Group) -> impl Iterator<Item = &'static ComponentPage> {
    PAGES.iter().filter(move |page| page.group == group)
}

/** 按侧栏顺序登记组件页面，每个组件只注册一次，供导航、总览和文档共用。 */
pub(super) const PAGES: &[ComponentPage] = &[
    basic::button::PAGE,
    basic::button::ICON_BUTTON,
    basic::switch::PAGE,
    basic::slider::PAGE,
    basic::icon::PAGE,
    basic::icon_frame::PAGE,
    basic::divider::PAGE,
    basic::text::PAGE,
    basic::formatted_text::PAGE,
    basic::link::PAGE,
    cards::card::PAGE,
    cards::card::CARD_ITEM_PAGE,
    cards::card::CARD_TITLE_PAGE,
    cards::card::CARD_SUBTITLE_PAGE,
    cards::card::CARD_TEXT_PAGE,
    cards::card::CARD_ACTIONS_PAGE,
    forms::form::PAGE,
    forms::form_field::PAGE,
    forms::text_field::PAGE,
    forms::text_area::PAGE,
    forms::select::PAGE,
    forms::autocomplete::PAGE,
    forms::checkbox::PAGE,
    forms::radio::PAGE,
    forms::radio::RADIO_GROUP_PAGE,
    forms::file_input::PAGE,
    forms::number_input::PAGE,
    navigation::tabs::PAGE,
    navigation::button_tabs::PAGE,
    navigation::sidebar::PAGE,
    navigation::list::PAGE,
    navigation::list_item::PAGE,
    navigation::breadcrumbs::PAGE,
    navigation::pagination::PAGE,
    navigation::expansion_panel::PAGE,
    navigation::expansion_panel::EXPANSION_PANELS_PAGE,
    navigation::stepper::PAGE,
    layout::app::PAGE,
    layout::app_layout::PAGE,
    layout::settings::SECTION,
    layout::settings::ITEM,
    layout::main::PAGE,
    layout::container::PAGE,
    layout::grid_row::PAGE,
    layout::grid_column::PAGE,
    layout::spacer::PAGE,
    layout::panel::PAGE,
    layout::app_bar::PAGE,
    layout::app_bar::APPBAR_BUTTON_PAGE,
    layout::app_bar::APPBAR_ICON_PAGE,
    layout::header::PAGE,
    layout::drawer::PAGE,
    layout::scroll_view::PAGE,
    layout::scroll_view::VIRTUAL_SCROLL_PAGE,
    data::table::PAGE,
    data::data_table::PAGE,
    data::avatar::PAGE,
    data::image::PAGE,
    data::badge::PAGE,
    data::chip::PAGE,
    data::skin_viewer::PAGE,
    overlays::overlay::PAGE,
    overlays::dialog::PAGE,
    overlays::confirm::PAGE,
    overlays::menu::PAGE,
    overlays::tooltip::PAGE,
    feedback::alert::PAGE,
    feedback::snackbar::PAGE,
    feedback::progress::PAGE,
    feedback::spinner::PAGE,
    feedback::skeleton::PAGE,
    feedback::loading_mask::PAGE,
    feedback::pop_host::PAGE,
    configuration::locale_provider::PAGE,
    configuration::oreui_theme::PAGE,
];

/** 核对组件目录与可访问的示例页面。 */
#[cfg(test)]
mod tests {
    use super::*;
    /** 检查每个短示例在独立 UI 中也能挂载、布局和绘制。 */
    #[test]
    fn all_examples_are_compiled_and_rendered_from_the_displayed_source() {
        let mut total = 0;
        for page in PAGES {
            let source = page.example.source();
            assert!(!source.trim().is_empty(), "{}", page.name);
            if let Some(run) = page.example.run {
                let mut ui = Ui::new();
                run(&mut ui);
                let mut app = minecraftui::Application::from_ui(ui);
                app.layout(minecraftui::Bounds {
                    x: 0.,
                    y: 0.,
                    width: 480.,
                    height: 640.,
                });
                app.tick(16);
                let _ = app.commands();
                total += 1;
            }
        }
        assert_eq!(total, PAGES.len() - 2);
        let Some(output) = std::env::var_os("MINECRAFTUI_API_MANIFEST") else {
            return;
        };
        let pages=PAGES.iter().map(|page|serde_json::json!({
            "name":page.name,"group":page.group.key(),"properties":page.properties,"events":page.events,
            "code":page.example.source(),"function":page.example.function,
        })).collect::<Vec<_>>();
        let catalog = serde_json::json!({"pages":pages,"views":super::super::combinations::documented_views()});
        std::fs::write(output, serde_json::to_vec(&catalog).unwrap()).unwrap();
    }
}
