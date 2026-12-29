/*! 场景、应用状态与各平台宿主共用的 Gallery 接口。 */

/** 业务弹窗负责编辑草稿和提交。 */
pub mod dialogs;
/** 可以单独挂载的简短示例。示例与应用的完整展示页面在相同的编译环境下检查。 */
pub mod examples;
/** 共享 Gallery 的语言目录，派生跟随偏好和数值更新的文案。 */
mod locales;
/** Gallery 设置页的组合函数。文字、开关和数值字段使用框架公开的 Ore 控件。 */
pub mod settings;
/** Gallery 的响应式导航、共享状态和分类入口。 */
mod showcase;
/** Gallery 内可以跨页面和对话框使用的组合视图。 */
pub mod views;

use std::rc::Rc;

use minecraftui::{Application, Binding, UiState};
use showcase::Preview;

/** 各平台共用的轻量导航快照。只保存位置与显示偏好，不保存输入草稿或弹窗操作。 */
mod navigation;
pub use navigation::GalleryNavigation;

/** 每个 Gallery 窗口独立持有导航状态和框架应用。 */
pub struct Gallery {
    /** 可直接交给桌面或 Android 宿主的逻辑窗口。 */
    pub window: Application,
    /** 只属于示例应用的语言、选项和导航记录。 */
    pub state: GalleryState,
}

/** 与原生表面分开保留的应用状态。 */
pub struct GalleryState {
    /** 当前页面及各个示例的配置。 */
    preview: Preview,
    /** 根作用域显式登记、可随导航一起恢复的值。 */
    ui: Rc<UiState>,
}

impl Default for Gallery {
    /** 建立一份新的展示应用。 */
    fn default() -> Self {
        Self::new()
    }
}

impl Gallery {
    /** 组装示例、返回行为和加载演示。输入、调度、反馈和平台资源由框架处理。 */
    pub fn new() -> Self {
        let preview = Preview::new();
        let enabled = preview.enabled.clone();
        let volume = preview.volume.clone();
        let mask = preview.clone();
        let mut started = None;
        let window = showcase::window(&preview)
            .volume(Binding::derive(move || {
                if enabled.get() { volume.get() } else { 0 }
            }))
            .on_frame(move |now| {
                if !mask.mask_visible() {
                    started = None;
                    return None;
                }
                let elapsed = now.saturating_sub(*started.get_or_insert(now));
                if elapsed < 1800 {
                    return Some(1800 - elapsed);
                }
                mask.close_mask();
                started = None;
                None
            });
        #[cfg(feature = "inspector")]
        let window = window.with_inspector(preview.inspector.clone());
        let ui = window
            .scene()
            .root_context()
            .expect("Gallery 挂载了 Ui 根作用域");
        Self {
            window,
            state: GalleryState { preview, ui },
        }
    }
}

impl GalleryState {
    /** 切换系统语言，保留用户明确选择的语言。 */
    pub fn set_locale(&self, language_tag: &str) {
        self.preview.set_system_locale(language_tag);
    }

    /** 将业务偏好和版本化的导航快照放入同一份窗口状态。 */
    pub fn save_window(&self) -> String {
        format!(
            "{}\n{}",
            self.snapshot(),
            self.navigation_snapshot().encode()
        )
    }

    /** 两部分独立校验，损坏的导航快照不会影响有效的音量偏好。 */
    pub fn restore_window(&self, value: &str) {
        let Some((options, navigation)) = value.split_once('\n') else {
            return;
        };
        if let Ok(snapshot) = options.parse() {
            self.restore(snapshot);
        }
        if let Some(navigation) = GalleryNavigation::decode(navigation) {
            self.restore_navigation(navigation);
        }
    }

    /** 进程重建前保存声音设置和分段滑块的档位。高位沿用旧协议的保留区。 */
    pub fn snapshot(&self) -> i64 {
        let enabled = i64::from(self.preview.enabled.get());
        let volume = i64::from(self.preview.volume.get());
        let level = i64::from(self.preview.intensity.get()) + 1;
        enabled | (volume << 8) | (level << 16)
    }

    /** 兼容未保存滑块的旧快照。较早版本的连续值取最近的五档之一。 */
    pub fn restore(&self, snapshot: i64) {
        self.preview.enabled.set(snapshot & 1 != 0);
        self.preview.volume.set(((snapshot >> 8) as u8).min(100));
        if let Some(level) = ((snapshot >> 16) as u8).checked_sub(1) {
            self.preview
                .intensity
                .set(((level.min(100) + 12) / 25) * 25);
        }
    }

    /** 将可恢复的界面状态与当前导航合并。 */
    pub fn navigation_snapshot(&self) -> GalleryNavigation {
        let mut navigation = self.preview.navigation_snapshot();
        navigation.ui_state = Some(self.ui.snapshot());
        navigation
    }

    /** 先恢复作用域中的待用值，再进入目标页面。 */
    pub fn restore_navigation(&self, state: GalleryNavigation) {
        if let Some(snapshot) = &state.ui_state {
            self.ui.restore_pending(snapshot);
        }
        self.preview.restore_navigation(state);
    }
}

/** Gallery 示例采用的逻辑尺寸。应用可以自行定义宽度和字号。 */
mod dimensions;
