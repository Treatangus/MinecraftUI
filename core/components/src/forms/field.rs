/*! 整数离散范围与共享字段。输入框草稿归编辑器，已提交值由字段保存。 */
use minecraftui_runtime::Signal;
use std::ops::RangeInclusive;

/** 显式共享的整数刻度，两个端点都必须是有效步点。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntScale {
    /** 下限与第一个有效刻度。 */
    min: i32,
    /** 最后一个有效刻度。 */
    max: i32,
    /** 每个步进单位。 */
    step: i32,
}

impl IntScale {
    /** 所有编辑器使用相同的闭区间。 */
    pub fn bounds(self) -> RangeInclusive<i32> {
        self.min..=self.max
    }
    /** 相邻有效值之间的步长。 */
    pub fn step_size(self) -> i32 {
        self.step
    }
    /** 固定范围的两个端点都必须可达。 */
    pub fn new(range: RangeInclusive<i32>, step: i32) -> Self {
        let (min, max) = range.into_inner();
        let span = i64::from(max) - i64::from(min);
        assert!(
            step > 0 && span > 0 && span % i64::from(step) == 0,
            "要求正步长和完整范围"
        );
        Self { min, max, step }
    }

    /** 半步时选更高的步点。非有限候选不产生提交。 */
    pub fn normalize(self, candidate: f64) -> Option<i32> {
        if !candidate.is_finite() {
            return None;
        }
        let (min, max, step) = (
            f64::from(self.min),
            f64::from(self.max),
            f64::from(self.step),
        );
        let index = ((candidate.clamp(min, max) - min) / step).round();
        Some((min + index * step) as i32)
    }
    /** 校验默认值。 */
    pub fn includes(self, value: i32) -> bool {
        self.normalize(f64::from(value)) == Some(value)
    }
    /** 先转为浮点，避免极值相减时整数溢出。 */
    fn fraction(self, value: i32) -> f32 {
        let min = f64::from(self.min);
        ((f64::from(value) - min) / (f64::from(self.max) - min)) as f32
    }
}

/** 多个控件显式绑定同一整数范围、步长和已确认值。仅需共享数值时使用普通信号。 */
#[derive(Clone)]
pub struct IntField {
    /** 唯一的已确认数值。 */
    value: Signal<i32>,
    /** 共享的离散范围。 */
    scale: IntScale,
    /** 重置使用的初始数值。 */
    initial: i32,
}

impl IntField {
    /** 用固定配置构造。非法的开发期常量立即报告。 */
    pub fn new(range: RangeInclusive<i32>, step: i32, initial: i32) -> Self {
        let scale = IntScale::new(range, step);
        assert!(scale.includes(initial), "默认值必须在步点上");
        Self {
            value: Signal::new(initial),
            scale,
            initial,
        }
    }
    /** 声明订阅已确认值。 */
    pub fn get(&self) -> i32 {
        self.value.get()
    }
    /** 给仪表或进度条共享的比例。 */
    pub fn fraction(&self) -> f32 {
        self.scale.fraction(self.get())
    }
    /** 输入框和滑块共用一次归一化。 */
    pub fn accept(&self, candidate: f64) -> bool {
        self.scale
            .normalize(candidate)
            .is_some_and(|v| self.value.set(v))
    }
    /** 只有调用者主动恢复时才重置。 */
    pub fn reset(&self) {
        self.value.set(self.initial);
    }
    /** 读取步进规则，不订阅数值变化。 */
    pub fn scale(&self) -> IntScale {
        self.scale
    }

    /** 同一字段重新声明时保留当前拖动。 */
    pub(crate) fn same_source(&self, other: &Self) -> bool {
        self.value.same_source(&other.value)
    }
}
