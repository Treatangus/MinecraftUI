/*! Windows 窗口的显式纯文本剪贴板操作，按一次按键的作用域持有系统资源。 */
use minecraftui_runtime::{Clipboard, ClipboardAction};
use windows_sys::Win32::{
    Foundation::GlobalFree,
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
        },
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        Ole::CF_UNICODETEXT,
    },
};
use winit::{
    keyboard::{Key, ModifiersState, NamedKey},
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

/** 识别显式操作。不要截获 AltGr 组合键产生的正常字符。 */
pub(super) fn shortcut(key: &Key, modifiers: ModifiersState) -> Option<ClipboardAction> {
    use ClipboardAction::{Copy, Cut, Paste};
    if modifiers.alt_key() || modifiers.super_key() {
        return None;
    }
    match key {
        Key::Named(NamedKey::Copy) => Some(Copy),
        Key::Named(NamedKey::Cut) => Some(Cut),
        Key::Named(NamedKey::Paste) => Some(Paste),
        Key::Named(NamedKey::Insert) if modifiers.control_key() => Some(Copy),
        Key::Named(NamedKey::Insert) if modifiers.shift_key() => Some(Paste),
        Key::Named(NamedKey::Delete) if modifiers.shift_key() => Some(Cut),
        Key::Character(letter) if modifiers.control_key() => {
            match letter.to_ascii_lowercase().as_str() {
                "c" => Some(Copy),
                "x" => Some(Cut),
                "v" => Some(Paste),
                _ => None,
            }
        }
        _ => None,
    }
}

/** 仅在当前按键回调内打开剪贴板，所有早返回路径都自动关闭。 */
pub(super) struct SystemClipboard;

impl SystemClipboard {
    /** 复制需要由实际窗口持有剪贴板。其他进程占用时立即返回，禁止阻塞事件循环。 */
    pub(super) fn for_window(window: &Window) -> Option<Self> {
        let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        /* SAFETY: 事件循环仍持有该窗口，句柄由 winit 提供。 */
        (unsafe { OpenClipboard(handle.hwnd.get() as _) } != 0).then(|| Self)
    }
}

impl Drop for SystemClipboard {
    /** 每次成功打开只关闭一次，已提交的内存继续由系统持有。 */
    fn drop(&mut self) {
        /* SAFETY: 仅成功取得系统剪贴板访问权时构造此对象，且在调用线程释放。 */
        unsafe {
            CloseClipboard();
        }
    }
}

impl Clipboard for SystemClipboard {
    /** 在系统报告的缓冲长度内查找终止符。拒绝没有终止符或包含无效代理项的数据。 */
    fn read_text(&mut self) -> Option<String> {
        /* SAFETY: 剪贴板已经打开，系统内存只在锁定期间读取，不取得所有权。 */
        unsafe {
            let data = GetClipboardData(CF_UNICODETEXT.into());
            if data.is_null() {
                return None;
            }
            let bytes = GlobalSize(data);
            if bytes < 2 || bytes > isize::MAX as usize {
                return None;
            }
            let ptr = GlobalLock(data).cast::<u16>();
            if ptr.is_null() {
                return None;
            }
            let units = std::slice::from_raw_parts(ptr, bytes / 2);
            let text = units
                .iter()
                .position(|&u| u == 0)
                .and_then(|n| String::from_utf16(&units[..n]).ok());
            GlobalUnlock(data);
            text
        }
    }

    /** 准备好 UTF-16 数据后才替换旧内容。只有提交成功才转移内存所有权。 */
    fn write_text(&mut self, text: &str) -> bool {
        if text.is_empty() || text.contains('\0') {
            return false;
        }
        let data: Vec<u16> = text.encode_utf16().chain([0]).collect();
        /* SAFETY: 分配的字节数与源切片完全相等，锁定写入后先解锁再交给系统。
         * 提交失败时调用方仍然拥有分配的内存，须自行释放。 */
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, size_of_val(data.as_slice()));
            if memory.is_null() {
                return false;
            }
            let target = GlobalLock(memory).cast::<u16>();
            if !target.is_null() {
                std::ptr::copy_nonoverlapping(data.as_ptr(), target, data.len());
                GlobalUnlock(memory);
                if EmptyClipboard() != 0
                    && !SetClipboardData(CF_UNICODETEXT.into(), memory).is_null()
                {
                    return true;
                }
            }
            GlobalFree(memory);
            false
        }
    }
}

/** 验证剪贴板快捷键与常规文本输入的区分。 */
#[cfg(test)]
mod tests {
    use super::*;

    /** 只检测键盘映射，不读取或覆盖开发机上的系统剪贴板。 */
    #[test]
    fn shortcuts_leave_alt_gr_and_unmodified_letters_to_the_editor() {
        for (letter, action) in [
            ("x", ClipboardAction::Cut),
            ("C", ClipboardAction::Copy),
            ("v", ClipboardAction::Paste),
        ] {
            let key = Key::Character(letter.into());
            assert_eq!(shortcut(&key, ModifiersState::CONTROL), Some(action));
            assert_eq!(
                shortcut(&key, ModifiersState::CONTROL | ModifiersState::ALT),
                None
            );
            assert_eq!(shortcut(&key, ModifiersState::empty()), None);
        }
        assert_eq!(
            shortcut(&Key::Named(NamedKey::Insert), ModifiersState::SHIFT),
            Some(ClipboardAction::Paste)
        );
    }
}
