/*! 表单、输入与选择的声明式入口。 */
use super::*;

impl Ui {
    /** 声明表单。统一处理一组输入控件的字段校验、提交和重置。 */
    #[track_caller]
    pub fn form(&mut self) -> Builder<'_, MinecraftForm> {
        let id = self.identity("form");
        self.component_with_identity(id, MinecraftForm::new())
    }

    /** 声明表单字段。为输入控件组合标签、说明和校验反馈。 */
    #[track_caller]
    pub fn form_field(&mut self) -> Builder<'_, MinecraftFormField> {
        let id = self.identity("form_field");
        self.component_with_identity(id, MinecraftFormField::new())
    }

    /** 声明数值输入框。直接输入数值，也可通过加减按钮按步长调整。 */
    #[track_caller]
    pub fn number_input(&mut self) -> Builder<'_, MinecraftNumberInput> {
        let id = self.identity("number_input");
        self.component_with_identity(id, MinecraftNumberInput::new())
    }

    /** 声明复选框。独立勾选一个选项，也可表示一组子项的半选状态。 */
    #[track_caller]
    pub fn checkbox(&mut self) -> Builder<'_, MinecraftCheckbox> {
        let id = self.identity("checkbox");
        self.component_with_identity(id, MinecraftCheckbox::new(""))
    }

    /** 声明单选项。表示互斥选项组中的一项，支持方形和 45° 菱形指示符。 */
    #[track_caller]
    pub fn radio(&mut self) -> Builder<'_, MinecraftRadio> {
        let id = self.identity("radio");
        self.component_with_identity(id, MinecraftRadio::new(""))
    }

    /** 声明单选组。统一排列相互关联的单选项，并用一个信号记录选择。 */
    #[track_caller]
    pub fn radio_group(&mut self) -> Builder<'_, MinecraftRadioGroup> {
        let id = self.identity("radio_group");
        self.component_with_identity(id, MinecraftRadioGroup::new(Vec::new()))
    }

    /** 声明单行输入框。编辑单行文本，支持键盘输入、光标导航和校验反馈。 */
    #[track_caller]
    pub fn text_field(&mut self) -> Builder<'_, MinecraftTextField> {
        let id = self.identity("text_field");
        self.component_with_identity(id, MinecraftTextField::new())
    }

    /** 声明多行文本域。编辑包含换行的多行内容，输入区会跟随光标滚动。 */
    #[track_caller]
    pub fn text_area(&mut self) -> Builder<'_, MinecraftTextArea> {
        let id = self.identity("text_area");
        self.component_with_identity(id, MinecraftTextArea::new())
    }

    /** 声明选择器。从锚定下拉列表或模态对话框中选择一项。选中项在右侧显示勾号。 */
    #[track_caller]
    pub fn select(&mut self) -> Builder<'_, MinecraftSelect> {
        let id = self.identity("select");
        self.component_with_identity(id, MinecraftSelect::unbound())
    }

    /** 声明自动补全。根据输入内容筛选建议，在选中建议后提交它的值。 */
    #[track_caller]
    pub fn autocomplete(&mut self) -> Builder<'_, MinecraftAutocomplete> {
        let id = self.identity("autocomplete");
        self.component_with_identity(id, MinecraftAutocomplete::unbound())
    }

    /** 声明文件输入。通过宿主的系统选择器选取文件，并展示已选文件。 */
    #[track_caller]
    pub fn file_input(&mut self) -> Builder<'_, MinecraftFileInput> {
        let id = self.identity("file_input");
        let picker = self.require::<MinecraftFilePicker>().as_ref().clone();
        self.component_with_identity(id, MinecraftFileInput::new(picker))
    }
}

/** 为文本编辑控件生成链式属性设置方法。 */
macro_rules! editor_properties {
    ($ty:ty) => {
        control_properties!($ty {
            /** 显示当前文本长度。 */
            show_counter: bool,
            /** 选择控件的视觉样式。 */
            variant: crate::MinecraftTextFieldVariant,
            /** 设置标题文案。 */
            title: impl Into<Binding<String>>,
            /** 设置补充说明文案。 */
            description: impl Into<Binding<String>>,
            /** 设置校验失败时的提示。 */
            error: impl Into<Binding<String>>,
            /** 指定非受控编辑器首次挂载时的内容。 */
            default_text: impl Into<String>,
            /** 由外部控制编辑内容，通过 on_change 接收用户输入。 */
            text: impl Into<Binding<String>>,
            /** 在用户提交编辑时返回当前文本。 */
            on_submit: impl FnMut(String) + 'static,
        });
    };
}
editor_properties!(MinecraftTextField);
editor_properties!(MinecraftTextArea);

control_properties!(MinecraftForm {
    /** 将表单与操作句柄关联，供外部触发校验和重置。 */
    bind: MinecraftFormHandle,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 指定执行表单校验的时机。 */
    validate_on: MinecraftValidateOn,
    /** 首次校验失败后停止继续检查。 */
    fast_fail: bool,
    /** 处理提交结果。 */
    on_submit: impl FnMut(MinecraftFormResult) + 'static,
});

content_methods!(MinecraftForm {
    /** 用普通组合函数声明内部内容。 */
    content,
});

impl Builder<'_, MinecraftForm> {
    /** 注册字段规则。 */
    pub fn field<T: Clone + PartialEq + 'static>(
        self,
        id: impl Into<String>,
        value: Signal<T>,
        initial: T,
        validate: impl Fn(&T) -> Option<String> + 'static,
    ) -> Self {
        self.configure(|form| form.field(id, value, initial, validate))
    }

    /** 在操作区域声明按钮或其他控件。 */
    pub fn actions(self, compose: impl Fn(MinecraftFormActions, &mut Ui) + 'static) -> Self {
        self.configure(|form| {
            form.actions(move |actions| {
                let mut ui = Ui::new();
                compose(actions, &mut ui);
                ui.into_nodes()
            })
        })
    }
}

control_properties!(MinecraftFormField {
    /** 读取外层表单中同名字段的校验结果。 */
    name: impl Into<String>,
    /** 设置面向用户的标签文案。 */
    label: impl Into<Binding<String>>,
    /** 设置补充说明文案。 */
    description: impl Into<Binding<String>>,
    /** 设置输入提示。 */
    hint: impl Into<Binding<String>>,
    /** 设置校验失败时的提示。 */
    error: impl Into<Binding<String>>,
    /** 设置校验成功时显示的提示。 */
    success: impl Into<Binding<String>>,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 标记是否必填。 */
    required: impl Into<Binding<bool>>,
});

content_methods!(MinecraftFormField {
    /** 用普通组合函数声明内部内容。 */
    content,
});

control_properties!(MinecraftNumberInput {
    /** 普通信号只共享数值，范围与增减步长由本输入框设置。 */
    bind_value: impl Into<crate::MinecraftNumberBinding>,
    /** 设置数值下界。 */
    min: f64,
    /** 设置数值上界。 */
    max: f64,
    /** 设置按钮和方向键的步长。手动输入仅受上下界约束，绑定整数模型时遵循模型刻度。 */
    step: f64,
    /** 设置面向用户的标签文案。 */
    label: impl Into<Binding<String>>,
    /** 设置补充说明文案。 */
    description: impl Into<Binding<String>>,
    /** 设置输入提示。 */
    hint: impl Into<Binding<String>>,
    /** 内容为空时显示占位提示。 */
    placeholder: impl Into<Binding<String>>,
    /** 标记是否必填。 */
    required: impl Into<Binding<bool>>,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 允许查看当前值，阻止用户修改。 */
    readonly: impl Into<Binding<bool>>,
    /** 监听用户提出的值变更，受控模式由调用方决定是否采纳。 */
    on_change: impl FnMut(ValueChange<f64>) + 'static,
    /** 指定非受控实例首次挂载时的初始值。 */
    default_value: f64,
    /** 由外部控制当前值，变更候选通过 on_change 交给调用方。 */
    value: impl Into<Binding<f64>>,
    /** 选择输入区与增减按钮的排列方式。 */
    layout: crate::MinecraftNumberInputLayout,
    /** 在显示值末尾附加单位或说明。 */
    suffix: impl Into<String>,
    /** 控制持续按住增减按钮时是否重复调整。 */
    repeat: bool,
    /** 允许直接输入数字，关闭时保留增减操作。 */
    editable: bool,
    /** 接收包含空值在内的数值变更。 */
    on_optional_change: impl FnMut(ValueChange<Option<f64>>) + 'static,
    /** 在一次编辑或调整结束后通知调用方。 */
    on_commit: impl FnMut(ValueChange<f64>) + 'static,
});

impl Builder<'_, MinecraftNumberInput> {
    /** 显式共享范围、步长和已提交值。字段刻度优先于输入框的范围及步长，编辑过程仍保留独立草稿。 */
    pub fn bind_field(self, field: &IntField) -> Self {
        self.bind_value(MinecraftNumberBinding::Field(field.clone()))
    }
}

control_properties!(MinecraftCheckbox {
    /** 设置标签文案。 */
    text: impl Into<Binding<String>>,
    /** 设置逻辑字号，仅接受有限正值。 */
    font_size: f32,
    /** 禁用时使用禁用配色，并停止接收焦点和激活。 */
    disabled: impl Into<Binding<bool>>,
    /** 只读时保留视觉和焦点反馈，忽略用户对值的修改。 */
    readonly: impl Into<Binding<bool>>,
    /** 显示混合标记。 */
    indeterminate: impl Into<Binding<bool>>,
    /** 设置选中和混合时的底色，格式为 ARGB。 */
    color: impl Into<crate::Color>,
    /** 双向绑定勾选状态。 */
    bind_checked: impl Into<Signal<bool>>,
    /** 用户修改时先写入勾选值，再调用回调。 */
    on_change: impl FnMut(ValueChange<bool>) + 'static,
    /** 指定非受控实例首次挂载时是否选中。 */
    default_checked: bool,
    /** 从外部读取选中状态，用户提出的更改交由 on_change 处理。 */
    checked: impl Into<Binding<bool>>,
    /** 设置标签与指示器之间的逻辑间距。 */
    label_gap: f32,
    /** 指定标签显示在指示器的哪一侧。 */
    label_position: crate::MinecraftControlLabelPosition,
    /** 设置选择标记的逻辑尺寸。 */
    indicator_size: f32,
    /** 配置外框的绘制方式。 */
    frame: impl Into<crate::FrameMode>,
});

content_methods!(MinecraftCheckbox {
    /** 用自定义内容替换默认标签，保留原控件的交互逻辑。 */
    label_content,
});

control_properties!(MinecraftRadio {
    /** 设置标签文案。 */
    text: impl Into<Binding<String>>,
    /** 设置逻辑字号，仅接受有限正值。 */
    font_size: f32,
    /** 禁用时使用禁用配色，并停止接收焦点和激活。 */
    disabled: impl Into<Binding<bool>>,
    /** 只读时保留视觉和焦点反馈，忽略用户选择。 */
    readonly: impl Into<Binding<bool>>,
    /** 设置选中底色，格式为 ARGB。 */
    color: impl Into<crate::Color>,
    /** 将指示器及其选中标记旋转 45 度，形成菱形。 */
    rotate: bool,
    /** 设置选项值。 */
    option: usize,
    /** 多个选项共享同一个信号时保持互斥。 */
    bind_selection: impl Into<Signal<usize>>,
    /** 用户选中不同值时先写入选择，再调用回调。 */
    on_change: impl FnMut(ValueChange<usize>) + 'static,
    /** 指定非受控实例首次挂载时的选中值。 */
    default_selection: usize,
    /** 从外部读取当前选择，用户操作不会改写传入值。 */
    selection: impl Into<Binding<usize>>,
    /** 设置标签与指示器之间的逻辑间距。 */
    label_gap: f32,
    /** 指定标签显示在指示器的哪一侧。 */
    label_position: crate::MinecraftControlLabelPosition,
    /** 设置选择标记的逻辑尺寸。 */
    indicator_size: f32,
    /** 配置外框的绘制方式。 */
    frame: impl Into<crate::FrameMode>,
});

content_methods!(MinecraftRadio {
    /** 用自定义内容替换默认标签，保留原控件的交互逻辑。 */
    label_content,
});

control_properties!(MinecraftRadioGroup {
    /** 替换选项。 */
    options: Vec<MinecraftRadioOption>,
    /** 设置选项上方的组标题。 */
    label: impl Into<Binding<String>>,
    /** 设置所有选项及组标题的逻辑字号。 */
    font_size: f32,
    /** 设置选项排列方向。 */
    direction: MinecraftRadioGroupDirection,
    /** 设置选项之间的逻辑像素间距。 */
    gap: f32,
    /** 禁用组内全部选项，保留已选择的值。 */
    disabled: impl Into<Binding<bool>>,
    /** 组内选项可获得焦点，但用户不能更改选择。 */
    readonly: impl Into<Binding<bool>>,
    /** 绑定整组共用的选择信号。 */
    bind_selection: impl Into<Signal<usize>>,
    /** 用户选中不同值时在提交后调用一次。 */
    on_change: impl FnMut(ValueChange<usize>) + 'static,
    /** 指定非受控实例首次挂载时的选中值。 */
    default_selection: usize,
    /** 从外部读取当前选择，用户操作不会改写传入值。 */
    selection: impl Into<Binding<usize>>,
});

control_properties!(MinecraftTextField {
    /** 限制文本长度。 */
    max_length: usize,
    /** 允许用户通过清空按钮移除当前内容。 */
    clearable: bool,
    /** 显示切换密码可见性的操作。 */
    password_toggle: bool,
    /** 在内容起始端显示指定图标。 */
    leading_icon: impl Into<Binding<String>>,
    /** 在内容末尾显示指定图标。 */
    trailing_icon: impl Into<Binding<String>>,
    /** 在输入内容前显示固定文案。 */
    prefix: impl Into<Binding<String>>,
    /** 在显示值末尾附加单位或说明。 */
    suffix: impl Into<Binding<String>>,
    /** 在用户主动清空时通知调用方。 */
    on_clear: impl FnMut() + 'static,
    /** 设置编辑器为空时显示的提示文案。 */
    placeholder: impl Into<Binding<String>>,
    /** 设置逻辑字号，仅接受有限正值。 */
    font_size: f32,
    /** 禁用后停止处理输入，并释放焦点。 */
    disabled: impl Into<Binding<bool>>,
    /** 只读编辑器可获得焦点及移动光标，拒绝编辑。 */
    readonly: impl Into<Binding<bool>>,
    /** 设置用户输入过滤器。 */
    filter: MinecraftTextFilter,
    /** 指定软键盘布局。 */
    keyboard_type: minecraftui_runtime::KeyboardType,
    /** 用遮罩字符展示内容，绑定与事件仍携带原文。 */
    password: impl Into<Binding<bool>>,
    /** 与应用双向同步文本。 */
    bind_text: impl Into<Signal<String>>,
    /** 用户编辑时先提交新文本，再发送改动。 */
    on_change: impl FnMut(ValueChange<String>) + 'static,
    /** 用户输入被字符过滤器拒绝时触发。 */
    on_invalid_input: impl FnMut() + 'static,
    /** 编辑前处理按键。 */
    on_key: impl FnMut(Key) -> bool + 'static,
    /** 每次焦点变化时通知调用方。 */
    on_focus: impl FnMut(bool) + 'static,
    /** 失去焦点时通知调用方。 */
    on_blur: impl FnMut() + 'static,
});

content_methods!(MinecraftTextField {
    /** 自定义内容起始端的布局。 */
    leading_content,
    /** 自定义内容末尾的布局。 */
    trailing_content,
});

control_properties!(MinecraftTextArea {
    /** 设置初始可见行数，至少保留一行。 */
    min_rows: usize,
    /** 限制自动增高时的可见行数。 */
    max_rows: usize,
    /** 焦点发生变化时返回当前是否聚焦。 */
    on_focus: impl FnMut(bool) + 'static,
    /** 在编辑器失去焦点时通知调用方。 */
    on_blur: impl FnMut() + 'static,
    /** 设置为空时的提示。 */
    placeholder: impl Into<Binding<String>>,
    /** 设置逻辑字号，仅接受有限正值。 */
    font_size: f32,
    /** 禁用后拒绝焦点和用户输入。 */
    disabled: impl Into<Binding<bool>>,
    /** 在保留键盘导航的同时停止编辑。 */
    readonly: impl Into<Binding<bool>>,
    /** 根据文本中的换行扩展到至少所需行数。 */
    auto_grow: impl Into<Binding<bool>>,
    /** 限制用户输入中的 Unicode 字符数。 */
    max_length: usize,
    /** 绑定输入值，内含换行符的文字按多行显示。 */
    bind_text: impl Into<Signal<String>>,
    /** 用户编辑提交后调用，携带编辑前后的完整文本。 */
    on_change: impl FnMut(ValueChange<String>) + 'static,
});

control_properties!(MinecraftSelect {
    /** 控制下拉箭头和两种选项列表的默认图标边长。 */
    icon_size: f32,
    /** 提供可选项及其业务值。 */
    options: impl Into<Binding<Vec<MinecraftSelectOption>>>,
    /** 设置对话框标题，也作为未指定占位文案时的触发文字。 */
    label: impl Into<Binding<String>>,
    /** 内容为空时显示占位提示。 */
    placeholder: impl Into<Binding<String>>,
    /** 设置选项列表的呈现方式。 */
    presentation: MinecraftSelectPresentation,
    /** 设置下拉列表或对话框外投影级别。 */
    elevation: u8,
    /** 没有可用选项时显示的提示。 */
    empty_text: impl Into<Binding<String>>,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 允许查看当前值，阻止用户修改。 */
    readonly: impl Into<Binding<bool>>,
    /** 监听用户提出的值变更，受控模式由调用方决定是否采纳。 */
    on_change: impl FnMut(ValueChange<Option<String>>) + 'static,
    /** 指定非受控实例首次挂载时的初始值。 */
    default_value: Option<String>,
    /** 由外部控制当前值，变更候选通过 on_change 交给调用方。 */
    value: impl Into<Binding<Option<String>>>,
    /** 连接可读写的值信号，接受信号或其引用。 */
    bind_value: impl Into<Signal<Option<String>>>,
    /** 在内容起始端显示指定图标。 */
    leading_icon: impl Into<String>,
    /** 指定展开状态指示图标。 */
    expand_icon: impl Into<String>,
});

impl Builder<'_, MinecraftSelect> {
    /** 用组合函数自定义当前选中项的展示。 */
    pub fn current_content(
        self,
        compose: impl Fn(&mut Ui, &MinecraftSelectOption) + 'static,
    ) -> Self {
        self.configure(|select| {
            select.current_content(move |option| {
                let mut ui = Ui::new();
                compose(&mut ui, option);
                ui.into_nodes()
            })
        })
    }
}

control_properties!(MinecraftAutocomplete {
    /** 设置搜索建议中左侧图标的默认边长。 */
    icon_size: f32,
    /** 提供可选项及其业务值。 */
    options: impl Into<Binding<Vec<MinecraftSelectOption>>>,
    /** 内容为空时显示占位提示。 */
    placeholder: impl Into<Binding<String>>,
    /** 没有可用选项时显示的提示。 */
    empty_text: impl Into<Binding<String>>,
    /** 设置建议列表外投影级别。 */
    elevation: u8,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 允许查看当前值，阻止用户修改。 */
    readonly: impl Into<Binding<bool>>,
    /** 保留输入事件，交由调用方供应筛选后的建议列表。 */
    no_filter: impl Into<Binding<bool>>,
    /** 输入搜索词时通知调用方，可据此更新候选项。 */
    on_search: impl FnMut(String) + 'static,
    /** 监听用户提出的值变更，受控模式由调用方决定是否采纳。 */
    on_change: impl FnMut(ValueChange<Option<String>>) + 'static,
    /** 指定非受控实例首次挂载时的初始值。 */
    default_value: Option<String>,
    /** 由外部控制当前值，变更候选通过 on_change 交给调用方。 */
    value: impl Into<Binding<Option<String>>>,
    /** 连接可读写的值信号，接受信号或其引用。 */
    bind_value: impl Into<Signal<Option<String>>>,
    /** 允许用户通过清空按钮移除当前内容。 */
    clearable: bool,
    /** 在内容起始端显示指定图标。 */
    leading_icon: impl Into<Binding<String>>,
    /** 在内容末尾显示指定图标。 */
    trailing_icon: impl Into<Binding<String>>,
    /** 在用户主动清空时通知调用方。 */
    on_clear: impl FnMut() + 'static,
});

content_methods!(MinecraftAutocomplete {
    /** 自定义内容起始端的布局。 */
    leading_content,
    /** 自定义内容末尾的布局。 */
    trailing_content,
});

control_properties!(MinecraftFileInput {
    /** 仅在接入自定义宿主时覆盖窗口提供的系统选择通道。 */
    picker: MinecraftFilePicker,
    /** 双向绑定已经选择的文件。 */
    bind_files: impl Into<Signal<Vec<MinecraftSelectedFile>>>,
    /** 接受逗号分隔的文件扩展名、MIME 类型或 MIME 通配符。 */
    accept: impl Into<String>,
    /** 选择控件的视觉样式。 */
    variant: MinecraftFileInputVariant,
    /** 允许一次选择多个文件。 */
    multiple: bool,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 允许查看当前值，阻止用户修改。 */
    readonly: impl Into<Binding<bool>>,
    /** 标记是否必填。 */
    required: bool,
    /** 设置面向用户的标签文案。 */
    label: impl Into<Binding<String>>,
    /** 设置补充说明文案。 */
    description: impl Into<Binding<String>>,
    /** 设置输入提示。 */
    hint: impl Into<Binding<String>>,
    /** 设置选择文件前的提示。 */
    prompt: impl Into<Binding<String>>,
    /** 选择的文件不符合限制时显示的提示。 */
    invalid_text: impl Into<Binding<String>>,
    /** 文件选择服务失败时显示的提示。 */
    failure_text: impl Into<Binding<String>>,
    /** 没有选择必填文件时显示的提示。 */
    required_text: impl Into<Binding<String>>,
    /** 在一次有效文件选择完成后传出文件列表变化。 */
    on_change: impl FnMut(ValueChange<Vec<MinecraftSelectedFile>>) + 'static,
});
