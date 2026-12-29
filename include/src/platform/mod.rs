/*! 将平台输入、呈现与窗口生命周期连接到应用。 */

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
/** 桌面窗口和系统服务。 */
pub mod desktop;

#[cfg(target_os = "android")]
/** Android 原生窗口、生命周期和 JNI 入口。 */
pub mod android;
