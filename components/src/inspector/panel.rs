/*! 检查器局部界面。仅使用已有文字、按钮、行列与滚动容器。 */
use super::{Action, Session, Tab};
use crate::{MinecraftButtonVariant, Ui};
use minecraftui_core::{
    Bounds, Insets, Inspection, InteractionSettings, Length, Scene, TextMetrics, UpdateReason,
};

/** 即使页面包含上千个节点，树页也只声明当前这一段。 */
pub(super) const PAGE: usize = 12;

/** 使用宿主单位摆放独立场景，从可点击区域扣除系统遮挡。 */
pub(super) fn bounds(info: &Inspection, opposite: bool) -> Bounds {
    let safe = info.safe_area.apply(info.viewport);
    let scale = info.ui_scale;
    let mut area = Bounds {
        x: safe.x * scale,
        y: safe.y * scale,
        width: safe.width * scale,
        height: safe.height * scale,
    };
    if area.width >= 720. || (area.width >= 560. && area.height < 380.) {
        let width = (area.width * 0.41).clamp(300., 370.).min(area.width);
        if !opposite {
            area.x += area.width - width;
        }
        area.width = width;
    } else {
        let height = (area.height * 0.46).clamp(196., 366.).min(area.height);
        if !opposite {
            area.y += area.height - height;
        }
        area.height = height;
    }
    area
}

/** 构建独立的、无声音和无动画的面板，业务场景只提供相同的文本度量。 */
pub(super) fn build(session: &Session, info: &Inspection, scene: &Scene) -> Scene {
    let mut ui = Ui::new();
    let width = (session.bounds.width - 20.).max(0.);
    let title = session.label("Inspector", "检查控件");
    ui.column()
        .height(Length::Fill)
        .gap(6.)
        .padding(10.)
        .content(|ui| {
            ui.row().gap(5.).content(|ui| {
                ui.text(title)
                    .color(0xffb3ffa6)
                    .font_size(17.)
                    .height(36.)
                    .width((width - 148.).max(0.));
                session.button(ui, session.label("Move", "换边"), 69., Action::Move, false);
                session.button(
                    ui,
                    session.label("Close", "关闭"),
                    69.,
                    Action::Close,
                    false,
                );
            });
            ui.row().gap(5.).content(|ui| {
                for (label, tab) in [
                    (session.label("Node", "节点"), Tab::Node),
                    (session.label("Tree", "层级"), Tab::Tree),
                    (session.label("Frame", "帧与渲染"), Tab::Frame),
                ] {
                    session.button(
                        ui,
                        label,
                        (width - 10.) / 3.,
                        Action::Tab(tab),
                        tab == session.tab,
                    );
                }
            });
            ui.scroll_view()
                .height(Length::Fill)
                .frame(false)
                .gap(6.)
                .content(|ui| {
                    let inside = (width - 22.).max(0.);
                    match session.tab {
                        Tab::Node => session.details(ui, info, inside),
                        Tab::Tree => session.tree(ui, info, inside),
                        Tab::Frame => session.frame(ui, info, inside),
                    }
                });
        });
    let mut panel = if let Some(metrics) = scene.root_context::<TextMetrics>() {
        ui.mount_with_context(metrics)
    } else {
        ui.mount()
    };
    panel.set_interaction_settings(InteractionSettings {
        animations_enabled: false,
        sound_enabled: false,
        ..Default::default()
    });
    panel.layout(session.bounds);
    panel
}

impl Session {
    /** 检查器在没有应用翻译表的宿主中也能直接使用。 */
    fn label(&self, en: &'static str, zh: &'static str) -> &'static str {
        if self.chinese { zh } else { en }
    }

    /** 使用相同的键盘和触摸交互组件，回调仅更新面板。 */
    fn button(&self, ui: &mut Ui, label: &str, width: f32, action: Action, active: bool) {
        let pending = self.action.clone();
        let button = ui
            .button(label)
            .height(36.)
            .width(width.max(0.))
            .font_size(14.);
        let button = if active {
            button.variant(MinecraftButtonVariant::Primary)
        } else {
            button
        };
        button.on_activate(move |_| pending.set(Some(action)));
    }

    /** 显示当前选择、几何、命中所有者与读到的真实状态。 */
    fn details(&self, ui: &mut Ui, info: &Inspection, width: f32) {
        let Some(pos) = self.position() else {
            headline(ui, self.label("Pick a control", "点选一个控件"));
            line(ui, self.label(
                "Tap outside this panel. The app stays read-only. Move the panel to reach covered areas.",
                "点选面板外的界面查看尺寸和事件目标。检查时不会触发操作。点击换边可查看被遮住的区域。",
            ));
            line(
                ui,
                format!(
                    "{}  {}   ·   {:.0} × {:.0}",
                    self.label("Mounted", "已挂载"),
                    info.nodes.len(),
                    info.viewport.width,
                    info.viewport.height
                ),
            );
            return;
        };
        let node = &info.nodes[pos];
        headline(ui, format!("#{}  {}", pos + 1, node.name));
        if let Some(tag) = &node.test_tag {
            line(
                ui,
                format!(
                    "{}  {}",
                    self.label("Tag", "标签"),
                    tag.chars().take(96).collect::<String>()
                ),
            );
        }
        line(
            ui,
            format!(
                "{}  {}",
                self.label("Bounds", "边界"),
                geometry(node.bounds)
            ),
        );
        let owner = self.node(self.target);
        line(
            ui,
            format!(
                "{}  {}",
                self.label("Input", "事件目标"),
                owner.map_or("—", |n| n.name)
            ),
        );
        let parent = node.parent.map(|i| &info.nodes[i]);
        ui.row().gap(5.).content(|ui| {
            if let Some(parent) = parent {
                self.button(
                    ui,
                    self.label("Parent", "父节点"),
                    (width - 5.) / 2.,
                    Action::Select(parent.id),
                    false,
                );
            }
            if let Some(target) = owner.filter(|n| n.id != node.id) {
                self.button(
                    ui,
                    self.label("Target", "事件目标"),
                    (width - 5.) / 2.,
                    Action::Select(target.id),
                    false,
                );
            }
        });
        if let Some(parent) = parent {
            line(
                ui,
                format!(
                    "{}  {}   ·   {} {}",
                    self.label("Parent", "父级"),
                    parent.name,
                    self.label("Depth", "深度"),
                    node.depth
                ),
            );
        }
        let mut state = Vec::new();
        if let Some(role) = node.role {
            state.push(format!("{role:?}"));
        }
        if node.decorative {
            state.push(self.label("Decoration", "装饰").into());
        }
        if node.focused {
            state.push(self.label("Focused", "有焦点").into());
        }
        if node.disabled {
            state.push(self.label("Disabled", "禁用").into());
        }
        if let Some(checked) = node.checked {
            state.push(
                if checked {
                    self.label("On", "选中")
                } else {
                    self.label("Off", "未选")
                }
                .into(),
            );
        }
        if !state.is_empty() {
            line(ui, state.join("  ·  "));
        }
        line(
            ui,
            format!(
                "{}  {}",
                self.label("Visible", "可见"),
                geometry(node.visible)
            ),
        );
        line(
            ui,
            format!(
                "{}  {}",
                self.label("Padding L T R B", "内边距 左上右下"),
                edges(node.padding)
            ),
        );
        line(
            ui,
            format!(
                "{}  {}",
                self.label("Margin L T R B", "外边距 左上右下"),
                edges(node.margin)
            ),
        );
        line(
            ui,
            format!(
                "{}  {:.2} × {:.2}",
                self.label("UI × device", "界面 × 设备倍率"),
                info.ui_scale,
                info.device_scale
            ),
        );
        if let Some((fill, border)) = node.backdrop {
            line(
                ui,
                format!(
                    "{}  #{fill:08X}  #{border:08X}",
                    self.label("Fill / border", "背景与边框")
                ),
            );
        }
        let change = match node.last_update {
            UpdateReason::Mount => self.label("Mount", "初次挂载"),
            UpdateReason::Declaration => self.label("Parent declaration", "父级重声明"),
            UpdateReason::Dependency => self.label("Dependency", "依赖变化"),
            UpdateReason::Width => self.label("Width", "测量宽度改变"),
        };
        line(
            ui,
            format!("{}  {change}", self.label("Last change", "最近变化")),
        );
    }

    /** 以实际挂载顺序分段展示，缩进和深度均来自布局树。 */
    fn tree(&self, ui: &mut Ui, info: &Inspection, width: f32) {
        let count = info.nodes.len();
        let first = self.first.min(count.saturating_sub(1) / PAGE * PAGE);
        let end = (first + PAGE).min(count);
        headline(
            ui,
            format!(
                "{}  {}–{} / {}",
                self.label("Mounted", "挂载树"),
                first + 1,
                end,
                count
            ),
        );
        ui.row().gap(5.).content(|ui| {
            let w = (width - 5.) / 2.;
            if first > 0 {
                self.button(
                    ui,
                    self.label("Previous", "上一组"),
                    w,
                    Action::Page(first.saturating_sub(PAGE)),
                    false,
                );
            }
            if end < count {
                self.button(
                    ui,
                    self.label("Next", "下一组"),
                    w,
                    Action::Page(end),
                    false,
                );
            }
        });
        for (offset, node) in info.nodes[first..end].iter().enumerate() {
            let index = first + offset + 1;
            let title = format!("#{index}  {}  {}", node.depth, node.name);
            let indent = (node.depth % 8) as f32 * 4.;
            ui.key(node.id, |ui| {
                ui.column()
                    .padding(Insets::new(indent, 0., 0., 0.))
                    .content(|ui| {
                        self.button(
                            ui,
                            &title,
                            width - indent,
                            Action::Select(node.id),
                            self.selected == Some(node.id),
                        );
                    });
            });
        }
    }

    /** 计数来自业务场景。显示主动采样值，面板没有自己的刷新定时器。 */
    fn frame(&self, ui: &mut Ui, info: &Inspection, width: f32) {
        self.button(
            ui,
            self.label("Refresh sample", "刷新采样"),
            width,
            Action::Tab(Tab::Frame),
            false,
        );
        headline(ui, self.label("Page", "页面"));
        if let Some(delta) = self.delta {
            line(
                ui,
                format!(
                    "{}  {} / {} / {}",
                    self.label("Declare / measure / reuse", "声明 / 测量 / 复用"),
                    delta.declarations,
                    delta.measurements,
                    delta.reused_measurements
                ),
            );
        } else {
            line(ui, self.label("Waiting for a frame", "等待下一帧"));
        }
        line(
            ui,
            format!(
                "{}  {} / {}",
                self.label("Record / reuse", "重录 / 复用"),
                info.paint.recorded,
                info.paint.reused
            ),
        );
        headline(ui, self.label("Last submission", "最近提交"));
        if self.render.is_empty() {
            line(ui, self.label("No host report", "宿主尚未报告"));
        } else {
            for item in self.render.lines() {
                line(ui, item.to_owned());
            }
        }
        line(
            ui,
            self.label(
                "Host timings include the panel. Tap refresh for a new sample.",
                "宿主耗时包含面板。点击刷新采样获取最近一帧。",
            ),
        );
    }
}

/** 单行标题允许在窄窗口换行。 */
fn headline(ui: &mut Ui, value: impl Into<String>) {
    ui.text(value.into())
        .font_size(16.)
        .wrap(true)
        .color(0xffa9eddc);
}

/** 诊断文本只读，不接收点击。 */
fn line(ui: &mut Ui, value: impl Into<String>) {
    ui.text(value.into())
        .font_size(14.)
        .wrap(true)
        .color(0xffe7e9ea);
}

/** 使用相同精度展示位置和尺寸。 */
fn geometry(bounds: Bounds) -> String {
    format!(
        "{:.1} × {:.1}   @ {:.1}, {:.1}",
        bounds.width, bounds.height, bounds.x, bounds.y
    )
}

/** 四边以物理方向左上右下为序。 */
fn edges(value: Insets) -> String {
    format!(
        "{:.1}  {:.1}  {:.1}  {:.1}",
        value.left, value.top, value.right, value.bottom
    )
}
