/*! 从窗口尺寸和缩放计算逻辑视口，协调测量与摆放并保留滚动锚点。 */

use super::Scene;
use crate::{Bounds, Insets};

impl Scene {
    /** 接收与宿主视口同单位的系统遮挡。只更新读取边距的内容，背景仍可铺满窗口。 */
    pub fn set_safe_area(&mut self, insets: Insets) {
        self.host_insets = Insets::new(insets.left, insets.top, insets.right, insets.bottom);
        if self.update_safe_area() {
            self.layout(self.host_viewport);
        }
    }

    /** 从原始边距计算，避免反复缩放后的累计误差。 */
    fn update_safe_area(&self) -> bool {
        let edges = self.host_insets;
        let scale = self.ui_scale;
        self.resources.safe_area.set(Insets::new(
            edges.left / scale,
            edges.top / scale,
            edges.right / scale,
            edges.bottom / scale,
        ))
    }

    /** 系统文字缩放独立于设备像素密度和整体 UI 比例。 */
    pub fn set_font_scale(&mut self, scale: f32) {
        if scale.is_finite() && scale > 0.0 && self.resources.font_scale.set(scale) {
            self.invalidate_layout();
        }
    }

    /** 宿主已按此密度提供逻辑坐标。仅影响依赖物理像素的资源，不重复缩放几何。 */
    pub fn set_device_scale(&mut self, scale: f32) {
        if scale.is_finite() && scale > 0. && self.device_scale != scale {
            self.device_scale = scale;
            self.resources.pixel_scale.set(self.ui_scale * scale);
        }
    }

    /** 设置独立于屏幕 DPI 的整体比例。窗口、画布和指针共用同一套坐标变换。 */
    pub fn set_ui_scale(&mut self, scale: f32) {
        if !scale.is_finite() || scale <= 0.0 || self.ui_scale == scale {
            return;
        }
        self.cancel();
        self.pending_click = None;
        self.cursor = None;
        self.ui_scale = scale;
        self.update_safe_area();
        self.resources.pixel_scale.set(self.device_scale * scale);
        self.layout(self.host_viewport);
    }

    /** 以宿主坐标设置窗口边界，按界面倍率更新逻辑尺寸并恢复阅读位置。 */
    pub fn layout(&mut self, host: Bounds) {
        self.host_viewport = host;
        if self.suspended {
            return;
        }
        let viewport = Bounds {
            x: host.x / self.ui_scale,
            y: host.y / self.ui_scale,
            width: host.width / self.ui_scale,
            height: host.height / self.ui_scale,
        };
        let reveal_text = viewport.height < self.viewport.height && self.accepts_text();
        let anchors = if viewport.width != self.viewport.width && !self.viewport.is_empty() {
            self.scroll_anchors()
        } else {
            Vec::new()
        };
        if self.viewport != viewport {
            self.layout_invalid = true;
            self.remeasure_all = true;
        }
        self.viewport = viewport;
        self.resources.viewport.set(viewport);
        self.sync_nodes();
        self.measure_if_needed();
        self.restore_scroll_anchors(anchors);
        if reveal_text {
            self.reveal_focus();
        }
    }

    /** 每个已滚动的视口记住靠近上边界的条目，保留换行或分组高度变化前的阅读位置。 */
    fn scroll_anchors(&self) -> Vec<(Vec<String>, f32)> {
        let mut anchors = std::collections::BTreeMap::new();
        self.root.visit_semantics(
            &mut Vec::new(),
            &mut Vec::new(),
            &mut |path, index, _, _, _, _, _| {
                let Some(id) = index else { return };
                let item = self.placements[id];
                let Some(parent) = item.scroll_ancestor else {
                    return;
                };
                let Some(view) = self.placements[parent].scroll_viewport else {
                    return;
                };
                if item.visible.is_empty()
                    || item.bounds.height > view.height
                    || item.bounds.height < 8.0
                {
                    return;
                }
                let offset = item.bounds.y - view.y;
                if offset.abs() > view.height || self.placements[parent].scroll_offset <= 0.0 {
                    return;
                }
                let current = anchors
                    .entry(parent)
                    .or_insert_with(|| (path.to_vec(), offset));
                if offset.abs() < current.1.abs() {
                    *current = (path.to_vec(), offset);
                }
            },
        );
        anchors.into_values().collect()
    }

    /** 按重排后仍存在的锚点修正滚动视口。 */
    fn restore_scroll_anchors(&mut self, anchors: Vec<(Vec<String>, f32)>) {
        let mut changed = false;
        for (path, offset) in anchors {
            let Some(index) = self.root.control_at_path(&path) else {
                continue;
            };
            let item = self.placements[index];
            let Some(parent) = item.scroll_ancestor else {
                continue;
            };
            let Some(view) = self.placements[parent].scroll_viewport else {
                continue;
            };
            let adjustment = offset - (item.bounds.y - view.y);
            if adjustment.abs() >= 0.5 {
                changed |= self.controls.get_mut(parent).scroll(adjustment);
            }
        }
        if changed {
            self.arrange();
        }
    }

    /** 只在目标失效或时钟前进时采样过渡并区分可见刷新。 */
    fn sample_properties(&mut self) {
        if !self.layout_invalid
            && !self.motion_observer.is_dirty()
            && (!self.motion_active || self.motion_time == self.now)
        {
            return;
        }
        let mut active = false;
        let mut redraw = false;
        let changed = self.motion_observer.track_isolated(|| {
            self.root.sample_motion(
                self.now,
                self.resources.settings.get(),
                self.viewport,
                true,
                &mut active,
                &mut redraw,
            )
        });
        self.motion_active = active;
        self.motion_visible = redraw;
        self.motion_time = self.now;
        self.layout_invalid |= changed;
    }

    /** 按实际失效阶段执行测量、边线修正和摆放。 */
    pub(super) fn measure_if_needed(&mut self) {
        self.sample_properties();
        if !self.layout_invalid && !self.layout_observer.is_dirty() {
            if self.placement_observer.is_dirty() {
                self.arrange();
            }
            return;
        }
        /* 容器查询与共享边框都可能改变内容宽度，先稳定几何，再通知控件。 */
        /** 限制宽度依赖在一次布局中的重新声明轮数。 */
        const MAX_WIDTH_UPDATES: usize = 3;
        /** 限制共享边线与内容测量相互修正的轮数。 */
        const MAX_BORDER_UPDATES: usize = 3;
        let mut width_updates = 0;
        let mut border_updates = 0;
        loop {
            self.layout_invalid = false;
            self.resources.width_changed.set(false);
            let remeasure_all = std::mem::take(&mut self.remeasure_all);
            self.layout_observer.track_isolated(|| {
                self.root
                    .measure_frame(self.viewport, &self.controls, remeasure_all);
            });
            if self.resources.width_changed.get() && width_updates < MAX_WIDTH_UPDATES {
                width_updates += 1;
                self.sync_nodes();
                self.sample_properties();
                continue;
            }
            self.max_scroll = self.root.max_scroll();
            self.scroll = self.scroll.clamp(0.0, self.max_scroll);
            self.arrange_geometry();
            /* 收回重复边线后复核贴合关系。若自适应尺寸使两边分开，优先恢复边线。 */
            let allow_merge = border_updates + 1 < MAX_BORDER_UPDATES;
            if border_updates == MAX_BORDER_UPDATES
                || !self.root.resolve_borders(&self.placements, allow_merge)
            {
                break;
            }
            border_updates += 1;
        }
        self.finish_arrangement();
    }

    /** 在不强制全树复测的情况下更新位置和交互范围。 */
    pub(super) fn arrange(&mut self) {
        self.arrange_geometry();
        self.finish_arrangement();
    }

    /** 根据已有测量结果求出滚动范围及实际位置。 */
    fn arrange_geometry(&mut self) {
        self.placement_observer.track_isolated(|| {
            self.root.arrange_frame(
                self.viewport,
                self.scroll,
                &mut self.placements,
                &self.controls,
                &mut self.floating,
            );
        });
    }

    /** 提交摆放结果，处理待定焦点并更新悬停和浮层状态。 */
    fn finish_arrangement(&mut self) {
        self.active_modal = self.floating.iter().rposition(|event| event.is_modal);
        for &index in &self.control_order {
            let bounds = self.placements[index].bounds;
            let record = self.controls.record_mut(index);
            if self.placements[index].visible.is_empty() {
                record.paint.clear();
            }
            if record.bounds != Some(bounds) {
                record.bounds = Some(bounds);
                record.control.layout_changed(bounds);
            }
        }
        self.update_modal_focus();
        let returning = self.resources.pages.returning.take();
        /* 等所有浮层完成摆放后再选焦点。先消费请求序号，滚入视口引起的再次摆放不会重复执行。 */
        if let Some((request, index)) = self
            .control_order
            .iter()
            .copied()
            .map(|i| (self.placements[i].focus_request, i))
            .filter(|(request, _)| *request > self.last_focus_request)
            .max()
        {
            self.last_focus_request = request;
            if self.can_focus(index) {
                self.set_focus(Some(index), true);
                self.reveal(index);
            }
        } else if let Some((path, visible)) = returning
            && self.active_modal.is_none()
            && let Some(index) = self.root.control_at_path(&path)
            && self.can_focus(index)
        {
            self.set_focus(Some(index), visible);
            self.reveal(index);
        }
        self.update_hover();
        self.update_floating_presence();
    }
}
