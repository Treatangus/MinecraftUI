use jni::errors::LogErrorAndDefault;
use jni::objects::{JByteArray, JClass, JObject, JObjectArray, JString, Reference};
use jni::{EnvUnowned, jni_sig, jni_str};
use minecraftui_backend_android::{AndroidApp, AndroidHost, key_from_code, pointer_from_action};
use minecraftui_core::{Command, Insets, SemanticRole, Sound};
use minecraftui_gallery::{
    Gallery, GalleryNavigation, MinecraftFileLocation, MinecraftFilePicker,
    MinecraftFilePickerResult, MinecraftSelectedFile,
};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};

type Env = *mut c_void;
type Object = *mut c_void;
type Boolean = u8;

struct Session {
    gallery: Gallery,
    semantic_paths: BTreeMap<i32, Vec<String>>,
}

impl Session {
    /// 按需生成可见节点。ID 来自稳定路径，跨语言切换和滚动复用。
    fn semantic_rows(&mut self) -> Vec<String> {
        let mut paths = BTreeMap::new();
        let mut rows = Vec::new();
        for node in self.gallery.semantics() {
            if node.role == SemanticRole::Backdrop
                || (node.role == SemanticRole::Group && node.label.is_empty())
            {
                continue;
            }
            let mut hash = DefaultHasher::new();
            node.path.hash(&mut hash);
            let mut id = hash.finish() as i32 & 0x3fff_ffff;
            // 与系统保留的负编号分开。避免碰撞使旧快照的操作命中另一个控件。
            while paths.contains_key(&id)
                || self
                    .semantic_paths
                    .get(&id)
                    .is_some_and(|path| path != &node.path)
            {
                id = (id + 1) & 0x3fff_ffff;
            }
            paths.insert(id, node.path);
            let role = match node.role {
                SemanticRole::TextField => "EditText",
                SemanticRole::Slider => "SeekBar",
                SemanticRole::ScrollView => "ScrollView",
                SemanticRole::Button | SemanticRole::Option => "Button",
                SemanticRole::Checkbox => "CheckBox",
                SemanticRole::Radio => "RadioButton",
                SemanticRole::Switch => "Switch",
                SemanticRole::Group | SemanticRole::Backdrop => "TextView",
            };
            let checked = match node.checked {
                Some(false) => 0,
                Some(true) => 1,
                None if node.role == SemanticRole::Checkbox => 2,
                None => -1,
            };
            let bounds = node.bounds;
            // 标签放在最后一列，保留文案里的制表符和换行。输入框仅传语义名称。
            rows.push(format!(
                "{id}\t{role}\t{}\t{}\t{}\t{}\t{}\t{}\t{checked}\t{}",
                bounds.x,
                bounds.y,
                bounds.x + bounds.width,
                bounds.y + bounds.height,
                u8::from(node.focused),
                u8::from(node.disabled),
                node.label,
            ));
        }
        self.semantic_paths = paths;
        rows
    }
}

impl AndroidApp for Session {
    fn layout(&mut self, width: f32, height: f32) {
        self.gallery.layout(width, height);
    }

    fn configure(&mut self, font_scale: f32, safe: Insets) {
        self.gallery.set_font_scale(font_scale);
        self.gallery
            .set_safe_area(safe.left, safe.top, safe.right, safe.bottom);
    }

    fn draw(&mut self, now_ms: u64, render: impl FnOnce(&[Command]) -> bool) -> bool {
        self.gallery
            .with_prepared_frame(now_ms, |_, commands| render(commands))
    }

    fn frame_delay(&self) -> Option<u64> {
        self.gallery.frame_delay()
    }
}

thread_local! {
    static SESSIONS: RefCell<BTreeMap<i64, AndroidHost<Session>>> = const { RefCell::new(BTreeMap::new()) };
}
static NEXT_HANDLE: AtomicI64 = AtomicI64::new(1);

fn boundary<T: Default>(call: impl FnOnce() -> T) -> T {
    // Rust 恐慌不能穿过 JNI 边界，失败时返回调用方约定的默认值。
    catch_unwind(AssertUnwindSafe(call)).unwrap_or_default()
}

fn with_host<T: Default>(handle: i64, call: impl FnOnce(&mut AndroidHost<Session>) -> T) -> T {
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

fn with_session<T: Default>(handle: i64, call: impl FnOnce(&mut Session) -> T) -> T {
    with_host(handle, |host| call(&mut host.app))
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
        let session = AndroidHost::new(Session {
            gallery,
            semantic_paths: BTreeMap::new(),
        });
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
    with_host(handle, |host| {
        while host.app.gallery.take_sound().is_some() {}
        host.trim();
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_trimMemory(
    _env: Env,
    _class: Object,
    handle: i64,
) {
    with_host(handle, |host| {
        host.app.semantic_paths.clear();
        host.trim();
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_semanticNodes<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
) -> Object {
    env.with_env(|env| -> jni::errors::Result<Object> {
        let rows = with_session(handle, Session::semantic_rows);
        let empty = JString::from_str(env, "")?;
        let array = JObjectArray::<JString>::new(env, rows.len(), &empty)?;
        for (index, row) in rows.into_iter().enumerate() {
            env.with_local_frame(4, |env| -> jni::errors::Result<()> {
                let row = JString::from_str(env, row)?;
                array.set_element(env, index, &row)
            })?;
        }
        Ok(array.into_raw().cast())
    })
    .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_semanticAction(
    _env: Env,
    _class: Object,
    handle: i64,
    id: i32,
    action: i32,
    time_ms: i64,
) -> Boolean {
    with_session(handle, |session| {
        let Some(path) = session.semantic_paths.get(&id) else {
            return 0;
        };
        session.gallery.set_time(time_ms.max(0) as u64);
        Boolean::from(match action {
            0 => session.gallery.activate_semantic(path),
            1 | 2 => session.gallery.adjust_semantic(path, action == 1),
            _ => false,
        })
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_gallery_Native_configure(
    _env: Env,
    _class: Object,
    handle: i64,
    font_scale: f32,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
) {
    with_host(handle, |host| {
        host.configure(font_scale, Insets::new(left, top, right, bottom))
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
            "2\t{}\t{}\t{compact}\t{}\t{}\t{}\t{}",
            state.page,
            state.language,
            state.sidebar_scroll,
            state.content_scroll,
            u8::from(state.examples_disabled),
            state.sidebar_appearance,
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
        // 第 2 版最多八个字段，多出的分隔符说明快照格式有误。
        let parts: Vec<_> = saved.splitn(9, '\t').collect();
        let [
            version,
            page,
            language,
            compact,
            sidebar_scroll,
            content_scroll,
            disabled,
            appearance @ ..,
        ] = parts.as_slice()
        else {
            return Ok(());
        };
        let sidebar_appearance = match (*version, appearance) {
            ("1", []) => "",
            ("2", [value]) if !value.contains(['\r', '\n']) => *value,
            _ => return Ok(()),
        };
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
                sidebar_appearance: sidebar_appearance.to_owned(),
            })
        });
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
    with_host(handle, |host| host.resize(width, height));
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
    touch: Boolean,
) -> Boolean {
    let Some(pointer) = pointer_from_action(action, x, y) else {
        return 0;
    };
    with_session(handle, |session| {
        let time = time_ms.max(0) as u64;
        Boolean::from(if touch != 0 {
            session.gallery.touch_at(pointer, time)
        } else {
            session.gallery.pointer_at(pointer, time)
        })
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
    let Some(key) = key_from_code(code) else {
        return 0;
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
    with_host(handle, |host| {
        // SAFETY: Android 保证 env 和 Java Surface 引用在本次调用期间有效。
        unsafe { host.render(env, surface, density, time_ms.max(0) as u64) }
    })
    .and_then(|delay| i64::try_from(delay).ok())
    .unwrap_or(-1)
}
