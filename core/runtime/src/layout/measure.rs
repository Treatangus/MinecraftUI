/*! 根据布局约束、文字度量和可见性测量节点，处理行分配与换行。 */

use super::{Axis, MountedContent, MountedNode, dimension, length, share_unit};
use crate::component::mounted_controls::MountedControls;
use crate::{Bounds, FrameObserver, Length};

impl MountedNode {
    /** 只在请求自然宽度时测量文字。普通行仍按等宽列分配，避免额外的字形度量。 */
    fn natural_width(&self, controls: &MountedControls) -> Option<f32> {
        let padding = self.content_padding();
        let mut width = self
            .content
            .index()
            .and_then(|index| controls.get(index).intrinsic_width());
        /* 显式 Auto 优先采用组件自己的度量，避免长名称撑开紧凑图标栏。 */
        if self.layout.width_rule == Some(Length::Auto)
            && let Some(preferred) = width
        {
            return Some(preferred + padding.left + padding.right);
        }
        let horizontal = matches!(self.content, MountedContent::Container(Axis::Horizontal, _));
        let stack = matches!(self.content, MountedContent::Container(Axis::Stack, _));
        let mut children = 0.0_f32;
        for (i, child) in self.children[..self.main_children_count()]
            .iter()
            .filter(|child| !child.collapsed() && !(stack && child.options.overlay))
            .enumerate()
        {
            let preferred = child
                .layout
                .width
                .or_else(|| child.natural_width(controls))?;
            let outer = preferred + child.layout.margin.left + child.layout.margin.right;
            if horizontal {
                children += outer + if i > 0 { self.gap } else { 0.0 };
            } else {
                children = children.max(outer);
            }
            width = Some(width.unwrap_or_default().max(children));
        }
        width.map(|value| value + padding.left + padding.right)
    }

    /** 根据有效约束测量当前子树，依赖与输入均未变化时复用结果。 */
    fn measure(&mut self, controls: &MountedControls, remeasure_all: bool, width: f32) -> f32 {
        let reuse = self.reuse_measurement && !remeasure_all && self.measured_width == width;
        controls.measured(reuse);
        if reuse {
            return self.outer_height();
        }
        #[cfg(feature = "inspector")]
        self.inspection.measured(width);
        self.measured_width = width;
        let padding = self.content_padding();
        /* 滚动条预留和内容高度可能读取不同信号。任一变化都需要重新测量。 */
        let (reserved, reads_reserved) = self.content.index().map_or((0.0, false), |index| {
            FrameObserver::track_measurement(|| {
                controls
                    .get(index)
                    .reserved_width(width, self.effective_padding())
            })
        });
        let inner_width = (width - padding.left - padding.right - reserved).max(0.0);
        if let MountedContent::Component(component) = &self.content
            && let Some(signal) = &component.available_width
            && signal.set(inner_width)
        {
            self.context.width_changed();
        }
        let horizontal = matches!(self.content, MountedContent::Container(Axis::Horizontal, _));
        /* 控件的自然高度保留基本尺寸，组合内容超出时再撑开控件。 */
        let count = self.main_children_count();
        let has_children = !self.children.is_empty();
        let (main, layers) = self.children.split_at_mut(count);
        if let (Some(spec), Some(popup)) = (&self.floating, layers.first_mut()) {
            /* 百分比相对根视口解析，再按浮层可用宽度测量，确保标题行与最终面框同宽。 */
            let viewport = self.context.viewport_bounds();
            let available = spec.available_bounds(viewport);
            let width = popup.layout.width(viewport.width).min(available.width);
            popup.measure(controls, remeasure_all, width);
        }
        /* 换行时每个候选行的百分比基准单独求解。 */
        let mut reads_width = false;
        for child in main.iter_mut() {
            if child.outside_flow() {
                /* 浮层依据宿主视口独立测量。声明点保持零尺寸。 */
                child.measure(controls, remeasure_all, 0.);
            }
            if child.collapsed() {
                child.preferred_width = Some(0.0);
                child.fills_height = false;
                child.reuse_measurement = false;
                continue;
            }
            let layout = child.layout;
            let margins = layout.margin.left + layout.margin.right;
            let limit = (inner_width - margins).max(0.0);
            let auto = layout.width_rule == Some(Length::Auto);
            child.preferred_width = if horizontal && layout.weight.is_some() {
                None
            } else if auto {
                let (natural, observed) =
                    FrameObserver::track_measurement(|| child.natural_width(controls));
                reads_width |= observed;
                natural.map(|w| {
                    dimension(Some(w), layout.min_width, layout.max_width, 0.0)
                        .min(layout.width_limit(limit))
                })
            } else if layout.width.is_some()
                || matches!(layout.width_rule, Some(Length::Percent(_)))
            {
                Some(layout.width(limit))
            } else {
                None
            };
            /* 记录初始意图，避免分配过程中把已经测量过的 Auto 项误当作弹性项。 */
            child.auto_flex = child.preferred_width.is_none();
        }
        self.children_height = if horizontal {
            Self::measure_rows(
                main,
                inner_width,
                self.gap,
                self.layout.wrap,
                controls,
                remeasure_all,
            )
        } else {
            let layered = matches!(
                self.content,
                MountedContent::Container(Axis::Layered | Axis::Modal, _)
            );
            let stack = matches!(self.content, MountedContent::Container(Axis::Stack, _));
            let mut height = 0.0_f32;
            for (index, child) in main
                .iter_mut()
                .filter(|child| !child.collapsed())
                .enumerate()
            {
                let limit = (inner_width - child.horizontal_margin()).max(0.0);
                let assigned = child
                    .preferred_width
                    .unwrap_or_else(|| child.layout.width(limit));
                let actual = child.measure(
                    controls,
                    remeasure_all,
                    assigned.min(child.layout.width_limit(limit)),
                );
                if stack {
                    if !child.options.overlay {
                        height = height.max(actual);
                    }
                } else if index == 0 {
                    height = actual;
                } else if !layered {
                    height += self.gap + actual;
                }
            }
            height
        };
        let padded_children = self.children_height + padding.top + padding.bottom;
        let mut scrolling = false;
        let (extra, reads_signals) = if let Some(index) = self.content.index() {
            let control = controls.get(index);
            let ((natural, scrolls_children, extra), reads_signals) =
                FrameObserver::track_measurement(|| {
                    (
                        length(control.height_for_width(inner_width)),
                        control.scrolls_children(),
                        length(control.extra_height()),
                    )
                });
            /* 换行结果等可在测量时更新，即使最终高度没变也不能复用旧文本命令。 */
            if reads_signals || reads_reserved {
                controls.record(index).paint.invalidate();
            }
            scrolling = scrolls_children;
            self.content_height =
                if scrolls_children && self.layout.height_rule == Some(Length::Auto) {
                    /* 先按完整内容测量，随后由布局上限截取视口，保留真实滚动范围。 */
                    padded_children
                } else if !has_children || scrolls_children {
                    natural + padding.top + padding.bottom
                } else {
                    natural.max(padded_children)
                };
            (extra, reads_signals)
        } else {
            self.content_height = padded_children;
            (0.0, false)
        };
        let natural = self
            .layout
            .aspect_ratio
            .map_or(self.content_height, |ratio| width / ratio);
        self.height = self.layout.height(natural) + extra;
        if let Some(expansion) = self
            .options
            .motion
            .as_ref()
            .and_then(|motion| motion.expansion.as_ref())
        {
            self.height *= expansion.value();
        }
        if let Some(size) = &self.options.measured_size
            && size.set((width, self.height))
        {
            self.context.width_changed();
        }
        /* 透明包装节点传递剩余高度请求。滚动内容沿滚动轴按自然高度测量。 */
        self.fills_height = self.layout.height_rule == Some(Length::Fill)
            || (self.layout.height.is_none()
                && self.layout.height_rule.is_none()
                && self.layout.aspect_ratio.is_none()
                && !scrolling
                && main.iter().any(|child| {
                    !child.collapsed()
                        && !child.options.overlay
                        && (child.fills_height || (!horizontal && child.layout.weight.is_some()))
                }));
        /* 有信号依赖的分支重测时重新订阅，旧 Control 也可能依赖内部可变状态。 */
        self.reuse_measurement = self.options.visibility.is_none()
            && !reads_signals
            && !reads_width
            && !reads_reserved
            && !matches!(self.content, MountedContent::Control(_))
            && self.children.iter().all(|child| child.reuse_measurement);
        self.outer_height()
    }

    /** 计算节点高度及上下外边距共同占用的空间。 */
    pub(super) fn outer_height(&self) -> f32 {
        if self.collapsed() {
            return 0.0;
        }
        self.height + self.layout.margin.top + self.layout.margin.bottom
    }

    /** 求左右外边距之和，供行内分配扣除。 */
    pub(super) fn horizontal_margin(&self) -> f32 {
        if self.collapsed() {
            return 0.0;
        }
        self.layout.margin.left + self.layout.margin.right
    }

    /** 取得进入行宽弹性分配前的基础尺寸。 */
    fn row_basis(&self) -> f32 {
        self.preferred_width
            .unwrap_or_else(|| dimension(None, self.layout.min_width, self.layout.max_width, 0.0))
    }

    /** 先确定每行的边界，再分配剩余宽度。摆放阶段复用实际测量宽度。 */
    fn measure_rows(
        mut nodes: &mut [Self],
        width: f32,
        gap: f32,
        wrap: bool,
        controls: &MountedControls,
        remeasure_all: bool,
    ) -> f32 {
        let mut total = 0.0;
        while !nodes.is_empty() {
            let mut count = 0;
            let mut present = 0usize;
            let mut fixed = 0.;
            let mut margins = 0.;
            let mut percent = 0.;
            let mut constrained = false;
            for child in nodes.iter() {
                if child.collapsed() {
                    count += 1;
                    continue;
                }
                margins += child.horizontal_margin();
                if wrap {
                    let net = width - margins - gap * present as f32;
                    if let Some(Length::Percent(part)) = child.layout.width_rule
                        && child.layout.weight.is_none()
                        && part.is_finite()
                    {
                        percent += part.clamp(0., 100.) / 100.;
                        constrained |=
                            child.layout.min_width.is_some() || child.layout.max_width.is_some();
                    } else {
                        fixed += child.row_basis();
                    }
                    let used = if constrained {
                        /* 带上下限时，仅简单相加百分比无法判断是否需要换行。 */
                        nodes[..=count]
                            .iter()
                            .filter(|item| !item.collapsed())
                            .map(|item| {
                                if matches!(item.layout.width_rule, Some(Length::Percent(_)))
                                    && item.layout.weight.is_none()
                                {
                                    item.layout.width(net.max(0.))
                                } else {
                                    item.row_basis()
                                }
                            })
                            .sum()
                    } else {
                        fixed + net.max(0.) * percent
                    };
                    if present > 0 && used > net + 0.001 {
                        break;
                    }
                }
                count += 1;
                present += 1;
            }
            let (line, rest) = nodes.split_at_mut(count);
            /* 百分比按本行扣掉间距和外边距后的实际净宽计算，换行后重新建立基准。 */
            let margins = line.iter().map(Self::horizontal_margin).sum::<f32>();
            let available = (width - margins - gap * present.saturating_sub(1) as f32).max(0.);
            for child in line.iter_mut().filter(|child| !child.collapsed()) {
                if matches!(child.layout.width_rule, Some(Length::Percent(_)))
                    && child.layout.weight.is_none()
                {
                    child.preferred_width = Some(child.layout.width(available));
                }
            }
            let occupied = line.iter().map(Self::row_basis).sum::<f32>();
            Self::distribute_width(line, available - occupied);
            let mut height = 0.0_f32;
            for (index, child) in line.iter_mut().enumerate() {
                child.line_start = index == 0;
                if child.collapsed() {
                    child.measured_width = 0.0;
                    continue;
                }
                let assigned = child.row_basis().min(
                    child
                        .layout
                        .width_limit((width - child.horizontal_margin()).max(0.)),
                );
                height = height.max(child.measure(controls, remeasure_all, assigned));
            }
            total += height;
            if !rest.is_empty() {
                total += gap;
            }
            nodes = rest;
        }
        total
    }

    /** 根据主轴剩余空间的正负选择扩展或收缩权重。 */
    fn flex_weight(&self, growing: bool) -> f32 {
        if self.collapsed() {
            return 0.0;
        }
        if growing {
            if self
                .layout
                .max_width
                .is_some_and(|limit| self.row_basis() >= limit)
            {
                return 0.0;
            }
            self.layout
                .weight
                .or(self.layout.flex_grow)
                .unwrap_or(if self.auto_flex { 1.0 } else { 0.0 })
        } else {
            if self.row_basis() <= self.layout.min_width.map(length).unwrap_or_default() {
                return 0.0;
            }
            self.layout.flex_shrink.unwrap_or(1.0) * self.row_basis()
        }
    }

    /** 在同一行内按权重分配宽度并遵守各项的最小和最大限制。 */
    fn distribute_width(line: &mut [Self], mut free: f32) {
        /* 份额先从零基准开始。触及最小或最大尺寸的项固定，剩下的按原比例重新分配。 */
        if free > 0.
            && line
                .iter()
                .any(|child| !child.collapsed() && child.layout.weight.is_some())
        {
            let budget = free
                + line
                    .iter()
                    .filter(|child| !child.collapsed() && child.auto_flex)
                    .map(Self::row_basis)
                    .sum::<f32>();
            let share = share_unit(
                budget,
                line.iter()
                    .filter(|child| !child.collapsed() && child.auto_flex)
                    .map(|child| {
                        (
                            child.layout.weight.or(child.layout.flex_grow).unwrap_or(1.),
                            child.layout.min_width,
                            child.layout.max_width,
                        )
                    }),
            );
            for child in line
                .iter_mut()
                .filter(|child| !child.collapsed() && child.auto_flex)
            {
                let factor = child.layout.weight.or(child.layout.flex_grow).unwrap_or(1.);
                child.preferred_width = Some(dimension(
                    Some(share * factor),
                    child.layout.min_width,
                    child.layout.max_width,
                    0.,
                ));
            }
            free = budget
                - line
                    .iter()
                    .filter(|child| !child.collapsed() && child.auto_flex)
                    .map(Self::row_basis)
                    .sum::<f32>();
        }
        let growing = free > 0.0;
        /* 已触及上下限的节点退出本轮分配，余量继续交给其他节点。 */
        for _ in 0..line.len() {
            if free.abs() < 0.001 {
                break;
            }
            let weights: f32 = line.iter().map(|child| child.flex_weight(growing)).sum();
            if weights <= 0.0 || !weights.is_finite() {
                break;
            }
            let share = free / weights;
            let mut used = 0.0;
            for child in line.iter_mut() {
                let weight = child.flex_weight(growing);
                if weight > 0.0 {
                    let base = child.row_basis();
                    let assigned = dimension(
                        Some(base + share * weight),
                        child.layout.min_width,
                        child.layout.max_width,
                        0.0,
                    );
                    child.preferred_width = Some(assigned);
                    used += assigned - base;
                }
            }
            if used.abs() < 0.001 {
                break;
            }
            free -= used;
        }
        /* 余量耗尽后保留最小宽度，溢出交给父级的换行、滚动或裁剪策略。 */
    }

    /** 在摆放阶段解析百分比、填充和自然高度规则。 */
    pub(super) fn resolved_height(&self, available: f32, fill: f32, bounded: bool) -> f32 {
        if !bounded || self.expansion().is_some() {
            return self.height;
        }
        if self.fills_height {
            return dimension(
                Some(fill),
                self.layout.min_height,
                self.layout.max_height,
                fill,
            )
            .min(available.max(self.layout.min_height.map(length).unwrap_or_default()));
        }
        self.layout
            .height_rule
            .and_then(|rule| rule.resolve(available))
            .map_or(self.height, |height| self.layout.height(height))
    }

    /** 从根约束开始测量并确定窗口本次可用的内容边界。 */
    pub(crate) fn measure_frame(
        &mut self,
        viewport: Bounds,
        controls: &MountedControls,
        remeasure_all: bool,
    ) {
        self.prepare_borders(controls, remeasure_all);
        let frame = self.layout.margin.apply(viewport);
        self.measure(controls, remeasure_all, self.layout.width(frame.width));
        let height = if let Some(h) = self
            .layout
            .height_rule
            .and_then(|rule| rule.resolve(frame.height))
        {
            self.layout.height(h)
        } else if self.content.index().is_some() && !self.fills_height {
            self.height
        } else {
            self.layout.height(frame.height)
        };
        self.bounds = Bounds {
            width: self.layout.width(frame.width),
            height: height.min(frame.height),
            ..frame
        };
    }
}
