use jni::errors::LogErrorAndDefault;
use jni::objects::{JByteArray, JClass, JObject, JObjectArray, JString, Reference};
use jni::{EnvUnowned, jni_sig, jni_str};
use minecraftui_backend_android::render_surface;
use minecraftui_core::{Key, Pointer, Sound};
use minecraftui_gallery::{
    Gallery, GalleryNavigation, MinecraftFileLocation, MinecraftFilePicker,
    MinecraftFilePickerResult, MinecraftSelectedFile,
};
use minecraftui_skia::{MAX_FRAME_BYTES, Renderer};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};

type Env = *mut c_void;
type Object = *mut c_void;
type Boolean = u8;

struct Session {
    gallery: Gallery,
    renderer: Renderer,
    viewport: Option<(f32, f32)>,
}

impl Session {
    fn resize(&mut self, width: f32, height: f32) {
        if self.viewport != Some((width, height)) {
            self.gallery.layout(width, height);
            self.viewport = Some((width, height));
        }
    }
}

thread_local! {
    static SESSIONS: RefCell<BTreeMap<i64, Session>> = const { RefCell::new(BTreeMap::new()) };
}
static NEXT_HANDLE: AtomicI64 = AtomicI64::new(1);

fn boundary<T: Default>(call: impl FnOnce() -> T) -> T {
    // Rust 恐慌不能穿过 JNI 边界，失败时返回调用方约定的默认值。
    catch_unwind(AssertUnwindSafe(call)).unwrap_or_default()
}

fn with_session<T: Default>(handle: i64, call: impl FnOnce(&mut Session) -> T) -> T {
    // 每个会话的界面、渲染器和事件回调归 Activity 线程所有。
    boundary(|| {
        SESSIONS.with(|sessions| {
            sessions
                .borrow_mut()
                .get_mut(&handle)
                .map_or_else(T::default, call)
        })
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_create(
    _env: Env,
    _class: Object,
    saved_state: i64,
    has_saved_state: Boolean,
) -> i64 {
    boundary(|| {
        let handle = NEXT_HANDLE.fetch_add(1, Ordering::Relaxed);
        let mut gallery = Gallery::new();
        if has_saved_state != 0 {
            gallery.restore(
                saved_state & 1 != 0,
                (saved_state >> 8) as u8,
                (saved_state >> 32) as u32,
            );
            // 旧版状态没有分段滑块，预留字节为零。
            if let Some(level) = ((saved_state >> 16) as u8).checked_sub(1) {
                gallery.restore_segmented_level(level);
            }
        }
        let session = Session {
            gallery,
            renderer: Renderer::new(),
            viewport: None,
        };
        SESSIONS.with(|sessions| sessions.borrow_mut().insert(handle, session));
        handle
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_destroy(
    _env: Env,
    _class: Object,
    handle: i64,
) {
    boundary(|| SESSIONS.with(|sessions| sessions.borrow_mut().remove(&handle)));
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_setFrameWaker<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
    runnable: JObject<'caller>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let waker: Option<Rc<dyn Fn()>> = if runnable.is_null() {
            None
        } else {
            let vm = env.get_java_vm()?;
            // JNI 只持有弱引用，关闭后 Activity 和视图可以被回收。
            let runnable = env.new_weak_ref(&runnable)?;
            Some(Rc::new(move || {
                let _: jni::errors::Result<()> = vm.attach_current_thread_for_scope(|env| {
                    if let Some(runnable) = runnable.upgrade_local(env)? {
                        env.call_method(&runnable, jni_str!("run"), jni_sig!("()V"), &[])?;
                    }
                    Ok(())
                });
            }))
        };
        with_session(handle, |session| session.gallery.set_frame_waker(waker));
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_setLocale<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
    language_tag: JString<'caller>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let language_tag = language_tag.try_to_string(env)?;
        with_session(handle, |session| session.gallery.set_locale(&language_tag));
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_pause(
    _env: Env,
    _class: Object,
    handle: i64,
) {
    with_session(handle, |session| {
        while session.gallery.take_sound().is_some() {}
        session.renderer.trim();
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_snapshot(
    _env: Env,
    _class: Object,
    handle: i64,
) -> i64 {
    with_session(handle, |session| {
        let (enabled, volume, activations) = session.gallery.snapshot();
        let segmented = i64::from(session.gallery.segmented_level()) + 1;
        i64::from(enabled)
            | (i64::from(volume) << 8)
            | (segmented << 16)
            | (i64::from(activations) << 32)
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_snapshotNavigation<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
) -> Object {
    env.with_env(|env| -> jni::errors::Result<Object> {
        let state = with_session(handle, |session| {
            Some(session.gallery.navigation_snapshot())
        });
        let Some(state) = state else {
            return Ok(std::ptr::null_mut());
        };
        // Bundle 按版本保存这一小段导航数据，页面使用稳定名称。
        let compact = state.compact_sidebar.map_or(0, |value| 1 + u8::from(value));
        let wire = format!(
            "1\t{}\t{}\t{compact}\t{}\t{}\t{}",
            state.page,
            state.language,
            state.sidebar_scroll,
            state.content_scroll,
            u8::from(state.examples_disabled)
        );
        Ok(JString::from_str(env, wire)?.as_raw().cast())
    })
    .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_restoreNavigation<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
    saved: JString<'caller>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let saved = saved.try_to_string(env)?;
        let parts: Vec<_> = saved.split('\t').collect();
        if let [
            "1",
            page,
            language,
            compact,
            sidebar_scroll,
            content_scroll,
            disabled,
        ] = parts.as_slice()
        {
            let compact_sidebar = match *compact {
                "1" => Some(false),
                "2" => Some(true),
                _ => None,
            };
            with_session(handle, |session| {
                session.gallery.restore_navigation(GalleryNavigation {
                    page: (*page).to_owned(),
                    language: (*language).to_owned(),
                    compact_sidebar,
                    sidebar_scroll: sidebar_scroll.parse().unwrap_or_default(),
                    content_scroll: content_scroll.parse().unwrap_or_default(),
                    examples_disabled: *disabled == "1",
                })
            });
        }
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_resize(
    _env: Env,
    _class: Object,
    handle: i64,
    width: f32,
    height: f32,
) {
    if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
        with_session(handle, |session| session.resize(width, height));
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_pointer(
    _env: Env,
    _class: Object,
    handle: i64,
    action: i32,
    x: f32,
    y: f32,
    time_ms: i64,
) -> Boolean {
    if !x.is_finite() || !y.is_finite() {
        return 0;
    }
    let pointer = match action {
        0 => Pointer::Move { x, y },
        1 => Pointer::Down { x, y },
        2 => Pointer::Up { x, y },
        3 => Pointer::Cancel,
        4 => Pointer::Scroll { delta_y: y },
        _ => return 0,
    };
    with_session(handle, |session| {
        Boolean::from(session.gallery.pointer_at(pointer, time_ms.max(0) as u64))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_key(
    _env: Env,
    _class: Object,
    handle: i64,
    code: i32,
    time_ms: i64,
) -> Boolean {
    let key = match code {
        0 => Key::Tab,
        1 => Key::BackTab,
        2 => Key::Enter,
        3 => Key::Space,
        4 => Key::Left,
        5 => Key::Right,
        6 => Key::Up,
        7 => Key::Down,
        8 => Key::Home,
        9 => Key::End,
        10 => Key::Escape,
        11 => Key::Backspace,
        12 => Key::Delete,
        _ => return 0,
    };
    with_session(handle, |session| {
        session.gallery.set_time(time_ms.max(0) as u64);
        Boolean::from(session.gallery.key(key))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_acceptsText(
    _env: Env,
    _class: Object,
    handle: i64,
) -> Boolean {
    with_session(handle, |session| {
        Boolean::from(session.gallery.accepts_text())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_textMultiline(
    _env: Env,
    _class: Object,
    handle: i64,
) -> Boolean {
    with_session(handle, |session| {
        Boolean::from(session.gallery.text_multiline())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_inputText<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
    text: JString<'caller>,
) -> Boolean {
    env.with_env(|env| -> jni::errors::Result<Boolean> {
        let text = text.try_to_string(env)?;
        Ok(with_session(handle, |session| {
            Boolean::from(session.gallery.input_text(&text))
        }))
    })
    .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_takeSound(
    _env: Env,
    _class: Object,
    handle: i64,
) -> i32 {
    with_session(handle, |session| {
        let effect = match session.gallery.take_sound() {
            Some(Sound::Button) => 1,
            Some(Sound::Click) => 2,
            Some(Sound::Toast) => 3,
            None => return 0,
        };
        let (_, volume, _) = session.gallery.snapshot();
        effect | (i32::from(volume) << 8)
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_takeFilePickerRequest<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
) -> Object {
    env.with_env(|env| -> jni::errors::Result<Object> {
        let request = with_session(handle, |session| {
            session.gallery.file_picker().take_request()
        });
        let Some(request) = request else {
            return Ok(std::ptr::null_mut());
        };
        let wire = format!(
            "{}\n{}\n{}\n{}",
            request.id,
            u8::from(request.multiple),
            request.max_bytes.unwrap_or(0),
            request.accept
        );
        Ok(JString::from_str(env, wire)?.as_raw().cast())
    })
    .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_finishFilePicker<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
    id: i64,
    status: i32,
    files: JObjectArray<'caller, JString<'caller>>,
    bytes: JByteArray<'caller>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let result = match status {
            1 => MinecraftFilePickerResult::Cancelled,
            0 => {
                let mut selected = Vec::new();
                // 每个记录使用独立局部引用帧，支持系统一次返回多个文件。
                for start in (0..files.len(env)?).step_by(4) {
                    let file = env.with_local_frame(8, |env| -> jni::errors::Result<_> {
                        let [uri, name, size, mime] =
                            [start, start + 1, start + 2, start + 3].map(|index| {
                                files
                                    .get_element(env, index)
                                    .and_then(|value| value.try_to_string(env))
                            });
                        let mime = mime?;
                        Ok(MinecraftSelectedFile {
                            location: MinecraftFileLocation::Uri(uri?),
                            name: name?,
                            size: size?.parse().ok(),
                            mime_type: (!mime.is_empty()).then_some(mime),
                        })
                    })?;
                    selected.push(file);
                }
                if bytes.is_null() {
                    MinecraftFilePickerResult::Selected(selected)
                } else if bytes.len(env)? > MinecraftFilePicker::MAX_READ_BYTES {
                    MinecraftFilePickerResult::Failed
                } else if let [file] = selected.as_mut_slice() {
                    MinecraftFilePickerResult::Read {
                        file: file.clone(),
                        bytes: env.convert_byte_array(&bytes)?,
                    }
                } else {
                    MinecraftFilePickerResult::Failed
                }
            }
            _ => MinecraftFilePickerResult::Failed,
        };
        with_session(handle, |session| {
            session.gallery.file_picker().complete(id as u64, result)
        });
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_render(
    env: Env,
    _class: Object,
    handle: i64,
    surface: Object,
    density: f32,
    time_ms: i64,
) -> i64 {
    if !density.is_finite() || density <= 0.0 {
        return -1;
    }
    with_session(handle, |session| {
        // SAFETY: Android 保证 env 和 Java Surface 引用在本次调用期间有效。
        let posted = unsafe {
            render_surface(env, surface, MAX_FRAME_BYTES, |frame| {
                session.resize(frame.width as f32 / density, frame.height as f32 / density);
                session
                    .gallery
                    .with_prepared_frame(time_ms.max(0) as u64, |_, commands| {
                        session.renderer.draw(
                            commands,
                            frame.pixels,
                            frame.width,
                            frame.height,
                            frame.row_bytes,
                            density,
                        )
                    })
            })
        };
        posted
            .then(|| session.gallery.frame_delay())
            .flatten()
            .and_then(|delay| i64::try_from(delay).ok())
    })
    .unwrap_or(-1)
}
