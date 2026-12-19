mod minecraft_alert;
mod minecraft_app;
mod minecraft_appbar;
mod minecraft_appbar_button;
mod minecraft_appbar_icon;
mod minecraft_autocomplete;
mod minecraft_avatar;
mod minecraft_badge;
mod minecraft_breadcrumbs;
mod minecraft_button;
mod minecraft_button_tabs;
mod minecraft_card;
mod minecraft_card_actions;
mod minecraft_card_item;
mod minecraft_card_subtitle;
mod minecraft_card_text;
mod minecraft_card_title;
mod minecraft_checkbox;
mod minecraft_chip;
mod minecraft_col;
mod minecraft_confirm;
mod minecraft_container;
mod minecraft_data_table;
mod minecraft_defaults_provider;
mod minecraft_dialog;
mod minecraft_divider;
mod minecraft_drawer;
mod minecraft_expansion_panel;
mod minecraft_expansion_panels;
mod minecraft_file_input;
mod minecraft_form;
mod minecraft_form_field;
mod minecraft_formatted_text;
mod minecraft_header;
mod minecraft_icon;
mod minecraft_icon_frame;
mod minecraft_layout;
mod minecraft_link;
mod minecraft_list;
mod minecraft_list_item;
mod minecraft_loading_mask;
mod minecraft_locale_provider;
mod minecraft_main;
mod minecraft_menu;
mod minecraft_number_input;
mod minecraft_overlay;
mod minecraft_pagination;
mod minecraft_panel;
mod minecraft_pop_host;
mod minecraft_progress;
mod minecraft_radio;
mod minecraft_radio_group;
mod minecraft_row;
mod minecraft_scroll_view;
mod minecraft_section;
mod minecraft_select;
mod minecraft_setting_item;
mod minecraft_sidebar;
mod minecraft_skeleton;
mod minecraft_skin_viewer;
mod minecraft_slider;
mod minecraft_snackbar;
mod minecraft_spacer;
mod minecraft_spinner;
mod minecraft_stepper;
mod minecraft_switch;
mod minecraft_table;
mod minecraft_tabs;
mod minecraft_text;
mod minecraft_text_field;
mod minecraft_textarea;
mod minecraft_tooltip;
mod minecraft_virtual_scroll;
mod ore_ui;
mod oreui_colors;
mod oreui_theme;

pub use minecraft_alert::{MinecraftAlert, MinecraftAlertVariant};
pub use minecraft_app::MinecraftApp;
pub use minecraft_appbar::{MinecraftAppbar, MinecraftAppbarPosition};
pub use minecraft_appbar_button::MinecraftAppbarButton;
pub use minecraft_appbar_icon::MinecraftAppbarIcon;
pub use minecraft_autocomplete::MinecraftAutocomplete;
pub use minecraft_avatar::{MinecraftAvatar, MinecraftAvatarSize, MinecraftAvatarVariant};
pub use minecraft_badge::MinecraftBadge;
pub use minecraft_breadcrumbs::{MinecraftBreadcrumbItem, MinecraftBreadcrumbs};
pub use minecraft_button::{MinecraftButton, MinecraftButtonDefaults, MinecraftButtonStyle};
pub use minecraft_button_tabs::{MinecraftButtonTabs, MinecraftButtonTabsStyle};
pub use minecraft_card::MinecraftCard;
pub use minecraft_card_actions::MinecraftCardActions;
pub use minecraft_card_item::MinecraftCardItem;
pub use minecraft_card_subtitle::MinecraftCardSubtitle;
pub use minecraft_card_text::MinecraftCardText;
pub use minecraft_card_title::MinecraftCardTitle;
pub use minecraft_checkbox::MinecraftCheckbox;
pub use minecraft_chip::MinecraftChip;
pub use minecraft_col::{MinecraftCol, MinecraftGridBreakpoint};
pub use minecraft_confirm::MinecraftConfirm;
pub use minecraft_container::MinecraftContainer;
pub use minecraft_data_table::{
    MinecraftDataColumn, MinecraftDataLoadingHeight, MinecraftDataRow, MinecraftDataSort,
    MinecraftDataSortOrder, MinecraftDataTable, MinecraftDataTableMode, MinecraftDataTableOptions,
    MinecraftDataValue,
};
pub use minecraft_defaults_provider::{MinecraftDefaults, MinecraftDefaultsProvider};
pub use minecraft_dialog::{MinecraftDialog, MinecraftDialogActions, MinecraftDialogScrollMode};
pub use minecraft_divider::MinecraftDivider;
pub use minecraft_drawer::{MinecraftDrawer, MinecraftDrawerMode};
pub use minecraft_expansion_panel::{MinecraftExpansionPanel, MinecraftExpansionValue};
pub use minecraft_expansion_panels::MinecraftExpansionPanels;
pub use minecraft_file_input::{
    MinecraftFileInput, MinecraftFileInputVariant, MinecraftFileLocation, MinecraftFilePicker,
    MinecraftFilePickerRequest, MinecraftFilePickerResult, MinecraftSelectedFile,
};
pub use minecraft_form::{
    MinecraftForm, MinecraftFormActions, MinecraftFormHandle, MinecraftFormResult,
    MinecraftValidateOn,
};
pub use minecraft_form_field::MinecraftFormField;
pub use minecraft_formatted_text::{MinecraftFormatEdition, MinecraftFormattedText};
pub use minecraft_header::MinecraftHeader;
pub use minecraft_icon::{MinecraftIcon, MinecraftIconSet};
pub use minecraft_icon_frame::MinecraftIconFrame;
pub use minecraft_layout::MinecraftLayout;
pub use minecraft_link::MinecraftLink;
pub use minecraft_list::{
    MinecraftList, MinecraftListDivider, MinecraftListEvent, MinecraftListMode,
    MinecraftListSelectionStyle, MinecraftListStyle,
};
pub use minecraft_list_item::MinecraftListItem;
pub use minecraft_loading_mask::MinecraftLoadingMask;
pub use minecraft_locale_provider::{MinecraftLocaleProvider, MinecraftLocaleSettings};
pub use minecraft_main::{MinecraftLayoutOffsets, MinecraftMain};
pub use minecraft_menu::{MinecraftMenu, MinecraftMenuItem};
pub use minecraft_number_input::MinecraftNumberInput;
pub use minecraft_overlay::{MinecraftOverlay, MinecraftOverlayLocation};
pub use minecraft_pagination::MinecraftPagination;
pub use minecraft_panel::MinecraftPanel;
pub use minecraft_pop_host::{MinecraftPopHost, MinecraftPopQueue};
pub use minecraft_progress::{MinecraftProgress, MinecraftProgressStyle, MinecraftProgressVariant};
pub use minecraft_radio::MinecraftRadio;
pub use minecraft_radio_group::{
    MinecraftRadioGroup, MinecraftRadioGroupDirection, MinecraftRadioOption,
};
pub use minecraft_row::{MinecraftGridJustify, MinecraftRow};
pub use minecraft_scroll_view::{
    MinecraftScrollView, MinecraftScrollbarMode, MinecraftScrollbarPlacement,
};
pub use minecraft_section::MinecraftSection;
pub use minecraft_select::{MinecraftSelect, MinecraftSelectOption, MinecraftSelectPresentation};
pub use minecraft_setting_item::MinecraftSettingItem;
pub use minecraft_sidebar::{MinecraftSidebar, MinecraftSidebarGroup};
pub mod oreui_size;
pub use minecraft_skeleton::MinecraftSkeleton;
pub use minecraft_skin_viewer::{
    MinecraftSkinError, MinecraftSkinPose, MinecraftSkinTexture, MinecraftSkinViewer,
};
pub use minecraft_slider::MinecraftSlider;
pub use minecraft_snackbar::{
    MinecraftSnackbar, MinecraftSnackbarLocation, MinecraftSnackbarVariant,
};
pub use minecraft_spacer::MinecraftSpacer;
pub use minecraft_spinner::{MinecraftSpinner, MinecraftSpinnerColor};
pub use minecraft_stepper::{
    MinecraftStepper, MinecraftStepperActions, MinecraftStepperItem, MinecraftStepperValue,
};
pub use minecraft_switch::MinecraftSwitch;
pub use minecraft_table::{
    MinecraftTable, MinecraftTableAlign, MinecraftTableCell, MinecraftTableRow,
};
pub use minecraft_tabs::{
    MinecraftTabActivation, MinecraftTabItem, MinecraftTabs, MinecraftTabsDirection,
};
pub use minecraft_text::MinecraftText;
pub use minecraft_text_field::{MinecraftTextField, MinecraftTextFilter};
pub use minecraft_textarea::MinecraftTextarea;
pub use minecraft_tooltip::{MinecraftTooltip, MinecraftTooltipPlacement};
pub use minecraft_virtual_scroll::MinecraftVirtualScroll;
pub use oreui_size::OreUiSize;
pub use oreui_theme::{MinecraftTheme, MinecraftThemeColors, OreUiTheme};

/// 用同类型的新声明更新无局部状态的控件及其回调。
fn replace_props<T: minecraftui_core::Control>(
    current: &mut T,
    declaration: &mut dyn minecraftui_core::Control,
) -> bool {
    let Some(next) = declaration.as_any_mut().downcast_mut::<T>() else {
        return false;
    };
    std::mem::swap(current, next);
    true
}
