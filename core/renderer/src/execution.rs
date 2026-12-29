/*! 同一份 Skia 命令的执行选择、失败分类与资源生命周期。 */
use crate::{FrameUpdate, Renderer, vulkan::VulkanDevice};
use skia_safe::{AlphaType, ColorSpace, ColorType, ImageInfo, surfaces};
use std::{error::Error, fmt, sync::Arc};

/** 每个窗口独立选择执行方式，强制 GPU 时失败由宿主处理。 */
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderMode {
    /** 优先尝试 Vulkan，初始化失败或有限恢复后仍失败时改用 CPU。 */
    #[default]
    Auto,
    /** 只在 CPU 上执行绘制，无需初始化 Vulkan。 */
    Cpu,
    /** 要求 Vulkan 成功完成绘制，失败时返回具体阶段的错误。 */
    Gpu,
}

impl RenderMode {
    /** 允许诊断构建指定 MINECRAFTUI_RENDERER，应用显式设置的值优先。 */
    pub fn from_env() -> Self {
        match std::env::var("MINECRAFTUI_RENDERER").as_deref() {
            Ok("cpu") => Self::Cpu,
            Ok("gpu" | "vulkan") => Self::Gpu,
            _ => Self::Auto,
        }
    }
}

/** 窗口的提交方式。指定交换链时若表面不支持直呈，仍可通过宿主缓冲区提交。 */
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentationMode {
    /** Windows 优先交换链，Android 采用宿主选择，其他平台采用宿主缓冲区。 */
    #[default]
    Auto,
    /** 复用保留帧并复制到宿主缓冲区。Vulkan 在离屏目标绘制后读回像素。 */
    Buffered,
    /** 优先直接在 Vulkan 交换链上绘制并呈现，省去像素回读与复制。 */
    Swapchain,
}

impl PresentationMode {
    /** 读取 MINECRAFTUI_PRESENTATION，未指定或无法识别时沿用平台默认值。 */
    pub fn from_env() -> Self {
        match std::env::var("MINECRAFTUI_PRESENTATION").as_deref() {
            Ok("buffer") => Self::Buffered,
            Ok("swapchain") => Self::Swapchain,
            _ => Self::Auto,
        }
    }

    /** 结合宿主默认选项决定是否尝试直呈。明确要求 CPU 时始终跳过 Vulkan。 */
    pub fn prefers_swapchain(self, mode: RenderMode, platform_default: bool) -> bool {
        mode != RenderMode::Cpu
            && match self {
                Self::Auto => platform_default,
                Self::Buffered => false,
                Self::Swapchain => true,
            }
    }
}

/** 实际完成该帧绘制的路径。 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderPath {
    /** 本帧由 Skia 的 CPU 光栅表面完成。 */
    Cpu,
    /** 本帧由 Skia 在 Vulkan 目标上执行，可由宿主读回或通过交换链呈现。 */
    Vulkan,
}

/** 加载、创建设备、分配目标和读回各阶段独立诊断。 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuError {
    /** 无法装入 Vulkan 运行库。 */
    Loader,
    /** 运行库版本无法满足设备创建要求。 */
    Version,
    /** 无法创建 Vulkan 实例。 */
    Instance,
    /** 没有符合要求且具备图形队列的设备。 */
    NoAdapter,
    /** 无法创建逻辑设备或取得所需队列。 */
    Device,
    /** 无法建立 Skia 的 Vulkan 绘制上下文。 */
    Context,
    /** 无法为当前像素规格建立绘制目标。 */
    Target,
    /** 绘制设备已丢失，需要重新创建。 */
    Lost,
    /** 无法把已绘制的设备像素读回宿主缓冲区。 */
    Readback,
}

/** 帧无效时不触碰宿主缓冲，强制 GPU 失败也不会静默切换执行方式。 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderError {
    /** 宽高、缩放、行跨度或可用字节数不符合要求。 */
    InvalidBuffer,
    /** 无法以目标缓冲区建立 CPU 光栅表面。 */
    CpuSurface,
    /** 强制 GPU 模式下的分阶段设备错误。 */
    Gpu(/** 执行 Vulkan 路径时失败的阶段。 */ GpuError),
}

impl fmt::Display for RenderError {
    /** 输出失败的执行阶段，便于宿主记录和诊断。 */
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBuffer => {
                output.write_str("invalid frame dimensions, stride, scale or byte budget")
            }
            Self::CpuSurface => output.write_str("Skia could not wrap the RGBA buffer"),
            Self::Gpu(error) => write!(output, "Skia Vulkan failed at {error:?}"),
        }
    }
}
impl Error for RenderError {}

/** 窗口可检查实际路径、局部绘制是否扩大以及自动回退的原因。 */
#[derive(Debug, Clone, Copy)]
pub struct RenderReport {
    /** 最终完成绘制的真实执行路径。 */
    pub path: RenderPath,
    /** 后端实际更新的像素范围，可能因目标变化扩大为整帧。 */
    pub update: FrameUpdate,
    /** 自动模式回退 CPU 时记录的 Vulkan 失败原因。 */
    pub fallback: Option<GpuError>,
}

/** 将基于行跨度的字节校验和 Skia 格式约束集中在一处。 */
pub(super) struct FrameTarget<'a> {
    /** 经过尺寸和颜色格式校验的目标图像信息。 */
    pub info: ImageInfo,
    /** 当前绘制期间可独占写入的宿主字节。 */
    pub pixels: &'a mut [u8],
    /** 相邻像素行起点之间的实际字节数。 */
    pub row_bytes: usize,
    /** 准备执行的像素更新范围。 */
    pub update: FrameUpdate,
    /** 可选的保留帧身份，防止跨窗口沿用设备上的旧像素。 */
    pub owner: Option<&'a Arc<()>>,
}

impl<'a> FrameTarget<'a> {
    /** 核验尺寸、跨度和内存预算后借用帧缓冲区。 */
    pub(super) fn new(
        pixels: &'a mut [u8],
        width: usize,
        height: usize,
        row_bytes: usize,
        update: FrameUpdate,
        owner: Option<&'a Arc<()>>,
    ) -> Result<Self, RenderError> {
        let invalid = RenderError::InvalidBuffer;
        let minimum_row = width.checked_mul(4).ok_or(invalid)?;
        let bytes = row_bytes.checked_mul(height).ok_or(invalid)?;
        if width == 0
            || height == 0
            || row_bytes < minimum_row
            || !row_bytes.is_multiple_of(4)
            || bytes > pixels.len()
            || bytes > crate::MAX_FRAME_BYTES
        {
            return Err(invalid);
        }
        let info = ImageInfo::new(
            (width as i32, height as i32),
            ColorType::RGBA8888,
            AlphaType::Premul,
            ColorSpace::new_srgb(),
        );
        Ok(Self {
            info,
            pixels,
            row_bytes,
            update,
            owner,
        })
    }
}

/** 自动模式的设备故障只在该渲染器内生效，其他窗口不受影响。 */
#[derive(Default)]
pub(super) struct Execution {
    /** 宿主要求使用的执行策略。 */
    pub mode: RenderMode,
    /** 按需创建并跨帧复用的 Vulkan 设备。 */
    pub device: Option<VulkanDevice>,
    /** 上次不能恢复的设备错误，防止每帧重复探测。 */
    failed: Option<GpuError>,
    /** 最近一次绘制尝试的结果，包括失败阶段。 */
    pub last: Option<Result<RenderReport, RenderError>>,
}

impl Renderer {
    /** 指定执行模式，可用于测试以及要求特定后端的宿主。 */
    pub fn with_mode(mode: RenderMode) -> Self {
        let mut renderer = Self::new();
        renderer.execution.mode = mode;
        renderer
    }

    /** 读取宿主指定的执行策略，实际完成路径以渲染报告为准。 */
    pub fn mode(&self) -> RenderMode {
        self.execution.mode
    }
    /** 读取最近一次绘制结果，首次执行前为空。 */
    pub fn last_render(&self) -> Option<Result<RenderReport, RenderError>> {
        self.execution.last
    }

    /** 返回当前 Vulkan 设备名称及其 API 版本。是否实际绘制请同时检查 last_render。 */
    pub fn vulkan_adapter(&self) -> Option<&str> {
        self.execution
            .device
            .as_ref()
            .map(|device| device.adapter.as_str())
    }

    /** 显式恢复设备探测，通常仅在宿主确认设备环境变化时调用。 */
    pub fn reset_device(&mut self) {
        self.execution.device = None;
        self.execution.failed = None;
    }

    /** 绘制到不保证保存上一帧内容的外部 RGBA8 缓冲区。 */
    pub fn try_draw(
        &mut self,
        list: &[minecraftui_runtime::Command],
        pixels: &mut [u8],
        width: usize,
        height: usize,
        row_bytes: usize,
        scale: f32,
    ) -> Result<RenderReport, RenderError> {
        let frame = FrameTarget::new(pixels, width, height, row_bytes, FrameUpdate::Full, None);
        self.draw_frame(list, frame, scale)
    }

    /** 执行已校验的绘制任务，并记录包含缓冲校验失败在内的最终结果。 */
    pub(super) fn draw_frame(
        &mut self,
        list: &[minecraftui_runtime::Command],
        frame: Result<FrameTarget<'_>, RenderError>,
        scale: f32,
    ) -> Result<RenderReport, RenderError> {
        let result = frame.and_then(|mut target| self.execute(list, &mut target, scale));
        self.execution.last = Some(result);
        result
    }

    /** 在所选执行策略下提交命令，设备丢失时最多立即重建一次。 */
    fn execute(
        &mut self,
        list: &[minecraftui_runtime::Command],
        frame: &mut FrameTarget<'_>,
        scale: f32,
    ) -> Result<RenderReport, RenderError> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(RenderError::InvalidBuffer);
        }
        self.cache.purge_dead();
        if self.execution.mode != RenderMode::Cpu && self.execution.failed.is_none() {
            /* 只有真正丢失设备才重建一次。启动失败及持续故障不会在每帧重复探测。 */
            for attempt in 0..=1 {
                let result = self
                    .execution
                    .device
                    .take()
                    .map(Ok)
                    .unwrap_or_else(|| VulkanDevice::open(self.cache_stats().budget.gpu))
                    .and_then(|mut device| {
                        let update = device.draw(frame, self, list, scale)?;
                        self.execution.device = Some(device);
                        Ok(update)
                    });
                match result {
                    Ok(update) => {
                        return Ok(RenderReport {
                            path: RenderPath::Vulkan,
                            update,
                            fallback: None,
                        });
                    }
                    Err(GpuError::Lost) if attempt == 0 => continue,
                    Err(error) => {
                        self.execution.failed = Some(error);
                        /* 读回失败可能部分写入，回退必须完整重绘。 */
                        frame.update = FrameUpdate::Full;
                        break;
                    }
                }
            }
        }
        if self.execution.mode == RenderMode::Gpu
            && let Some(error) = self.execution.failed
        {
            return Err(RenderError::Gpu(error));
        }
        let mut surface = surfaces::wrap_pixels(&frame.info, frame.pixels, frame.row_bytes, None)
            .ok_or(RenderError::CpuSurface)?;
        self.paint_commands(list, surface.canvas(), scale, frame.update);
        #[cfg(feature = "inspector")]
        self.stage(crate::RenderStage::Draw);
        Ok(RenderReport {
            path: RenderPath::Cpu,
            update: frame.update,
            fallback: self.execution.failed,
        })
    }
}

/** 检查平台选项、显式覆盖及渲染失败恢复规则。 */
#[cfg(test)]
mod tests {
    use super::*;

    /** 呈现偏好只在可使用 Vulkan 的窗口生效，显式选择优先于平台默认。 */
    #[test]
    fn presentation_respects_cpu_and_window_preferences() {
        for default in [false, true] {
            for mode in [RenderMode::Auto, RenderMode::Gpu] {
                assert_eq!(
                    PresentationMode::default().prefers_swapchain(mode, default),
                    default
                );
                assert!(!PresentationMode::Buffered.prefers_swapchain(mode, default));
                assert!(PresentationMode::Swapchain.prefers_swapchain(mode, default));
            }
            for presentation in [
                PresentationMode::Auto,
                PresentationMode::Buffered,
                PresentationMode::Swapchain,
            ] {
                assert!(!presentation.prefers_swapchain(RenderMode::Cpu, default));
            }
        }
    }

    /** 模拟设备丢失，核验强制 GPU 和自动模式各自的处理路径。 */
    #[test]
    fn lost_device_fails_closed_in_forced_mode_and_falls_back_in_auto() {
        let mut pixels = [0; 16];
        let mut renderer = Renderer::with_mode(RenderMode::Gpu);
        renderer.execution.failed = Some(GpuError::Lost);
        assert_eq!(
            renderer
                .try_draw(&[], &mut pixels, 2, 2, 8, 1.)
                .unwrap_err(),
            RenderError::Gpu(GpuError::Lost)
        );
        assert_eq!(pixels, [0; 16]);
        renderer.execution.mode = RenderMode::Auto;
        let report = renderer.try_draw(&[], &mut pixels, 2, 2, 8, 1.).unwrap();
        assert_eq!(report.path, RenderPath::Cpu);
        assert_eq!(report.fallback, Some(GpuError::Lost));
        assert_eq!(pixels[3], 255);
        renderer.reset_device();
        assert!(renderer.execution.failed.is_none());
    }
}
