/*! 各平台共用的轻量导航快照。只保存位置与显示偏好，不保存输入草稿或弹窗操作。 */
#[derive(Clone, Debug, PartialEq)]
/** 可由宿主保存并在视图重建前恢复的 Gallery 导航状态。 */
pub struct GalleryNavigation {
    /** 当前页面的稳定路由名。 */
    pub page: String,
    /** 框架校验的页面栈，老版本和超限状态只恢复当前页。 */
    pub history: Option<String>,
    /** 手动选择的语言标签。空字符串表示跟随当前系统语言。 */
    pub language: String,
    /** 显式指定是否紧凑，空值表示根据可用宽度选择。 */
    pub compact_sidebar: Option<bool>,
    /** 展示应用的侧栏外观，随导航快照一起恢复。 */
    pub sidebar_appearance: String,
    /** 侧栏从列表顶部开始的逻辑滚动距离。 */
    pub sidebar_scroll: f32,
    /** 正文从页面顶部开始的逻辑滚动距离。 */
    pub content_scroll: f32,
    /** 是否禁用支持交互开关的示例控件。 */
    pub examples_disabled: bool,
    /** 使用稳定名称恢复自定义 View，目录重新排序不会改变选择。 */
    pub example: String,
    /** 示例密度独立于侧栏展示选项。 */
    pub compact_example: bool,
    /** 仅当从自定义 View 进入详情时才提供返回按钮。 */
    pub from_example: bool,
    /** 只包含页面显式登记的轻量值。 */
    pub ui_state: Option<minecraftui::UiSnapshot>,
}

impl GalleryNavigation {
    /** Android Bundle 中保存的格式由 Gallery 自己维护。 */
    pub fn encode(&self) -> String {
        let compact = self.compact_sidebar.map_or(0, |value| 1 + u8::from(value));
        let mut wire = format!(
            "3\t{}\t{}\t{compact}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.page,
            self.language,
            self.sidebar_scroll,
            self.content_scroll,
            u8::from(self.examples_disabled),
            self.sidebar_appearance,
            self.example,
            u8::from(self.compact_example),
            u8::from(self.from_example)
        );
        if let Some(snapshot) = &self.ui_state {
            wire.replace_range(..1, "4");
            wire.push('\t');
            wire.push_str(snapshot.as_json());
        }
        if let Some(history) = &self.history
            && self.ui_state.is_some()
            && wire.len() + 1 + history.len() <= 4096 + 128 * 1024
        {
            wire.replace_range(..1, "5");
            wire.push('\t');
            wire.push_str(history);
        }
        wire
    }

    /** 读取旧版快照。字段损坏或版本超前时让应用使用默认导航。 */
    pub fn decode(saved: &str) -> Option<Self> {
        if saved.len() > 4096 + 128 * 1024 || saved.contains(['\r', '\n']) {
            return None;
        }
        let parts: Vec<_> = saved.splitn(13, '\t').collect();
        let [
            version,
            page,
            language,
            compact,
            sidebar_scroll,
            content_scroll,
            disabled,
            rest @ ..,
        ] = parts.as_slice()
        else {
            return None;
        };
        let mut ui_state = None;
        let mut history = None;
        let (appearance, example, compact_example, from_example) = match (*version, rest) {
            ("5", [appearance, example, density, back, snapshot, routes]) => {
                ui_state = minecraftui::UiSnapshot::from_json(snapshot);
                history = Some((*routes).to_owned());
                (*appearance, *example, *density == "1", *back == "1")
            }
            ("4", [appearance, example, density, back, snapshot]) => {
                ui_state = minecraftui::UiSnapshot::from_json(snapshot);
                (*appearance, *example, *density == "1", *back == "1")
            }
            ("1", []) => ("", "", true, false),
            ("2", [appearance]) => (*appearance, "", true, false),
            ("3", [appearance, example, density, back]) => {
                (*appearance, *example, *density == "1", *back == "1")
            }
            _ => return None,
        };
        Some(Self {
            page: (*page).to_owned(),
            history,
            language: (*language).to_owned(),
            compact_sidebar: match *compact {
                "1" => Some(false),
                "2" => Some(true),
                _ => None,
            },
            sidebar_scroll: sidebar_scroll.parse().unwrap_or_default(),
            content_scroll: content_scroll.parse().unwrap_or_default(),
            examples_disabled: *disabled == "1",
            sidebar_appearance: appearance.to_owned(),
            example: example.to_owned(),
            compact_example,
            from_example,
            ui_state,
        })
    }
}

/** 验证导航数据版本的兼容策略。 */
#[cfg(test)]
mod tests {
    use super::GalleryNavigation;

    /** 检查旧数据使用缺省值并妥善处理未来版本。 */
    #[test]
    fn old_navigation_defaults_and_future_versions() {
        let first = "1\tMinecraftAppbar\t\t2\t0\t130\t1";
        let second = "2\tcombinations\ten\t0\t38\t72\t0\tdefault";
        let old = GalleryNavigation::decode(first).unwrap();
        assert!(old.compact_example && old.examples_disabled);
        assert_eq!(old.compact_sidebar, Some(true));
        let old = GalleryNavigation::decode(second).unwrap();
        assert_eq!(old.sidebar_appearance, "default");
        assert_eq!(GalleryNavigation::decode(&old.encode()), Some(old));
        for bad in [
            "4\tnewer",
            &format!("{second}\textra"),
            &format!("{second}\n"),
        ] {
            assert!(GalleryNavigation::decode(bad).is_none());
        }
    }
}
