/*! 将系统文件对话框放到独立线程，完成后回到应用事件线程更新绑定。 */

use std::sync::{Arc, mpsc};

use crate::{MinecraftFilePicker, MinecraftFilePickerRequest, MinecraftFilePickerResult};

/** 在独立线程调用系统文件对话框并将结果送回所属窗口。 */
#[derive(Default)]
pub(super) struct DesktopFilePicker {
    /** 结果到达时唤醒所属窗口的线程安全回调。 */
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
    /** 正在执行的唯一请求编号及其结果接收端。 */
    pending: Option<(u64, mpsc::Receiver<MinecraftFilePickerResult>)>,
}

impl DesktopFilePicker {
    /** 绑定当前窗口事件循环的唤醒通道。 */
    pub(super) fn set_waker(&mut self, waker: Arc<dyn Fn() + Send + Sync>) {
        self.waker = Some(waker);
    }

    /** 取出尚未派发的请求并在工作线程打开选择器。 */
    pub(super) fn start(&mut self, picker: &MinecraftFilePicker) {
        if self.pending.is_some() {
            return;
        }
        let Some(request) = picker.take_request() else {
            return;
        };
        let id = request.id;
        let waker = self.waker.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        let worker = std::thread::Builder::new().name("minecraftui-file-picker".into());
        let started = worker.spawn(move || {
            let result = pick_files(request);
            if sender.send(result).is_ok()
                && let Some(waker) = waker
            {
                waker();
            }
        });
        if started.is_ok() {
            self.pending = Some((id, receiver));
        } else {
            picker.complete(id, MinecraftFilePickerResult::Failed);
        }
    }

    /** 在事件线程非阻塞地接收并验证请求编号，结果只交付一次。 */
    pub(super) fn finish(&mut self, picker: &MinecraftFilePicker) {
        let Some((id, receiver)) = &self.pending else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => MinecraftFilePickerResult::Failed,
        };
        let id = *id;
        self.pending = None;
        picker.complete(id, result);
    }
}

/** 按请求条件选择文件并在需要时读取受限大小的内容。 */
#[cfg(windows)]
fn pick_files(request: MinecraftFilePickerRequest) -> MinecraftFilePickerResult {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};

    use crate::{MinecraftFileLocation, MinecraftSelectedFile};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, OFN_ALLOWMULTISELECT, OFN_EXPLORER,
        OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let filter = filters(&request.accept);
    let mut result = vec![0u16; 64 * 1024];
    let mut flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if request.multiple {
        flags |= OFN_ALLOWMULTISELECT;
    }
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: result.as_mut_ptr(),
        nMaxFile: result.len() as u32,
        Flags: flags,
        ..OPENFILENAMEW::default()
    };
    /* SAFETY: 字符串以零结尾，结果缓冲区大小与传给系统的长度一致。 */
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        /* SAFETY: 当前线程刚调用系统对话框，读取的是该次调用结果。 */
        return if unsafe { CommDlgExtendedError() } == 0 {
            MinecraftFilePickerResult::Cancelled
        } else {
            MinecraftFilePickerResult::Failed
        };
    }
    let mut paths = result
        .split(|unit| *unit == 0)
        .take_while(|path| !path.is_empty());
    let Some(first) = paths.next() else {
        return MinecraftFilePickerResult::Cancelled;
    };
    let first = PathBuf::from(OsString::from_wide(first));
    /* 多选时第一个字符串是目录，后续字符串是该目录中的相对文件名。 */
    let paths: Vec<_> = if let Some(name) = paths.next() {
        std::iter::once(name)
            .chain(paths)
            .map(|path| first.join(OsString::from_wide(path)))
            .collect()
    } else {
        vec![first]
    };
    let mut files: Vec<_> = paths
        .into_iter()
        .map(|path| {
            let name = path
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            let size = path.metadata().ok().map(|metadata| metadata.len());
            let mime_type = path.extension().and_then(|extension| {
                let key = format!(".{}", extension.to_string_lossy());
                registry_string(&key, "Content Type")
            });
            MinecraftSelectedFile {
                location: MinecraftFileLocation::Path(path),
                name,
                size,
                mime_type,
            }
        })
        .collect();
    if let Some(max_bytes) = request.max_bytes {
        use std::io::Read;

        let Some(file) = files.pop() else {
            return MinecraftFilePickerResult::Cancelled;
        };
        let MinecraftFileLocation::Path(path) = &file.location else {
            return MinecraftFilePickerResult::Failed;
        };
        let mut bytes = Vec::new();
        let read = std::fs::File::open(path)
            .and_then(|source| source.take(max_bytes as u64 + 1).read_to_end(&mut bytes));
        return if read.is_ok() && bytes.len() <= max_bytes {
            MinecraftFilePickerResult::Read { file, bytes }
        } else {
            MinecraftFilePickerResult::Failed
        };
    }
    MinecraftFilePickerResult::Selected(files)
}

/** 将扩展名和 MIME 过滤条件编码为系统文件对话框要求的双零结尾字符串。 */
#[cfg(windows)]
fn filters(accept: &str) -> Vec<u16> {
    let mut extensions: Vec<_> = accept
        .split(',')
        .map(str::trim)
        .filter_map(|pattern| {
            if pattern.starts_with('.') {
                Some(pattern.to_owned())
            } else if !pattern.is_empty() && !pattern.contains('*') {
                registry_string(
                    &format!("MIME\\Database\\Content Type\\{pattern}"),
                    "Extension",
                )
            } else {
                None
            }
        })
        .filter(|extension| !extension.contains(['*', '?', ';', '\\', '/', '\0']))
        .map(|extension| format!("*{extension}"))
        .collect();
    extensions.sort_unstable();
    extensions.dedup();
    if extensions.is_empty() {
        return "*.*\0*.*\0\0".encode_utf16().collect();
    }
    let patterns = extensions.join(";");
    format!("{patterns}\0{patterns}\0*.*\0*.*\0\0")
        .encode_utf16()
        .collect()
}

/** 按系统注册信息查找文件扩展名与内容类型之间的映射。 */
#[cfg(windows)]
fn registry_string(key: &str, name: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_CLASSES_ROOT, RRF_RT_REG_SZ, RegGetValueW};

    let key: Vec<u16> = key.encode_utf16().chain([0]).collect();
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let mut buffer = [0u16; 256];
    let mut bytes = size_of_val(&buffer) as u32;
    /* SAFETY: 输入以零结尾，注册表读取由缓冲区字节长度限制。 */
    let status = unsafe {
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != 0 {
        return None;
    }
    let count = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    (count > 0).then(|| String::from_utf16_lossy(&buffer[..count]))
}

/** 当前未接入原生文件选择器的平台立即报告失败，让界面可重新操作。 */
#[cfg(not(windows))]
fn pick_files(_: MinecraftFilePickerRequest) -> MinecraftFilePickerResult {
    MinecraftFilePickerResult::Failed
}
