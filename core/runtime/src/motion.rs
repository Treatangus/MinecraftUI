/*! 显式属性过渡。每个挂载实例持有自己的时间线，布局和输入共用同一采样。 */
use crate::{Binding, InteractionSettings};

/** 通用缓动曲线，输入输出均为 0 到 1 的进度。 */
#[derive(Clone, Copy, Debug)]
pub enum Easing {
    /** 匀速。 */
    Linear,
    /** 快速起步，在终点减速。 */
    EaseOut,
    /** 首尾平滑，适合展开和收起。 */
    Smooth,
    /** 应用自定义的归一化曲线。 */
    Custom(/** 接收归一化时间进度的自定义函数。 */ fn(f32) -> f32),
}

impl Easing {
    /** 将线性时间进度映射到当前缓动曲线上的值。 */
    fn sample(self, progress: f32) -> f32 {
        let value = match self {
            Self::Linear => progress,
            Self::EaseOut => 1. - (1. - progress).powi(2),
            Self::Smooth => progress * progress * (3. - 2. * progress),
            Self::Custom(ease) => ease(progress),
        };
        if value.is_finite() {
            value.clamp(0., 1.)
        } else {
            progress
        }
    }
}

/** 一次属性过渡的时长和缓动。时长按毫秒计算。 */
#[derive(Clone, Copy, Debug)]
pub struct MotionSpec {
    /** 未应用用户倍率前的动画时长，单位为毫秒。 */
    pub duration_ms: u64,
    /** 从起始值过渡到目标值所用的曲线。 */
    pub easing: Easing,
}

impl MotionSpec {
    /** 零时长直接显示目标值。 */
    pub const fn new(duration_ms: u64, easing: Easing) -> Self {
        Self {
            duration_ms,
            easing,
        }
    }
}

/** 从最后实际显示值开始的单段动画。 */
#[derive(Clone, Copy, Default)]
pub(crate) struct Tween {
    /** 当前过渡的起始显示值。 */
    start: f32,
    /** 当前过渡的目标值。 */
    target: f32,
    /** 最近一次采样得到的显示值。 */
    value: f32,
    /** 开始当前过渡的窗口时刻，单位为毫秒。 */
    since: u64,
    /** 本段过渡采用的实际时长。倍率改变时从当前显示值平滑接续。 */
    duration_ms: f64,
}

impl Tween {
    /** 创建已经到达初始值的过渡记录。 */
    pub(crate) fn initial(value: f32, now: u64) -> Self {
        Self {
            start: value,
            target: value,
            value,
            since: now,
            duration_ms: 0.,
        }
    }

    /** 对给定时刻进行只读采样，绘制和按压反向共用同一条曲线。 */
    pub(crate) fn value_at(&self, time: u64, easing: Easing) -> f32 {
        let elapsed = time.saturating_sub(self.since) as f64;
        if elapsed >= self.duration_ms || self.start == self.target {
            return self.target;
        }
        let progress = easing.sample((elapsed / self.duration_ms) as f32);
        self.start + (self.target - self.start) * progress
    }

    /** 输入时钟可先于下一帧推进。先按旧曲线取得显示值，再更新按压目标。 */
    pub(crate) fn advance(
        &mut self,
        target: Option<f32>,
        spec: MotionSpec,
        time: u64,
        settings: InteractionSettings,
    ) -> bool {
        if target.is_some_and(|next| next != self.target) {
            self.value = self.value_at(time, spec.easing);
        }
        self.sample(target.unwrap_or(self.target), spec, time, settings)
    }

    /** 关闭动效时直接落到目标并结束时间线，重新开启不会回放已经结束的动作。 */
    fn sample(
        &mut self,
        target: f32,
        spec: MotionSpec,
        time: u64,
        settings: InteractionSettings,
    ) -> bool {
        let duration = spec.duration_ms as f64 * f64::from(settings.animation_scale);
        if !settings.animations_enabled || duration <= 0. || !duration.is_finite() {
            *self = Self::initial(target, time);
            return false;
        }
        if self.target != target || self.duration_ms != duration {
            self.start = self.value;
            self.target = target;
            self.since = time;
            self.duration_ms = duration;
        }
        self.value = self.value_at(time, spec.easing);
        self.start != self.target && (time.saturating_sub(self.since) as f64) < duration
    }
}

/** 绑定的目标值与其过渡配置。声明更新时保留同一属性的时间线。 */
pub struct AnimatedValue {
    /** 提供期望值的响应式来源。 */
    target: Binding<f32>,
    /** 时长和缓动曲线。 */
    spec: MotionSpec,
    /** 跨帧保存的过渡进度。 */
    tween: Option<Tween>,
}

impl AnimatedValue {
    /** 初次出现直接取目标值，后续变化才进行插值。 */
    pub fn new(target: Binding<f32>, spec: MotionSpec) -> Self {
        Self {
            target,
            spec,
            tween: None,
        }
    }

    /** 读取当前已采样的显示值。 */
    pub(crate) fn value(&self) -> f32 {
        self.tween
            .map_or_else(|| self.target.get(), |tween| tween.value)
    }

    /** 按时钟更新显示值并报告变化和后续帧需求。 */
    fn sample(&mut self, time: u64, settings: InteractionSettings, limit: f32) -> (bool, bool) {
        let target = self.target.get();
        let target = if target.is_finite() {
            target.clamp(0., limit)
        } else {
            0.
        };
        let tween = self
            .tween
            .get_or_insert_with(|| Tween::initial(target, time));
        let previous = tween.value;
        let active = tween.sample(target, self.spec, time, settings);
        (previous != tween.value, active)
    }
}

/** 仅保存调用者明确指定的属性。普通节点不分配时间线。 */
#[derive(Default)]
pub struct PropertyMotion {
    /** 影响布局宽度的过渡。 */
    pub width: Option<AnimatedValue>,
    /** 影响布局高度的过渡。 */
    pub height: Option<AnimatedValue>,
    /** 影响子树透明度的过渡。 */
    pub opacity: Option<AnimatedValue>,
    /** 折叠和展开之间的可见比例。 */
    pub expansion: Option<AnimatedValue>,
}

impl PropertyMotion {
    /** 在重声明时延续仍有对应目标的过渡状态。 */
    pub(crate) fn preserve(&mut self, previous: &Self) {
        for (next, old) in [
            (&mut self.width, &previous.width),
            (&mut self.height, &previous.height),
            (&mut self.opacity, &previous.opacity),
            (&mut self.expansion, &previous.expansion),
        ] {
            if let (Some(next), Some(old)) = (next, old) {
                next.tween = old.tween;
            }
        }
    }

    /** 返回几何是否改变，以及是否仍有未结束的过渡。 */
    pub(crate) fn sample(
        &mut self,
        time: u64,
        settings: InteractionSettings,
        layout: &mut crate::Layout,
    ) -> (bool, bool) {
        let mut active = false;
        let mut geometry = false;
        for (property, dimension) in [(&mut self.width, true), (&mut self.height, false)] {
            if let Some(property) = property {
                let (changed, running) = property.sample(time, settings, f32::MAX);
                if dimension {
                    *layout = layout.with_width(property.value())
                } else {
                    *layout = layout.with_height(property.value())
                }
                geometry |= changed;
                active |= running;
            }
        }
        if let Some(expansion) = &mut self.expansion {
            let (changed, running) = expansion.sample(time, settings, 1.);
            geometry |= changed;
            active |= running;
        }
        if let Some(opacity) = &mut self.opacity {
            active |= opacity.sample(time, settings, 1.).1;
        }
        (geometry, active)
    }

    /** 判断展开比例是否已收缩到无需占位。 */
    pub(crate) fn collapsed(&self) -> bool {
        self.expansion
            .as_ref()
            .and_then(|value| value.tween)
            .is_some_and(|tween| tween.value <= 0. && tween.target <= 0.)
    }
}
