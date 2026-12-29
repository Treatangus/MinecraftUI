/*! 图标、图像和皮肤模型的声明式入口。 */
use super::*;

impl Ui {
    /** 声明皮肤查看器。以三维方式预览 Minecraft 玩家皮肤，支持拖动旋转和姿势动画。 */
    #[track_caller]
    pub fn skin_viewer(
        &mut self,
        skin: impl Into<Binding<MinecraftSkinTexture>>,
    ) -> Builder<'_, MinecraftSkinViewer> {
        let id = self.identity("skin_viewer");
        self.builder(
            id,
            MinecraftSkinViewer::new(skin),
            |id, layout, viewer, _| viewer.into_node(id, layout),
        )
    }

    /** 声明选中时沿图标边缘播放白线的图标控件。 */
    #[track_caller]
    pub fn icon_frame(
        &mut self,
        label: impl Into<Binding<String>>,
    ) -> Builder<'_, MinecraftIconFrame> {
        let id = self.identity("icon_frame");
        self.component_with_identity(id, MinecraftIconFrame::new(label))
    }

    /** 从指定图标集中选取图标。 */
    #[track_caller]
    pub fn icon_from_set(
        &mut self,
        set: MinecraftIconSet,
        name: impl Into<Binding<String>>,
    ) -> Builder<'_, MinecraftIcon> {
        let id = self.identity("icon_from_set");
        self.component_with_identity(id, MinecraftIcon::new(set, name))
    }

    /** 由 `mc-`、`mc-key-`、`mc-x-` 前缀自动选择图标组。 */
    #[track_caller]
    pub fn icon(&mut self, name: impl Into<Binding<String>>) -> Builder<'_, MinecraftIcon> {
        let id = self.identity("icon");
        self.component_with_identity(id, MinecraftIcon::named(name))
    }

    /** 将自定义 SVG 路径绘制成像素图标。 */
    #[track_caller]
    pub fn svg_icon(&mut self, path: impl Into<Arc<str>>) -> Builder<'_, MinecraftIcon> {
        let id = self.identity("svg_icon");
        self.component_with_identity(id, MinecraftIcon::from_svg_path(path))
    }

    /** 声明头像。使用首字母、图标或传入的图片标识玩家。 */
    #[track_caller]
    pub fn avatar(&mut self) -> Builder<'_, MinecraftAvatar> {
        let id = self.identity("avatar");
        self.builder(id, MinecraftAvatar::new(), |id, layout, avatar, _| {
            avatar.into_node(id, layout)
        })
    }

    /** 显示来自内嵌资源、内存或本地文件的静态图片。 */
    #[track_caller]
    pub fn image(
        &mut self,
        source: impl Into<crate::ImageSource>,
    ) -> Builder<'_, crate::MinecraftImage> {
        let id = self.identity("image");
        self.component_with_identity(id, crate::MinecraftImage::new().src(source))
    }
}

control_properties!(MinecraftSkinViewer {
    /** 指定预览使用的皮肤资源。 */
    skin: impl Into<Binding<MinecraftSkinTexture>>,
    /** 使用 3 像素宽手臂。 */
    slim: impl Into<Binding<bool>>,
    /** 设置每个皮肤像素所占逻辑像素。 */
    scale: f32,
    /** 显示皮肤的外层装饰。 */
    show_second_layer: impl Into<Binding<bool>>,
    /** 选择预览姿势。 */
    pose: MinecraftSkinPose,
    /** 控制预览模型是否自动旋转。 */
    auto_rotate: impl Into<Binding<bool>>,
    /** 设置初始俯仰角，单位为度。 */
    pitch: f32,
    /** 设置初始水平旋转角，单位为度。 */
    yaw: f32,
    /** 允许用户拖动预览。 */
    interactive: impl Into<Binding<bool>>,
    /** 指定预览背景。 */
    background: impl Into<Binding<u32>>,
    /** 开启时透出父布局，关闭后恢复当前背景色。 */
    transparent_background: impl Into<Binding<bool>>,
    /** 拖动后发送当前偏航和俯仰角，单位为度。 */
    on_view_change: impl FnMut((f32, f32)) + 'static,
});

control_properties!(MinecraftIconFrame {
    /** 设置图标边长，轨迹沿缩放后的图标轮廓播放。 */
    icon_size: f32,
    /** 设置固定或响应式图标名，彩色资源使用 `mc-x-` 前缀。 */
    icon: impl Into<Binding<String>>,
    /** 由未选中变为选中时播放。 */
    selected: impl Into<Binding<bool>>,
});

control_properties!(MinecraftIcon {
    /** 覆盖从右到左布局中的镜像策略。 */
    mirror_in_rtl: bool,
    /** 单色图标的白色路径使用此颜色，其他路径保留原色。 */
    color: impl Into<Binding<u32>>,
    /** 设置 SVG 的 `viewBox`。 */
    view_box: Bounds,
    /** 设置像素网格边长，取值限制为 1 到 512。 */
    pixel_size: u16,
});

impl Builder<'_, MinecraftIcon> {
    /** 设置内部图标边长。外部布局通过 `size((width, height))` 设置。 */
    pub fn icon_size(self, size: f32) -> Self {
        self.configure(|icon| icon.size(size))
    }
}

control_properties!(MinecraftAvatar {
    /** 设置占位图标的逻辑边长，图片和头像外框使用各自的尺寸。 */
    icon_size: f32,
    /** 设置头像的外框、底色和阴影样式。 */
    variant: MinecraftAvatarVariant,
    /** 设置底色，格式为 ARGB。 */
    color: impl Into<Binding<u32>>,
    /** 设置圆角半径，单位为逻辑像素。 */
    rounded: f32,
    /** 为 `Elevated` 样式设置外投影级别。 */
    elevation: u8,
    /** 提供本地 PNG。 */
    src: &'static [u8],
    /** 设置图片不可用时显示的内置图标名。 */
    icon: impl Into<Binding<String>>,
    /** 设置短文字或姓名首字母。 */
    text: impl Into<Binding<String>>,
    /** 设置图片替代文案，仅在图片、图标和占位文字均不可用时显示。 */
    alt: impl Into<Binding<String>>,
    /** 注册指针或键盘激活的回调。 */
    on_activate: impl FnMut(minecraftui_runtime::InputSource) + 'static,
});

control_properties!(MinecraftImage {
    /** 指定图片来源。 */
    src: impl Into<crate::ImageSource>,
    /** 选择图像在目标区域内的缩放与裁切方式。 */
    fit: crate::ImageFit,
    /** 设置图像缩放时的采样方式。 */
    sampling: crate::ImageSampling,
    /** 设置图像在目标区域内的对齐方式。 */
    alignment: crate::ImageAlignment,
    /** 指定图片着色。 */
    tint: impl Into<crate::Color>,
    /** 控制图像缓存策略。 */
    cache: crate::ImageCachePolicy,
    /** 提供图像未显示时的替代文案。 */
    alt: impl Into<Binding<String>>,
});

impl Builder<'_, crate::MinecraftImage> {
    /** 保留四角，只延展图片边缘和中心。后续 fit 会取消九宫格。 */
    pub fn nine_slice(self, insets: impl Into<minecraftui_runtime::Insets>) -> Self {
        self.configure(|image| image.nine_slice(insets))
    }

    /** 内容为空时显示占位提示。 */
    pub fn placeholder(self, content: impl Fn(&mut Ui) + 'static) -> Self {
        self.configure(|image| image.placeholder(named_content(content)))
    }
    /** 指定找不到当前语言文案时的回退语言。 */
    pub fn fallback(self, content: impl Fn(&mut Ui) + 'static) -> Self {
        self.configure(|image| image.fallback(named_content(content)))
    }
}
