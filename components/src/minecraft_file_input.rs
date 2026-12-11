//! 选取文件的控件及宿主请求通道。普通文件选择仅传递元数据。

use std::{cell::RefCell, path::PathBuf, rc::Rc};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    InputSource, Insets, Label, Layout, Node, Rect, Signal, Sound, ValueChange, VisualState,
};

use crate::{
    MinecraftFormField,
    ore_ui::{Bevel, paint_framed, rect},
    oreui_colors::{DISABLED_EDGE, INK, SURFACE, SURFACE_LIGHT, TEXT, TEXT_MUTED},
};

const FONT_SIZE: f32 = 15.0;
const MAX_VISIBLE_FILES: usize = 8;
type Change = Rc<RefCell<dyn FnMut(ValueChange<Vec<MinecraftSelectedFile>>)>>;
type Completion = Box<dyn FnOnce(MinecraftFilePickerResult)>;

/// 文件路径或由系统文件提供者交付的 URI。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MinecraftFileLocation {
    Path(PathBuf),
    Uri(String),
}

/// 文件选择器返回的元数据，无需将文件本身加载进控件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MinecraftSelectedFile {
    pub location: MinecraftFileLocation,
    pub name: String,
    pub size: Option<u64>,
    pub mime_type: Option<String>,
}

/// 系统选择器的调用参数。宿主应在完成后返回相同请求 ID。
#[derive(Clone, Debug)]
pub struct MinecraftFilePickerRequest {
    pub id: u64,
    pub accept: String,
    pub multiple: bool,
    /// 指定后读取单个文件，至多允许这些字节。
    pub max_bytes: Option<usize>,
}

#[derive(Clone, Debug)]
pub enum MinecraftFilePickerResult {
    Selected(Vec<MinecraftSelectedFile>),
    Read {
        file: MinecraftSelectedFile,
        bytes: Vec<u8>,
    },
    Cancelled,
    Failed,
}

#[derive(Default)]
struct PickerState {
    next_id: u64,
    request: Option<MinecraftFilePickerRequest>,
    completion: Option<(u64, Completion)>,
}

/// 控件和宿主共享的文件选择通道，一次最多处理一个请求。
#[derive(Clone, Default)]
pub struct MinecraftFilePicker(Rc<RefCell<PickerState>>);

impl MinecraftFilePicker {
    /// 单次读取的上限，避免文档提供者返回过大的数据。
    pub const MAX_READ_BYTES: usize = 8 * 1024 * 1024;

    /// 宿主在分发 UI 事件后取走需要打开的请求。
    pub fn take_request(&self) -> Option<MinecraftFilePickerRequest> {
        self.0.borrow_mut().request.take()
    }

    /// 在界面线程提交结果。超过当前会话的结果会被忽略。
    pub fn complete(&self, id: u64, result: MinecraftFilePickerResult) -> bool {
        let completion = {
            let mut state = self.0.borrow_mut();
            if !state.completion.as_ref().is_some_and(|(key, _)| *key == id) {
                return false;
            }
            state.request = None;
            state.completion.take()
        };
        if let Some((_, callback)) = completion {
            callback(result);
        }
        true
    }

    /// 请求系统选择一个文件并读取其内容。读取失败与取消分别报告。
    pub fn read_file(
        &self,
        accept: impl Into<String>,
        max_bytes: usize,
        callback: impl FnOnce(MinecraftFilePickerResult) + 'static,
    ) -> bool {
        if max_bytes == 0 {
            return false;
        }
        self.request(
            accept.into(),
            false,
            Some(max_bytes.min(Self::MAX_READ_BYTES)),
            Box::new(callback),
        )
    }

    fn request(
        &self,
        accept: String,
        multiple: bool,
        max_bytes: Option<usize>,
        callback: Completion,
    ) -> bool {
        let mut state = self.0.borrow_mut();
        if state.completion.is_some() {
            return false;
        }
        state.next_id = state.next_id.wrapping_add(1);
        let id = state.next_id;
        state.request = Some(MinecraftFilePickerRequest {
            id,
            accept,
            multiple,
            max_bytes,
        });
        state.completion = Some((id, callback));
        true
    }
}

/// 文件区域的三种布局预设。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftFileInputVariant {
    #[default]
    Dropzone,
    Compact,
    Button,
}

/// 显示选中的文件名和体积，激活后交给宿主打开系统选择器。
pub struct MinecraftFileInput {
    picker: MinecraftFilePicker,
    files: Option<Signal<Vec<MinecraftSelectedFile>>>,
    accept: String,
    variant: MinecraftFileInputVariant,
    multiple: bool,
    disabled: Binding<bool>,
    readonly: Binding<bool>,
    required: bool,
    label: Binding<String>,
    description: Binding<String>,
    hint: Binding<String>,
    prompt: Binding<String>,
    invalid_text: Binding<String>,
    failure_text: Binding<String>,
    required_text: Binding<String>,
    on_change: Option<Change>,
}

impl MinecraftFileInput {
    pub fn new(picker: MinecraftFilePicker) -> Self {
        Self {
            picker,
            files: None,
            accept: String::new(),
            variant: MinecraftFileInputVariant::Dropzone,
            multiple: false,
            disabled: false.into(),
            readonly: false.into(),
            required: false,
            label: "".into(),
            description: "".into(),
            hint: "".into(),
            prompt: "Choose files".into(),
            invalid_text: "Some files do not match the allowed types.".into(),
            failure_text: "The file picker could not open.".into(),
            required_text: "Select a file.".into(),
            on_change: None,
        }
    }

    pub fn bind_files(mut self, files: Signal<Vec<MinecraftSelectedFile>>) -> Self {
        self.files = Some(files);
        self
    }

    /// 接受逗号分隔的文件扩展名、MIME 类型或 MIME 通配符。
    pub fn accept(mut self, accept: impl Into<String>) -> Self {
        self.accept = accept.into();
        self
    }

    pub fn variant(mut self, variant: MinecraftFileInputVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = label.into();
        self
    }

    pub fn description(mut self, description: impl Into<Binding<String>>) -> Self {
        self.description = description.into();
        self
    }

    pub fn hint(mut self, hint: impl Into<Binding<String>>) -> Self {
        self.hint = hint.into();
        self
    }

    pub fn prompt(mut self, prompt: impl Into<Binding<String>>) -> Self {
        self.prompt = prompt.into();
        self
    }

    pub fn invalid_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.invalid_text = text.into();
        self
    }

    pub fn failure_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.failure_text = text.into();
        self
    }

    pub fn required_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.required_text = text.into();
        self
    }

    pub fn on_change(
        mut self,
        callback: impl FnMut(ValueChange<Vec<MinecraftSelectedFile>>) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum FileError {
    #[default]
    None,
    Required,
    InvalidType,
    PickerFailed,
}

struct FileInputState {
    files: Signal<Vec<MinecraftSelectedFile>>,
    error: Signal<FileError>,
}

impl Component for MinecraftFileInput {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let state = cx.state(|| FileInputState {
            files: Signal::new(Vec::new()),
            error: Signal::new(FileError::None),
        });
        let files = self.files.clone().unwrap_or_else(|| state.files.clone());
        let current = files.get();
        let blocked = {
            let disabled = self.disabled.clone();
            let readonly = self.readonly.clone();
            Binding::derive(move || disabled.get() || readonly.get())
        };
        let update = Rc::new(FileUpdate {
            files,
            error: state.error.clone(),
            blocked: blocked.clone(),
            accept: parse_accept(&self.accept),
            multiple: self.multiple,
            required: self.required,
            on_change: self.on_change.clone(),
        });
        let mut names: Vec<_> = current
            .iter()
            .take(MAX_VISIBLE_FILES)
            .map(file_display)
            .collect();
        if current.len() > MAX_VISIBLE_FILES {
            names.push(format!("+{}", current.len() - MAX_VISIBLE_FILES));
        }
        let field = FileSurface {
            picker: self.picker.clone(),
            variant: self.variant,
            accept: self.accept.clone(),
            prompt: self.prompt.clone(),
            files: names,
            disabled: self.disabled.clone(),
            update: update.clone(),
        };
        let error = match state.error.get() {
            FileError::None => None,
            FileError::Required if !current.is_empty() => None,
            FileError::Required => Some(&self.required_text),
            FileError::InvalidType => Some(&self.invalid_text),
            FileError::PickerFailed => Some(&self.failure_text),
        };
        let show_clear = !current.is_empty();
        let mut form_field = MinecraftFormField::new()
            .label(self.label.clone())
            .description(self.description.clone())
            .hint(self.hint.clone())
            .disabled(self.disabled.clone())
            .required(self.required)
            .content(move || {
                let mut children =
                    vec![Node::component("browse", Layout::default(), field.clone())];
                if show_clear {
                    children.push(Node::component(
                        "clear",
                        Layout {
                            width: Some(36.0),
                            ..Layout::default()
                        },
                        ClearFiles {
                            update: update.clone(),
                        },
                    ));
                }
                vec![Node::row("field", Layout::default(), 4.0, children)]
            });
        if let Some(error) = error {
            form_field = form_field.error(error.clone());
        }
        Element::new(Rect::new(0.0)).with_children(
            0.0,
            vec![Node::component("form_field", Layout::default(), form_field)],
        )
    }
}

struct FileUpdate {
    files: Signal<Vec<MinecraftSelectedFile>>,
    error: Signal<FileError>,
    blocked: Binding<bool>,
    accept: Vec<String>,
    multiple: bool,
    required: bool,
    on_change: Option<Change>,
}

impl FileUpdate {
    fn apply(&self, result: MinecraftFilePickerResult, source: InputSource) {
        if self.blocked.get() {
            return;
        }
        let MinecraftFilePickerResult::Selected(mut files) = result else {
            if matches!(result, MinecraftFilePickerResult::Failed) {
                self.error.set(FileError::PickerFailed);
            }
            return;
        };
        let count = files.len();
        files.retain(|file| accepts(&self.accept, file));
        let error = if count != files.len() {
            FileError::InvalidType
        } else if files.is_empty() && self.required {
            FileError::Required
        } else {
            FileError::None
        };
        if !self.multiple {
            files.truncate(1);
        }
        let old_value = self.files.get();
        self.error.set(error);
        if self.files.set(files.clone())
            && let Some(callback) = &self.on_change
        {
            callback.borrow_mut()(ValueChange {
                old_value,
                new_value: files,
                source,
            });
        }
    }
}

#[derive(Clone)]
struct FileSurface {
    picker: MinecraftFilePicker,
    accept: String,
    variant: MinecraftFileInputVariant,
    prompt: Binding<String>,
    files: Vec<String>,
    disabled: Binding<bool>,
    update: Rc<FileUpdate>,
}

impl Component for FileSurface {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let picker = self.picker.clone();
        let accept = self.accept.clone();
        let update = self.update.clone();
        Element::new(FilePaint {
            variant: self.variant,
            prompt: self.prompt.clone(),
            files: self.files.clone(),
            disabled: self.disabled.clone(),
        })
        .with_activation(Activation::button(
            self.update.blocked.clone(),
            move |source| {
                let output = update.clone();
                picker
                    .request(
                        accept.clone(),
                        update.multiple,
                        None,
                        Box::new(move |result| {
                            output.apply(result, source);
                        }),
                    )
                    .then_some(Sound::Click)
            },
        ))
    }
}

struct ClearFiles {
    update: Rc<FileUpdate>,
}

impl Component for ClearFiles {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let update = self.update.clone();
        let blocked = self.update.blocked.clone();
        let muted = blocked.clone();
        let element = Rect::new(44.0)
            .with_fill(Binding::derive(move || {
                if muted.get() { DISABLED_EDGE } else { SURFACE }
            }))
            .with_label(Label::new("×", 20.0, TEXT).centered(), Insets::default());
        Element::new(element).with_activation(Activation::button(blocked, move |source| {
            update.apply(MinecraftFilePickerResult::Selected(Vec::new()), source);
            Some(Sound::Click)
        }))
    }
}

struct FilePaint {
    variant: MinecraftFileInputVariant,
    prompt: Binding<String>,
    files: Vec<String>,
    disabled: Binding<bool>,
}

impl ElementExt for FilePaint {
    fn height(&self) -> f32 {
        let minimum: f32 = match self.variant {
            MinecraftFileInputVariant::Dropzone => 96.0,
            MinecraftFileInputVariant::Compact => 56.0,
            MinecraftFileInputVariant::Button => 44.0,
        };
        minimum.max(44.0 + self.files.len() as f32 * 22.0)
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let disabled = self.disabled.get();
        let active = !disabled && (state.hovered || state.focused);
        let face = if active { SURFACE_LIGHT } else { SURFACE };
        let border = if state.focused { TEXT } else { INK };
        if self.variant == MinecraftFileInputVariant::Dropzone && !state.focused {
            rect(out, bounds.x, bounds.y, bounds.width, bounds.height, face);
            dashed_border(out, bounds, border);
        } else {
            paint_framed(
                out,
                bounds,
                Bevel::highlighted(face, 10, 4),
                border,
                (2.0, INK),
            );
        }
        let content = padding.unwrap_or(Insets::from(12.0)).apply(bounds);
        let centered = self.variant == MinecraftFileInputVariant::Button;
        let line = Bounds {
            height: 22.0,
            ..content
        };
        Label::paint_text(
            out,
            &self.prompt.get(),
            line,
            FONT_SIZE,
            TEXT_MUTED,
            centered,
        );
        let color = if disabled { TEXT_MUTED } else { TEXT };
        for (index, file) in self.files.iter().enumerate() {
            let y = line.y + (index + 1) as f32 * line.height;
            if y + line.height > content.y + content.height {
                break;
            }
            Label::paint_text(out, file, Bounds { y, ..line }, FONT_SIZE, color, centered);
        }
    }
}

fn dashed_border(out: &mut Vec<Command>, bounds: Bounds, color: u32) {
    const EDGE: f32 = 2.0;
    const DASH: f32 = 6.0;
    const STEP: usize = 10;
    for x in (0..bounds.width.ceil() as usize)
        .step_by(STEP)
        .map(|x| x as f32)
    {
        let width = DASH.min(bounds.width - x);
        rect(out, bounds.x + x, bounds.y, width, EDGE, color);
        rect(
            out,
            bounds.x + x,
            bounds.y + bounds.height - EDGE,
            width,
            EDGE,
            color,
        );
    }
    for y in (STEP..bounds.height.ceil() as usize)
        .step_by(STEP)
        .map(|y| y as f32)
    {
        let height = DASH.min(bounds.height - EDGE - y);
        rect(out, bounds.x, bounds.y + y, EDGE, height, color);
        rect(
            out,
            bounds.x + bounds.width - EDGE,
            bounds.y + y,
            EDGE,
            height,
            color,
        );
    }
}

fn file_display(file: &MinecraftSelectedFile) -> String {
    match file.size {
        None => file.name.clone(),
        Some(size) if size < 1024 => format!("{}  {} B", file.name, size),
        Some(size) if size < 1024 * 1024 => {
            format!("{}  {:.1} KB", file.name, size as f64 / 1024.0)
        }
        Some(size) => format!("{}  {:.1} MB", file.name, size as f64 / (1024.0 * 1024.0)),
    }
}

fn parse_accept(accept: &str) -> Vec<String> {
    accept
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

fn accepts(patterns: &[String], file: &MinecraftSelectedFile) -> bool {
    if patterns.is_empty() {
        return true;
    }
    let name = file.name.to_ascii_lowercase();
    let mime = file.mime_type.as_deref().unwrap_or("").to_ascii_lowercase();
    patterns.iter().any(|pattern| {
        if pattern == "*/*" {
            true
        } else if pattern.starts_with('.') {
            name.ends_with(pattern)
        } else if let Some(prefix) = pattern.strip_suffix('*') {
            prefix.is_empty() || (!mime.is_empty() && mime.starts_with(prefix))
        } else {
            mime == *pattern
        }
    })
}
