/*! 固定输入的离屏对照。每帧比较完整像素，计时不包含比较和统计。
    cargo run --release -p minecraftui-gallery --bin minecraftui-profile [-- --gpu]
*/
use minecraftui::{
    FrameUpdate, Key, Locale, MinecraftIconSet, RenderMode, Renderer, RetainedFrame, prelude::*,
};
use minecraftui_gallery::{
    dialogs::audio::audio_dialog,
    views::{audio::AUDIO_DEFAULTS, notification::notification_row},
};
use std::time::Instant;

/** 离屏帧缓冲区宽度，单位为像素。 */
const WIDTH: usize = 880;
/** 离屏帧缓冲区高度，单位为像素。 */
const HEIGHT: usize = 660;
/** 每帧参与完整比对的像素数。 */
const PIXELS: usize = WIDTH * HEIGHT;
/** 每个场景不计入统计的预热帧数。 */
const WARMUP: usize = 24;
/** 每个场景参与计时的帧数。 */
const SAMPLES: usize = 120;

/** 采用同一帧数和输入脚本测量的界面情形。 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Case {
    /** 没有输入的静止界面。 */
    Idle,
    /** 按脚本编辑文本。 */
    Edit,
    /** 滚动长列表。 */
    Scroll,
    /** 显示多层对话框。 */
    Dialogs,
}

/** 单个场景的一种绘制策略，独立保存渲染器、窗口与工作量样本。 */
struct Run {
    /** 该轮采样独占的界面应用。 */
    app: Application,
    /** 按固定输入序列更新的滚动控制器。 */
    scroll: ScrollController,
    /** 按帧切换的内层弹窗状态。 */
    dialog: Signal<bool>,
    /** 本轮指定运行模式的 Skia 渲染器。 */
    renderer: Renderer,
    /** 增量路径使用的上帧记录与像素。 */
    retained: RetainedFrame,
    /** 完整重绘路径的 RGBA 输出缓冲。 */
    full: Vec<u8>,
    /** 预热结束后累计的本轮样本。 */
    samples: Samples,
}

impl Run {
    /** 以相同界面和尺寸构造指定渲染路径的测量对象。 */
    fn new(case: Case, mode: RenderMode, force_full: bool) -> Self {
        let scroll = ScrollController::new();
        let dialog = Signal::new(false);
        let list = scroll.clone();
        let inner = dialog.clone();
        let mut app = Application::new(move |ui| {
            ui.column().padding(16.).gap(12.).content(|ui| {
                if case == Case::Edit {
                    let text = ui.state("Minecraft".to_owned());
                    ui.text_field().test_tag("editor").bind_text(text);
                }
                ui.row().height(32.).content(|ui| {
                    ui.image(include_bytes!(
                        "../apps/gallery/ui/src/showcase/images/avatar-demo.png"
                    ))
                    .size((32., 32.));
                    ui.svg_icon("M2 2H22V9H12V22H2Z").size((24., 24.));
                });
                let enabled = ui.state(true);
                notification_row(ui, "world", "好友上线", "接收通知", &enabled, |_| {});
                if case == Case::Scroll {
                    ui.virtual_scroll(10_000, 52., |ui, index| {
                        ui.list_item(index.to_string())
                            .title(format!("世界 {}", index + 1))
                            .icon(
                                MinecraftIconSet::Normal,
                                if index % 2 == 0 { "world" } else { "star" },
                            );
                    })
                    .controller(&list)
                    .height(500.)
                    .overscan(3);
                } else {
                    let muted = ui.state(false);
                    notification_row(ui, "settings", "下载完成", "接收通知", &muted, |_| {});
                }
                if case == Case::Dialogs {
                    let parent = ui.state(true);
                    let child = inner.clone();
                    ui.dialog().width(560.).bind_open(&parent).show(move |ui| {
                        ui.text("设置").font_size(24.);
                        ui.button("声音");
                        let levels = ui.state(AUDIO_DEFAULTS);
                        let language = ui.state(Locale::ZhHans);
                        audio_dialog(ui, &child, &language, &levels);
                    });
                }
            });
        });
        app.layout(Bounds {
            width: WIDTH as f32,
            height: HEIGHT as f32,
            ..Default::default()
        });
        /* 让异步图片在计时前就绪。两个窗口首帧的资源必须完全一致。 */
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        loop {
            app.tick(0);
            if app
                .commands()
                .iter()
                .any(|cmd| matches!(cmd, minecraftui::Command::Image { .. }))
            {
                break;
            }
            assert!(Instant::now() < deadline, "image did not load");
            std::thread::yield_now();
        }
        if case == Case::Edit {
            assert!(app.key(Key::Tab));
            assert!(app.scene().accepts_text());
        }
        Self {
            app,
            scroll,
            dialog,
            renderer: Renderer::with_mode(mode),
            retained: RetainedFrame::default(),
            full: if force_full {
                vec![0; PIXELS * 4]
            } else {
                vec![]
            },
            samples: Samples::default(),
        }
    }

    /** 读取本轮实际绘制结果用于逐帧一致性比较。 */
    fn pixels(&self) -> &[u8] {
        if self.full.is_empty() {
            self.retained.pixels()
        } else {
            &self.full
        }
    }

    /** 推进一轮脚本化输入和绘制，预热后记录耗时及工作量。 */
    fn step(&mut self, case: Case, index: usize) {
        let before = self.app.scene().layout_stats();
        let start = Instant::now();
        match case {
            Case::Idle => {}
            Case::Edit if index.is_multiple_of(2) => assert!(self.app.input_text("界")),
            Case::Edit => assert!(self.app.key(Key::Backspace)),
            Case::Scroll => self.scroll.scroll_to((index * 13) as f32),
            Case::Dialogs => {
                self.dialog.set((index / 6).is_multiple_of(2));
            }
        }
        if !self.full.is_empty() {
            self.app.scene_mut().invalidate_layout();
        }
        let update = self
            .app
            .with_prepared_frame((index as u64 + 1) * 16, |_, commands| {
                if self.full.is_empty() {
                    self.retained
                        .draw(&mut self.renderer, commands, WIDTH, HEIGHT, 1.)
                        .unwrap()
                } else {
                    self.renderer
                        .try_draw(commands, &mut self.full, WIDTH, HEIGHT, WIDTH * 4, 1.)
                        .unwrap();
                    FrameUpdate::Full
                }
            });
        let elapsed = start.elapsed().as_nanos() as u64;
        if index < WARMUP {
            return;
        }
        let stats = &mut self.samples;
        stats.nanos.push(elapsed);
        let scene = self.app.scene();
        let after = scene.layout_stats();
        stats.declared += after.declarations - before.declarations;
        stats.measured += after.measurements - before.measurements;
        stats.recorded += scene.paint_stats().recorded;
        match update {
            FrameUpdate::Full => {
                stats.full += 1;
                stats.pixels += PIXELS;
            }
            FrameUpdate::Unchanged => stats.skipped += 1,
            _ => {
                for rect in update.rectangles() {
                    stats.pixels +=
                        (rect.right - rect.left) as usize * (rect.bottom - rect.top) as usize;
                    stats.rects += 1;
                }
            }
        }
        let cache = self.renderer.cache_stats();
        stats.images = stats.images.max(cache.image_bytes);
        stats.gpu = stats.gpu.max(cache.gpu_bytes);
        stats.decoded = stats.decoded.max(self.app.image_manager().stats().bytes);
    }
}

/** 本次采样实际累计的工作量和按帧获取的缓存峰值。 */
#[derive(Default)]
struct Samples {
    /** 每个有效样本的耗时，单位为纳秒。 */
    nanos: Vec<u64>,
    /** 采样期重新执行的声明总数。 */
    declared: u64,
    /** 采样期实际测量的节点总数。 */
    measured: u64,
    /** 采样期重新记录绘制命令的节点数。 */
    recorded: usize,
    /** 完整或局部重绘涉及的累计像素数。 */
    pixels: usize,
    /** 执行完整重绘的帧数。 */
    full: usize,
    /** 画面未变而复用已有像素的帧数。 */
    skipped: usize,
    /** 局部重绘使用的累计矩形数。 */
    rects: usize,
    /** 逐帧观测到的渲染器图片缓存峰值字节数。 */
    images: usize,
    /** 逐帧观测到的图形设备缓存峰值字节数。 */
    gpu: usize,
    /** 图片管理器已解码缓存的峰值字节数。 */
    decoded: usize,
}

impl Samples {
    /** 输出耗时分位数、累计工作量和缓存峰值。 */
    fn report(&mut self, case: Case, path: &str) {
        self.nanos.sort_unstable();
        let percentile = |p: usize| self.nanos[(SAMPLES * p).div_ceil(100) - 1] as f64 / 1_000_000.;
        let mean = |total: u64| total as f64 / SAMPLES as f64;
        println!(
            "{case:?},{path},{:.3},{:.3},{:.2},{:.2},{:.2},{:.2},{},{},{},{},{},{},{}",
            percentile(50),
            percentile(95),
            mean(self.declared),
            mean(self.measured),
            mean(self.recorded as u64),
            100. * self.pixels as f64 / (SAMPLES * PIXELS) as f64,
            self.full,
            SAMPLES - self.full - self.skipped,
            self.skipped,
            self.rects,
            self.decoded,
            self.images,
            self.gpu
        );
    }
}

/** 逐场景运行离屏对照并汇总像素一致性和耗时。 */
fn main() {
    let mode = if std::env::args().any(|arg| arg == "--gpu") {
        RenderMode::Gpu
    } else {
        RenderMode::Cpu
    };
    eprintln!(
        "mode={mode:?} size={WIDTH}x{HEIGHT} step=16ms warmup={WARMUP} samples={SAMPLES} rgba_bytes={}",
        PIXELS * 4
    );
    println!(
        "case,path,p50_ms,p95_ms,declarations,measurements,recorded,damage_pct,full,partial,unchanged,rectangles,decode_peak,image_peak,gpu_peak"
    );
    for case in [Case::Idle, Case::Edit, Case::Scroll, Case::Dialogs] {
        let mut reference = Run::new(case, mode, true);
        let mut candidate = Run::new(case, mode, false);
        for index in 0..WARMUP + SAMPLES {
            if index % 2 == 0 {
                reference.step(case, index);
                candidate.step(case, index);
            } else {
                candidate.step(case, index);
                reference.step(case, index);
            }
            if let Some((byte, _)) = reference
                .pixels()
                .iter()
                .zip(candidate.pixels())
                .enumerate()
                .find(|(_, (a, b))| a != b)
            {
                panic!(
                    "{case:?} frame {index} mismatch at ({},{})",
                    byte / 4 % WIDTH,
                    byte / 4 / WIDTH
                );
            }
        }
        if case == Case::Idle {
            assert_eq!(candidate.samples.skipped, SAMPLES);
        } else {
            assert!(
                candidate.samples.skipped < SAMPLES,
                "script produced no updates for {case:?}"
            );
        }
        assert!(candidate.samples.images > 0 && candidate.samples.decoded > 0);
        if case == Case::Scroll {
            assert_eq!(candidate.samples.full, 0);
        }
        reference.samples.report(case, "full");
        candidate.samples.report(case, "retained");
    }
}
