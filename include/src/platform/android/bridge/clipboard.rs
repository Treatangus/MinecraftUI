/*! JNI 仅同步借用当前窗口的剪贴板服务，选区和编辑策略由同一份核心逻辑负责。 */
use super::{Boolean, with_host};
use crate::{Clipboard, ClipboardAction};
use jni::errors::LogErrorAndDefault;
use jni::objects::{JClass, JObject, JString, Reference};
use jni::{Env, EnvUnowned, JValue, jni_sig, jni_str};

/** 本次显式编辑操作的短期 JNI 借用，不能移到后台线程。 */
struct TextClipboard<'a, 'local, 'caller> {
    /** 当前线程的局部引用环境。 */
    env: &'a mut Env<'local>,
    /** Kotlin 传入的纯文本服务，在本次 JNI 返回后失效。 */
    service: JObject<'caller>,
}

impl Clipboard for TextClipboard<'_, '_, '_> {
    /** 仅读取系统提供的普通文本。空值和平台限制均视为没有可用数据。 */
    fn read_text(&mut self) -> Option<String> {
        let value = self
            .env
            .call_method(
                &self.service,
                jni_str!("readText"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )
            .ok()?
            .l()
            .ok()?;
        if value.is_null() {
            return None;
        }
        JString::cast_local(self.env, value)
            .ok()?
            .try_to_string(self.env)
            .ok()
    }

    /** 系统确认收到内容后才允许编辑器完成剪切。 */
    fn write_text(&mut self, text: &str) -> bool {
        let Ok(value) = JString::from_str(self.env, text) else {
            return false;
        };
        self.env
            .call_method(
                &self.service,
                jni_str!("writeText"),
                jni_sig!("(Ljava/lang/String;)Z"),
                &[JValue::from(&value)],
            )
            .and_then(|result| result.z())
            .unwrap_or(false)
    }
}

/** 核对仍在活动的编辑器会话后，将显式用户命令传给当前窗口。 */
#[unsafe(no_mangle)]
extern "system" fn Java_dev_minecraftui_android_Native_clipboard<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: i64,
    epoch: i64,
    action: i32,
    service: JObject<'caller>,
) -> Boolean {
    env.with_env(|env| -> jni::errors::Result<Boolean> {
        let action = match action {
            0 => ClipboardAction::Copy,
            1 => ClipboardAction::Cut,
            2 => ClipboardAction::Paste,
            _ => return Ok(0),
        };
        Ok(with_host(handle, |host| {
            if !host
                .app
                .scene_mut()
                .sync_text_state()
                .is_some_and(|state| state.session == epoch as u64)
            {
                return 0;
            }
            let mut clipboard = TextClipboard { env, service };
            Boolean::from(host.app.scene_mut().clipboard(action, &mut clipboard))
        }))
    })
    .resolve::<LogErrorAndDefault>()
}
