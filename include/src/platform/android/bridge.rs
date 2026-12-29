/*! 框架的原生窗口会话和 JNI 入口。所有场景访问均在拥有 Activity 的 UI 线程上进行。 */
/** 接入 Android 剪贴板并管理文本读写。 */
mod clipboard;

use super::{Activity, AndroidHost, FACTORY, LocaleHandler, key_from_code, pointer_from_action};
use crate::{
    Application, Insets, MinecraftFileLocation, MinecraftFilePicker, MinecraftFilePickerResult,
    MinecraftSelectedFile, SemanticRole,
};
use jni::errors::LogErrorAndDefault;
use jni::objects::{JByteArray, JClass, JObject, JObjectArray, JString, Reference};
use jni::{EnvUnowned, jni_sig, jni_str};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

/** 为系统 Bundle 的其余内容预留空间，禁止在这里保存图片和大文件。 */
const MAX_STATE_BYTES: usize = 192 * 1024;

/** 当前 JNI 调用有效的运行环境。 */
type Env = *mut c_void;
/** Java 传入或接收的局部引用。 */
type Object = *mut c_void;
/** 与系统 jboolean 保持相同的单字节布局。 */
type Boolean = u8;

/** Android Activity 对应的独立窗口、业务状态及无障碍索引。 */
struct Session {
    /** 保留当前应用和原生绘制表面的 Android 宿主。 */
    host: AndroidHost<Application>,
    /** 当前窗口显式登记的轻量保存策略。 */
    save: Option<Box<dyn Fn() -> String>>,
    /** 与当前窗口同寿命的系统语言变更回调。 */
    locale: Option<LocaleHandler>,
    /** 最近向辅助服务发布的节点编号及对应的控件路径。 */
    semantic_paths: BTreeMap<i32, Vec<String>>,
}

impl Session {
    /** 按需生成可见节点。ID 来自稳定路径，跨语言切换和滚动复用。 */
    fn semantic_rows(&mut self) -> Vec<String> {
        let mut paths = BTreeMap::new();
        let mut rows = Vec::new();
        for node in self.host.app.scene().semantics() {
            let mut label = node.label;
            if let Some(description) = node.description
                && !description.is_empty()
                && description != label
            {
                if !label.is_empty() {
                    label.push_str(" · ");
                }
                label.push_str(&description);
            }
            if node.role == SemanticRole::Backdrop
                || (node.role == SemanticRole::Group && label.is_empty())
            {
                continue;
            }
            let mut hash = DefaultHasher::new();
            node.path.hash(&mut hash);
            let mut id = hash.finish() as i32 & 0x3fff_ffff;
            /* 与系统保留的负编号分开。避免碰撞使旧快照的操作命中另一个控件。 */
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
            /* 标签放在最后一列，保留文案里的制表符和换行。输入框仅传语义名称。 */
            rows.push(format!(
                "{id}\t{role}\t{}\t{}\t{}\t{}\t{}\t{}\t{checked}\t{}",
                bounds.x,
                bounds.y,
                bounds.x + bounds.width,
                bounds.y + bounds.height,
                u8::from(node.focused),
                u8::from(node.disabled),
                label,
            ));
        }
        self.semantic_paths = paths;
        rows
    }
}

thread_local! {
    /** 仅在拥有窗口的界面线程上保存原生会话。 */
    static SESSIONS: RefCell<BTreeMap<i64, Session>> = const { RefCell::new(BTreeMap::new()) };
}
/** 为新会话分配独立的 Java 层句柄。 */
static NEXT_HANDLE: AtomicI64 = AtomicI64::new(1);

/** 拦截异常，避免 Rust 展开跨越 JNI 边界。 */
fn boundary<T: Default>(call: impl FnOnce() -> T) -> T {
    /* Rust 恐慌不能穿过 JNI 边界，失败时返回调用方约定的默认值。 */
    catch_unwind(AssertUnwindSafe(call)).unwrap_or_default()
}

/** 按句柄查找当前线程拥有的会话并执行操作。 */
fn with_session<T: Default>(handle: i64, call: impl FnOnce(&mut Session) -> T) -> T {
    /* 每个会话的界面、渲染器和事件回调归 Activity 线程所有。 */
    boundary(|| {
        SESSIONS.with(|sessions| {
            sessions
                .borrow_mut()
                .get_mut(&handle)
                .map_or_else(T::default, call)
        })
    })
}

/** 借用会话关联的 Android 宿主处理平台操作。 */
fn with_host<T: Default>(handle: i64, call: impl FnOnce(&mut AndroidHost<Application>) -> T) -> T {
    with_session(handle, |session| call(&mut session.host))
}

/** 创建界面会话并把句柄交给 Activity。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_create<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    saved: JString<'caller>,
) -> i64 {
    env.with_env(|env| -> jni::errors::Result<i64> {
        let saved = if saved.is_null() {
            None
        } else {
            Some(saved.try_to_string(env)?)
        };
        Ok(boundary(|| {
            let Some(create) = FACTORY.get() else {
                return 0;
            };
            let Activity {
                window,
                save,
                locale,
            } = create(saved.as_deref().filter(|s| s.len() <= MAX_STATE_BYTES));
            let handle = NEXT_HANDLE.fetch_add(1, Ordering::Relaxed);
            let session = Session {
                host: AndroidHost::new(window),
                save,
                locale,
                semantic_paths: BTreeMap::new(),
            };
            SESSIONS.with(|sessions| sessions.borrow_mut().insert(handle, session));
            handle
        }))
    })
    .resolve::<LogErrorAndDefault>()
}

/** 销毁指定会话并释放对应的窗口资源。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_destroy(
    _env: Env,
    _class: Object,
    handle: i64,
) {
    boundary(|| SESSIONS.with(|sessions| sessions.borrow_mut().remove(&handle)));
}

/** 注册用于请求下一帧的 Java 回调。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_setFrameWaker<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
    runnable: JObject<'caller>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let waker: Option<crate::WindowWake> = if runnable.is_null() {
            None
        } else {
            let vm = env.get_java_vm()?;
            /* JNI 只持有弱引用，关闭后 Activity 和视图可以被回收。 */
            let runnable = env.new_weak_ref(&runnable)?;
            Some(Arc::new(move || {
                let _: jni::errors::Result<()> = vm.attach_current_thread_for_scope(|env| {
                    if let Some(runnable) = runnable.upgrade_local(env)? {
                        env.call_method(&runnable, jni_str!("run"), jni_sig!("()V"), &[])?;
                    }
                    Ok(())
                });
            }))
        };
        with_session(handle, |session| {
            session.host.app.set_dispatch_waker(waker.clone());
            session
                .host
                .app
                .set_frame_waker(waker.map(|wake| Rc::new(move || wake()) as Rc<dyn Fn()>));
        });
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/** 将 Android 语言设置转交应用。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_setLocale<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
    language_tag: JString<'caller>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let language_tag = language_tag.try_to_string(env)?;
        with_session(handle, |session| {
            if let Some(notify) = &session.locale {
                notify(&language_tag);
            }
        });
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/** 通知渲染器原生绘图表面发生变化。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_surfaceChanged(
    _env: Env,
    _class: Object,
    handle: i64,
    use_swapchain: Boolean,
) {
    with_host(handle, |host| host.surface_changed(use_swapchain != 0));
}

/** 恢复暂停的界面会话。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_resume(
    _env: Env,
    _class: Object,
    handle: i64,
) {
    with_host(handle, |host| host.resume());
}

/** 暂停不可见窗口的帧调度。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_pause(
    _env: Env,
    _class: Object,
    handle: i64,
) {
    with_host(handle, |host| {
        host.pause();
    });
}

/** 响应 Android 内存压力通知并释放可回收资源。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_trimMemory(
    _env: Env,
    _class: Object,
    handle: i64,
) {
    with_session(handle, |session| {
        session.semantic_paths.clear();
        session.host.trim();
    });
}

/** 导出当前界面的无障碍节点数据。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_semanticNodes<'caller>(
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

/** 派发 Android 无障碍服务请求的节点操作。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_semanticAction(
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
        session.host.app.set_time(time_ms.max(0) as u64);
        Boolean::from(match action {
            0 => session.host.app.activate_semantic(path),
            1 | 2 => session.host.app.adjust_semantic(path, action == 1),
            _ => false,
        })
    })
}

/** 同步 Android 宿主的窗口配置。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_configure(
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

/** 导出可用于恢复界面状态的快照。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_snapshot<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
) -> Object {
    env.with_env(|env| -> jni::errors::Result<Object> {
        let state = with_session(handle, |session| {
            let data = match &session.save {
                Some(save) => save(),
                None => session.host.app.snapshot().as_json().to_owned(),
            };
            (data.len() <= MAX_STATE_BYTES).then_some(data)
        });
        let Some(state) = state else {
            return Ok(std::ptr::null_mut());
        };
        Ok(JString::from_str(env, state)?.as_raw().cast())
    })
    .resolve::<LogErrorAndDefault>()
}

/** 更新原生窗口可用尺寸。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_resize(
    _env: Env,
    _class: Object,
    handle: i64,
    width: f32,
    height: f32,
) {
    with_host(handle, |host| host.resize(width, height));
}

/** 将触摸或指针事件派发到当前界面。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_pointer(
    _env: Env,
    _class: Object,
    handle: i64,
    action: i32,
    x: f32,
    y: f32,
    time_ms: i64,
    tool: i32,
) -> Boolean {
    let Some(pointer) = pointer_from_action(action, x, y) else {
        return 0;
    };
    with_session(handle, |session| {
        let time = time_ms.max(0) as u64;
        Boolean::from(match tool {
            1 => session.host.app.touch_at(pointer, time),
            2 | 4 => session.host.app.pen_at(pointer, time),
            _ => session.host.app.pointer_at(pointer, time),
        })
    })
}

/** 将硬件按键事件转交焦点控件。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_key(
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
        session.host.app.set_time(time_ms.max(0) as u64);
        Boolean::from(session.host.app.key(key))
    })
}

/** 查询当前焦点是否需要输入法。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_acceptsText(
    _env: Env,
    _class: Object,
    handle: i64,
) -> Boolean {
    with_session(handle, |session| {
        Boolean::from(session.host.app.accepts_text())
    })
}

/** 查询输入法目标是否允许多行文本。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_textMultiline(
    _env: Env,
    _class: Object,
    handle: i64,
) -> Boolean {
    with_session(handle, |session| {
        Boolean::from(session.host.app.text_multiline())
    })
}

/** 向当前编辑目标提交文本。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_inputText<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
    text: JString<'caller>,
) -> Boolean {
    env.with_env(|env| -> jni::errors::Result<Boolean> {
        let text = text.try_to_string(env)?;
        Ok(with_session(handle, |session| {
            Boolean::from(session.host.app.input_text(&text))
        }))
    })
    .resolve::<LogErrorAndDefault>()
}

/** 读取输入法同步所需的文本和选区。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_textState<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
) -> Object {
    env.with_env(|env| -> jni::errors::Result<Object> {
        let Some(state) = with_session(handle, |session| session.host.app.text_state()) else {
            return Ok(std::ptr::null_mut());
        };
        let (start, end) = state
            .composing
            .map_or((-1, -1), |range| (range.start as i64, range.end as i64));
        let caret = state.caret_bounds.unwrap_or_default();
        /* 输入标志与 EditingState.kt 一致。低位为密码，其余位分别为数字、负号和小数点。 */
        let flags = u8::from(state.obscured)
            | match state.keyboard {
                crate::KeyboardType::Text => 0,
                crate::KeyboardType::Number { signed, decimal } => {
                    2 | (u8::from(signed) << 2) | (u8::from(decimal) << 3)
                }
            };
        /* 最后一列可包含换行和制表符，前十个字段均为数值。 */
        let wire = format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            state.session,
            state.anchor,
            state.caret,
            start,
            end,
            flags,
            caret.x,
            caret.y,
            caret.width,
            caret.height,
            state.text
        );
        Ok(JString::from_str(env, wire)?.as_raw().cast())
    })
    .resolve::<LogErrorAndDefault>()
}

/** 执行输入法发起的编辑操作。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_editText<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
    epoch: i64,
    op: i32,
    first: i32,
    second: i32,
    text: JString<'caller>,
) -> Boolean {
    use crate::{EditCommand, TextUnit};
    env.with_env(|env| -> jni::errors::Result<Boolean> {
        let text = text.try_to_string(env)?;
        Ok(with_session(handle, |session| {
            if session.host.app.inspecting()
                || !session
                    .host
                    .app
                    .scene_mut()
                    .sync_text_state()
                    .is_some_and(|state| state.session == epoch as u64)
            {
                return 0;
            }
            let left = first.max(0) as usize;
            let right = second.max(0) as usize;
            let command = match op {
                0 => {
                    let cursor = if first > 0 { None } else { Some(0) };
                    EditCommand::Preedit {
                        text: &text,
                        cursor,
                    }
                }
                1 => EditCommand::FinishPreedit,
                2 => EditCommand::CancelPreedit,
                3 => EditCommand::Select {
                    anchor: left,
                    caret: right,
                },
                4 | 5 => EditCommand::DeleteSurrounding {
                    before: left,
                    after: right,
                    unit: if op == 4 {
                        TextUnit::Utf16
                    } else {
                        TextUnit::CodePoints
                    },
                },
                6 => EditCommand::SelectAll,
                7 => EditCommand::Undo,
                8 => EditCommand::Redo,
                11 => EditCommand::Submit,
                9 => {
                    if let Some(key) = key_from_code(first) {
                        EditCommand::Extend(key)
                    } else {
                        return 0;
                    }
                }
                10 => {
                    if text.is_empty() {
                        return Boolean::from(
                            session.host.app.edit_text(EditCommand::CancelPreedit),
                        );
                    }
                    let previous = session.host.app.text_state();
                    let changed = session.host.app.input_text(&text);
                    /* InputConnection 的正位置相对插入末尾，零或负位置相对插入起点。 */
                    if changed
                        && first != 1
                        && let Some(current) = session.host.app.scene_mut().sync_text_state()
                        && current.session == epoch as u64
                    {
                        let start = previous.map_or(0, |state| {
                            state
                                .composing
                                .map_or(state.caret.min(state.anchor), |range| range.start)
                        });
                        let target = if first > 0 {
                            current.caret.saturating_add(left - 1)
                        } else {
                            start.saturating_sub(first.unsigned_abs() as usize)
                        };
                        session.host.app.edit_text(EditCommand::Select {
                            anchor: target,
                            caret: target,
                        });
                    }
                    return Boolean::from(changed);
                }
                _ => return 0,
            };
            Boolean::from(session.host.app.edit_text(command))
        }))
    })
    .resolve::<LogErrorAndDefault>()
}

/** 播放界面积累的待处理音效。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_playPendingSounds(
    _env: Env,
    _class: Object,
    handle: i64,
) {
    with_host(handle, AndroidHost::play_pending_sounds);
}

/** 取出等待系统文件选择器处理的请求。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_takeFilePickerRequest<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
) -> Object {
    env.with_env(|env| -> jni::errors::Result<Object> {
        let request = with_session(handle, |session| {
            session.host.app.file_picker()?.take_request()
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

/** 将文件选择结果回传给请求者。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_finishFilePicker<'caller>(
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
                /* 每个记录使用独立局部引用帧，支持系统一次返回多个文件。 */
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
            session
                .host
                .app
                .file_picker()
                .is_some_and(|picker| picker.complete(id as u64, result))
        });
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/** 按需读取实际提交统计，避免在每个原生绘制回调上创建 Java 对象。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_renderStatus<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
) -> Object {
    env.with_env(|env| -> jni::errors::Result<Object> {
        let Some(status) = with_host(handle, |host| Some(host.render_status())) else {
            return Ok(std::ptr::null_mut());
        };
        Ok(JString::from_str(env, status)?.as_raw().cast())
    })
    .resolve::<LogErrorAndDefault>()
}

/** 绘制并提交 Android 窗口的当前帧。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_render(
    env: Env,
    _class: Object,
    handle: i64,
    surface: Object,
    density: f32,
    time_ms: i64,
) -> i64 {
    with_host(handle, |host| {
        /* SAFETY: Android 保证 env 和 Java Surface 引用在本次调用期间有效。 */
        let report = unsafe { host.render(env, surface, density, time_ms.max(0) as u64) };
        if report.status == crate::FrameStatus::Failed {
            return Some(-2);
        }
        report
            .next_frame_ms
            .and_then(|delay| i64::try_from(delay).ok())
    })
    .unwrap_or(-1)
}
