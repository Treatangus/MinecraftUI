use crate::{CrossAxisAlignment, Length, MainAxisAlignment, MinecraftAvatarSize, OreUiSize};
use crate::{MinecraftSection, MinecraftSettingItem};
use std::{any::Any, ops::RangeInclusive, rc::Rc, sync::Arc};

use crate::{
    FloatingPosition, MinecraftAutocomplete, MinecraftMenu, MinecraftMenuItem, MinecraftPopHost,
    MinecraftPopQueue, MinecraftSelect, MinecraftSelectOption, MinecraftSelectPresentation,
    MinecraftSnackbar, MinecraftSnackbarLocation, MinecraftSnackbarVariant, MinecraftTooltip,
    MinecraftTooltipPlacement,
};

use crate::{Bounds, MinecraftSkinPose, MinecraftSkinTexture, MinecraftSkinViewer};
use crate::{Key, MinecraftTextFilter, MinecraftTextarea};
use crate::{MinecraftConfirm, MinecraftDialog, MinecraftDialogActions};
use crate::{
    MinecraftDataColumn, MinecraftDataLoadingHeight, MinecraftDataRow, MinecraftDataTable,
    MinecraftDataTableMode, MinecraftDataTableOptions, MinecraftFileInput,
    MinecraftFileInputVariant, MinecraftFilePicker, MinecraftSelectedFile, MinecraftTable,
    MinecraftTableRow,
};
use crate::{
    MinecraftDefaults, MinecraftDefaultsProvider, MinecraftForm, MinecraftFormActions,
    MinecraftFormField, MinecraftFormHandle, MinecraftFormResult, MinecraftLocaleProvider,
    MinecraftNumberInput, MinecraftThemeColors, MinecraftValidateOn, OreUiTheme,
};

use crate::{
    MinecraftAvatar, MinecraftAvatarVariant, MinecraftBreadcrumbItem, MinecraftBreadcrumbs,
    MinecraftButtonTabs, MinecraftButtonTabsStyle, MinecraftDrawer, MinecraftDrawerMode,
    MinecraftExpansionPanel, MinecraftExpansionPanels, MinecraftExpansionValue,
    MinecraftLoadingMask, MinecraftOverlay, MinecraftOverlayLocation, MinecraftPagination,
    MinecraftStepper, MinecraftStepperItem, MinecraftStepperValue, MinecraftTabActivation,
    MinecraftTabItem, MinecraftTabs, MinecraftTabsDirection, MinecraftVirtualScroll,
};

use crate::{
    MinecraftApp, MinecraftAppbar, MinecraftAppbarButton, MinecraftAppbarIcon,
    MinecraftAppbarPosition, MinecraftCol, MinecraftContainer, MinecraftFormatEdition,
    MinecraftFormattedText, MinecraftGridBreakpoint, MinecraftGridJustify, MinecraftHeader,
    MinecraftLayout, MinecraftLayoutOffsets, MinecraftList, MinecraftListEvent, MinecraftListItem,
    MinecraftListMode, MinecraftListSelectionStyle, MinecraftMain, MinecraftRow, MinecraftSidebar,
    MinecraftSidebarGroup,
};

use crate::{
    Binding, Component, Insets, Layout, MinecraftAlert, MinecraftAlertVariant, MinecraftBadge,
    MinecraftButton, MinecraftButtonStyle, MinecraftCard, MinecraftCardActions, MinecraftCardItem,
    MinecraftCardSubtitle, MinecraftCardText, MinecraftCardTitle, MinecraftCheckbox, MinecraftChip,
    MinecraftDivider, MinecraftIcon, MinecraftIconFrame, MinecraftIconSet, MinecraftLink,
    MinecraftPanel, MinecraftProgress, MinecraftProgressStyle, MinecraftProgressVariant,
    MinecraftRadio, MinecraftRadioGroup, MinecraftRadioGroupDirection, MinecraftRadioOption,
    MinecraftScrollView, MinecraftSkeleton, MinecraftSlider, MinecraftSpacer, MinecraftSpinner,
    MinecraftSpinnerColor, MinecraftSwitch, MinecraftText, MinecraftTextField, Node, Scene, Signal,
    ValueChange,
};

// 将纯控件属性转接到声明式构建器，布局配置仍由 Builder 单独处理。
macro_rules! control_properties {
    ($control:ty { $($method:ident: $value:ty),+ $(,)? }) => {
        impl Builder<'_, $control> {
            $(
                pub fn $method(self, value: $value) -> Self {
                    self.configure(|control| control.$method(value))
                }
            )+
        }
    };
}

// 用相同的 DSL 作用域声明可反复渲染的命名插槽。
macro_rules! content_slots {
    ($control:ty { $($slot:ident),+ $(,)? }) => {
        impl Builder<'_, $control> {
            $(
                pub fn $slot(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
                    self.configure(|control| control.$slot(named_content(compose)))
                }
            )+
        }
    };
}

/// 按声明顺序收集子节点的界面作用域。
#[derive(Default)]
pub struct Ui {
    children: Vec<Box<dyn Declaration>>,
}

impl Ui {
    pub fn new() -> Self {
        Self::default()
    }

    /// 将声明树挂载为带布局、焦点和输入状态的场景。
    pub fn mount(self) -> Scene {
        // 无名根容器统一承载视口滚动，外层节点的声明 ID 仍可直接查询。
        let root = Node::column("", Layout::default(), 0.0, self.into_nodes());
        #[cfg(feature = "skia")]
        let root = root.with_context(minecraftui_skia::text_metrics());
        root.mount()
    }

    /// 将宿主服务传给场景根节点，供所有后代读取。
    pub fn mount_with_context<T: 'static>(self, value: Rc<T>) -> Scene {
        let root = Node::column("", Layout::default(), 0.0, self.into_nodes()).with_context(value);
        #[cfg(feature = "skia")]
        if std::any::TypeId::of::<T>() != std::any::TypeId::of::<crate::TextMetrics>() {
            return root.mount_with_service(minecraftui_skia::text_metrics());
        }
        root.mount()
    }

    /// 声明可随读取的信号更新的子树。同级节点用业务 ID 保留各自状态。
    pub fn scope(&mut self, id: impl Into<String>, compose: impl Fn(&mut Ui) + 'static) {
        self.children.push(Box::new(Node::scope(
            id,
            Layout::default(),
            0.0,
            move || {
                let mut ui = Ui::new();
                compose(&mut ui);
                ui.into_nodes()
            },
        )));
    }

    /// 从上到下摆放子节点。
    pub fn column(&mut self, id: impl Into<String>) -> Builder<'_, StackContent> {
        self.builder(id, StackContent::default(), |id, layout, column, _| {
            Node::column(id, layout, column.gap, column.children.into_nodes())
        })
    }

    /// 从左到右摆放子节点，未指定宽度的子节点均分剩余空间。
    pub fn row(&mut self, id: impl Into<String>) -> Builder<'_, StackContent> {
        self.builder(id, StackContent::default(), |id, layout, row, _| {
            Node::row(id, layout, row.gap, row.children.into_nodes())
        })
    }

    /// 声明可组合组件。组件属性由调用者配置，布局可以继续链式配置。
    pub fn component<C: Component>(
        &mut self,
        id: impl Into<String>,
        component: C,
    ) -> Builder<'_, C> {
        self.builder(id, component, |id, layout, component, _| {
            Node::component(id, layout, component)
        })
    }

    pub fn minecraft_defaults_provider(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftDefaultsProvider> {
        self.component(id, MinecraftDefaultsProvider::new())
    }

    pub fn minecraft_locale_provider(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftLocaleProvider> {
        self.component(id, MinecraftLocaleProvider::new())
    }

    /// 为子树声明可继承的 Ore UI 主题。
    pub fn oreui_theme(&mut self, id: impl Into<String>) -> Builder<'_, OreUiTheme> {
        self.component(id, OreUiTheme::new())
    }

    pub fn minecraft_form(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftForm> {
        self.component(id, MinecraftForm::new())
    }

    pub fn minecraft_form_field(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftFormField> {
        self.component(id, MinecraftFormField::new())
    }

    pub fn minecraft_number_input(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftNumberInput> {
        self.component(id, MinecraftNumberInput::new())
    }

    pub fn minecraft_button(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftButton> {
        self.builder(
            id,
            MinecraftButton::with_text(""),
            |id, mut layout, button, composition| {
                if let Some((gap, children)) = composition.and_then(ChildContent::into_nodes) {
                    layout.padding.get_or_insert(6.0.into());
                    Node::component_with_children(id, layout, button.with_children(), gap, children)
                } else {
                    Node::component(id, layout, button)
                }
            },
        )
    }

    /// 声明一个可绑定布尔状态的开关。
    pub fn minecraft_switch(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftSwitch> {
        self.component(id, MinecraftSwitch::with_text(""))
    }

    pub fn minecraft_slider(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftSlider> {
        self.component(id, MinecraftSlider::new(0..=100))
    }

    pub fn minecraft_text(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftText> {
        self.component(id, MinecraftText::new(""))
    }

    pub fn minecraft_checkbox(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftCheckbox> {
        self.component(id, MinecraftCheckbox::with_text(""))
    }

    pub fn minecraft_radio(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftRadio> {
        self.component(id, MinecraftRadio::with_text(""))
    }

    pub fn minecraft_radio_group(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftRadioGroup> {
        self.component(id, MinecraftRadioGroup::new(Vec::new()))
    }

    pub fn minecraft_text_field(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftTextField> {
        self.component(id, MinecraftTextField::new())
    }

    pub fn minecraft_textarea(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftTextarea> {
        self.component(id, MinecraftTextarea::new())
    }

    pub fn minecraft_skin_viewer(
        &mut self,
        id: impl Into<String>,
        skin: impl Into<Binding<MinecraftSkinTexture>>,
    ) -> Builder<'_, MinecraftSkinViewer> {
        self.builder(
            id,
            MinecraftSkinViewer::new(skin),
            |id, layout, viewer, _| viewer.into_node(id, layout),
        )
    }

    pub fn minecraft_select(
        &mut self,
        id: impl Into<String>,
        value: Signal<Option<String>>,
    ) -> Builder<'_, MinecraftSelect> {
        self.component(id, MinecraftSelect::new(value))
    }

    pub fn minecraft_autocomplete(
        &mut self,
        id: impl Into<String>,
        value: Signal<Option<String>>,
    ) -> Builder<'_, MinecraftAutocomplete> {
        self.component(id, MinecraftAutocomplete::new(value))
    }

    pub fn minecraft_menu(
        &mut self,
        id: impl Into<String>,
        open: Signal<bool>,
    ) -> Builder<'_, MinecraftMenu> {
        self.component(id, MinecraftMenu::new(open))
    }

    pub fn minecraft_tooltip(
        &mut self,
        id: impl Into<String>,
        content: impl Into<Binding<String>>,
    ) -> Builder<'_, MinecraftTooltip> {
        self.component(id, MinecraftTooltip::new(content))
    }

    pub fn minecraft_pop_host(
        &mut self,
        id: impl Into<String>,
        queue: MinecraftPopQueue,
    ) -> Builder<'_, MinecraftPopHost> {
        self.component(id, MinecraftPopHost::new(queue))
    }

    pub fn minecraft_snackbar(
        &mut self,
        id: impl Into<String>,
        open: Signal<bool>,
        text: impl Into<Binding<String>>,
    ) -> Builder<'_, MinecraftSnackbar> {
        self.component(id, MinecraftSnackbar::new(open, text))
    }

    pub fn minecraft_scroll_view(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftScrollView> {
        self.builder(
            id,
            MinecraftScrollView::new(Vec::new()),
            |id, mut layout, scroll, composition| {
                if let Some((gap, children)) = composition.and_then(ChildContent::into_nodes) {
                    layout
                        .padding
                        .get_or_insert(Insets::new(4.0, 2.0, 0.0, 2.0));
                    Node::component_with_children(id, layout, scroll.with_children(), gap, children)
                } else {
                    Node::component(id, layout, scroll)
                }
            },
        )
    }

    pub fn minecraft_badge(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftBadge> {
        self.component(id, MinecraftBadge::new(""))
    }

    pub fn minecraft_chip(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftChip> {
        self.component(id, MinecraftChip::new(""))
    }

    /// 声明选中时沿图标边缘播放白线的图标控件。
    pub fn minecraft_icon_frame(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftIconFrame> {
        self.component(id, MinecraftIconFrame::new(""))
    }

    pub fn minecraft_icon(
        &mut self,
        id: impl Into<String>,
        set: MinecraftIconSet,
        name: impl Into<Binding<String>>,
    ) -> Builder<'_, MinecraftIcon> {
        self.component(id, MinecraftIcon::new(set, name))
    }

    /// 由 `mc-`、`mc-key-`、`mc-x-` 前缀自动选择图标组。
    pub fn minecraft_named_icon(
        &mut self,
        id: impl Into<String>,
        name: impl Into<Binding<String>>,
    ) -> Builder<'_, MinecraftIcon> {
        self.component(id, MinecraftIcon::named(name))
    }

    /// 将自定义 SVG 路径绘制成像素图标。
    pub fn minecraft_svg_icon(
        &mut self,
        id: impl Into<String>,
        path: impl Into<Arc<str>>,
    ) -> Builder<'_, MinecraftIcon> {
        self.component(id, MinecraftIcon::from_svg_path(path))
    }

    pub fn minecraft_card(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftCard> {
        self.component(id, MinecraftCard::new())
    }

    pub fn minecraft_app(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftApp> {
        self.component(id, MinecraftApp::new())
    }

    pub fn minecraft_layout(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftLayout> {
        self.component(id, MinecraftLayout::new())
    }

    pub fn minecraft_section(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftSection> {
        self.component(id, MinecraftSection::new())
    }

    pub fn minecraft_setting_item(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftSettingItem> {
        self.component(id, MinecraftSettingItem::new())
    }

    pub fn minecraft_main(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftMain> {
        self.component(id, MinecraftMain::new())
    }

    pub fn minecraft_header(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftHeader> {
        self.builder(id, MinecraftHeader::new(), |id, layout, control, _| {
            control.into_node(id, layout)
        })
    }

    pub fn minecraft_appbar(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftAppbar> {
        self.builder(id, MinecraftAppbar::new(), |id, layout, control, _| {
            control.into_node(id, layout)
        })
    }

    pub fn minecraft_appbar_button(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftAppbarButton> {
        self.builder(
            id,
            MinecraftAppbarButton::new(),
            |id, layout, control, _| control.into_node(id, layout),
        )
    }

    pub fn minecraft_appbar_icon(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftAppbarIcon> {
        self.builder(id, MinecraftAppbarIcon::new(), |id, layout, control, _| {
            control.into_node(id, layout)
        })
    }

    pub fn minecraft_list(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftList> {
        self.component(id, MinecraftList::new(Vec::new()))
    }

    pub fn minecraft_sidebar(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftSidebar> {
        self.component(id, MinecraftSidebar::new())
    }

    pub fn minecraft_list_item(
        &mut self,
        id: impl Into<String>,
        value: impl Into<String>,
    ) -> Builder<'_, MinecraftListItem> {
        self.component(id, MinecraftListItem::new(value, ""))
    }

    pub fn minecraft_breadcrumbs(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftBreadcrumbs> {
        self.component(id, MinecraftBreadcrumbs::new(Vec::new()))
    }

    pub fn minecraft_pagination(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftPagination> {
        self.component(id, MinecraftPagination::new())
    }

    pub fn minecraft_table(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftTable> {
        self.component(id, MinecraftTable::new())
    }

    pub fn minecraft_data_table(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftDataTable> {
        self.component(id, MinecraftDataTable::new())
    }

    pub fn minecraft_file_input(
        &mut self,
        id: impl Into<String>,
        picker: MinecraftFilePicker,
    ) -> Builder<'_, MinecraftFileInput> {
        self.component(id, MinecraftFileInput::new(picker))
    }

    pub fn minecraft_tabs(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftTabs> {
        self.component(id, MinecraftTabs::new(Vec::new()))
    }

    pub fn minecraft_button_tabs(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftButtonTabs> {
        self.component(id, MinecraftButtonTabs::new(Vec::new()))
    }

    pub fn minecraft_loading_mask(
        &mut self,
        id: impl Into<String>,
        open: Signal<bool>,
        viewport: impl Into<Binding<(f32, f32)>>,
    ) -> Builder<'_, MinecraftLoadingMask> {
        self.component(id, MinecraftLoadingMask::new(open, viewport))
    }

    pub fn minecraft_stepper(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftStepper> {
        self.component(id, MinecraftStepper::new())
    }

    pub fn minecraft_expansion_panel(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftExpansionPanel> {
        self.component(id, MinecraftExpansionPanel::new())
    }

    pub fn minecraft_expansion_panels(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftExpansionPanels> {
        self.component(id, MinecraftExpansionPanels::new())
    }

    pub fn minecraft_overlay(
        &mut self,
        id: impl Into<String>,
        open: Signal<bool>,
        viewport: impl Into<Binding<(f32, f32)>>,
    ) -> Builder<'_, MinecraftOverlay> {
        self.component(id, MinecraftOverlay::new(open, viewport))
    }

    pub fn minecraft_dialog(
        &mut self,
        id: impl Into<String>,
        open: Signal<bool>,
        viewport: impl Into<Binding<(f32, f32)>>,
    ) -> Builder<'_, MinecraftDialog> {
        self.component(id, MinecraftDialog::new(open, viewport))
    }

    pub fn minecraft_confirm(
        &mut self,
        id: impl Into<String>,
        open: Signal<bool>,
        viewport: impl Into<Binding<(f32, f32)>>,
    ) -> Builder<'_, MinecraftConfirm> {
        self.component(id, MinecraftConfirm::new(open, viewport))
    }

    pub fn minecraft_drawer(
        &mut self,
        id: impl Into<String>,
        open: Signal<bool>,
        viewport: impl Into<Binding<(f32, f32)>>,
    ) -> Builder<'_, MinecraftDrawer> {
        self.component(id, MinecraftDrawer::new(open, viewport))
    }

    pub fn minecraft_avatar(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftAvatar> {
        self.builder(id, MinecraftAvatar::new(), |id, layout, avatar, _| {
            avatar.into_node(id, layout)
        })
    }

    pub fn minecraft_virtual_scroll(
        &mut self,
        id: impl Into<String>,
        item_count: impl Into<Binding<usize>>,
        item_height: f32,
        row: impl Fn(usize) -> Node + 'static,
    ) -> Builder<'_, MinecraftVirtualScroll> {
        self.component(
            id,
            MinecraftVirtualScroll::new(item_count, item_height, row),
        )
    }

    pub fn minecraft_card_item(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftCardItem> {
        self.component(id, MinecraftCardItem::new())
    }

    pub fn minecraft_card_title(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftCardTitle> {
        self.component(id, MinecraftCardTitle::new())
    }

    pub fn minecraft_card_subtitle(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftCardSubtitle> {
        self.component(id, MinecraftCardSubtitle::new())
    }

    pub fn minecraft_card_text(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftCardText> {
        self.component(id, MinecraftCardText::new())
    }

    pub fn minecraft_card_actions(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftCardActions> {
        self.component(id, MinecraftCardActions::new())
    }

    pub fn minecraft_panel(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftPanel> {
        self.builder(id, MinecraftPanel::new(), |id, layout, panel, _| {
            panel.into_node(id, layout)
        })
    }

    pub fn minecraft_spacer(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftSpacer> {
        self.component(id, MinecraftSpacer::new())
    }

    pub fn minecraft_progress(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftProgress> {
        self.component(id, MinecraftProgress::new())
    }

    pub fn minecraft_spinner(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftSpinner> {
        self.component(id, MinecraftSpinner::new())
    }

    pub fn minecraft_skeleton(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftSkeleton> {
        self.component(id, MinecraftSkeleton::new())
    }

    pub fn minecraft_container(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftContainer> {
        self.component(id, MinecraftContainer::new())
    }

    pub fn minecraft_row(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftRow> {
        self.component(id, MinecraftRow::new())
    }

    pub fn minecraft_col(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftCol> {
        self.component(id, MinecraftCol::new())
    }

    pub fn minecraft_formatted_text(
        &mut self,
        id: impl Into<String>,
    ) -> Builder<'_, MinecraftFormattedText> {
        self.component(id, MinecraftFormattedText::new(""))
    }

    pub fn minecraft_divider(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftDivider> {
        self.builder(id, MinecraftDivider::new(), |id, layout, divider, _| {
            divider.into_node(id, layout)
        })
    }

    pub fn minecraft_link(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftLink> {
        self.component(id, MinecraftLink::new(""))
    }

    pub fn minecraft_alert(&mut self, id: impl Into<String>) -> Builder<'_, MinecraftAlert> {
        self.component(id, MinecraftAlert::new(""))
    }

    fn builder<T: 'static>(
        &mut self,
        id: impl Into<String>,
        content: T,
        node: fn(String, Layout, T, Option<Box<ChildContent>>) -> Node,
    ) -> Builder<'_, T> {
        // 节点立即加入当前容器，链式调用只配置这条已注册的声明。
        self.children.push(Box::new(TypedDeclaration {
            id: id.into(),
            layout: Layout::default(),
            accessibility_label: None,
            content: Some(content),
            children: None,
            node,
        }));
        let declaration = self
            .children
            .last_mut()
            .and_then(|declaration| (declaration.as_mut() as &mut dyn Any).downcast_mut())
            .expect("刚注册的声明必须具有对应的控件类型");
        Builder { declaration }
    }

    fn into_nodes(self) -> Vec<Node> {
        self.children
            .into_iter()
            .map(|declaration| declaration.into_node())
            .collect()
    }
}

trait Declaration: Any {
    fn into_node(self: Box<Self>) -> Node;
}

impl Declaration for Node {
    fn into_node(self: Box<Self>) -> Node {
        *self
    }
}

struct TypedDeclaration<T> {
    id: String,
    layout: Layout,
    accessibility_label: Option<Binding<String>>,
    content: Option<T>,
    children: Option<Box<ChildContent>>,
    node: fn(String, Layout, T, Option<Box<ChildContent>>) -> Node,
}

impl<T: 'static> Declaration for TypedDeclaration<T> {
    fn into_node(self: Box<Self>) -> Node {
        let content = self.content.expect("挂载前必须完成控件配置");
        let node = (self.node)(self.id, self.layout, content, self.children);
        match self.accessibility_label {
            Some(label) => node.with_accessibility_label(label),
            None => node,
        }
    }
}

#[derive(Default)]
struct ChildContent {
    gap: f32,
    ui: Option<Ui>,
}

impl ChildContent {
    fn into_nodes(self: Box<Self>) -> Option<(f32, Vec<Node>)> {
        let Self { gap, ui } = *self;
        ui.map(|ui| (gap, ui.into_nodes()))
    }
}

#[derive(Default)]
/// 子节点和间距的配置，由横向和纵向容器共用。
pub struct StackContent {
    gap: f32,
    children: Ui,
}

/// 配置一条已经加入父容器的节点声明。
pub struct Builder<'ui, T> {
    declaration: &'ui mut TypedDeclaration<T>,
}

/// 宽高允许分别使用像素、百分比或父容器的剩余空间。
pub struct Size(Length, Length);

impl<W: Into<Length>, H: Into<Length>> From<(W, H)> for Size {
    fn from((width, height): (W, H)) -> Self {
        Self(width.into(), height.into())
    }
}

impl From<OreUiSize> for Size {
    fn from(size: OreUiSize) -> Self {
        Self::from(<(f32, f32)>::from(size))
    }
}

impl From<MinecraftAvatarSize> for Size {
    fn from(size: MinecraftAvatarSize) -> Self {
        Self::from(<(f32, f32)>::from(size))
    }
}

impl<T> Builder<'_, T> {
    /// 为图标按钮或自定义内容提供可朗读的名称，支持响应式多语言文案。
    pub fn accessibility_label(self, label: impl Into<Binding<String>>) -> Self {
        self.declaration.accessibility_label = Some(label.into());
        self
    }

    /// 使用逻辑像素宽高元组或尺寸预设。最终宽度受父容器可用空间限制。
    pub fn size(self, size: impl Into<Size>) -> Self {
        let Size(width, height) = size.into();
        self.width(width).height(height)
    }

    pub fn width(self, width: impl Into<Length>) -> Self {
        self.declaration.layout = self.declaration.layout.with_width(width);
        self
    }

    pub fn height(self, height: impl Into<Length>) -> Self {
        self.declaration.layout = self.declaration.layout.with_height(height);
        self
    }

    /// 在父容器有足够空间时，为宽和高设置下限。
    pub fn min_size(self, width: f32, height: f32) -> Self {
        self.min_width(width).min_height(height)
    }

    /// 限制节点的布局宽和高。
    pub fn max_size(self, width: f32, height: f32) -> Self {
        self.max_width(width).max_height(height)
    }

    /// 仅设置宽度下限。
    pub fn min_width(self, width: f32) -> Self {
        self.declaration.layout.min_width = Some(width);
        self
    }

    /// 仅设置高度下限。
    pub fn min_height(self, height: f32) -> Self {
        self.declaration.layout.min_height = Some(height);
        self
    }

    /// 限制内容伸展的宽度，保留高度声明。
    pub fn max_width(self, width: f32) -> Self {
        self.declaration.layout.max_width = Some(width);
        self
    }

    /// 限制自然高度，适用于内容不足时自动收缩的滚动视口。
    pub fn max_height(self, height: f32) -> Self {
        self.declaration.layout.max_height = Some(height);
        self
    }

    /// 未指定高度时，按分配到的宽度和宽高比计算自然高度。
    pub fn aspect_ratio(self, ratio: f32) -> Self {
        self.declaration.layout.aspect_ratio = Some(ratio);
        self
    }

    /// 在水平容器中按权重分配额外空间。权重为零时不参与扩展。
    pub fn flex_grow(self, weight: f32) -> Self {
        self.declaration.layout.flex_grow = Some(weight);
        self
    }

    /// 在常规行空间不足时按权重收缩，零表示优先保留当前尺寸。
    pub fn flex_shrink(self, weight: f32) -> Self {
        self.declaration.layout.flex_shrink = Some(weight);
        self
    }

    /// 设置由父布局计算的外边距，外边距不参与命中。
    pub fn margin(self, margin: impl Into<Insets>) -> Self {
        self.declaration.layout.margin = margin.into();
        self
    }

    /// 设置内容内边距。显式的零内边距会覆盖控件默认值。
    pub fn padding(self, padding: impl Into<Insets>) -> Self {
        self.declaration.layout.padding = Some(padding.into());
        self
    }

    /// 设置紧贴的标准外框是否共用边线，默认为自动合并。
    pub fn border_collapse(self, mode: crate::BorderCollapse) -> Self {
        self.declaration.layout.border_collapse = mode;
        self
    }

    /// 限制控件绘制的外框边，可用 `|` 组合多个方向。
    pub fn border_edges(self, edges: crate::BorderEdges) -> Self {
        self.declaration.layout.border_edges = edges;
        self
    }

    fn configure(self, apply: impl FnOnce(T) -> T) -> Self {
        let content = self.declaration.content.take().expect("控件声明缺少配置");
        self.declaration.content = Some(apply(content));
        self
    }

    fn properties(&mut self) -> &mut T {
        self.declaration.content.as_mut().expect("控件声明缺少配置")
    }

    fn child_content(&mut self) -> &mut ChildContent {
        self.declaration.children.get_or_insert_with(Box::default)
    }
}

control_properties!(MinecraftDefaultsProvider { defaults: impl Into<Binding<MinecraftDefaults>> });
content_slots!(MinecraftDefaultsProvider { content });
control_properties!(MinecraftLocaleProvider {
    language: impl Into<Binding<String>>,
    fallback: impl Into<Binding<String>>,
    right_to_left: impl Into<Binding<bool>>,
});
content_slots!(MinecraftLocaleProvider { content });
control_properties!(OreUiTheme { name: impl Into<Binding<String>>, colors: impl Into<Binding<MinecraftThemeColors>> });
content_slots!(OreUiTheme { content });
control_properties!(MinecraftForm {
    bind: MinecraftFormHandle, disabled: impl Into<Binding<bool>>,
    validate_on: MinecraftValidateOn, fast_fail: bool,
    on_submit: impl FnMut(MinecraftFormResult) + 'static,
});
content_slots!(MinecraftForm { content });

impl Builder<'_, MinecraftLocaleProvider> {
    pub fn catalog(self, catalog: std::sync::Arc<minecraftui_i18n::Catalog>) -> Self {
        self.configure(|provider| provider.catalog(catalog))
    }

    pub fn messages(
        self,
        language: impl AsRef<str>,
        messages: std::collections::HashMap<String, String>,
    ) -> Self {
        self.configure(|provider| provider.messages(language, messages))
    }
}

impl Builder<'_, MinecraftForm> {
    pub fn field<T: Clone + PartialEq + 'static>(
        self,
        id: impl Into<String>,
        value: Signal<T>,
        initial: T,
        validate: impl Fn(&T) -> Option<String> + 'static,
    ) -> Self {
        self.configure(|form| form.field(id, value, initial, validate))
    }

    pub fn actions(self, compose: impl Fn(MinecraftFormActions, &mut Ui) + 'static) -> Self {
        self.configure(|form| {
            form.actions(move |actions| {
                let mut ui = Ui::new();
                compose(actions, &mut ui);
                ui.into_nodes()
            })
        })
    }
}

control_properties!(MinecraftFormField {
    name: impl Into<String>, label: impl Into<Binding<String>>, description: impl Into<Binding<String>>,
    hint: impl Into<Binding<String>>, error: impl Into<Binding<String>>, success: impl Into<Binding<String>>,
    disabled: impl Into<Binding<bool>>, required: impl Into<Binding<bool>>,
});
content_slots!(MinecraftFormField { content });
control_properties!(MinecraftNumberInput {
    bind_value: Signal<Option<f64>>, min: f64, max: f64, step: f64,
    label: impl Into<Binding<String>>, description: impl Into<Binding<String>>, hint: impl Into<Binding<String>>,
    placeholder: impl Into<Binding<String>>, required: impl Into<Binding<bool>>,
    disabled: impl Into<Binding<bool>>, readonly: impl Into<Binding<bool>>,
    on_change: impl FnMut(ValueChange<Option<f64>>) + 'static,
});

impl Builder<'_, StackContent> {
    /// 水平排列时，放不下的子项移到下一行，行间沿用 gap。
    pub fn wrap(self, enabled: bool) -> Self {
        self.declaration.layout.wrap = enabled;
        self
    }

    /// 分配主轴上的剩余空间，gap 为最小间距。
    pub fn justify(self, alignment: MainAxisAlignment) -> Self {
        self.declaration.layout.justify = alignment;
        self
    }

    pub fn align(self, alignment: CrossAxisAlignment) -> Self {
        self.declaration.layout.align = alignment;
        self
    }

    /// 指定相邻子节点在排列方向上的间距。
    pub fn gap(mut self, gap: f32) -> Self {
        self.properties().gap = gap;
        self
    }

    /// 在容器自己的子作用域中声明节点。
    pub fn content(mut self, compose: impl FnOnce(&mut Ui)) -> Self {
        compose(&mut self.properties().children);
        self
    }
}

impl Builder<'_, MinecraftButton> {
    /// 用声明式视觉内容替代文字标签。焦点和激活都由按钮处理。
    pub fn content(mut self, compose: impl FnOnce(&mut Ui)) -> Self {
        compose(self.child_content().ui.get_or_insert_with(Ui::new));
        self
    }

    pub fn text(self, text: impl Into<Binding<String>>) -> Self {
        self.configure(|button| button.text(text))
    }

    /// 声明与按钮文字一起居中的内置图标。
    pub fn icon(self, name: impl Into<Binding<String>>) -> Self {
        self.configure(|button| button.icon(name))
    }

    /// 设置按钮图标的逻辑边长。
    pub fn icon_size(self, size: f32) -> Self {
        self.configure(|button| button.icon_size(size))
    }

    pub fn font_size(self, size: f32) -> Self {
        self.configure(|button| button.font_size(size))
    }

    pub fn style(self, style: MinecraftButtonStyle) -> Self {
        self.configure(|button| button.style(style))
    }

    pub fn color(self, color: impl Into<Binding<u32>>) -> Self {
        self.configure(|button| button.color(color))
    }

    pub fn disabled(self, disabled: impl Into<Binding<bool>>) -> Self {
        self.configure(|button| button.disabled(disabled))
    }

    /// 监听按钮激活并读取输入来源。
    pub fn on_activate(self, callback: impl FnMut(crate::InputSource) + 'static) -> Self {
        self.configure(|button| button.on_activate(callback))
    }
}

impl Builder<'_, MinecraftScrollView> {
    /// 设置滚动子控件间的纵向间距，单位为逻辑像素。
    pub fn gap(mut self, gap: f32) -> Self {
        self.child_content().gap = gap;
        self
    }

    /// 滚动真实子控件。子内容取代文字行，保留各自的焦点和事件。
    pub fn content(mut self, compose: impl FnOnce(&mut Ui)) -> Self {
        compose(self.child_content().ui.get_or_insert_with(Ui::new));
        self
    }
}

impl Builder<'_, MinecraftSwitch> {
    pub fn frame(self, frame: bool) -> Self {
        self.configure(|toggle| toggle.frame(frame))
    }

    pub fn text(self, text: impl Into<Binding<String>>) -> Self {
        self.configure(|toggle| toggle.text(text))
    }

    pub fn font_size(self, size: f32) -> Self {
        self.configure(|toggle| toggle.font_size(size))
    }

    pub fn disabled(self, disabled: impl Into<Binding<bool>>) -> Self {
        self.configure(|toggle| toggle.disabled(disabled))
    }

    pub fn readonly(self, readonly: impl Into<Binding<bool>>) -> Self {
        self.configure(|toggle| toggle.readonly(readonly))
    }

    pub fn bind_checked(self, checked: Signal<bool>) -> Self {
        self.configure(|toggle| toggle.bind_checked(checked))
    }

    pub fn on_change(self, callback: impl FnMut(ValueChange<bool>) + 'static) -> Self {
        self.configure(|toggle| toggle.on_change(callback))
    }
}

impl Builder<'_, MinecraftSlider> {
    pub fn frame(self, frame: bool) -> Self {
        self.configure(|slider| slider.frame(frame))
    }

    pub fn range(self, range: RangeInclusive<u8>) -> Self {
        self.configure(|slider| slider.range(range))
    }

    pub fn segments(self, count: u8) -> Self {
        self.configure(|slider| slider.segments(count))
    }

    pub fn disabled(self, disabled: impl Into<Binding<bool>>) -> Self {
        self.configure(|slider| slider.disabled(disabled))
    }

    pub fn readonly(self, readonly: impl Into<Binding<bool>>) -> Self {
        self.configure(|slider| slider.readonly(readonly))
    }

    pub fn vertical(self, vertical: bool) -> Self {
        self.configure(|slider| slider.vertical(vertical))
    }

    pub fn color(self, color: u32) -> Self {
        self.configure(|slider| slider.color(color))
    }

    pub fn bind_value(self, value: Signal<u8>) -> Self {
        self.configure(|slider| slider.bind_value(value))
    }

    /// 注册滑块值提交回调。分段滑块在松手前只更新预览。
    pub fn on_commit(self, callback: impl FnMut(ValueChange<u8>) + 'static) -> Self {
        self.configure(|slider| slider.on_commit(callback))
    }
}

impl Builder<'_, MinecraftText> {
    pub fn wrap(self, enabled: bool) -> Self {
        self.configure(|label| label.wrap(enabled))
    }

    pub fn text(self, text: impl Into<Binding<String>>) -> Self {
        self.configure(|label| label.text(text))
    }

    pub fn font_size(self, size: f32) -> Self {
        self.configure(|label| label.font_size(size))
    }

    pub fn color(self, color: u32) -> Self {
        self.configure(|label| label.color(color))
    }

    pub fn disabled(self, disabled: impl Into<Binding<bool>>) -> Self {
        self.configure(|label| label.disabled(disabled))
    }
}

control_properties!(MinecraftCheckbox {
    text: impl Into<Binding<String>>,
    font_size: f32,
    disabled: impl Into<Binding<bool>>,
    readonly: impl Into<Binding<bool>>,
    indeterminate: impl Into<Binding<bool>>,
    color: u32,
    bind_checked: Signal<bool>,
    on_change: impl FnMut(ValueChange<bool>) + 'static,
});

control_properties!(MinecraftRadio {
    text: impl Into<Binding<String>>,
    font_size: f32,
    disabled: impl Into<Binding<bool>>,
    readonly: impl Into<Binding<bool>>,
    color: u32,
    rotate: bool,
    option: usize,
    bind_selection: Signal<usize>,
    on_change: impl FnMut(ValueChange<usize>) + 'static,
});

control_properties!(MinecraftRadioGroup {
    options: Vec<MinecraftRadioOption>,
    label: impl Into<Binding<String>>,
    font_size: f32,
    direction: MinecraftRadioGroupDirection,
    gap: f32,
    disabled: impl Into<Binding<bool>>,
    readonly: impl Into<Binding<bool>>,
    bind_selection: Signal<usize>,
    on_change: impl FnMut(ValueChange<usize>) + 'static,
});

control_properties!(MinecraftTextField {
    placeholder: impl Into<Binding<String>>,
    font_size: f32,
    disabled: impl Into<Binding<bool>>,
    readonly: impl Into<Binding<bool>>,
    filter: MinecraftTextFilter,
    password: impl Into<Binding<bool>>,
    bind_text: Signal<String>,
    on_change: impl FnMut(ValueChange<String>) + 'static,
    on_invalid_input: impl FnMut() + 'static,
    on_key: impl FnMut(Key) -> bool + 'static,
    on_focus: impl FnMut(bool) + 'static,
    on_blur: impl FnMut() + 'static,
});

control_properties!(MinecraftTextarea {
    placeholder: impl Into<Binding<String>>,
    font_size: f32,
    disabled: impl Into<Binding<bool>>,
    readonly: impl Into<Binding<bool>>,
    rows: usize,
    auto_grow: impl Into<Binding<bool>>,
    max_length: usize,
    bind_text: Signal<String>,
    on_change: impl FnMut(ValueChange<String>) + 'static,
});

control_properties!(MinecraftSkinViewer {
    skin: impl Into<Binding<MinecraftSkinTexture>>,
    slim: impl Into<Binding<bool>>,
    scale: f32,
    show_second_layer: impl Into<Binding<bool>>,
    pose: MinecraftSkinPose,
    auto_rotate: impl Into<Binding<bool>>,
    pitch: f32,
    yaw: f32,
    interactive: impl Into<Binding<bool>>,
    background: impl Into<Binding<u32>>,
    transparent_background: impl Into<Binding<bool>>,
    on_view_change: impl FnMut((f32, f32)) + 'static,
});

control_properties!(MinecraftSelect {
    icon_size: f32,
    options: impl Into<Binding<Vec<MinecraftSelectOption>>>,
    label: impl Into<Binding<String>>,
    placeholder: impl Into<Binding<String>>,
    presentation: MinecraftSelectPresentation,
    elevation: u8,
    empty_text: impl Into<Binding<String>>,
    disabled: impl Into<Binding<bool>>,
    readonly: impl Into<Binding<bool>>,
    on_change: impl FnMut(ValueChange<Option<String>>) + 'static,
});

control_properties!(MinecraftAutocomplete {
    icon_size: f32,
    options: impl Into<Binding<Vec<MinecraftSelectOption>>>,
    placeholder: impl Into<Binding<String>>,
    empty_text: impl Into<Binding<String>>,
    elevation: u8,
    disabled: impl Into<Binding<bool>>,
    readonly: impl Into<Binding<bool>>,
    no_filter: impl Into<Binding<bool>>,
    on_search: impl FnMut(String) + 'static,
    on_change: impl FnMut(ValueChange<Option<String>>) + 'static,
});

control_properties!(MinecraftMenu {
    icon_size: f32,
    label: impl Into<Binding<String>>,
    disabled: impl Into<Binding<bool>>,
    item: MinecraftMenuItem,
    items: Vec<MinecraftMenuItem>,
    location: FloatingPosition,
    elevation: u8,
    close_on_content_click: bool,
});

impl Builder<'_, MinecraftMenu> {
    pub fn menu_width(self, width: f32) -> Self {
        self.configure(|menu| menu.width(width))
    }

    pub fn trigger_content(self, compose: impl Fn(&mut Ui, Signal<bool>) + 'static) -> Self {
        self.configure(|menu| {
            menu.trigger(move |open| {
                let mut ui = Ui::new();
                compose(&mut ui, open);
                Node::column("trigger", Layout::default(), 0.0, ui.into_nodes())
            })
        })
    }
}

control_properties!(MinecraftTooltip {
    disabled: impl Into<Binding<bool>>,
    placement: MinecraftTooltipPlacement,
    delay: u64,
    elevation: u8,
});

impl Builder<'_, MinecraftTooltip> {
    pub fn trigger_content(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
        let children = named_content(compose);
        self.configure(|tooltip| {
            tooltip.trigger(move || Node::column("trigger", Layout::default(), 0.0, children()))
        })
    }

    pub fn popup_content(self, width: f32, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.configure(|tooltip| tooltip.popup_content(width, named_content(compose)))
    }
}

control_properties!(MinecraftSnackbar {
    timeout: u64,
    location: MinecraftSnackbarLocation,
    variant: MinecraftSnackbarVariant,
    elevation: u8,
    on_close: impl FnMut() + 'static,
});

impl Builder<'_, MinecraftSnackbar> {
    pub fn action(self, label: impl Into<Binding<String>>, action: impl FnMut() + 'static) -> Self {
        self.configure(|snackbar| snackbar.action(label, action))
    }
}

control_properties!(MinecraftPopHost { elevation: u8 });

impl Builder<'_, MinecraftPopHost> {
    pub fn surface_width(self, width: f32) -> Self {
        self.configure(|host| host.width(width))
    }
}

control_properties!(MinecraftScrollView {
    scrollbar: crate::MinecraftScrollbarMode,
    scrollbar_placement: crate::MinecraftScrollbarPlacement,
    items: Vec<Binding<String>>,
    font_size: f32,
    disabled: impl Into<Binding<bool>>,
    bind_offset: Signal<f32>,
    frame: bool,
});

control_properties!(MinecraftBadge {
    text: impl Into<Binding<String>>,
    font_size: f32,
    color: u32,
    disabled: impl Into<Binding<bool>>,
    anchor: impl Into<Binding<String>>,
    dot: bool,
    inline: bool,
    elevation: u8,
});
content_slots!(MinecraftBadge { anchor_content });

control_properties!(MinecraftChip {
    text: impl Into<Binding<String>>,
    font_size: f32,
    color: u32,
    disabled: impl Into<Binding<bool>>,
    selected: impl Into<Binding<bool>>,
    closable: bool,
    on_click: impl FnMut() + 'static,
    on_close: impl FnMut() + 'static,
});

control_properties!(MinecraftIconFrame {
    icon_size: f32,
    icon: impl Into<Binding<String>>,
    selected: impl Into<Binding<bool>>,
});

control_properties!(MinecraftIcon {
    color: impl Into<Binding<u32>>,
    view_box: Bounds,
    pixel_size: u16,
});

control_properties!(MinecraftApp { background: impl Into<Binding<u32>>, gap: f32 });
content_slots!(MinecraftApp { content });
control_properties!(MinecraftSection {
    title: impl Into<Binding<String>>,
    description: impl Into<Binding<String>>,
    gap: f32,
});
content_slots!(MinecraftSection { content });
control_properties!(MinecraftSettingItem {
    title: impl Into<Binding<String>>,
    description: impl Into<Binding<String>>,
    value: impl Into<Binding<String>>,
    divider: bool,
});
content_slots!(MinecraftSettingItem { content, trailing });
control_properties!(MinecraftLayout {
    scrollbar_placement: crate::MinecraftScrollbarPlacement,
    start_width: f32,
    end_width: f32,
    top_height: f32,
    bottom_height: f32,
    viewport_height: impl Into<Binding<f32>>,
    bind_scroll_offset: Signal<f32>,
});
content_slots!(MinecraftLayout {
    top,
    bottom,
    start,
    end,
    content
});

impl Builder<'_, MinecraftLayout> {
    pub fn appbar(self, id: impl Into<String>, appbar: MinecraftAppbar) -> Self {
        self.configure(|layout| layout.appbar(id, appbar))
    }
}

control_properties!(MinecraftMain {
    scrollbar_placement: crate::MinecraftScrollbarPlacement,
    offsets: MinecraftLayoutOffsets,
    gap: f32,
    scroll_height: f32,
    bind_scroll_offset: Signal<f32>,
});
content_slots!(MinecraftMain { content });
control_properties!(MinecraftHeader { title: impl Into<Binding<String>>, side_width: f32 });
content_slots!(MinecraftHeader {
    title_content,
    left,
    right
});
control_properties!(MinecraftAppbar {
    title: impl Into<Binding<String>>,
    position: MinecraftAppbarPosition,
    fixed: bool,
    order: i32,
    leading_width: f32,
    left_width: f32,
    right_width: f32,
});
content_slots!(MinecraftAppbar {
    leading,
    left,
    content,
    right
});
control_properties!(MinecraftAppbarButton {
    icon_size: f32,
    text: impl Into<Binding<String>>,
    icon: impl Into<Binding<String>>,
    disabled: impl Into<Binding<bool>>,
    color: impl Into<Binding<u32>>,
    tip: impl Into<Binding<String>>,
    on_click: impl FnMut() + 'static,
});
content_slots!(MinecraftAppbarButton { content });
control_properties!(MinecraftAppbarIcon {
    icon_size: f32,
    icon: impl Into<Binding<String>>,
    disabled: impl Into<Binding<bool>>,
    tip: impl Into<Binding<String>>,
    on_click: impl FnMut() + 'static,
});
control_properties!(MinecraftList {
    icon_size: f32,
    style: crate::MinecraftListStyle,
    divider: crate::MinecraftListDivider,
    items: Vec<MinecraftListItem>,
    mode: MinecraftListMode,
    show_radio: bool,
    compact: bool,
    selection_style: MinecraftListSelectionStyle,
    disabled: impl Into<Binding<bool>>,
    bind_single: Signal<String>,
    bind_multiple: Signal<Vec<String>>,
    on_change: impl FnMut(MinecraftListEvent) + 'static,
});
control_properties!(MinecraftSidebar {
    icon_size: f32,
    style: crate::MinecraftListStyle,
    items: Vec<MinecraftListItem>,
    groups: Vec<MinecraftSidebarGroup>,
    icon_selection_trail: bool,
    compact: impl Into<Binding<bool>>,
    compact_labels: impl Into<Binding<bool>>,
    disabled: impl Into<Binding<bool>>,
    selection_style: MinecraftListSelectionStyle,
    bind_selection: Signal<String>,
    viewport_height: impl Into<Binding<f32>>,
    bind_scroll_offset: Signal<f32>,
    on_change: impl FnMut(MinecraftListEvent) + 'static,
});
control_properties!(MinecraftListItem {
    icon_size: f32,
    style: crate::MinecraftListStyle,
    label: impl Into<Binding<String>>,
    subtitle: impl Into<Binding<String>>,
    disabled: impl Into<Binding<bool>>,
    interactive: bool,
    compact: bool,
    font_size: f32,
    on_click: impl FnMut(crate::InputSource) + 'static,
});

impl Builder<'_, MinecraftListItem> {
    pub fn icon(self, set: MinecraftIconSet, name: impl Into<Binding<String>>) -> Self {
        self.configure(|item| item.icon(set, name))
    }

    pub fn icon_right(self, set: MinecraftIconSet, name: impl Into<Binding<String>>) -> Self {
        self.configure(|item| item.icon_right(set, name))
    }

    pub fn left_content(self, width: f32, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.configure(|item| item.left_content(width, compose))
    }

    pub fn right_content(self, width: f32, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.configure(|item| item.right_content(width, compose))
    }

    /// 自定义主内容，label 仍作为列表项的语义名称。
    pub fn content(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.configure(|item| item.content(compose))
    }

    /// 在主行下方放置通栏控件。
    pub fn bottom_content(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.configure(|item| item.bottom_content(compose))
    }
}

/// 让传给 items 的行也能使用与独立列表项相同的 Ui 插槽。
pub trait MinecraftListItemExt {
    fn left_content(self, width: f32, compose: impl Fn(&mut Ui) + 'static) -> Self;
    fn right_content(self, width: f32, compose: impl Fn(&mut Ui) + 'static) -> Self;
    fn content(self, compose: impl Fn(&mut Ui) + 'static) -> Self;
    fn bottom_content(self, compose: impl Fn(&mut Ui) + 'static) -> Self;
}

impl MinecraftListItemExt for MinecraftListItem {
    fn left_content(self, width: f32, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.left_slot(width, list_content(compose))
    }

    fn right_content(self, width: f32, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.right_slot(width, list_content(compose))
    }

    fn content(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.content_slot(list_content(compose))
    }

    fn bottom_content(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.bottom_slot(list_content(compose))
    }
}

fn list_content(compose: impl Fn(&mut Ui)) -> impl Fn() -> Node {
    let children = named_content(compose);
    move || Node::column("content", Layout::default(), 0.0, children())
}

control_properties!(MinecraftBreadcrumbs {
    items: Vec<MinecraftBreadcrumbItem>,
    divider: impl Into<Binding<String>>,
    font_size: f32,
    gap: f32,
    disabled: impl Into<Binding<bool>>,
});
control_properties!(MinecraftTabs {
    icon_size: f32,
    items: Vec<MinecraftTabItem>,
    direction: MinecraftTabsDirection,
    activation: MinecraftTabActivation,
    nav_width: f32,
    font_size: f32,
    disabled: impl Into<Binding<bool>>,
    bind_selection: Signal<String>,
    on_change: impl FnMut(ValueChange<String>) + 'static,
});
control_properties!(MinecraftButtonTabs {
    icon_size: f32,
    items: Vec<MinecraftTabItem>,
    title: impl Into<Binding<String>>,
    style: MinecraftButtonTabsStyle,
    icon_selection_trail: bool,
    activation: MinecraftTabActivation,
    font_size: f32,
    disabled: impl Into<Binding<bool>>,
    bind_selection: Signal<String>,
    on_change: impl FnMut(ValueChange<String>) + 'static,
});
control_properties!(MinecraftLoadingMask {
    text: impl Into<Binding<String>>,
    animated: impl Into<Binding<bool>>,
});
content_slots!(MinecraftLoadingMask { base });

impl Builder<'_, MinecraftTabs> {
    pub fn content(self, compose: impl Fn(&str, &mut Ui) + 'static) -> Self {
        self.configure(|tabs| tabs.content(tab_content(compose)))
    }
}

impl Builder<'_, MinecraftButtonTabs> {
    pub fn content(self, compose: impl Fn(&str, &mut Ui) + 'static) -> Self {
        self.configure(|tabs| tabs.content(tab_content(compose)))
    }
}

fn tab_content(compose: impl Fn(&str, &mut Ui)) -> impl Fn(&str) -> Vec<Node> {
    move |value| {
        let mut ui = Ui::new();
        compose(value, &mut ui);
        ui.into_nodes()
    }
}
control_properties!(MinecraftTable {
    caption: impl Into<Binding<String>>,
    hover: bool,
    striped: bool,
    disabled: impl Into<Binding<bool>>,
    column_widths: Vec<Option<f32>>,
    row_height: f32,
    header_rows: Vec<MinecraftTableRow>,
    rows: Vec<MinecraftTableRow>,
    footer_rows: Vec<MinecraftTableRow>,
});

control_properties!(MinecraftDataTable {
    columns: Vec<MinecraftDataColumn>,
    rows: impl Into<Binding<Rc<[MinecraftDataRow]>>>,
    mode: MinecraftDataTableMode,
    items_length: impl Into<Binding<usize>>,
    bind_options: Signal<MinecraftDataTableOptions>,
    items_per_page_options: Vec<usize>,
    bind_selection: Signal<Vec<String>>,
    show_select: bool,
    multi_sort: bool,
    loading: impl Into<Binding<bool>>,
    loading_auto_height: bool,
    loading_height: MinecraftDataLoadingHeight,
    disabled: impl Into<Binding<bool>>,
    no_data_text: impl Into<Binding<String>>,
    loading_text: impl Into<Binding<String>>,
    items_per_page_text: impl Into<Binding<String>>,
    on_options_change: impl FnMut(ValueChange<MinecraftDataTableOptions>) + 'static,
    on_selection_change: impl FnMut(ValueChange<Vec<String>>) + 'static,
});
content_slots!(MinecraftDataTable {
    no_data_content,
    loading_content
});

control_properties!(MinecraftFileInput {
    bind_files: Signal<Vec<MinecraftSelectedFile>>,
    accept: impl Into<String>,
    variant: MinecraftFileInputVariant,
    multiple: bool,
    disabled: impl Into<Binding<bool>>,
    readonly: impl Into<Binding<bool>>,
    required: bool,
    label: impl Into<Binding<String>>,
    description: impl Into<Binding<String>>,
    hint: impl Into<Binding<String>>,
    prompt: impl Into<Binding<String>>,
    invalid_text: impl Into<Binding<String>>,
    failure_text: impl Into<Binding<String>>,
    required_text: impl Into<Binding<String>>,
    on_change: impl FnMut(ValueChange<Vec<MinecraftSelectedFile>>) + 'static,
});

control_properties!(MinecraftPagination {
    length: usize,
    bind_page: Signal<usize>,
    total_visible: usize,
    show_first_last: bool,
    disabled: impl Into<Binding<bool>>,
    rtl: bool,
    available_width: impl Into<Binding<f32>>,
    on_change: impl FnMut(ValueChange<usize>) + 'static,
});
control_properties!(MinecraftStepper {
    items: Vec<MinecraftStepperItem>,
    bind_step: Signal<Option<MinecraftStepperValue>>,
    linear: bool,
    disabled: impl Into<Binding<bool>>,
    available_width: impl Into<Binding<f32>>,
    optional_label: impl Into<Binding<String>>,
    previous_label: impl Into<Binding<String>>,
    next_label: impl Into<Binding<String>>,
    on_change: impl FnMut(ValueChange<Option<MinecraftStepperValue>>) + 'static,
});
impl Builder<'_, MinecraftStepper> {
    /// 按当前步骤声明正文，保留步骤自身的交互和样式。
    pub fn content(
        self,
        compose: impl Fn(&MinecraftStepperItem, usize, &mut Ui) + 'static,
    ) -> Self {
        self.configure(|stepper| {
            stepper.content(move |item, index| {
                let mut ui = Ui::new();
                compose(item, index, &mut ui);
                ui.into_nodes()
            })
        })
    }
}
control_properties!(MinecraftExpansionPanel {
    title: impl Into<Binding<String>>,
    value: impl Into<MinecraftExpansionValue>,
    gap: f32,
    disabled: impl Into<Binding<bool>>,
    readonly: impl Into<Binding<bool>>,
    default_open: bool,
    bind_open: Signal<bool>,
    on_change: impl FnMut(ValueChange<bool>) + 'static,
});
content_slots!(MinecraftExpansionPanel {
    title_content,
    content
});
control_properties!(MinecraftExpansionPanels {
    multiple: bool,
    mandatory: bool,
    disabled: impl Into<Binding<bool>>,
    readonly: impl Into<Binding<bool>>,
    bind_open: Signal<Option<MinecraftExpansionValue>>,
    bind_opens: Signal<Vec<MinecraftExpansionValue>>,
    gap: f32,
    on_change: impl FnMut(ValueChange<Vec<MinecraftExpansionValue>>) + 'static,
});

impl Builder<'_, MinecraftExpansionPanels> {
    pub fn panel(self, id: impl Into<String>, panel: MinecraftExpansionPanel) -> Self {
        self.configure(|group| group.panel(id, panel))
    }
}

control_properties!(MinecraftOverlay {
    location: MinecraftOverlayLocation,
    scrim: u32,
    modal: bool,
    close_on_overlay: bool,
    close_on_escape: bool,
    on_close: impl FnMut() + 'static,
});
content_slots!(MinecraftOverlay { base, content });

control_properties!(MinecraftDialog {
    scroll_mode: crate::MinecraftDialogScrollMode,
    stack_actions: impl Into<Binding<bool>>,
    title: impl Into<Binding<String>>,
    text: impl Into<Binding<String>>,
    show_close: impl Into<Binding<bool>>,
    persistent: bool,
    close_on_overlay: bool,
    close_on_escape: bool,
    body_padding: Insets,
    body_gap: f32,
    bind_body_offset: Signal<f32>,
    action_height: f32,
    action_padding: Insets,
    footer_divider: bool,
    footer_bevel: bool,
    elevation: u8,
    on_dismiss: impl FnMut() + 'static,
    on_close: impl FnMut() + 'static,
});
content_slots!(MinecraftDialog {
    title_content,
    base,
    content
});

impl Builder<'_, MinecraftDialog> {
    /// 设置对话框面板的首选尺寸，浮层视口仍由构造时的绑定决定。
    pub fn surface_size(self, width: f32, height: f32) -> Self {
        self.configure(|dialog| dialog.width(width).height(height))
    }

    /// 声明底部动作，并向动作提供关闭当前对话框的句柄。
    pub fn actions(self, compose: impl Fn(MinecraftDialogActions, &mut Ui) + 'static) -> Self {
        self.configure(|dialog| {
            dialog.actions(move |actions| {
                let mut ui = Ui::new();
                compose(actions, &mut ui);
                ui.into_nodes()
            })
        })
    }
}

control_properties!(MinecraftConfirm {
    title: impl Into<Binding<String>>,
    confirm_text: impl Into<Binding<String>>,
    cancel_text: impl Into<Binding<String>>,
    danger: impl Into<Binding<bool>>,
    show_close: impl Into<Binding<bool>>,
    stack_actions: impl Into<Binding<bool>>,
    elevation: u8,
    on_confirm: impl FnMut() + 'static,
    on_cancel: impl FnMut() + 'static,
    on_close: impl FnMut() + 'static,
});
content_slots!(MinecraftConfirm { base, content });

impl Builder<'_, MinecraftConfirm> {
    pub fn surface_size(self, width: f32, height: f32) -> Self {
        self.configure(|confirm| confirm.width(width).height(height))
    }
}

impl Builder<'_, MinecraftOverlay> {
    pub fn surface_size(self, width: f32, height: f32) -> Self {
        self.configure(|overlay| overlay.surface_size(width, height))
    }
}

control_properties!(MinecraftDrawer {
    title: impl Into<Binding<String>>,
    close_label: impl Into<Binding<String>>,
    drawer_size: f32,
    location: MinecraftOverlayLocation,
    mode: MinecraftDrawerMode,
    collapse_below: f32,
    close_on_overlay: bool,
    close_on_escape: bool,
    bind_scroll_offset: Signal<f32>,
    on_close: impl FnMut() + 'static,
});
content_slots!(MinecraftDrawer {
    base,
    header,
    content,
    footer
});

control_properties!(MinecraftAvatar {
    icon_size: f32,
    variant: MinecraftAvatarVariant,
    color: impl Into<Binding<u32>>,
    rounded: f32,
    elevation: u8,
    src: &'static [u8],
    icon: impl Into<Binding<String>>,
    text: impl Into<Binding<String>>,
    alt: impl Into<Binding<String>>,
    on_click: impl FnMut() + 'static,
});

control_properties!(MinecraftVirtualScroll {
    scrollbar: crate::MinecraftScrollbarMode,
    scrollbar_placement: crate::MinecraftScrollbarPlacement,
    overscan: usize,
    item_key: impl Fn(usize) -> String + 'static,
    bind_offset: Signal<f32>,
    disabled: impl Into<Binding<bool>>,
});

impl Builder<'_, MinecraftIcon> {
    /// 设置内部图标边长。外部布局通过 `size((width, height))` 设置。
    pub fn icon_size(self, size: f32) -> Self {
        self.configure(|icon| icon.size(size))
    }
}

control_properties!(MinecraftCard {
    clickable: bool,
    disabled: impl Into<Binding<bool>>,
    href: impl Into<Binding<String>>,
    to: impl Into<Binding<String>>,
    on_click: impl FnMut() + 'static,
    on_navigate: impl FnMut(&str) + 'static,
    title_text: impl Into<Binding<String>>,
    subtitle_text: impl Into<Binding<String>>,
    body_text: impl Into<Binding<String>>,
    gap: f32,
});
content_slots!(MinecraftCard {
    prepend,
    title,
    subtitle,
    append,
    item,
    text,
    actions,
    content
});

control_properties!(MinecraftCardItem {
    title_text: impl Into<Binding<String>>,
    subtitle_text: impl Into<Binding<String>>,
    prepend_width: f32,
    append_width: f32,
});
content_slots!(MinecraftCardItem {
    prepend,
    title,
    subtitle,
    append,
    content
});

control_properties!(MinecraftCardTitle { text: impl Into<Binding<String>>, font_size: f32 });
control_properties!(MinecraftCardSubtitle { text: impl Into<Binding<String>>, font_size: f32 });
control_properties!(MinecraftCardText { text: impl Into<Binding<String>>, font_size: f32, leading: bool });
control_properties!(MinecraftCardActions { leading: bool });
content_slots!(MinecraftCardTitle { content });
content_slots!(MinecraftCardSubtitle { content });
content_slots!(MinecraftCardText { content });
content_slots!(MinecraftCardActions { content });

control_properties!(MinecraftPanel {
    title: impl Into<Binding<String>>,
    subtitle: impl Into<Binding<String>>,
    actions_width: f32,
    gap: f32,
    body_height: f32,
});

content_slots!(MinecraftPanel {
    header,
    actions,
    content,
    footer
});

fn named_content(compose: impl Fn(&mut Ui)) -> impl Fn() -> Vec<Node> {
    move || {
        let mut ui = Ui::new();
        compose(&mut ui);
        ui.into_nodes()
    }
}

control_properties!(MinecraftSpacer { gap: f32 });
content_slots!(MinecraftSpacer { content });

control_properties!(MinecraftContainer {
    fluid: bool,
    viewport_width: impl Into<Binding<f32>>,
    gap: f32,
});
content_slots!(MinecraftContainer { content });

control_properties!(MinecraftRow {
    dense: bool,
    no_gutters: bool,
    viewport_width: impl Into<Binding<f32>>,
    available_width: impl Into<Binding<f32>>,
    justify: MinecraftGridJustify,
});
content_slots!(MinecraftRow { content });

impl Builder<'_, MinecraftRow> {
    pub fn justify_at(
        self,
        breakpoint: MinecraftGridBreakpoint,
        justify: MinecraftGridJustify,
    ) -> Self {
        self.configure(|row| row.justify_at(breakpoint, justify))
    }

    pub fn col(
        self,
        id: impl Into<String>,
        column: MinecraftCol,
        compose: impl Fn(&mut Ui) + 'static,
    ) -> Self {
        self.configure(|row| row.col(id, column.content(named_content(compose))))
    }
}

control_properties!(MinecraftCol {
    cols: u8,
    offset: u8,
    order: i8,
    gap: f32
});
content_slots!(MinecraftCol { content });

impl Builder<'_, MinecraftCol> {
    pub fn cols_at(self, breakpoint: MinecraftGridBreakpoint, cols: u8) -> Self {
        self.configure(|column| column.cols_at(breakpoint, cols))
    }

    pub fn equal_width_at(self, breakpoint: MinecraftGridBreakpoint) -> Self {
        self.configure(|column| column.equal_width_at(breakpoint))
    }

    pub fn offset_at(self, breakpoint: MinecraftGridBreakpoint, cols: u8) -> Self {
        self.configure(|column| column.offset_at(breakpoint, cols))
    }

    pub fn order_at(self, breakpoint: MinecraftGridBreakpoint, order: i8) -> Self {
        self.configure(|column| column.order_at(breakpoint, order))
    }
}

control_properties!(MinecraftFormattedText {
    text: impl Into<Binding<String>>,
    font_size: f32,
    color: u32,
    edition: MinecraftFormatEdition,
    reduced_motion: impl Into<Binding<bool>>,
});

control_properties!(MinecraftProgress {
    value: impl Into<Binding<f32>>,
    max: f32,
    label: impl Into<Binding<String>>,
    show_value: bool,
    indeterminate: impl Into<Binding<bool>>,
    variant: MinecraftProgressVariant,
    style: MinecraftProgressStyle,
    color: u32,
});

control_properties!(MinecraftSpinner {
    diameter: f32,
    color: MinecraftSpinnerColor,
    animated: impl Into<Binding<bool>>,
});

control_properties!(MinecraftSkeleton {
    animated: impl Into<Binding<bool>>,
});

control_properties!(MinecraftDivider {
    color: u32,
    disabled: impl Into<Binding<bool>>,
    vertical: bool,
    decorative: bool,
});

control_properties!(MinecraftLink {
    text: impl Into<Binding<String>>,
    font_size: f32,
    disabled: impl Into<Binding<bool>>,
    on_click: impl FnMut() + 'static,
});

control_properties!(MinecraftAlert {
    text: impl Into<Binding<String>>,
    title: impl Into<Binding<String>>,
    font_size: f32,
    variant: MinecraftAlertVariant,
    closable: impl Into<Binding<bool>>,
    elevation: u8,
    on_close: impl FnMut() + 'static,
});
content_slots!(MinecraftAlert {
    content,
    title_content
});
