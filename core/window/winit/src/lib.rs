#[cfg(windows)]
mod gamepad;

use std::error::Error;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use minecraftui_audio::{self as audio, Cue};
use minecraftui_core::{Command, Key, Pointer, Sound};
use minecraftui_skia::{FrameUpdate, Renderer, RetainedFrame};
use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle};
use winit::keyboard::{Key as NativeKey, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

pub use minecraftui_skia::{MCUI_ICON_LICENSE, NOTO_LICENSE};

const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// 共享界面接收逻辑坐标，并生成与平台无关的绘制命令。
pub trait DesktopApp {
    fn layout(&mut self, width: f32, height: f32);
    fn commands(&self) -> Vec<Command>;
    fn pointer(&mut self, event: Pointer) -> bool;
    fn key(&mut self, event: Key) -> bool;
    fn accepts_text(&self) -> bool {
        false
    }
    fn input_text(&mut self, _text: &str) -> bool {
        false
    }
    fn tick(&mut self, now_ms: u64) -> bool;
    fn set_time(&mut self, now_ms: u64);
    fn take_sound(&mut self) -> Option<Sound>;
    fn set_frame_waker(&self, _waker: Option<Rc<dyn Fn()>>) {}
    fn set_host_waker(&mut self, _waker: Arc<dyn Fn() + Send + Sync>) {}
    fn host_event(&mut self) {}
    fn prepare_frame(&mut self, now_ms: u64) -> (bool, Vec<Command>) {
        (self.tick(now_ms), self.commands())
    }
    fn with_prepared_frame<R>(
        &mut self,
        now_ms: u64,
        render: impl FnOnce(bool, &[Command]) -> R,
    ) -> R {
        let (animation, commands) = self.prepare_frame(now_ms);
        render(animation, &commands)
    }
    fn output_volume(&self) -> u8 {
        100
    }
    fn frame_delay(&self) -> Option<u64> {
        None
    }
}

pub fn run(title: &str, mut app: impl DesktopApp) -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::new()?;
    let proxy = event_loop.create_proxy();
    // 系统选择器等后台任务可将处理恢复到拥有界面状态的事件线程。
    app.set_host_waker(Arc::new(move || {
        let _ = proxy.send_event(());
    }));
    let mut desktop = Desktop {
        app,
        title: title.into(),
        window: None,
        renderer: Renderer::new(),
        clock: Instant::now(),
        error: None,
    };
    event_loop.run_app(&mut desktop)?;
    if let Some(error) = desktop.error {
        return Err(error);
    }
    Ok(())
}

struct Desktop<A> {
    app: A,
    title: String,
    window: Option<FrameWindow>,
    renderer: Renderer,
    clock: Instant,
    error: Option<Box<dyn Error>>,
}

struct FrameWindow {
    window: Rc<Window>,
    surface: Surface<OwnedDisplayHandle, Rc<Window>>,
    frame: RetainedFrame,
    presented: bool,
    occluded: bool,
    render_error: bool,
    next_frame: Option<Instant>,
    viewport: Option<LogicalSize<f32>>,
    cursor: Option<PhysicalPosition<f64>>,
    mouse_down: bool,
    active_touch: Option<u64>,
    modifiers: ModifiersState,
    text_input: bool,
    #[cfg(windows)]
    gamepad: gamepad::Gamepad,
}

impl FrameWindow {
    fn open(event_loop: &ActiveEventLoop, title: &str) -> Result<Self, Box<dyn Error>> {
        let attributes = Window::default_attributes()
            .with_title(title)
            .with_inner_size(LogicalSize::new(920.0, 720.0))
            .with_min_inner_size(LogicalSize::new(320.0, 280.0));
        let window = Rc::new(event_loop.create_window(attributes)?);
        let context = Context::new(event_loop.owned_display_handle())?;
        let surface = Surface::new(&context, window.clone())?;
        Ok(Self {
            window,
            surface,
            frame: RetainedFrame::default(),
            presented: false,
            occluded: false,
            render_error: false,
            next_frame: None,
            viewport: None,
            cursor: None,
            mouse_down: false,
            active_touch: None,
            modifiers: ModifiersState::empty(),
            text_input: false,
            #[cfg(windows)]
            gamepad: gamepad::Gamepad::default(),
        })
    }

    fn drawable(&self) -> bool {
        let size = self.window.inner_size();
        !self.occluded
            && size.width != 0
            && size.height != 0
            && self.window.is_minimized() != Some(true)
    }

    fn layout(&mut self, app: &mut impl DesktopApp) {
        let size = self
            .window
            .inner_size()
            .to_logical::<f32>(self.window.scale_factor());
        if size.width > 0.0 && size.height > 0.0 && self.viewport != Some(size) {
            app.layout(size.width, size.height);
            self.viewport = Some(size);
        }
    }

    fn draw(
        &mut self,
        renderer: &mut Renderer,
        commands: &[Command],
    ) -> Result<(), Box<dyn Error>> {
        let size = self.window.inner_size();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(());
        };
        let pixel_width = width.get() as usize;
        let pixel_height = height.get() as usize;
        let previous_presented = std::mem::take(&mut self.presented);
        let update = self.frame.draw(
            renderer,
            commands,
            pixel_width,
            pixel_height,
            self.window.scale_factor() as f32,
        )?;

        self.surface.resize(width, height)?;
        let mut target = self.surface.buffer_mut()?;
        // 双缓冲切换、首次展示和提交失败后，目标缓冲均须重新填满。
        let update = if previous_presented && target.age() == 1 {
            update
        } else {
            FrameUpdate::Full
        };
        let pixels = self.frame.pixels();
        let damage = match update {
            FrameUpdate::Full => {
                copy_rgba(&mut target, pixels);
                None
            }
            FrameUpdate::Region {
                left,
                top,
                right,
                bottom,
            } => {
                for row in top..bottom {
                    let start = row * pixel_width + left;
                    let end = row * pixel_width + right;
                    copy_rgba(&mut target[start..end], &pixels[start * 4..end * 4]);
                }
                Some(softbuffer::Rect {
                    x: left as u32,
                    y: top as u32,
                    width: NonZeroU32::new((right - left) as u32).expect("更新区域宽度为正"),
                    height: NonZeroU32::new((bottom - top) as u32).expect("更新区域高度为正"),
                })
            }
            FrameUpdate::Unchanged => None,
        };
        self.window.pre_present_notify();
        if let Some(rect) = damage {
            target.present_with_damage(&[rect])?;
        } else {
            target.present()?;
        }
        self.presented = true;
        Ok(())
    }

    fn pause(&mut self, app: &mut impl DesktopApp) -> bool {
        #[cfg(windows)]
        {
            self.gamepad = gamepad::Gamepad::default();
        }
        self.cursor = None;
        self.mouse_down = false;
        self.active_touch = None;
        self.modifiers = ModifiersState::empty();
        self.next_frame = None;
        audio::stop();
        app.pointer(Pointer::Cancel)
    }

    fn finish_input(&mut self, app: &mut impl DesktopApp, previous_volume: u8, changed: bool) {
        let text_input = self.window.has_focus() && app.accepts_text();
        if self.text_input != text_input {
            self.text_input = text_input;
            self.window.set_ime_allowed(text_input);
        }
        let volume = app.output_volume();
        if previous_volume != 0 && volume == 0 {
            audio::stop();
        }
        play_pending_sounds(app, volume);
        if changed && self.drawable() {
            self.window.request_redraw();
        }
    }
}

fn copy_rgba(target: &mut [u32], pixels: &[u8]) {
    for (target, source) in target.iter_mut().zip(pixels.chunks_exact(4)) {
        // Softbuffer 接收 0x00RRGGBB，Skia 按 RGBA 字节顺序写入。
        *target = u32::from_be_bytes([0, source[0], source[1], source[2]]);
    }
}

impl<A: DesktopApp> ApplicationHandler for Desktop<A> {
    fn user_event(&mut self, _: &ActiveEventLoop, _: ()) {
        self.app.host_event();
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        match FrameWindow::open(event_loop, &self.title) {
            Ok(mut window) => {
                // 重绘回调仅持有弱引用，窗口关闭后可以释放。
                let weak_window = Rc::downgrade(&window.window);
                self.app.set_frame_waker(Some(Rc::new(move || {
                    if let Some(window) = weak_window.upgrade() {
                        window.request_redraw();
                    }
                })));
                window.layout(&mut self.app);
                window.window.request_redraw();
                self.window = Some(window);
            }
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        if let Some(mut window) = self.window.take() {
            self.app.set_frame_waker(None);
            self.app.set_time(self.clock.elapsed().as_millis() as u64);
            window.pause(&mut self.app);
            self.renderer.trim();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // 只在动画或手柄采样到期时唤醒，手柄轮询本身不触发重绘。
        let next_frame = self
            .window
            .as_mut()
            .filter(|window| window.drawable())
            .and_then(|window| {
                let due = window.next_frame?;
                if Instant::now() < due {
                    return Some(due);
                }
                window.next_frame = None;
                window.window.request_redraw();
                None
            });
        #[cfg(windows)]
        let next_frame = if let Some(window) = self.window.as_mut()
            && window.window.has_focus()
            && window.drawable()
        {
            let (due, key) = window.gamepad.poll(Instant::now());
            if let Some(key) = key {
                self.app.set_time(self.clock.elapsed().as_millis() as u64);
                let volume = self.app.output_volume();
                let changed = self.app.key(key);
                window.finish_input(&mut self.app, volume, changed);
            }
            Some(next_frame.map_or(due, |frame| frame.min(due)))
        } else {
            next_frame
        };
        event_loop.set_control_flow(next_frame.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self
            .window
            .as_mut()
            .filter(|window| window.window.id() == window_id)
        else {
            return;
        };
        let now = self.clock.elapsed().as_millis() as u64;
        self.app.set_time(now);
        let previous_volume = self.app.output_volume();
        let mut changed = false;
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                self.app.set_frame_waker(None);
                window.pause(&mut self.app);
                event_loop.exit();
                return;
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                if window.drawable() {
                    window.layout(&mut self.app);
                    changed = true;
                } else {
                    window.pause(&mut self.app);
                    window.frame = RetainedFrame::default();
                }
            }
            WindowEvent::Occluded(occluded) => {
                window.occluded = occluded;
                if occluded {
                    window.pause(&mut self.app);
                    window.frame = RetainedFrame::default();
                    self.renderer.trim();
                } else {
                    window.layout(&mut self.app);
                    changed = true;
                }
            }
            WindowEvent::RedrawRequested => {
                window.next_frame = None;
                if window.drawable() {
                    let frame_start = Instant::now();
                    window.layout(&mut self.app);
                    let (animation, result) =
                        self.app.with_prepared_frame(now, |animation, commands| {
                            (animation, window.draw(&mut self.renderer, commands))
                        });
                    match result {
                        Ok(()) => {
                            window.render_error = false;
                            if animation {
                                let delay =
                                    self.app.frame_delay().map_or(FRAME_INTERVAL, |delay| {
                                        Duration::from_millis(delay).max(FRAME_INTERVAL)
                                    });
                                window.next_frame = frame_start.checked_add(delay);
                            }
                            let text_input = window.window.has_focus() && self.app.accepts_text();
                            if window.text_input != text_input {
                                window.text_input = text_input;
                                window.window.set_ime_allowed(text_input);
                            }
                            let volume = self.app.output_volume();
                            play_pending_sounds(&mut self.app, volume);
                        }
                        Err(error) => {
                            // 同一轮连续绘制失败只记录一次，成功后重新允许记录。
                            if !window.render_error {
                                eprintln!("{error}");
                                window.render_error = true;
                            }
                        }
                    }
                }
                return;
            }
            WindowEvent::Focused(false) => changed = window.pause(&mut self.app),
            WindowEvent::Ime(Ime::Commit(text)) => changed = self.app.input_text(&text),
            WindowEvent::ModifiersChanged(modifiers) => window.modifiers = modifiers.state(),
            WindowEvent::CursorLeft { .. } if window.active_touch.is_none() => {
                window.cursor = None;
                if !window.mouse_down {
                    changed = self.app.pointer(Pointer::Cancel);
                }
            }
            WindowEvent::CursorMoved { position, .. } if window.active_touch.is_none() => {
                window.cursor = Some(position);
                let position = position.to_logical::<f32>(window.window.scale_factor());
                changed = self.app.pointer(Pointer::Move {
                    x: position.x,
                    y: position.y,
                });
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } if window.active_touch.is_none() => {
                window.mouse_down = state == ElementState::Pressed;
                if let Some(position) = window.cursor {
                    let position = position.to_logical::<f32>(window.window.scale_factor());
                    let x = position.x;
                    let y = position.y;
                    let pointer = match state {
                        ElementState::Pressed => Pointer::Down { x, y },
                        ElementState::Released => Pointer::Up { x, y },
                    };
                    changed = self.app.pointer(pointer);
                } else if state == ElementState::Released {
                    changed = self.app.pointer(Pointer::Cancel);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let delta_y = match delta {
                    MouseScrollDelta::LineDelta(_, distance) => 40.0 * distance,
                    MouseScrollDelta::PixelDelta(distance) => {
                        distance.to_logical::<f32>(window.window.scale_factor()).y
                    }
                };
                changed = self.app.pointer(Pointer::Scroll { delta_y });
            }
            WindowEvent::Touch(touch) => {
                // 运行时只有一条指针流，只转发生效触点的后续事件。
                let position = touch
                    .location
                    .to_logical::<f32>(window.window.scale_factor());
                let x = position.x;
                let y = position.y;
                let pointer = match touch.phase {
                    TouchPhase::Started if window.active_touch.is_none() && !window.mouse_down => {
                        window.active_touch = Some(touch.id);
                        Pointer::Down { x, y }
                    }
                    TouchPhase::Moved if window.active_touch == Some(touch.id) => {
                        Pointer::Move { x, y }
                    }
                    TouchPhase::Ended if window.active_touch == Some(touch.id) => {
                        window.active_touch = None;
                        Pointer::Up { x, y }
                    }
                    TouchPhase::Cancelled if window.active_touch == Some(touch.id) => {
                        window.active_touch = None;
                        Pointer::Cancel
                    }
                    _ => return,
                };
                changed = self.app.pointer(pointer);
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed => {
                let accepts_text = self.app.accepts_text();
                let text = event.text.as_deref().filter(|text| {
                    accepts_text
                        && text.chars().any(|character| !character.is_control())
                        && (matches!(event.logical_key, NativeKey::Character(_))
                            || event.logical_key == NativeKey::Named(NamedKey::Space))
                        && !window.modifiers.super_key()
                        && (!window.modifiers.control_key() || window.modifiers.alt_key())
                });
                if let Some(text) = text {
                    changed = self.app.input_text(text);
                } else if let Some(key) = key_event(event.logical_key, window.modifiers) {
                    let single_press =
                        matches!(key, Key::Enter | Key::Space | Key::Tab | Key::BackTab);
                    if !event.repeat || !single_press {
                        changed = self.app.key(key);
                    }
                }
            }
            _ => {}
        }
        window.finish_input(&mut self.app, previous_volume, changed);
    }
}

fn play_pending_sounds(app: &mut impl DesktopApp, volume: u8) {
    while let Some(sound) = app.take_sound() {
        let cue = match sound {
            Sound::Button => Cue::Activate,
            Sound::Click => Cue::Toggle,
            Sound::Toast => Cue::Toast,
        };
        audio::play_at_volume(cue, volume);
    }
}

fn key_event(key: NativeKey, modifiers: ModifiersState) -> Option<Key> {
    if modifiers.control_key() || modifiers.super_key() || modifiers.alt_key() {
        return None;
    }
    Some(match key {
        NativeKey::Named(NamedKey::Tab) if modifiers.shift_key() => Key::BackTab,
        NativeKey::Named(NamedKey::Tab) => Key::Tab,
        NativeKey::Named(NamedKey::Enter) => Key::Enter,
        NativeKey::Named(NamedKey::Space) => Key::Space,
        NativeKey::Character(text) if text == " " => Key::Space,
        NativeKey::Named(NamedKey::ArrowLeft) => Key::Left,
        NativeKey::Named(NamedKey::ArrowRight) => Key::Right,
        NativeKey::Named(NamedKey::ArrowUp) => Key::Up,
        NativeKey::Named(NamedKey::ArrowDown) => Key::Down,
        NativeKey::Named(NamedKey::Home) => Key::Home,
        NativeKey::Named(NamedKey::End) => Key::End,
        NativeKey::Named(NamedKey::Escape) => Key::Escape,
        NativeKey::Named(NamedKey::Backspace) => Key::Backspace,
        NativeKey::Named(NamedKey::Delete) => Key::Delete,
        _ => return None,
    })
}
