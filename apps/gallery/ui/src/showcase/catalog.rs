//! 组件目录为导航、总览和详情页提供同一份索引。

use minecraftui::{Locale, Ui};

use crate::locales::messages;

use super::{Preview, pages::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Group {
    Basic,
    Cards,
    Forms,
    Navigation,
    Layout,
    Data,
    Overlays,
    Feedback,
    Configuration,
}

impl Group {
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

pub(super) struct ComponentPage {
    pub name: &'static str,
    pub group: Group,
    pub icon: &'static str,
    pub supports_disabling: bool,
    pub render: fn(&mut Ui, &Preview),
    pub properties: &'static [&'static str],
    pub events: &'static [&'static str],
    pub dsl: &'static str,
}

impl ComponentPage {
    pub fn label(&self, locale: Locale) -> &str {
        messages().message(locale, self.name)
    }

    pub fn description(&self, locale: Locale) -> String {
        self.message(locale, "description")
    }

    pub fn usage(&self, locale: Locale) -> String {
        self.message(locale, "usage")
    }

    fn message(&self, locale: Locale, suffix: &str) -> String {
        messages()
            .message(locale, &format!("{}.{suffix}", self.name))
            .to_owned()
    }
}

pub(super) fn find(name: &str) -> Option<&'static ComponentPage> {
    PAGES.iter().find(|page| page.name == name)
}

pub(super) fn pages(group: Group) -> impl Iterator<Item = &'static ComponentPage> {
    PAGES.iter().filter(move |page| page.group == group)
}

// 保持各组的侧边栏顺序。每个组件只注册一次。
pub(super) const PAGES: &[ComponentPage] = &[
    basic::button::PAGE,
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
    forms::textarea::PAGE,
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
    layout::layout::PAGE,
    layout::settings::SECTION,
    layout::settings::ITEM,
    layout::main::PAGE,
    layout::container::PAGE,
    layout::row::PAGE,
    layout::column::PAGE,
    layout::spacer::PAGE,
    layout::panel::PAGE,
    layout::appbar::PAGE,
    layout::appbar::APPBAR_BUTTON_PAGE,
    layout::appbar::APPBAR_ICON_PAGE,
    layout::header::PAGE,
    layout::drawer::PAGE,
    layout::scroll_view::PAGE,
    layout::scroll_view::VIRTUAL_SCROLL_PAGE,
    data::table::PAGE,
    data::data_table::PAGE,
    data::avatar::PAGE,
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
    configuration::defaults_provider::PAGE,
    configuration::locale_provider::PAGE,
    configuration::oreui_theme::PAGE,
];
