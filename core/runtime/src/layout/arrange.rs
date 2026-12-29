/*! 按测量结果摆放普通内容和浮层，计算裁剪、滚动与命中区域。 */

use super::{Axis, LayerQueue, MountedContent, MountedNode, Placement, dimension, share_unit};
use crate::component::mounted_controls::MountedControls;
use crate::floating::FloatingEvents;
use crate::input::focus::FocusRegistration;
use crate::{
    BorderEdges, Bounds, CrossAxisAlignment, Floating, HitTest, LayoutDirection, MainAxisAlignment,
};

/** 摆放子树时继承的裁剪、交互和层级约束。 */
#[derive(Clone, Copy)]
struct Arrangement {
    /** 是否忽略当前子树的指针命中。 */
    ignore_pointer: bool,
    /** 接收子树激活通知的最近祖先编号。 */
    observer: Option<usize>,
    /** 当前子树是否继承静音偏好。 */
    muted: bool,
    /** 父级传入的绘制和命中裁剪范围。 */
    clip: Bounds,
    /** 允许焦点导航进入的有效裁剪范围。 */
    focus_clip: Option<Bounds>,
    /** 最近的滚动祖先编号，供滚轮转交和焦点显示使用。 */
    scroll_ancestor: Option<usize>,
    /** 窗口主内容相对视口的滚动量。 */
    frame_scroll: f32,
    /** 祖先是否已经禁止当前子树接收交互。 */
    input_blocked: bool,
    /** 限制当前子树输入范围的模态层编号。 */
    modal: Option<usize>,
    /** 当前节点所属的独立命中层。 */
    layer: Option<usize>,
}

/** 正文摆放完成后再相对窗口或锚点定位的浮层。 */
struct PendingLayer<'a> {
    /** 是否忽略当前子树的指针命中。 */
    ignore_pointer: bool,
    /** 接收子树激活通知的最近祖先编号。 */
    observer: Option<usize>,
    /** 当前子树是否继承静音偏好。 */
    muted: bool,
    /** 等待独立摆放的弹出内容。 */
    popup: Option<&'a mut MountedNode>,
    /** 当前浮层的定位与交互规则。 */
    spec: &'a Floating,
    /** 触发控件未裁剪的实际位置。 */
    anchor: Bounds,
    /** 触发控件与上层可见区域的交集。 */
    anchor_visible: Bounds,
    /** 祖先是否已经禁止当前子树接收交互。 */
    input_blocked: bool,
    /** 限制当前子树输入范围的模态层编号。 */
    modal: Option<usize>,
}

impl<'a> PendingLayer<'a> {
    /** 普通布局完成后根据锚点和可用视口摆放弹层。 */
    fn arrange(
        self,
        viewport: Bounds,
        placements: &mut [Placement],
        controls: &MountedControls,
        events: &mut Vec<FloatingEvents>,
        layers: &mut LayerQueue<PendingLayer<'a>>,
    ) {
        let (anchor, anchor_visible) =
            self.spec
                .anchor
                .as_ref()
                .map_or((self.anchor, self.anchor_visible), |controller| {
                    layers
                        .anchors
                        .get(&(controller.id(), self.modal))
                        .copied()
                        .unwrap_or_default()
                });
        let mut surface = Bounds::default();
        let mut modal = self.modal;
        let mut is_modal = false;
        if let Some(popup) = self.popup {
            let size = (popup.measured_width, popup.height);
            if !self.input_blocked
                && (self.spec.scrim.is_some()
                    || (!self.spec.has_anchor && self.spec.anchor.is_none())
                    || !anchor_visible.is_empty())
            {
                surface = self.spec.surface(viewport, anchor, size);
            }
            if self.spec.scrim.is_some() && !surface.is_empty() {
                modal = Some(events.len());
                is_modal = true;
            }
            popup.arrange(
                surface,
                Arrangement {
                    ignore_pointer: self.ignore_pointer,
                    observer: self.observer,
                    muted: self.muted,
                    clip: viewport,
                    focus_clip: Some(surface),
                    scroll_ancestor: None,
                    frame_scroll: 0.0,
                    input_blocked: self.input_blocked || surface.is_empty(),
                    modal,
                    layer: Some(events.len()),
                },
                placements,
                controls,
                layers,
            );
        }
        if !self.input_blocked
            && (!surface.is_empty()
                || self.spec.retains_focus
                || self.spec.presence.is_some()
                || self.spec.key.is_some()
                || self.spec.outside.is_some())
        {
            events.push(FloatingEvents {
                spec: self.spec.clone(),
                anchor: anchor_visible,
                surface,
                modal,
                is_modal,
            });
        }
    }
}

impl MountedNode {
    /** 摆放主体和排队的浮层，更新本帧布局及命中记录。 */
    pub(crate) fn arrange_frame(
        &mut self,
        viewport: Bounds,
        scroll: f32,
        placements: &mut [Placement],
        controls: &MountedControls,
        events: &mut Vec<FloatingEvents>,
    ) {
        let mut layers = LayerQueue::new();
        self.arrange(
            self.bounds,
            Arrangement {
                ignore_pointer: false,
                observer: None,
                muted: false,
                clip: self.bounds,
                focus_clip: None,
                scroll_ancestor: None,
                frame_scroll: scroll,
                input_blocked: false,
                modal: None,
                layer: None,
            },
            placements,
            controls,
            &mut layers,
        );
        events.clear();
        while let Some(layer) = layers.next() {
            layer.arrange(viewport, placements, controls, events, &mut layers);
        }
    }

    /** 递归撤销不再可见的控件位置，防止命中旧区域。 */
    fn clear_placement(&mut self, placements: &mut [Placement]) {
        self.bounds = Bounds::default();
        self.content_clip = Bounds::default();
        if let Some(i) = self.content.index() {
            placements[i] = Placement {
                input_blocked: true,
                ..Default::default()
            };
        }
        for child in &mut self.children {
            child.clear_placement(placements);
        }
    }

    /** 应用布局、可见变换与滚动偏移并传递后代可用区域。 */
    fn arrange<'a>(
        &'a mut self,
        bounds: Bounds,
        area: Arrangement,
        placements: &mut [Placement],
        controls: &MountedControls,
        layers: &mut LayerQueue<PendingLayer<'a>>,
    ) {
        if self.options.visibility() != crate::Visibility::Visible {
            self.clear_placement(placements);
            if !self.collapsed() {
                self.bounds = bounds;
            }
            return;
        }
        let bounds = self.options.translated(bounds);
        let hit_test = if area.ignore_pointer {
            HitTest::Ignore
        } else {
            self.options.hit_test
        };
        let muted = area.muted || self.options.muted;
        self.bounds = bounds;
        let visible = bounds.intersect(area.clip);
        if !area.input_blocked
            && let Some(controller) = &self.options.layer_anchor
        {
            layers
                .anchors
                .insert((controller.id(), area.modal), (bounds, visible));
        }
        let mut inner = self.content_padding().apply(bounds);
        let mut y = inner.y - area.frame_scroll;
        let mut focus_clip = if self.options.decorative {
            Some(Bounds::default())
        } else {
            area.focus_clip
        };
        let mut scroll_ancestor = area.scroll_ancestor;
        let mut bounded = true;
        let mut block_children = area.input_blocked || self.options.decorative;
        if let Some(index) = self.content.index() {
            let mut placement = Placement {
                muted,
                activation_sound: self.options.activation_sound,
                skip_focus: self.options.focusable == Some(false),
                hit_test,
                observer: area.observer,
                focus_request: self
                    .focus_registration
                    .as_ref()
                    .map_or(0, FocusRegistration::pending),
                bounds,
                border_edges: self.border_edges,
                border_mask: self.frame.map_or(BorderEdges::ALL, |frame| {
                    frame.edges & self.layout.border_edges
                }),
                visible,
                focus_bounds: focus_clip.map_or(bounds, |clip| bounds.intersect(clip)),
                padding: self.effective_padding(),
                scroll_ancestor,
                scroll_viewport: None,
                scroll_offset: 0.0,
                input_blocked: block_children,
                modal: area.modal,
                layer: area.layer,
            };
            if let Some((viewport, offset)) =
                controls
                    .get(index)
                    .scroll_content(bounds, placement.padding, self.children_height)
            {
                inner = viewport.intersect(bounds);
                y = inner.y - offset;
                bounded = false;
                /* 键盘能滚动到视口之外的子节点，仍保留普通容器的内容裁剪。 */
                let available = focus_clip.map_or(inner, |clip| clip.intersect(inner));
                placement.scroll_viewport = Some(available);
                placement.scroll_offset = offset;
                focus_clip = available.is_empty().then(Bounds::default);
                scroll_ancestor = Some(index);
            } else if matches!(
                &self.content,
                MountedContent::Component(_) | MountedContent::Container(..)
            ) && (!controls.get(index).focusable()
                || controls.get(index).allows_child_input())
            {
                /* 组合行优先检查子控件。整行禁用时同时阻止子控件接收输入。 */
                block_children |=
                    controls.get(index).allows_child_input() && controls.get(index).disabled();
                focus_clip = Some(focus_clip.map_or(inner, |clip| inner.intersect(clip)));
            } else {
                /* 按钮之类的子内容仅用于绘制，输入始终交给外层控件。 */
                y = inner.y + (inner.height - self.children_height).max(0.0) * 0.5;
                focus_clip = Some(Bounds::default());
            }
            placements[index] = placement;
        }
        /* 普通布局允许子项绘制到自己的边界之外，祖先的裁剪始终有效。 */
        let free_container = matches!(
            self.content,
            MountedContent::Container(
                Axis::Vertical | Axis::CenteredVertical | Axis::Horizontal | Axis::Stack,
                None
            )
        ) && !self.options.clip
            && self.expansion().is_none();
        self.content_clip = if free_container {
            area.clip
        } else {
            inner.intersect(visible)
        };
        if !free_container && self.content.index().is_none() {
            focus_clip = Some(focus_clip.map_or(inner, |clip| clip.intersect(inner)));
        }
        let mut children = Arrangement {
            ignore_pointer: hit_test == HitTest::Ignore,
            observer: self
                .content
                .index()
                .filter(|_| {
                    self.options
                        .gestures
                        .as_ref()
                        .is_some_and(|handlers| handlers.observer.is_some())
                })
                .or(area.observer),
            muted,
            clip: self.content_clip,
            focus_clip,
            scroll_ancestor,
            frame_scroll: 0.0,
            input_blocked: block_children,
            modal: area.modal,
            layer: area.layer,
        };
        if matches!(self.content, MountedContent::Container(Axis::Horizontal, _)) {
            self.arrange_row(
                Bounds { y, ..inner },
                children,
                placements,
                controls,
                layers,
            );
            return;
        }
        let layered = matches!(
            self.content,
            MountedContent::Container(Axis::Stack | Axis::Layered | Axis::Modal, _)
        );
        let modal = matches!(self.content, MountedContent::Container(Axis::Modal, _));
        let stack = matches!(self.content, MountedContent::Container(Axis::Stack, _));
        let rtl = self.options.layout_direction == Some(LayoutDirection::Rtl);
        let count = self.main_children_count();
        let (main, popup) = self.children.split_at_mut(count);
        let visible_count = main.iter().filter(|c| !c.collapsed()).count();
        let mut fill = 0.0;
        let mut gap = self.gap;
        if bounded && !layered {
            let mut remaining = inner.height - self.gap * visible_count.saturating_sub(1) as f32;
            let mut flexible = 0.0;
            for child in main.iter() {
                if child.collapsed() {
                    continue;
                }
                let margin = child.layout.margin.top + child.layout.margin.bottom;
                remaining -= margin;
                if child.fills_height || child.layout.weight.is_some() {
                    flexible += child.layout.weight.unwrap_or(1.);
                } else {
                    remaining -= child.resolved_height((inner.height - margin).max(0.0), 0.0, true);
                }
            }
            if flexible > 0. {
                /* 保持未受限子项的比例。达到最小或最大高度后将剩余空间重新分配。 */
                fill = share_unit(
                    remaining.max(0.),
                    main.iter()
                        .filter(|child| {
                            !child.collapsed()
                                && (child.fills_height || child.layout.weight.is_some())
                        })
                        .map(|child| {
                            (
                                child.layout.weight.unwrap_or(1.),
                                child.layout.min_height,
                                child.layout.max_height,
                            )
                        }),
                );
            } else {
                let justify = if matches!(
                    self.content,
                    MountedContent::Container(Axis::CenteredVertical, _)
                ) {
                    MainAxisAlignment::Center
                } else {
                    self.layout.justify
                };
                let (start, spacing) = justify.spacing(remaining, visible_count);
                y += start;
                gap += spacing;
            }
        }
        if let Some(spec) = &self.floating {
            let anchor = main.first().map_or(bounds, |child| {
                let available = child.layout.margin.apply(Bounds { y, ..inner });
                child.options.translated(Bounds {
                    width: child
                        .preferred_width
                        .unwrap_or_else(|| child.layout.width(available.width))
                        .min(available.width),
                    height: child.resolved_height(available.height, fill, bounded),
                    ..available
                })
            });
            layers.push(
                PendingLayer {
                    ignore_pointer: hit_test == HitTest::Ignore,
                    observer: children.observer,
                    muted,
                    popup: popup.first_mut(),
                    spec,
                    anchor,
                    anchor_visible: anchor.intersect(self.content_clip),
                    input_blocked: area.input_blocked,
                    modal: area.modal,
                },
                spec.scrim.is_some() && spec.has_popup,
                spec.order,
            );
        }
        for (index, child) in main.iter_mut().enumerate() {
            if child.outside_flow() {
                child.arrange(Bounds::default(), children, placements, controls, layers);
                continue;
            }
            if child.collapsed() {
                child.clear_placement(placements);
                continue;
            }
            let margin = child.layout.margin;
            /* 外边距计入容器布局，控件的命中区域从边距以内开始。 */
            let available = margin.apply(Bounds { y, ..inner });
            let width = child
                .preferred_width
                .unwrap_or_else(|| child.layout.width(available.width))
                .min(child.layout.width_limit(available.width));
            let (across, down) = if stack {
                child
                    .options
                    .stack_alignment
                    .unwrap_or((self.layout.align, CrossAxisAlignment::Start))
            } else {
                (self.layout.align, CrossAxisAlignment::Start)
            };
            let free = available.width - width;
            let dx = across.offset(free);
            let mut bounds = Bounds {
                x: available.x + if rtl { free - dx } else { dx },
                width,
                height: if bounded
                    && !layered
                    && let Some(weight) = child.layout.weight
                {
                    dimension(
                        Some(fill * weight),
                        child.layout.min_height,
                        child.layout.max_height,
                        0.,
                    )
                } else {
                    child.resolved_height(
                        available.height,
                        if layered { available.height } else { fill },
                        bounded,
                    )
                },
                ..available
            };
            if down == CrossAxisAlignment::Stretch
                && child.layout.height.is_none()
                && child.layout.height_rule.is_none()
            {
                bounds.height = child.layout.height(available.height);
            }
            bounds.y += down.offset(available.height - bounds.height);
            children.focus_clip = focus_clip;
            children.input_blocked = block_children || (modal && index + 1 < count);
            child.arrange(bounds, children, placements, controls, layers);
            if !layered {
                y += margin.top + bounds.height + margin.bottom + gap;
            }
        }
    }

    /** 根据行内尺寸、对齐和换行结果定位各项。 */
    fn arrange_row<'a>(
        &'a mut self,
        inner: Bounds,
        mut area: Arrangement,
        placements: &mut [Placement],
        controls: &MountedControls,
        layers: &mut LayerQueue<PendingLayer<'a>>,
    ) {
        let focus_clip = area.focus_clip;
        let mut y = inner.y;
        let rtl = self.options.layout_direction == Some(LayoutDirection::Rtl);
        let mut remaining = self.children.as_mut_slice();
        while !remaining.is_empty() {
            let count = remaining
                .iter()
                .skip(1)
                .position(|node| node.line_start)
                .map_or(remaining.len(), |index| index + 1);
            let (line, rest) = remaining.split_at_mut(count);
            let count = line.iter().filter(|child| !child.collapsed()).count();
            let occupied = line
                .iter()
                .map(|node| node.measured_width + node.horizontal_margin())
                .sum::<f32>()
                + self.gap * count.saturating_sub(1) as f32;
            let (start, spacing) = self.layout.justify.spacing(inner.width - occupied, count);
            let line_height = if self.layout.wrap {
                line.iter().map(Self::outer_height).fold(0.0, f32::max)
            } else {
                inner.height
            };
            let mut x = inner.x + start;
            for child in line {
                if child.outside_flow() {
                    child.arrange(Bounds::default(), area, placements, controls, layers);
                    continue;
                }
                if child.collapsed() {
                    child.clear_placement(placements);
                    continue;
                }
                let margin = child.layout.margin;
                x += if rtl { margin.right } else { margin.left };
                let available = (line_height - margin.top - margin.bottom).max(0.0);
                let height = if self.layout.align == CrossAxisAlignment::Stretch
                    && child.layout.height_rule.is_none()
                    && child.layout.height.is_none()
                    && child.layout.aspect_ratio.is_none()
                {
                    child.layout.height(available)
                } else {
                    child.resolved_height(available, available, true)
                };
                let bounds = Bounds {
                    x: if rtl {
                        inner.x + inner.width - (x - inner.x) - child.measured_width
                    } else {
                        x
                    },
                    y: y + margin.top + self.layout.align.offset(available - height),
                    width: child.measured_width,
                    height,
                };
                area.focus_clip = focus_clip;
                child.arrange(bounds, area, placements, controls, layers);
                x += bounds.width
                    + if rtl { margin.left } else { margin.right }
                    + self.gap
                    + spacing;
            }
            y += line_height + self.gap;
            remaining = rest;
        }
    }
}
