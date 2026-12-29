/*! 普通滚动与虚拟列表。 */

use super::example_support::{demo_heading, demo_height};
use minecraftui::{
    Binding, Length, MinecraftButtonVariant, MinecraftIconSet, MinecraftScrollbarMode,
    MinecraftScrollbarPlacement, ScrollController, Signal, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::pages::navigation::list::BIOMES;

/** 普通滚动容器页的滚动选项。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftScrollView",
    group: Group::Layout,
    icon: "scale",
    supports_disabling: true,
    render: scroll_view,
    properties: &[
        "items",
        "content",
        "gap",
        "bind_offset",
        "font_size",
        "frame",
        "scrollbar",
        "scrollbar_placement",
        "disabled",
    ],
    events: &[],
    example: sample!(layout::scroll_view),
};

/** 演示滚动内容及位置变化。 */
fn scroll_view(ui: &mut Ui, preview: &Preview) {
    let offset = ui.state(0.0);
    let height = demo_height(preview);
    let always = ui.state(false);
    let overlay = ui.state(true);
    ui.switch()
        .text(preview.text("scroll_always"))
        .bind_checked(&always)
        .disabled(preview.disabled());
    ui.switch()
        .text(preview.text("scroll_overlay"))
        .bind_checked(&overlay)
        .disabled(preview.disabled());
    let list = preview.clone();
    let position = offset.clone();
    ui.view(move |ui| {
        let mode = if always.get() {
            MinecraftScrollbarMode::Always
        } else {
            MinecraftScrollbarMode::Auto
        };
        let placement = if overlay.get() {
            MinecraftScrollbarPlacement::OverlayWithTrack
        } else {
            MinecraftScrollbarPlacement::Reserved
        };
        ui.scroll_view()
            .height(Length::Auto)
            .max_height(height)
            .scrollbar(mode)
            .scrollbar_placement(placement)
            .font_size(18.0)
            .items(
                BIOMES
                    .into_iter()
                    .cycle()
                    .take(18)
                    .map(|key| list.text(key))
                    .collect(),
            )
            .bind_offset(&position)
            .disabled(list.disabled());
    });
    scroll_reset(ui, preview, offset);
    let content = preview.clone();
    ui.panel()
        .title(preview.text("scroll_form"))
        .content(move |ui| {
            ui.scroll_view()
                .height(height)
                .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
                .gap(10.0)
                .disabled(content.disabled())
                .content(|ui| {
                    for name in BIOMES {
                        ui.key(format!("text_field:{}", name), |ui| {
                            ui.text_field()
                                .placeholder(content.text(name))
                                .disabled(content.disabled());
                        });
                    }
                });
        });
    demo_heading(ui, preview, "scroll_hidden");
    ui.scroll_view()
        .height(height)
        .scrollbar(MinecraftScrollbarMode::Hidden)
        .disabled(preview.disabled())
        .content(|ui| {
            for key in BIOMES {
                ui.key(format!("list_item:{}", key), |ui| {
                    ui.list_item(key)
                        .title(preview.text(key))
                        .icon(MinecraftIconSet::Normal, "world")
                        .description(preview.text("table_caption"));
                });
            }
        });
    demo_heading(ui, preview, "scroll_framed");
    ui.scroll_view()
        .height(height)
        .frame(true)
        .items(
            BIOMES
                .into_iter()
                .cycle()
                .take(20)
                .map(|key| preview.text(key))
                .collect(),
        )
        .disabled(preview.disabled());
}

/** 虚拟滚动页的按需列表配置。 */
pub(in crate::showcase) const VIRTUAL_SCROLL_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftVirtualScroll",
    group: Group::Layout,
    icon: "reload",
    supports_disabling: true,
    render: virtual_scroll,
    properties: &[
        "height",
        "size",
        "overscan",
        "scrollbar",
        "scrollbar_placement",
        "item_key",
        "controller",
        "estimated_item_size",
        "item_size_by",
        "retain_state",
        "bind_offset",
        "disabled",
    ],
    events: &[],
    example: sample!(layout::virtual_scroll),
};

/** 演示长列表的按需挂载与跳转。 */
fn virtual_scroll(ui: &mut Ui, preview: &Preview) {
    let controller = ui.saveable_scroll("gallery/biomes");
    let target = controller.clone();
    let disabled = preview.disabled();
    let available = (preview.example_width() - 34.).max(80.);
    let fit = (available / (90. * preview.font_scale.get().max(1.)))
        .floor()
        .clamp(1., 10.) as usize;
    let group_width = available / fit as f32;
    ui.view(move |ui| {
        let groups = ui.remember(ScrollController::new);
        let current = target.anchor().index / 100;
        let reveal = groups.clone();
        ui.effect((fit, current), move || {
            reveal.scroll_to_index(current.saturating_sub(fit / 2));
            || {}
        });
        let target = target.clone();
        let locked = disabled.clone();
        ui.lazy_row(10usize, move |ui, index| {
            let target = target.clone();
            let first = 100 * index;
            ui.button(format!("{}–{}", first + 1, first + 100))
                .height(40.)
                .margin_horizontal(2.)
                .font_size(14.)
                .variant(if current == index {
                    MinecraftButtonVariant::Primary
                } else {
                    MinecraftButtonVariant::Secondary
                })
                .test_tag(format!("jump-{first}"))
                .disabled(locked.clone())
                .on_activate(move |_| target.scroll_to_index(first));
        })
        .height(40.)
        .controller(&groups)
        .item_size(group_width)
        .disabled(disabled.clone());
    });
    let content = preview.clone();
    ui.virtual_scroll(1_000, 52.0, move |ui, index| {
        let locale = content.locale.clone();
        let name = content.text(BIOMES[index % BIOMES.len()]);
        let label = Binding::derive(move || {
            format!(
                "{}  {}",
                locale.get().number((index + 1) as u32),
                name.get()
            )
        });
        ui.list_item(index.to_string())
            .title(label)
            .test_tag(format!("biome-{index}"))
            .icon(
                MinecraftIconSet::Normal,
                if index % 2 == 0 { "world" } else { "star" },
            );
    })
    .item_key(|index| format!("biome-{index}"))
    .height(demo_height(preview) + 40.0)
    .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
    .overscan(3)
    .controller(&controller)
    .disabled(preview.disabled());
    scroll_reset(ui, preview, controller.offset_signal());
}

/** 提供将示例滚动位置重置的操作。 */
fn scroll_reset(ui: &mut Ui, preview: &Preview, offset: Signal<f32>) {
    ui.link(preview.text("back_to_first_row"))
        .disabled(preview.disabled())
        .on_activate(move |_| {
            offset.set(0.0);
        });
}
