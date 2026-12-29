/*! 选取文件的控件及宿主请求通道。普通文件选择仅传递元数据。 */

use std::{
    cell::RefCell,
    path::PathBuf,
    rc::{Rc, Weak},
};

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    InputSource, Insets, Label, Layout, Node, Rect, Signal, Sound, ValueChange, VisualState,
};

use crate::{
    MinecraftFormField,
    minecraft_locale_provider::control_message,
    ore_ui::{Bevel, paint_framed, rect},
    oreui_colors::{DISABLED_EDGE, INK, SURFACE, SURFACE_LIGHT, TEXT, TEXT_MUTED},
};

/** 已选文件名称的字号。 */
const FONT_SIZE: f32 = 15.0;
/** 文件框内同时展示的文件数上限。 */
const MAX_VISIBLE_FILES: usize = 8;
/** 每次文件请求仅消费一次的完成回调。 */
type Completion = Box<dyn FnOnce(MinecraftFilePickerResult)>;

/** 文件路径或由系统文件提供者交付的 URI。 */
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MinecraftFileLocation {
    /** 本地文件系统路径。 */
    Path(/** 操作系统可直接打开的本地路径。 */ PathBuf),
    /** 平台资源地址。 */
    Uri(/** 由系统文档服务授予访问权限的资源标识。 */ String),
}

/** 文件选择器返回的元数据，无需将文件本身加载进控件。 */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MinecraftSelectedFile {
    /** 文件路径或平台提供的资源地址。 */
    pub location: MinecraftFileLocation,
    /** 文件的显示名称。 */
    pub name: String,
    /** 平台报告的文件字节数，未知时为空。 */
    pub size: Option<u64>,
    /** 平台返回的媒体类型。 */
    pub mime_type: Option<String>,
}

/** 系统选择器的调用参数。宿主应在完成后返回相同请求 ID。 */
#[derive(Clone, Debug)]
pub struct MinecraftFilePickerRequest {
    /** 与宿主返回结果匹配的文件请求编号。 */
    pub id: u64,
    /** 接受的文件类型限制。 */
    pub accept: String,
    /** 是否允许同时选择多个文件。 */
    pub multiple: bool,
    /** 指定后读取单个文件，至多允许这些字节。 */
    pub max_bytes: Option<usize>,
}

/** 系统文件服务完成、取消或失败后的返回值。 */
#[derive(Clone, Debug)]
pub enum MinecraftFilePickerResult {
    /** 用户已选择文件。 */
    Selected(/** 本次选择返回的文件信息，保持系统返回顺序。 */ Vec<MinecraftSelectedFile>),
    /** 已读取目标文件的内容。 */
    Read {
        /** 系统返回的文件名称、位置与类型。 */
        file: MinecraftSelectedFile,
        /** 对应文件的原始字节，未经过文本解码。 */
        bytes: Vec<u8>,
    },
    /** 用户取消文件选择。 */
    Cancelled,
    /** 文件服务未能完成请求。 */
    Failed,
}

/** 跟踪文件选择请求和对应的返回目标。 */
#[derive(Default)]
struct PickerState {
    /** 用于区分相邻两次文件选择的请求编号。 */
    next_id: u64,
    /** 当前请求及其有效性检查所需的数据。 */
    request: Option<MinecraftFilePickerRequest>,
    /** 只能消费一次的文件选择结果回调。 */
    completion: Option<(u64, Completion)>,
}

/** 控件和宿主共享的文件选择通道，一次最多处理一个请求。 */
#[derive(Clone, Default)]
pub struct MinecraftFilePicker(
    /** 在当前窗口内共享的待处理请求和结果接收状态。 */ Rc<RefCell<PickerState>>,
);

impl MinecraftFilePicker {
    /** 单次读取的上限，避免文档提供者返回过大的数据。 */
    pub const MAX_READ_BYTES: usize = 8 * 1024 * 1024;

    /** 宿主在分发 UI 事件后取走需要打开的请求。 */
    pub fn take_request(&self) -> Option<MinecraftFilePickerRequest> {
        self.0.borrow_mut().request.take()
    }

    /** 在界面线程提交结果。超过当前会话的结果会被忽略。 */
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

    /** 请求系统选择一个文件并读取其内容。读取失败与取消分别报告。 */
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

    /** 发起一次文件选择，并将返回值限定到当前请求。 */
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

/** 文件区域的三种布局预设。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftFileInputVariant {
    /** 使用大面积文件选择区。 */
    #[default]
    Dropzone,
    /** 使用较小的占位和留白。 */
    Compact,
    /** 使用按钮触发选择。 */
    Button,
}

/** 显示选中的文件名和体积，激活后交给宿主打开系统选择器。 */
pub struct MinecraftFileInput {
    /** 宿主提供的文件选择服务。 */
    picker: MinecraftFilePicker,
    /** 当前已选择的文件。 */
    files: Option<Signal<Vec<MinecraftSelectedFile>>>,
    /** 允许选择的文件类型。 */
    accept: String,
    /** 当前选用的外观预设。 */
    variant: MinecraftFileInputVariant,
    /** 是否允许同时选择多项。 */
    multiple: bool,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否阻止用户改写当前值。 */
    readonly: Binding<bool>,
    /** 是否要求存在有效值。 */
    required: bool,
    /** 展示给用户的标签。 */
    label: Binding<String>,
    /** 标题或字段下的补充说明。 */
    description: Binding<String>,
    /** 输入或校验提示。 */
    hint: Binding<String>,
    /** 未选择文件时的引导文字。 */
    prompt: Option<Binding<String>>,
    /** 文件类型不合要求时的提示。 */
    invalid_text: Option<Binding<String>>,
    /** 宿主文件服务失败时的提示。 */
    failure_text: Option<Binding<String>>,
    /** 未选择必填文件时的提示。 */
    required_text: Option<Binding<String>>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<Vec<MinecraftSelectedFile>>>,
}

impl MinecraftFileInput {
    /** 接入宿主文件选择器，创建文件输入。 */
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
            prompt: None,
            invalid_text: None,
            failure_text: None,
            required_text: None,
            on_change: None,
        }
    }

    /** 使用自定义宿主的文件选择通道。 */
    pub fn picker(mut self, picker: MinecraftFilePicker) -> Self {
        self.picker = picker;
        self
    }

    /** 双向绑定已经选择的文件。 */
    pub fn bind_files(mut self, files: impl Into<Signal<Vec<MinecraftSelectedFile>>>) -> Self {
        self.files = Some(files.into());
        self
    }

    /** 接受逗号分隔的文件扩展名、MIME 类型或 MIME 通配符。 */
    pub fn accept(mut self, accept: impl Into<String>) -> Self {
        self.accept = accept.into();
        self
    }

    /** 选择控件的视觉样式。 */
    pub fn variant(mut self, variant: MinecraftFileInputVariant) -> Self {
        self.variant = variant;
        self
    }

    /** 允许一次选择多个文件。 */
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 允许查看当前值，阻止用户修改。 */
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    /** 标记是否必填。 */
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /** 设置面向用户的标签文案。 */
    pub fn label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = label.into();
        self
    }

    /** 设置补充说明文案。 */
    pub fn description(mut self, description: impl Into<Binding<String>>) -> Self {
        self.description = description.into();
        self
    }

    /** 设置输入提示。 */
    pub fn hint(mut self, hint: impl Into<Binding<String>>) -> Self {
        self.hint = hint.into();
        self
    }

    /** 设置选择文件前的提示。 */
    pub fn prompt(mut self, prompt: impl Into<Binding<String>>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    /** 选择的文件不符合限制时显示的提示。 */
    pub fn invalid_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.invalid_text = Some(text.into());
        self
    }

    /** 文件选择服务失败时显示的提示。 */
    pub fn failure_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.failure_text = Some(text.into());
        self
    }

    /** 没有选择必填文件时显示的提示。 */
    pub fn required_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.required_text = Some(text.into());
        self
    }

    /** 在一次有效文件选择完成后传出文件列表变化。 */
    pub fn on_change(
        mut self,
        callback: impl FnMut(ValueChange<Vec<MinecraftSelectedFile>>) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

/** 文件输入的本地校验和宿主错误。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum FileError {
    /** 没有错误。 */
    #[default]
    None,
    /** 必选文件尚未提供。 */
    Required,
    /** 文件类型未通过过滤条件。 */
    InvalidType,
    /** 系统未能打开或完成文件选择。 */
    PickerFailed,
}

/** 只有已挂载的输入框持有接收者。请求不延长组件或业务回调的寿命。 */
type FileReceiver = RefCell<Rc<FileUpdate>>;
/** 在文件选择服务返回前保留当前请求与展示状态。 */
struct FileInputState {
    /** 同一绑定刷新时替换回调，换绑时改变接收者身份。 */
    receiver: Option<Rc<FileReceiver>>,
    /** 当前已选择的文件。 */
    files: Signal<Vec<MinecraftSelectedFile>>,
    /** 当前的错误信息。 */
    error: Signal<FileError>,
}

impl Component for MinecraftFileInput {
    /** 将文件输入的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let state = context.state(|| FileInputState {
            receiver: None,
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
            picker: Rc::downgrade(&self.picker.0),
            files,
            error: state.error.clone(),
            blocked,
            accept: parse_accept(&self.accept),
            multiple: self.multiple,
            required: self.required,
            on_change: self.on_change.clone(),
        });
        if let Some(receiver) = &state.receiver
            && receiver.borrow().same_target(&update)
        {
            receiver.replace(update.clone());
        } else {
            state.error.set(FileError::None);
            state.receiver = Some(Rc::new(RefCell::new(update.clone())));
        }
        let receiver = Rc::downgrade(state.receiver.as_ref().expect("已为当前绑定建立接收者"));
        let mut names: Vec<_> = current
            .iter()
            .take(MAX_VISIBLE_FILES)
            .map(file_display)
            .collect();
        if current.len() > MAX_VISIBLE_FILES {
            names.push(format!("+{}", current.len() - MAX_VISIBLE_FILES));
        }
        let error = state.error.get();
        let field = FileSurface {
            receiver,
            picker: self.picker.clone(),
            variant: self.variant,
            accept: self.accept.clone(),
            prompt: control_message(context, self.prompt.as_ref(), "oreui.file.choose", "choose")
                .into(),
            files: names,
            disabled: self.disabled.clone(),
            update: update.clone(),
        };
        let error = match error {
            FileError::None => None,
            FileError::Required if !current.is_empty() => None,
            FileError::Required => Some(control_message(
                context,
                self.required_text.as_ref(),
                "oreui.file.required",
                "required",
            )),
            FileError::InvalidType => Some(control_message(
                context,
                self.invalid_text.as_ref(),
                "oreui.file.invalid",
                "invalid",
            )),
            FileError::PickerFailed => Some(control_message(
                context,
                self.failure_text.as_ref(),
                "oreui.file.failure",
                "failure",
            )),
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
            form_field = form_field.error(error);
        }
        Element::new(Rect::new(0.0)).with_children(
            0.0,
            vec![Node::component("form_field", Layout::default(), form_field)],
        )
    }
}

/** 将选择结果交给仍有效的绑定和回调。 */
struct FileUpdate {
    /** 宿主提供的文件选择服务。 */
    picker: Weak<RefCell<PickerState>>,
    /** 当前已选择的文件。 */
    files: Signal<Vec<MinecraftSelectedFile>>,
    /** 当前的错误信息。 */
    error: Signal<FileError>,
    /** 当前是否禁止选择或清空文件。 */
    blocked: Binding<bool>,
    /** 允许选择的文件类型。 */
    accept: Vec<String>,
    /** 是否允许同时选择多项。 */
    multiple: bool,
    /** 是否要求存在有效值。 */
    required: bool,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<Vec<MinecraftSelectedFile>>>,
}

impl FileUpdate {
    /** 请求期间更换目标、选择器或筛选规则时丢弃旧结果。 */
    fn same_target(&self, next: &Self) -> bool {
        self.files.same_source(&next.files)
            && self.picker.ptr_eq(&next.picker)
            && self.accept == next.accept
            && self.multiple == next.multiple
    }
    /** 校验请求仍有效后提交文件结果。 */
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

/** 文件输入区域的交互外观。 */
#[derive(Clone)]
struct FileSurface {
    /** 当前仍可接收结果的文件绑定。 */
    receiver: Weak<FileReceiver>,
    /** 宿主提供的文件选择服务。 */
    picker: MinecraftFilePicker,
    /** 允许选择的文件类型。 */
    accept: String,
    /** 当前选用的外观预设。 */
    variant: MinecraftFileInputVariant,
    /** 未选择文件时的引导文字。 */
    prompt: Binding<String>,
    /** 当前已选择的文件。 */
    files: Vec<String>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 把文件选择结果交还给当前绑定的入口。 */
    update: Rc<FileUpdate>,
}

impl Component for FileSurface {
    /** 为文件选择区连接宿主选择器和文件类型过滤规则。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let picker = self.picker.clone();
        let accept = self.accept.clone();
        let receiver = self.receiver.clone();
        let multiple = self.update.multiple;
        Element::new(FilePaint {
            variant: self.variant,
            prompt: self.prompt.clone(),
            files: self.files.clone(),
            disabled: self.disabled.clone(),
        })
        .with_accessibility_label(self.prompt.clone())
        .with_activation(Activation::button(
            self.update.blocked.clone(),
            move |source| {
                let output = receiver.clone();
                picker
                    .request(
                        accept.clone(),
                        multiple,
                        None,
                        Box::new(move |result| {
                            if let Some(live) = output.upgrade() {
                                let current = Rc::clone(&live.borrow());
                                current.apply(result, source);
                            }
                        }),
                    )
                    .then_some(Sound::Click)
            },
        ))
    }
}

/** 处理清空文件列表的独立操作。 */
struct ClearFiles {
    /** 把文件选择结果交还给当前绑定的入口。 */
    update: Rc<FileUpdate>,
}

impl Component for ClearFiles {
    /** 构建清空已选文件的操作并同步禁用条件。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let update = self.update.clone();
        let blocked = self.update.blocked.clone();
        let muted = blocked.clone();
        let element = Rect::new(44.0)
            .with_fill(Binding::derive(move || {
                if muted.get() { DISABLED_EDGE } else { SURFACE }
            }))
            .with_label(Label::new("×", 20.0, TEXT).centered(), Insets::default());
        Element::new(element)
            .with_accessibility_label(control_message(
                context,
                None,
                "oreui.file.clear",
                "clearFiles",
            ))
            .with_activation(Activation::button(blocked, move |source| {
                update.apply(MinecraftFilePickerResult::Selected(Vec::new()), source);
                Some(Sound::Click)
            }))
    }
}

/** 绘制文件输入框的名称和状态。 */
struct FilePaint {
    /** 当前选用的外观预设。 */
    variant: MinecraftFileInputVariant,
    /** 未选择文件时的引导文字。 */
    prompt: Binding<String>,
    /** 当前已选择的文件。 */
    files: Vec<String>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
}

impl ElementExt for FilePaint {
    /** 按按钮或拖放区样式计算最小高度。 */
    fn height(&self) -> f32 {
        let minimum: f32 = match self.variant {
            MinecraftFileInputVariant::Dropzone => 96.0,
            MinecraftFileInputVariant::Compact => 56.0,
            MinecraftFileInputVariant::Button => 44.0,
        };
        minimum.max(44.0 + self.files.len() as f32 * 22.0)
    }

    /** 绘制文件选择区的边框、内容及交互反馈。 */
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

/** 用重复线段绘制文件选择框的虚线轮廓。 */
fn dashed_border(out: &mut Vec<Command>, bounds: Bounds, color: u32) {
    /** 虚线的边线粗细。 */
    const EDGE: f32 = 2.0;
    /** 虚线每段实线的长度。 */
    const DASH: f32 = 6.0;
    /** 相邻虚线段起点之间的距离。 */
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

/** 生成用于显示所选文件的信息。 */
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

/** 拆分并规范化允许选择的文件类型。 */
fn parse_accept(accept: &str) -> Vec<String> {
    accept
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/** 检查所选文件是否符合类型筛选条件。 */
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
