/*!
 * Skia Ganesh 的 Vulkan 设备与离屏保留目标。Windows 和 Android 可直接使用交换链。
 * 两种路径共享设备与队列选择，离屏设备不要求窗口扩展。
 */
/** 支持直呈平台的窗口表面与帧同步。 */
#[cfg(any(windows, target_os = "android"))]
pub(super) mod swapchain;

use ash::{
    Entry,
    vk::{self, Handle},
};
use skia_safe::{Surface, gpu};
use std::sync::Weak;

use crate::{FrameTarget, FrameUpdate, GpuError};

/** 从外到内持有加载器、实例与逻辑设备。中途退出也按反序释放已创建的对象。 */
struct Handles {
    /** 保持 Vulkan 函数入口有效的加载器。 */
    entry: Entry,
    /** 设备创建和能力查询使用的 Vulkan 实例。 */
    instance: ash::Instance,
    /** 已取得所有权的逻辑设备，初始化失败时可为空。 */
    device: Option<ash::Device>,
    /** 只有直接呈现时建立，先于设备和实例释放。 */
    #[cfg(any(windows, target_os = "android"))]
    surface: Option<swapchain::WindowSurface>,
}

impl Drop for Handles {
    /** 在 Skia 对象释放后按设备、实例的次序回收原生资源。 */
    fn drop(&mut self) {
        /* SAFETY: 句柄为此结构独占。Skia 的目标和上下文先于 Handles 析构。 */
        unsafe {
            if let Some(device) = &self.device {
                let _ = device.device_wait_idle();
            }
            #[cfg(any(windows, target_os = "android"))]
            drop(self.surface.take());
            if let Some(device) = self.device.take() {
                device.destroy_device(None);
            }
            self.instance.destroy_instance(None);
        }
    }
}

/** 字段顺序保证在卸载动态库之前，先释放所有依赖设备的 Skia 对象。 */
pub(super) struct VulkanDevice {
    /** 可跨帧复用的离屏绘制表面。 */
    target: Option<Surface>,
    /** 实际交给 Skia 的物理设备名称和驱动报告的 Vulkan API 版本。 */
    pub adapter: String,
    /** 负责命令提交和缓存管理的 Skia GPU 上下文。 */
    context: gpu::DirectContext,
    /** 应当晚于表面与绘制上下文释放的原生资源。 */
    _handles: Handles,
    /** 上次完整绘制所属保留帧的弱引用。 */
    owner: Weak<()>,
}

impl VulkanDevice {
    /** 当前上下文实际保留的资源字节和条目数。 */
    pub(super) fn cache_usage(&self) -> (usize, usize) {
        let usage = self.context.resource_cache_usage();
        (usage.resource_bytes, usage.resource_count)
    }

    /** 限制当前设备允许保留的可回收 Skia 资源字节数。 */
    pub(super) fn set_cache_budget(&mut self, bytes: usize) {
        self.context.set_resource_cache_limit(bytes);
    }

    /** 仅使用 1.1 核心功能。无加载器、无图形队列、Skia 拒绝设备分别报告。 */
    pub(super) fn open(budget: usize) -> Result<Self, GpuError> {
        Self::create(
            budget,
            #[cfg(any(windows, target_os = "android"))]
            None,
        )
    }

    /** 有窗口时仅选择既能绘制又能向该表面呈现的队列族。 */
    fn create(
        budget: usize,
        #[cfg(any(windows, target_os = "android"))] window: Option<swapchain::WindowHandle>,
    ) -> Result<Self, GpuError> {
        #[cfg(any(windows, target_os = "android"))]
        let presenting = window.is_some();
        #[cfg(not(any(windows, target_os = "android")))]
        let presenting = false;
        /* SAFETY: 使用系统 Vulkan 加载器，所有函数指针都在 Handles 存活期间调用。 */
        let entry = unsafe { Entry::load() }.map_err(|_| GpuError::Loader)?;
        let version = vk::API_VERSION_1_1;
        /* SAFETY: 不依赖实例的入口，旧加载器返回 None。 */
        if unsafe { entry.try_enumerate_instance_version() }
            .ok()
            .flatten()
            .unwrap_or(0)
            < version
        {
            return Err(GpuError::Version);
        }
        let application = vk::ApplicationInfo::default()
            .application_name(c"MinecraftUI")
            .api_version(version);
        /* Vulkan 实例和 Skia 必须看到相同的窗口扩展，离屏路径不启用它们。 */
        let extensions = [
            ash::khr::surface::NAME,
            #[cfg(windows)]
            ash::khr::win32_surface::NAME,
            #[cfg(target_os = "android")]
            ash::khr::android_surface::NAME,
        ];
        let wsi = extensions.map(|extension| extension.as_ptr());
        let skia_wsi =
            extensions.map(|extension| extension.to_str().expect("Vulkan 扩展名为 ASCII"));
        let swapchain = [ash::khr::swapchain::NAME.as_ptr()];
        let info = vk::InstanceCreateInfo::default()
            .application_info(&application)
            .enabled_extension_names(if presenting { &wsi } else { &[] });
        /* SAFETY: application 及其静态名称在调用返回前有效，未使用自定义分配器。 */
        let instance =
            unsafe { entry.create_instance(&info, None) }.map_err(|_| GpuError::Instance)?;
        let mut handles = Handles {
            entry,
            instance,
            device: None,
            #[cfg(any(windows, target_os = "android"))]
            surface: None,
        };
        #[cfg(any(windows, target_os = "android"))]
        if let Some(window) = window {
            handles.surface = Some(swapchain::WindowSurface::new(
                &handles.entry,
                &handles.instance,
                window,
            )?);
        }
        /* SAFETY: 物理设备和队列信息都来自上述活跃的实例。 */
        let physical_devices = unsafe { handles.instance.enumerate_physical_devices() }
            .map_err(|_| GpuError::NoAdapter)?;
        let mut failure = GpuError::NoAdapter;
        for physical in physical_devices {
            /* SAFETY: 查询的物理设备属于 handles.instance。 */
            let (properties, families) = unsafe {
                (
                    handles.instance.get_physical_device_properties(physical),
                    handles
                        .instance
                        .get_physical_device_queue_family_properties(physical),
                )
            };
            if properties.api_version < version
                || properties.device_type == vk::PhysicalDeviceType::CPU
            {
                continue;
            }
            let Some(family) = families.iter().enumerate().position(|(_index, family)| {
                #[cfg(any(windows, target_os = "android"))]
                if let Some(surface) = &handles.surface
                    && !surface.supports(physical, _index as u32)
                {
                    return false;
                }
                family.queue_count > 0 && family.queue_flags.contains(vk::QueueFlags::GRAPHICS)
            }) else {
                continue;
            };
            let index = family as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(index)
                .queue_priorities(&[1.0])];
            let create = vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .enabled_extension_names(if presenting { &swapchain } else { &[] });
            /* SAFETY: 只申请该队列族已声明存在的第一个图形队列。 */
            let Ok(device) = (unsafe { handles.instance.create_device(physical, &create, None) })
            else {
                failure = GpuError::Device;
                continue;
            };
            handles.device = Some(device);
            let device = handles.device.as_ref().expect("已记录逻辑设备");
            /* SAFETY: Skia 使用上述实例、物理设备与逻辑设备的同一队列。
            查询回调仅在 make_vulkan 期间使用，返回的函数随加载器一起保活。
            */
            let context = unsafe {
                let queue = device.get_device_queue(index, 0);
                let resolve = |request| {
                    match request {
                        gpu::vk::GetProcOf::Instance(instance, name) => handles
                            .entry
                            .get_instance_proc_addr(vk::Instance::from_raw(instance as _), name),
                        gpu::vk::GetProcOf::Device(device, name) => handles
                            .instance
                            .get_device_proc_addr(vk::Device::from_raw(device as _), name),
                    }
                    .map(|function| function as _)
                    .unwrap_or(std::ptr::null())
                };
                let backend = gpu::vk::BackendContext::new_builder(
                    handles.instance.handle().as_raw() as _,
                    physical.as_raw() as _,
                    device.handle().as_raw() as _,
                    (queue.as_raw() as _, family),
                    &resolve,
                    Some((1, 1, 0).into()),
                )
                .with_extensions(
                    if presenting { &skia_wsi } else { &[] },
                    if presenting {
                        &["VK_KHR_swapchain"]
                    } else {
                        &[]
                    },
                )
                .build();
                gpu::direct_contexts::make_vulkan(&backend, None)
            };
            if let Some(mut context) = context {
                context.set_resource_cache_limit(budget);
                #[cfg(any(windows, target_os = "android"))]
                if let Some(surface) = &mut handles.surface {
                    surface.select(physical, index);
                }
                let name = properties
                    .device_name_as_c_str()
                    .map(|name| name.to_string_lossy())
                    .unwrap_or_else(|_| "unknown".into());
                let api = properties.api_version;
                let adapter = format!(
                    "{} (Vulkan {}.{}.{})",
                    name.replace(['\t', '\n', '\r'], " "),
                    vk::api_version_major(api),
                    vk::api_version_minor(api),
                    vk::api_version_patch(api)
                );
                return Ok(Self {
                    target: None,
                    adapter,
                    context,
                    _handles: handles,
                    owner: Weak::new(),
                });
            }
            /* SAFETY: 上下文创建失败，Skia 未保留此设备。下次循环尝试其他适配器。 */
            if let Some(device) = handles.device.take() {
                unsafe { device.destroy_device(None) };
            }
            failure = GpuError::Context;
        }
        Err(failure)
    }

    /** 保留设备和着色器，释放可重建的目标与未使用的资源。 */
    pub(super) fn trim(&mut self) {
        self.target = None;
        self.context.free_gpu_resources();
    }

    /** 同一渲染器交替服务不同窗口时，绝不复用上一个窗口的局部像素。 */
    pub(super) fn draw(
        &mut self,
        frame: &mut FrameTarget<'_>,
        renderer: &mut crate::Renderer,
        commands: &[minecraftui_runtime::Command],
        scale: f32,
    ) -> Result<FrameUpdate, GpuError> {
        let resized = self
            .target
            .as_ref()
            .is_none_or(|target| target.image_info().dimensions() != frame.info.dimensions());
        let same_owner = frame
            .owner
            .is_some_and(|owner| self.owner.ptr_eq(&std::sync::Arc::downgrade(owner)));
        let update = if resized || !same_owner {
            FrameUpdate::Full
        } else {
            frame.update
        };
        if resized {
            self.target = None;
            self.target = gpu::surfaces::render_target(
                &mut self.context,
                gpu::Budgeted::Yes,
                &frame.info,
                None,
                Some(gpu::SurfaceOrigin::TopLeft),
                None,
                false,
                false,
            );
        }
        let Some(target) = self.target.as_mut() else {
            return Err(if self.context.is_device_lost() {
                GpuError::Lost
            } else {
                GpuError::Target
            });
        };
        renderer.paint_commands(commands, target.canvas(), scale, update);
        #[cfg(feature = "inspector")]
        renderer.stage(crate::RenderStage::Draw);
        self.context.flush_and_submit();
        #[cfg(feature = "inspector")]
        renderer.stage(crate::RenderStage::Submit);
        /* 保留帧可只读变化部分。外部 Surface 仍要完整填充，不能依赖交换后的旧像素。 */
        let copied = if matches!(update, FrameUpdate::Full) {
            target.read_pixels(&frame.info, frame.pixels, frame.row_bytes, (0, 0))
        } else {
            update.rectangles().all(|rect| {
                let offset = rect.top as usize * frame.row_bytes + rect.left as usize * 4;
                let size = (
                    (rect.right - rect.left) as i32,
                    (rect.bottom - rect.top) as i32,
                );
                target.read_pixels(
                    &frame.info.with_dimensions(size),
                    &mut frame.pixels[offset..],
                    frame.row_bytes,
                    (rect.left as i32, rect.top as i32),
                )
            })
        };
        if self.context.is_device_lost() {
            return Err(GpuError::Lost);
        }
        #[cfg(feature = "inspector")]
        renderer.stage(crate::RenderStage::Readback);
        if !copied {
            return Err(GpuError::Readback);
        }
        self.owner = frame
            .owner
            .map(std::sync::Arc::downgrade)
            .unwrap_or_default();
        Ok(update)
    }
}
