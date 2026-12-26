/*! 可选的 Android 交换链。直接把取得的图像作为 Skia 绘制目标，不在同一表面并用 CPU 锁。 */
use super::{GpuError, VulkanDevice};
use crate::{FrameUpdate, RenderPath, RenderReport, Renderer};
use ash::{
    khr,
    vk::{self, Handle},
};
use minecraftui_core::Command;
use skia_safe::{ColorSpace, ColorType, gpu};
use std::{ffi::c_void, ptr::NonNull};

/** 直接呈现失败时保留具体阶段，供宿主决定重建或退回保留帧。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentError {
    /** 设备或图形环境初始化失败。 */
    Device(/** 设备失败阶段。 */ GpuError),
    /** 当前表面没有可安全使用的大小、格式、方向或使用方式。 */
    Unsupported,
    /** 交换链、图像或同步对象创建失败。 */
    Create,
    /** 等待可用图像超时，可以稍后重试。 */
    Busy,
    /** 窗口改变，原来的交换链不再可用。 */
    OutOfDate,
    /** 原生窗口已经丢失。 */
    SurfaceLost,
    /** 设备丢失，需要完全释放并重建。 */
    DeviceLost,
    /** 获取图像或等待获取完成失败。 */
    Acquire,
    /** Skia 无法包装交换链图像。 */
    Target,
    /** Skia 绘制或完成信号提交失败。 */
    Submit,
    /** 系统未接受本次队列呈现。 */
    Present,
}

/** 将需要专门恢复的驱动结果与普通的阶段错误区分开。 */
fn failure(error: vk::Result, step: PresentError) -> PresentError {
    match error {
        vk::Result::NOT_READY | vk::Result::TIMEOUT => PresentError::Busy,
        vk::Result::ERROR_SURFACE_LOST_KHR => PresentError::SurfaceLost,
        vk::Result::ERROR_OUT_OF_DATE_KHR => PresentError::OutOfDate,
        vk::Result::ERROR_DEVICE_LOST => PresentError::DeviceLost,
        _ => step,
    }
}

/** 只能从已校验的原生窗口入口创建，生存期由持有窗口引用的宿主保证。 */
pub(super) struct WindowHandle(/** 当前 Android 原生表面。 */ NonNull<c_void>);

/** 设备选择之前创建表面，选择成功后才创建交换链。 */
pub(super) struct WindowSurface {
    /** 设备销毁前释放与本表面关联的图像和同步对象。 */
    chain: Option<Chain>,
    /** 当前实例的窗口扩展函数。 */
    api: khr::surface::Instance,
    /** 原生窗口对应的 Vulkan 表面。 */
    handle: vk::SurfaceKHR,
    /** 与 Skia 上下文相同的设备及队列族。 */
    selected: Option<(vk::PhysicalDevice, u32)>,
}

impl WindowSurface {
    /** 按 Android 窗口引用创建表面，不获取软件缓冲锁。 */
    pub(super) fn new(
        entry: &ash::Entry,
        instance: &ash::Instance,
        window: WindowHandle,
    ) -> Result<Self, GpuError> {
        let api = khr::surface::Instance::new(entry, instance);
        let android = khr::android_surface::Instance::new(entry, instance);
        let spec = vk::AndroidSurfaceCreateInfoKHR::default().window(window.0.as_ptr().cast());
        /* SAFETY: 入口只接收宿主持有的有效 ANativeWindow，实例已经启用两个窗口扩展。 */
        let handle =
            unsafe { android.create_android_surface(&spec, None) }.map_err(|_| GpuError::Target)?;
        Ok(Self {
            chain: None,
            api,
            handle,
            selected: None,
        })
    }

    /** 当前图形队列必须同时支持该表面的呈现。 */
    pub(super) fn supports(&self, physical: vk::PhysicalDevice, family: u32) -> bool {
        /* SAFETY: 设备和队列族来自本实例的枚举结果。 */
        unsafe {
            self.api
                .get_physical_device_surface_support(physical, family, self.handle)
        }
        .unwrap_or(false)
    }

    /** 保留真正成功建立 Skia 上下文的设备信息。 */
    pub(super) fn select(&mut self, physical: vk::PhysicalDevice, family: u32) {
        self.selected = Some((physical, family));
    }
}

impl Drop for WindowSurface {
    /** Handles 已经等待设备空闲，按交换链、表面、设备、实例的次序释放。 */
    fn drop(&mut self) {
        drop(self.chain.take());
        /* SAFETY: 表面仅由本结构持有，所属的实例此时仍然有效。 */
        unsafe { self.api.destroy_surface(self.handle, None) };
    }
}

/** 已取得的交换链图像及专用呈现信号。再次取得同一图像后才能复用其信号。 */
struct Image {
    /** 图像由交换链管理，不单独销毁。 */
    handle: vk::Image,
    /** 已提交绘制且允许窗口系统读取本图像的信号。 */
    ready: vk::Semaphore,
}

/** 当前表面的设备资源。初始化过程中任何一步失败都回收已创建的对象。 */
struct Chain {
    /** 设备函数表，设备所有权仍属于 Handles。 */
    device: ash::Device,
    /** 当前设备的交换链扩展函数。 */
    api: khr::swapchain::Device,
    /** 原生交换链句柄。 */
    handle: vk::SwapchainKHR,
    /** 与 Skia 一致的图形和呈现队列。 */
    queue: vk::Queue,
    /** 取得下一幅图像的完成栅栏，重置后复用。 */
    acquired: vk::Fence,
    /** 顺序与 Vulkan 返回的图像索引一致。 */
    images: Vec<Image>,
    /** 本次交换链的物理像素大小。 */
    size: (u32, u32),
    /** 设备确认支持的图像用途。 */
    usage: vk::ImageUsageFlags,
    /** 明确要求线性存储的 RGBA 或 BGRA 通道顺序。 */
    format: vk::Format,
}

/** 根据表面的最小量和可选上限请求一幅额外缓冲。 */
fn image_count(min: u32, max: u32) -> u32 {
    min.saturating_add(1)
        .min(if max == 0 { u32::MAX } else { max })
}

/** 支持常规 sRGB 显示，避免在已经编码的颜色上额外进行一次伽马转换。 */
fn format_for(formats: &[vk::SurfaceFormatKHR]) -> Option<vk::Format> {
    [vk::Format::R8G8B8A8_UNORM, vk::Format::B8G8R8A8_UNORM]
        .into_iter()
        .find(|format| {
            formats.iter().any(|item| {
                item.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
                    && (item.format == *format || item.format == vk::Format::UNDEFINED)
            })
        })
}

impl Chain {
    /** 只选择与当前窗口大小、方向和 Skia 目标匹配的 FIFO 交换链。 */
    fn new(
        instance: &ash::Instance,
        device: &ash::Device,
        surface: &WindowSurface,
        size: (u32, u32),
    ) -> Result<Self, PresentError> {
        let (physical, family) = surface.selected.ok_or(PresentError::Unsupported)?;
        /* SAFETY: 在设备和表面均保活时查询能力，队列族在选卡时已验证。 */
        let (caps, formats, queue) = unsafe {
            let capabilities = surface
                .api
                .get_physical_device_surface_capabilities(physical, surface.handle)
                .map_err(|e| failure(e, PresentError::Unsupported))?;
            let formats = surface
                .api
                .get_physical_device_surface_formats(physical, surface.handle)
                .map_err(|e| failure(e, PresentError::Unsupported))?;
            (capabilities, formats, device.get_device_queue(family, 0))
        };
        let format = format_for(&formats).ok_or(PresentError::Unsupported)?;
        let extent = vk::Extent2D {
            width: size.0,
            height: size.1,
        };
        let required = vk::ImageUsageFlags::COLOR_ATTACHMENT
            | vk::ImageUsageFlags::TRANSFER_SRC
            | vk::ImageUsageFlags::TRANSFER_DST;
        let usage = required | (caps.supported_usage_flags & vk::ImageUsageFlags::INPUT_ATTACHMENT);
        if extent.width == 0
            || extent.height == 0
            || extent.width < caps.min_image_extent.width
            || extent.width > caps.max_image_extent.width
            || extent.height < caps.min_image_extent.height
            || extent.height > caps.max_image_extent.height
            || (caps.current_extent.width != u32::MAX && caps.current_extent != extent)
            || !caps
                .supported_transforms
                .contains(vk::SurfaceTransformFlagsKHR::IDENTITY)
            || !caps.supported_usage_flags.contains(required)
            || u64::from(size.0) * u64::from(size.1) > crate::MAX_FRAME_BYTES as u64 / 4
        {
            return Err(PresentError::Unsupported);
        }
        let alpha = [
            vk::CompositeAlphaFlagsKHR::OPAQUE,
            vk::CompositeAlphaFlagsKHR::INHERIT,
        ]
        .into_iter()
        .find(|mode| caps.supported_composite_alpha.contains(*mode))
        .ok_or(PresentError::Unsupported)?;
        let spec = vk::SwapchainCreateInfoKHR::default()
            .surface(surface.handle)
            .min_image_count(image_count(caps.min_image_count, caps.max_image_count))
            .image_format(format)
            .image_color_space(vk::ColorSpaceKHR::SRGB_NONLINEAR)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(usage)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(vk::SurfaceTransformFlagsKHR::IDENTITY)
            .composite_alpha(alpha)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true);
        let api = khr::swapchain::Device::new(instance, device);
        /* SAFETY: 交换链只在通过窗口能力校验后创建，尚未交给队列，初始化失败可立即释放。 */
        unsafe {
            let handle = api
                .create_swapchain(&spec, None)
                .map_err(|e| failure(e, PresentError::Create))?;
            let mut chain = Self {
                device: device.clone(),
                api,
                handle,
                queue,
                size,
                usage,
                format,
                acquired: vk::Fence::null(),
                images: Vec::new(),
            };
            chain.acquired = device
                .create_fence(&vk::FenceCreateInfo::default(), None)
                .map_err(|e| failure(e, PresentError::Create))?;
            let images = chain
                .api
                .get_swapchain_images(handle)
                .map_err(|e| failure(e, PresentError::Create))?;
            if images.is_empty() {
                return Err(PresentError::Create);
            }
            for handle in images {
                let ready = device
                    .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
                    .map_err(|e| failure(e, PresentError::Create))?;
                chain.images.push(Image { handle, ready });
            }
            Ok(chain)
        }
    }

    /** 最多等待 50 毫秒获取下一张图像；成功后等待获取栅栏才允许访问或复用同步对象。 */
    fn acquire(&self) -> Result<u32, PresentError> {
        /* SAFETY: 单线程单次获取。任何未完成的失败路径均由宿主整体销毁，不复用未复位的栅栏。 */
        unsafe {
            let (index, _) = self
                .api
                .acquire_next_image(
                    self.handle,
                    50_000_000,
                    vk::Semaphore::null(),
                    self.acquired,
                )
                .map_err(|e| failure(e, PresentError::Acquire))?;
            self.device
                .wait_for_fences(&[self.acquired], true, u64::MAX)
                .map_err(|e| failure(e, PresentError::Acquire))?;
            self.device
                .reset_fences(&[self.acquired])
                .map_err(|e| failure(e, PresentError::Acquire))?;
            Ok(index)
        }
    }

    /** 借用图像直至本帧提交。每次完整清屏和重画，无须假设队列返回的是上一帧的缓冲区。 */
    fn wrap(
        &self,
        index: u32,
        context: &mut gpu::DirectContext,
    ) -> Result<skia_safe::Surface, PresentError> {
        let image = &self.images[index as usize];
        let (format, color) = if self.format == vk::Format::R8G8B8A8_UNORM {
            (gpu::vk::Format::R8G8B8A8_UNORM, ColorType::RGBA8888)
        } else {
            (gpu::vk::Format::B8G8R8A8_UNORM, ColorType::BGRA8888)
        };
        /* SAFETY: 交换链持有图像及其内存，Skia 只借用，当前图像已通过获取栅栏。 */
        let mut info = unsafe {
            gpu::vk::ImageInfo::new(
                image.handle.as_raw() as _,
                gpu::vk::Alloc::default(),
                gpu::vk::ImageTiling::OPTIMAL,
                gpu::vk::ImageLayout::UNDEFINED,
                format,
                1,
                None,
                None,
                None,
                gpu::vk::SharingMode::EXCLUSIVE,
            )
        };
        info.image_usage_flags = self.usage.as_raw();
        let target =
            gpu::backend_render_targets::make_vk((self.size.0 as i32, self.size.1 as i32), &info);
        gpu::surfaces::wrap_backend_render_target(
            context,
            &target,
            gpu::SurfaceOrigin::TopLeft,
            color,
            ColorSpace::new_srgb(),
            None,
        )
        .ok_or(PresentError::Target)
    }

    /** 使用同一队列上的后续提交发出完成信号。呈现只等待本次取得图像对应的二值信号。 */
    fn present(&self, index: u32) -> Result<(), PresentError> {
        let ready = [self.images[index as usize].ready];
        let chains = [self.handle];
        let indices = [index];
        let signal = vk::SubmitInfo::default().signal_semaphores(&ready);
        let present = vk::PresentInfoKHR::default()
            .wait_semaphores(&ready)
            .swapchains(&chains)
            .image_indices(&indices);
        /* SAFETY: Skia 已将呈现布局转换提交到同一图形队列。队列调用均在窗口线程串行执行。 */
        unsafe {
            self.device
                .queue_submit(self.queue, &[signal], vk::Fence::null())
                .map_err(|e| failure(e, PresentError::Submit))?;
            self.api
                .queue_present(self.queue, &present)
                .map_err(|e| failure(e, PresentError::Present))?;
        }
        Ok(())
    }
}

impl Drop for Chain {
    /** 完整初始化后由 Handles 等待队列空闲，部分初始化时还没有提交工作。 */
    fn drop(&mut self) {
        /* SAFETY: 同步对象和交换链只由这里回收，图像随交换链统一释放。 */
        unsafe {
            for image in &self.images {
                self.device.destroy_semaphore(image.ready, None);
            }
            if self.acquired != vk::Fence::null() {
                self.device.destroy_fence(self.acquired, None);
            }
            self.api.destroy_swapchain(self.handle, None);
        }
    }
}

/** 一个 Android 原生窗口独占的直接呈现器，必须在其表面释放前销毁。 */
pub struct AndroidSwapchain {
    /** 持有 Skia 上下文、队列、表面和交换链。 */
    gpu: VulkanDevice,
}

impl AndroidSwapchain {
    /** 仅供已取得窗口引用的宿主使用。

    # Safety
    `window` 必须是有效的 ANativeWindow，且在当前线程独占并保持有效直至本对象释放。
    */
    pub unsafe fn open(
        window: NonNull<c_void>,
        size: (u32, u32),
        renderer: &Renderer,
    ) -> Result<Self, PresentError> {
        let mut gpu = VulkanDevice::create(
            renderer.cache_stats().budget.gpu,
            Some(WindowHandle(window)),
        )
        .map_err(PresentError::Device)?;
        let handles = &mut gpu._handles;
        let surface = handles.surface.as_mut().ok_or(PresentError::Unsupported)?;
        let device = handles.device.as_ref().ok_or(PresentError::Unsupported)?;
        surface.chain = Some(Chain::new(&handles.instance, device, surface, size)?);
        Ok(Self { gpu })
    }

    /** 实际创建交换链的设备名称，仅用于诊断。 */
    pub fn adapter(&self) -> &str {
        &self.gpu.adapter
    }

    /** 直接录制并呈现整幅窗口。返回成功才表示 vkQueuePresentKHR 已接受本帧。
    仅在获取图像时返回的 `Busy` 可以重试。其余失败后应销毁本对象，释放可能已获取的图像。 */
    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        commands: &[Command],
        scale: f32,
    ) -> Result<(), PresentError> {
        if !scale.is_finite() || scale <= 0. {
            return Err(PresentError::Unsupported);
        }
        let chain = self
            .gpu
            ._handles
            .surface
            .as_ref()
            .and_then(|s| s.chain.as_ref())
            .ok_or(PresentError::Unsupported)?;
        let index = chain.acquire()?;
        #[cfg(feature = "inspector")]
        renderer.stage(crate::RenderStage::Acquire);
        let context = &mut self.gpu.context;
        let mut target = chain.wrap(index, context)?;
        renderer.cache.purge_dead();
        renderer.paint_commands(commands, target.canvas(), scale, FrameUpdate::Full);
        #[cfg(feature = "inspector")]
        renderer.stage(crate::RenderStage::Draw);
        let present = gpu::vk::mutable_texture_states::new_vulkan(
            gpu::vk::ImageLayout::PRESENT_SRC_KHR,
            gpu::vk::QUEUE_FAMILY_IGNORED,
        );
        context.flush_surface_with_texture_state(
            &mut target,
            &gpu::FlushInfo::default(),
            Some(&present),
        );
        if !context.submit(gpu::SyncCpu::No) || context.is_device_lost() {
            return Err(PresentError::DeviceLost);
        }
        #[cfg(feature = "inspector")]
        renderer.stage(crate::RenderStage::Submit);
        chain.present(index)?;
        #[cfg(feature = "inspector")]
        renderer.stage(crate::RenderStage::Present);
        renderer.execution.last = Some(Ok(RenderReport {
            path: RenderPath::Vulkan,
            update: FrameUpdate::Full,
            fallback: None,
        }));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swapchain_limits_formats_and_recovery_are_explicit() {
        assert_eq!(image_count(2, 0), 3);
        assert_eq!(image_count(2, 2), 2);
        let bgra = vk::SurfaceFormatKHR::default().format(vk::Format::B8G8R8A8_UNORM);
        let rgba = vk::SurfaceFormatKHR::default().format(vk::Format::R8G8B8A8_UNORM);
        assert!(format_for(&[bgra, rgba]) == Some(vk::Format::R8G8B8A8_UNORM));
        assert!(format_for(&[bgra]) == Some(vk::Format::B8G8R8A8_UNORM));
        assert!(
            format_for(&[vk::SurfaceFormatKHR::default().format(vk::Format::R8G8B8A8_SRGB)])
                .is_none()
        );
        assert_eq!(
            failure(vk::Result::ERROR_OUT_OF_DATE_KHR, PresentError::Present),
            PresentError::OutOfDate
        );
        assert_eq!(
            failure(vk::Result::ERROR_DEVICE_LOST, PresentError::Acquire),
            PresentError::DeviceLost
        );
    }
}
