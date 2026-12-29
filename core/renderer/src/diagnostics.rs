/*! 开发构建的单帧分段计时。仅在检查器打开时启动，不累计历史、命令或界面数据。 */
use crate::{FrameUpdate, RenderPath, Renderer};
use std::time::{Duration, Instant};

/** 在宿主线程上实际等待或执行的阶段。GPU 提交耗时不表示显卡执行时间。 */
#[derive(Clone, Copy)]
pub enum RenderStage {
    /** 从原生窗口取得缓冲区，或从交换链取得图像。 */
    Acquire,
    /** 业务声明、布局和绘制命令准备。 */
    Prepare,
    /** 比较保留帧、处理资源及执行 Skia 命令。 */
    Draw,
    /** 请求驱动提交 GPU 工作。 */
    Submit,
    /** 从离屏 Vulkan 表面读回更新区域。 */
    Readback,
    /** 转换或复制宿主像素。 */
    Copy,
    /** 交给窗口系统的呈现调用。 */
    Present,
}

/** 一轮宿主绘制的开始、分段边界和实际执行过的阶段。 */
pub(super) struct Trace {
    /** 计时从宿主进入绘制开始。 */
    start: Instant,
    /** 上一段结束的时间。 */
    last: Instant,
    /** 跳过的操作不伪装成耗时为零。 */
    elapsed: [Option<Duration>; 7],
}

impl Renderer {
    /** 由宿主响应可见检查器，关闭时不读取时钟。 */
    pub fn start_trace(&mut self, enabled: bool) {
        self.trace = enabled.then(|| {
            let start = Instant::now();
            Trace {
                start,
                last: start,
                elapsed: [None; 7],
            }
        });
    }

    /** 记录从上个边界到本次调用的主机耗时。 */
    pub fn stage(&mut self, stage: RenderStage) {
        if let Some(trace) = &mut self.trace {
            let now = Instant::now();
            let slot = &mut trace.elapsed[stage as usize];
            *slot = Some(slot.unwrap_or_default() + now.duration_since(trace.last));
            trace.last = now;
        }
    }

    /** 返回宿主提交完成时刻及从开始绘制到提交完成的用时，不含后续统计开销。 */
    #[doc(hidden)]
    pub fn submission_timing(&self) -> Option<(Instant, Duration)> {
        let trace = self.trace.as_ref()?;
        Some((trace.last, trace.last.duration_since(trace.start)))
    }

    /** 仅在原生窗口已经成功接收本帧后生成报告。相同帧不会计作另一次 GPU 绘制。 */
    pub fn finish_trace(&mut self, update: FrameUpdate, presentation: &str) -> Option<String> {
        use std::fmt::Write;
        let (_, elapsed) = self.submission_timing()?;
        let trace = self.trace.take()?;
        let result = self.last_render()?.ok()?;
        let backend = match result.path {
            RenderPath::Cpu => "CPU",
            RenderPath::Vulkan => "Vulkan",
        };
        let area = match update {
            FrameUpdate::Full => "Full",
            FrameUpdate::Region { .. } | FrameUpdate::Regions(_) => "Partial",
            FrameUpdate::Unchanged => "Reused",
        };
        let total = elapsed.as_secs_f64() * 1000.;
        let mut text = format!("{backend}  ·  {presentation}\n{area}   {total:.2} ms");
        if let Some(reason) = result.fallback {
            let _ = write!(text, "\nGPU fallback  {reason:?}");
        }
        let labels = [
            "Acquire", "Prepare", "Draw", "Submit", "Readback", "Copy", "Present",
        ];
        for (name, duration) in labels.into_iter().zip(trace.elapsed) {
            if let Some(time) = duration {
                let _ = write!(text, "\n{name}  {:.2} ms", time.as_secs_f64() * 1000.);
            }
        }
        Some(text)
    }
}

/** 核对诊断报告与实际渲染路径一致。 */
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RenderMode, RetainedFrame};

    /** 确保软件绘制及帧复用不会被计为显卡工作。 */
    #[test]
    fn cpu_report_and_reuse_never_claim_gpu_work() {
        let mut renderer = Renderer::with_mode(RenderMode::Cpu);
        let mut frame = RetainedFrame::default();
        for expected in ["Full", "Reused"] {
            renderer.start_trace(true);
            let update = frame.draw(&mut renderer, &[], 4, 4, 1.).unwrap();
            renderer.stage(RenderStage::Present);
            let report = renderer.finish_trace(update, "Window").unwrap();
            assert!(report.contains(expected) && report.contains("CPU"));
            assert!(!report.contains("Submit") && !report.contains("Readback"));
            assert!(renderer.finish_trace(update, "Window").is_none());
        }
    }
}
