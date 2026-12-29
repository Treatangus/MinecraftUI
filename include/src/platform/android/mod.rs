/*! Android 的原生表面、声音和生命周期与桌面复用同一份应用。 */
use crate::{Application, Command, Insets, Sound};
/** 管理 Android 宿主资源和生命周期。 */
mod host;
/** 获取原生窗口并向其提交渲染帧。 */
mod surface;
pub use host::AndroidApp;
pub use host::{AndroidHost, key_from_code, pointer_from_action};
pub use minecraftui_audio::AudioSession;
use std::sync::OnceLock;
pub use surface::{Frame, render_surface};

/** 向 Java 宿主公开界面会话的 JNI 入口。 */
mod bridge;

/** 每次由 Android 创建逻辑窗口时单独组装的应用和可选系统回调。 */
pub struct Activity {
    /** 由平台宿主接管的应用，不持有 Java Activity 引用。 */
    window: Application,
    /** 由应用决定需要随这个窗口保存的内容，默认只保存显式登记的界面状态。 */
    save: Option<Box<dyn Fn() -> String>>,
    /** 系统语言变化时通知应用，业务可以保留用户的显式选择。 */
    locale: Option<LocaleHandler>,
}

/** 由 UI 线程同步回传有效的系统语言标签。 */
type LocaleHandler = Box<dyn Fn(&str)>;

/** 进程内只登记入口函数，不共享任何一个 Activity 的场景或业务状态。 */
static FACTORY: OnceLock<fn(Option<&str>) -> Activity> = OnceLock::new();

impl Activity {
    /** 接入已经配置过资源或恢复过状态的应用。 */
    pub fn new(window: Application) -> Self {
        Self {
            window,
            save: None,
            locale: None,
        }
    }

    /** 约定自己的轻量保存格式，创建函数会在首次声明前收到原字符串。
     * 超过 192 KiB 的结果会被丢弃，文件、纹理等大对象应由应用另外管理。
     */
    pub fn on_save_state(mut self, save: impl Fn() -> String + 'static) -> Self {
        self.save = Some(Box::new(save));
        self
    }

    /** 监听操作系统的语言切换。回调在界面线程执行。 */
    pub fn on_locale(mut self, update: impl Fn(&str) + 'static) -> Self {
        self.locale = Some(Box::new(update));
        self
    }
}

/** 为动态库装载入口登记创建函数。重复登记会拒绝装载，防止跨应用错误共享。 */
#[doc(hidden)]
pub fn register(create: fn(Option<&str>) -> Activity) -> i32 {
    if FACTORY.set(create).is_ok() {
        jni::sys::JNI_VERSION_1_6
    } else {
        jni::sys::JNI_ERR
    }
}

/** 在应用的 cdylib 中登记 Android 入口。传入普通根函数即可自动保存和恢复 UiSnapshot。
 * 需要自定义资源、系统语言或快照策略时，使用 android_main!(create = build)，
 * 其中 build 接收 Option<&str> 并返回 minecraftui::android::Activity。
 */
#[macro_export]
macro_rules! android_main {
    ($root:path) => {
        $crate::android_main!(@register |saved| {
            let window = match saved.and_then($crate::UiSnapshot::from_json) {
                Some(snapshot) => $crate::Application::restore(&snapshot, $root),
                None => $crate::Application::new($root),
            };
            $crate::android::Activity::new(window)
        });
    };
    (create = $create:path) => {
        $crate::android_main!(@register $create);
    };
    (@register $create:expr) => {
        /** Android 装载动态库时登记窗口创建函数。JavaVM 指针不跨调用持有。 */
        #[unsafe(no_mangle)]
        #[allow(non_snake_case)]
        pub extern "system" fn JNI_OnLoad(
            _: *mut ::std::ffi::c_void,
            _: *mut ::std::ffi::c_void,
        ) -> i32 {
            $crate::android::register($create)
        }
    };
}

impl AndroidApp for Application {
    /** 采用应用为本窗口指定的绘制策略。 */
    fn render_mode(&self) -> crate::RenderMode {
        self.render_mode()
    }

    /** 采用应用为本窗口指定的提交方式。 */
    fn presentation_mode(&self) -> crate::PresentationMode {
        self.presentation_mode()
    }

    /** 提供当前窗口的检查器，供宿主在成功提交后记录实际后端与耗时。 */
    #[cfg(feature = "inspector")]
    fn render_inspector(&self) -> Option<&crate::Inspector> {
        self.inspector()
    }

    /** 收到内存压力时回收可重建的图片缓存。 */
    fn trim_resources(&mut self) {
        Application::trim_resources(self);
    }

    /** 更新图片资源所需的物理密度。 */
    fn set_device_scale(&mut self, scale: f32) {
        self.scene_mut().set_device_scale(scale);
    }

    /** 接收 Surface 的逻辑宽高。 */
    fn layout(&mut self, width: f32, height: f32) {
        self.resize(width, height);
    }

    /** 暂停分发，保留绑定和组件树。 */
    fn suspend(&mut self) {
        Application::suspend(self);
    }

    /** 重新建立绘制目标后恢复同一个窗口。 */
    fn resume(&mut self) {
        Application::resume(self);
    }

    /** 将系统字体大小和安全边距发给已挂载的内容。 */
    fn configure(&mut self, font_scale: f32, safe: Insets) {
        self.scene_mut().set_font_scale(font_scale);
        self.scene_mut().set_safe_area(safe);
    }

    /** 让宿主在一次命令借用内完成向表面的提交。 */
    fn draw(&mut self, now_ms: u64, render: impl FnOnce(&[Command]) -> bool) -> bool {
        self.with_prepared_frame(now_ms, |_, commands| render(commands))
    }

    /** 把应用资源交给当前窗口的短音效会话。 */
    fn sound_assets(&self) -> Vec<(Sound, std::sync::Arc<[u8]>)> {
        Application::sound_assets(self)
    }

    /** 取走当前帧下一条有效反馈音。 */
    fn take_sound(&mut self) -> Option<Sound> {
        Application::take_sound(self)
    }

    /** 应用音量和场景设置合并后的百分比。 */
    fn sound_volume(&self) -> u8 {
        Application::sound_volume(self)
    }

    /** 返回场景和应用合并后的下次唤醒时间。 */
    fn frame_delay(&self) -> Option<u64> {
        Application::frame_delay(self)
    }
}
