/*! 在无 GPU 的构建机上运行 CPU 基准。带驱动的设备单独执行被忽略的 Vulkan 用例。 */
use minecraftui_renderer::RenderCacheBudget;
use minecraftui_renderer::{
    FrameUpdate, RenderError, RenderMode, RenderPath, Renderer, RetainedFrame,
};
use minecraftui_runtime::{Bounds, Command, RasterImage};

/** 构造用于比较不同渲染路径的矩形命令。 */
fn rect(x: f32, color: u32) -> Command {
    Command::Rect {
        x,
        y: 2.0,
        width: 6.0,
        height: 4.0,
        color,
    }
}

/** 逐像素比较渲染结果。 */
fn compare(path: RenderPath, renderer: &mut Renderer) {
    let mut reference = Renderer::with_mode(RenderMode::Cpu);
    let mut first = RetainedFrame::default();
    let mut second = RetainedFrame::default();
    for (sequence, (width, height, scale)) in [
        (48, 20, 1.0),
        (48, 20, 1.0),
        (48, 20, 1.0),
        (48, 20, 1.0),
        (48, 20, 1.0),
        (48, 20, 1.5),
        (50, 24, 1.5),
    ]
    .into_iter()
    .enumerate()
    {
        let frame = if sequence == 2 {
            &mut second
        } else {
            &mut first
        };
        let commands = [
            rect(sequence as f32 * 2.0, 0xff11bb22),
            rect(
                22.,
                if sequence == 2 {
                    0xffff0000
                } else {
                    0xff113377
                },
            ),
        ];
        if sequence == 4 {
            renderer.trim();
        }
        let update = frame
            .draw(renderer, &commands, width, height, scale)
            .unwrap();
        let report = renderer.last_render().unwrap().unwrap();
        assert_eq!(report.path, path);
        match path {
            RenderPath::Cpu => assert!(renderer.vulkan_adapter().is_none()),
            RenderPath::Vulkan => assert!(renderer.vulkan_adapter().unwrap().contains("Vulkan ")),
        }
        assert_eq!(report.fallback, None);
        assert_eq!(report.update, update);
        if sequence == 1 {
            assert!(matches!(update, FrameUpdate::Region { .. }));
        }
        let mut expected = vec![0; width * height * 4];
        assert!(reference.draw(&commands, &mut expected, width, height, width * 4, scale));
        assert!(
            expected == frame.pixels(),
            "rendering differs at frame {sequence}"
        );
        assert_eq!(
            frame
                .draw(renderer, &commands, width, height, scale)
                .unwrap(),
            FrameUpdate::Unchanged
        );
    }
    let mut islands = RetainedFrame::default();
    let base = [
        rect(3., 0xff123456),
        rect(48., 0xff654321),
        rect(96., 0xff112233),
    ];
    let mut changed = base.clone();
    changed[0] = rect(4., 0xff202020);
    changed[2] = rect(96., 0xff333333);
    islands.draw(renderer, &base, 120, 20, 1.).unwrap();
    let damage = islands.draw(renderer, &changed, 120, 20, 1.).unwrap();
    assert_eq!(damage.rectangles().count(), 2);
    assert!(
        damage
            .rectangles()
            .all(|rect| rect.right < 43 || rect.left > 60)
    );
    let mut full = vec![0; 120 * 20 * 4];
    assert!(reference.draw(&changed, &mut full, 120, 20, 480, 1.));
    assert_eq!(islands.pixels(), &full);
    islands.draw(renderer, &changed[..2], 120, 20, 1.).unwrap();
    assert!(reference.draw(&changed[..2], &mut full, 120, 20, 480, 1.));
    assert_eq!(islands.pixels(), &full);
    let mut mirrored = RetainedFrame::default();
    for offset in [1., 3.] {
        let commands = [
            Command::PushMirrorX { center_x: 32. },
            Command::PushTranslation { x: 4., y: 0. },
            rect(offset, 0xffff0000),
            Command::PopTransform,
            Command::PopTransform,
        ];
        let update = mirrored.draw(renderer, &commands, 80, 12, 1.).unwrap();
        if offset == 3. {
            assert!(
                update
                    .rectangles()
                    .any(|rect| rect.left > 40 && rect.right >= 59)
            );
        }
        assert!(reference.draw(&commands, &mut full, 80, 12, 320, 1.));
        assert_eq!(mirrored.pixels(), &full[..80 * 12 * 4]);
        assert_eq!(
            &mirrored.pixels()[4 * (2 * 80 + 54)..][..4],
            &[255, 0, 0, 255]
        );
    }
    let mut same_path = Renderer::with_mode(renderer.mode());
    scoped_changes(renderer, &mut same_path);
    let mut padded = [0xac; 12 * 10 * 4];
    assert!(renderer.draw(&[rect(0., 0xffff0000)], &mut padded, 10, 10, 48, 1.0));
    for row in padded.as_chunks::<48>().0 {
        assert_eq!(&row[40..], &[0xac; 8]);
    }
    assert_eq!(&padded[96..100], &[255, 0, 0, 255]);
}

/** 验证软件渲染按窗口维护尺寸、缩放比例和行跨度。 */
#[test]
fn cpu_resize_scale_stride_and_window_ownership() {
    compare(RenderPath::Cpu, &mut Renderer::with_mode(RenderMode::Cpu));
}

/** 检查无效目标既不改写内存也不触发显卡探测。 */
#[test]
fn invalid_targets_do_not_touch_memory_or_probe_gpu() {
    let mut renderer = Renderer::with_mode(RenderMode::Gpu);
    let mut pixels = [0xab; 24];
    for (width, height, row, scale) in [
        (3, 3, 8, 1.),
        (usize::MAX, 1, 4, 1.),
        (1, 1, 8, f32::NAN),
        (2, 4, 8, 1.),
        (0, 0, 0, 1.),
    ] {
        assert_eq!(
            renderer
                .try_draw(&[], &mut pixels, width, height, row, scale)
                .unwrap_err(),
            RenderError::InvalidBuffer
        );
        assert_eq!(pixels, [0xab; 24]);
    }
}

/** 对照尺寸、缩放及窗口切换前后的 Vulkan 与软件绘制结果。 */
#[test]
#[ignore = "requires a Vulkan 1.1 graphics device"]
fn vulkan_matches_cpu_for_scale_resize_and_window_switches() {
    let mut renderer = Renderer::with_mode(RenderMode::Gpu);
    let budget = RenderCacheBudget {
        images: 0,
        gpu: 8 * 1024 * 1024,
    };
    renderer.set_cache_budget(budget);
    compare(RenderPath::Vulkan, &mut renderer);
    let stats = renderer.cache_stats();
    assert_eq!(stats.budget, budget);
    assert!(stats.gpu_entries > 0 && stats.gpu_bytes > 0);
    renderer.reset_device();
    assert_eq!(renderer.cache_stats().gpu_bytes, 0);
    assert_eq!(renderer.cache_stats().budget, budget);
}

/** 通过隐藏的 Win32 窗口验证真实驱动的图像获取、提交、重用及尺寸变化。 */
#[cfg(windows)]
#[test]
#[ignore = "需要 Windows 桌面会话和支持 Vulkan 1.1 直呈的设备"]
fn windows_swapchain_presents_and_resizes() {
    use minecraftui_renderer::{PresentError, Swapchain};
    use std::{
        num::NonZeroIsize,
        ptr::{null, null_mut},
    };
    use windows_sys::{
        Win32::{
            Foundation::HWND,
            System::LibraryLoader::GetModuleHandleW,
            UI::WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
                SetWindowPos, WS_POPUP,
            },
        },
        core::w,
    };

    /** 比交换链先创建，测试结束或断言失败时最后销毁窗口。 */
    struct Window(/** 当前测试线程创建且独占的窗口句柄。 */ HWND);

    impl Drop for Window {
        /** 归还隐藏窗口。 */
        fn drop(&mut self) {
            /* SAFETY: 本线程创建且只在这里销毁，依赖它的交换链已释放。 */
            unsafe { DestroyWindow(self.0) };
        }
    }

    /* SAFETY: 空模块名获取当前进程实例，系统内置的 STATIC 类无须自行注册。 */
    let instance = unsafe { GetModuleHandleW(null()) };
    let module = NonZeroIsize::new(instance as isize).expect("无法获取进程实例");
    /* SAFETY: 使用内置类与当前进程实例，隐藏窗口没有父窗口、菜单和自定义参数。 */
    let handle = unsafe {
        CreateWindowExW(
            0,
            w!("STATIC"),
            w!("MinecraftUI"),
            WS_POPUP,
            0,
            0,
            160,
            100,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    let hwnd = NonZeroIsize::new(handle as isize).expect("无法创建隐藏窗口");
    let window = Window(handle);
    let mut renderer = Renderer::with_mode(RenderMode::Gpu);
    /* SAFETY: Window 在当前线程保持有效，且在交换链之后释放。 */
    let mut chain = unsafe { Swapchain::open_win32(module, hwnd, &renderer) }.unwrap();
    eprintln!("Win32 swapchain: {}", chain.adapter());
    for size in [(160, 100), (240, 128), (160, 100)] {
        /* SAFETY: 测试线程同步调整其窗口的客户区，无需改变位置和层次。 */
        let resized = unsafe {
            SetWindowPos(
                window.0,
                null_mut(),
                0,
                0,
                size.0 as i32,
                size.1 as i32,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
            )
        };
        assert_ne!(resized, 0);
        for index in 0..6 {
            let commands = [rect(index as f32 * 2., 0xff00b644)];
            #[cfg(feature = "inspector")]
            renderer.start_trace(true);
            let result = chain.draw(&mut renderer, &commands, size, 1.);
            if result == Err(PresentError::Busy) {
                chain.draw(&mut renderer, &commands, size, 1.).unwrap();
            } else {
                result.unwrap();
            }
            let report = renderer.last_render().unwrap().unwrap();
            assert_eq!(report.path, RenderPath::Vulkan);
            assert_eq!(report.update, FrameUpdate::Full);
            assert_eq!(report.fallback, None);
            #[cfg(feature = "inspector")]
            {
                let trace = renderer.finish_trace(report.update, "Swapchain").unwrap();
                assert!(trace.contains("Submit") && trace.contains("Present"));
                assert!(!trace.contains("Readback") && !trace.contains("Copy"));
            }
        }
    }
}

/** 独立宿主在低内存时逐级收紧预算，复用、裁剪与绘制输出都应保持正确。 */
#[test]
fn cache_pressure_keeps_hot_images_and_never_drops_draws() {
    let mut renderer = Renderer::with_mode(RenderMode::Cpu);
    let set = |renderer: &mut Renderer, bytes| {
        renderer.set_cache_budget(RenderCacheBudget {
            images: bytes,
            gpu: 0,
        })
    };
    let draw = |renderer: &mut Renderer, image: &RasterImage, value: u8| {
        let bounds = Bounds {
            x: 0.,
            y: 0.,
            width: 1.,
            height: 1.,
        };
        let commands = [Command::Image {
            bounds,
            source: bounds,
            image: image.clone(),
            linear: false,
            tint: None,
        }];
        let mut output = [0; 4];
        assert!(renderer.draw(&commands, &mut output, 1, 1, 4, 1.));
        assert_eq!(output, [value, 0, 0, 255]);
        let stats = renderer.cache_stats();
        assert!(stats.image_bytes <= stats.budget.images);
        stats
    };
    let red = RasterImage::from_rgba(1, 1, vec![255, 0, 0, 255]).unwrap();
    let dark = RasterImage::from_rgba(1, 1, vec![50, 0, 0, 255]).unwrap();
    let large = RasterImage::from_rgba(2, 1, vec![99, 0, 0, 255, 0, 0, 0, 255]).unwrap();
    set(&mut renderer, 8);
    draw(&mut renderer, &red, 255);
    assert_eq!(draw(&mut renderer, &dark, 50).image_bytes, 8);
    assert_eq!(draw(&mut renderer, &red, 255).image_hits, 1);
    set(&mut renderer, 4);
    assert_eq!(renderer.cache_stats().image_entries, 1);
    assert_eq!(draw(&mut renderer, &red, 255).image_hits, 2);
    assert_eq!(draw(&mut renderer, &large, 99).image_entries, 1);
    assert_eq!(draw(&mut renderer, &red, 255).image_hits, 3);
    assert_eq!(draw(&mut renderer, &dark, 50).image_misses, 4);
    assert_eq!(draw(&mut renderer, &red, 255).image_misses, 5);
    set(&mut renderer, 0);
    assert_eq!(renderer.cache_stats().image_entries, 0);
    renderer.trim();
    let stats = draw(&mut renderer, &red, 255);
    assert_eq!(
        (stats.image_bytes, stats.image_entries, stats.budget.images),
        (0, 0, 0)
    );
    assert_eq!(stats.gpu_entries, 0);
}

/** 新旧命令可以共享结尾的正文，正文上方的裁剪、透明度和坐标仍可能改变。 */
fn scoped_changes(renderer: &mut Renderer, reference: &mut Renderer) {
    let mut frame = RetainedFrame::default();
    let mut expected = vec![0; 160 * 96 * 4];
    for index in 0..42 {
        let clip = Bounds {
            x: 8.,
            y: 12.,
            width: 84.,
            height: 52.,
        };
        let mut list = vec![
            rect(138., 0xff224466),
            Command::PushClip(clip),
            Command::PushTranslation {
                x: 12. + (index / 2 % 4) as f32,
                y: 16. - (index / 3 % 5) as f32,
            },
            Command::PushRoundedClip {
                bounds: Bounds {
                    x: 0.,
                    y: 0.,
                    width: 66. + (index % 2) as f32 * 3.,
                    height: 38.,
                },
                radius: 3.,
                opacity: if index % 3 == 0 { 139 } else { 255 },
            },
        ];
        if index % 7 < 3 {
            list.push(Command::PushMirrorX { center_x: 29. });
            list.push(rect(10., 0xff00ce44));
            list.push(Command::PopTransform);
        }
        list.push(Command::Rect {
            x: 38.,
            y: 0.,
            width: 36.,
            height: 42.,
            color: 0xff886622,
        });
        list.push(Command::PopClip);
        if index % 4 == 0 {
            list.push(Command::PushTranslation { x: 1., y: 3. });
        }
        list.push(rect(22., 0xffff99aa));
        if index % 4 == 0 {
            list.push(Command::PopTransform);
        }
        list.extend([
            Command::PopTransform,
            Command::PopClip,
            rect(149., 0xffdddddd),
        ]);
        let update = frame.draw(renderer, &list, 160, 96, 1.).unwrap();
        if index != 0 {
            assert_ne!(update, FrameUpdate::Full, "{index}");
            assert!(
                update
                    .rectangles()
                    .all(|rect| rect.right <= 94 && rect.bottom <= 66)
            );
        }
        assert!(reference.draw(&list, &mut expected, 160, 96, 640, 1.));
        assert!(frame.pixels() == expected, "stale pixels in scope {index}");
    }
}
