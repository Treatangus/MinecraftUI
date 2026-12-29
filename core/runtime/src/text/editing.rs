/*!
 * 纯文本编辑的通用协议。内部偏移是 UTF-8 字节，所有可编辑位置都是扩展字素边界。
 * Android 的 UTF-16 长度、码点长度只在平台请求进入时换算一次。
 */
use crate::{Bounds, Key};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/** 外部请求的计数单位。退格键始终移动一个字素。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextUnit {
    /** 按 UTF-16 代码单元计数，兼容平台选区接口。 */
    Utf16,
    /** 按 Unicode 码点计数，代理对只计一次。 */
    CodePoints,
    /** 按扩展字素计数，组合字符和连写表情保持完整。 */
    Graphemes,
}

/** 平台动作与输入文字分开。预编辑不写绑定，也不触发业务的值变更回调。 */
#[derive(Clone, Copy, Debug)]
pub enum EditCommand<'a> {
    /** 预编辑内部的光标是 UTF-8 偏移，None 表示末尾。空串取消预编辑。 */
    Preedit {
        /** 候选文字，空串会撤回当前预编辑。 */
        text: &'a str,
        /** 候选文字内部的 UTF-8 字节位置，省略时移到末尾。 */
        cursor: Option<usize>,
    },
    /** 撤销尚未提交的输入法候选文字。 */
    CancelPreedit,
    /** 将候选文字作为一次编辑提交。 */
    FinishPreedit,
    /** 单行软键盘的完成操作。提交候选文字和值，然后退出本次输入连接。 */
    Submit,
    /** 以平台 UTF-16 索引选择文字，允许反向选择。 */
    Select {
        /** 选区固定端的 UTF-16 偏移。 */
        anchor: usize,
        /** 允许反向选择的活动端 UTF-16 偏移。 */
        caret: usize,
    },
    /** 只删除非空选区，剪切时在系统确认收到文字后使用。 */
    DeleteSelection,
    /** 选中当前编辑器中的全部文字。 */
    SelectAll,
    /** Shift 与方向键扩展选区。 */
    Extend(/** 移动选区活动端的方向键。 */ Key),
    /** 按指定单位删除选区周围的文字并对齐完整字素。 */
    DeleteSurrounding {
        /** 向选区左侧删除的单位数。 */
        before: usize,
        /** 向选区右侧删除的单位数。 */
        after: usize,
        /** 平台传入的长度单位。 */
        unit: TextUnit,
    },
    /** 恢复上一次编辑前的内容和选区。 */
    Undo,
    /** 重新应用最近撤销的编辑。 */
    Redo,
}

/** 给系统键盘的布局提示。实际输入校验仍由控件处理。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyboardType {
    /** 普通文字和多行编辑。 */
    #[default]
    Text,
    /** 根据数值类型选择数字、负号及小数点键。 */
    Number {
        /** 数字键盘是否应提供负号。 */
        signed: bool,
        /** 数字键盘是否应提供小数点。 */
        decimal: bool,
    },
}

/** 给宿主的文字、UTF-16 选区及候选窗锚点。密码字段只提供掩码。 */
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextInputState {
    /** 编辑器返回本地数据源的代次。Scene 将它和焦点变化统一转换为平台输入连接序号。 */
    pub session: u64,
    /** 提供给平台的显示文本，密码只传掩码。 */
    pub text: String,
    /** 选区固定端的 UTF-16 偏移。 */
    pub anchor: usize,
    /** 选区活动端的 UTF-16 偏移。 */
    pub caret: usize,
    /** 候选文字在平台文本中的 UTF-16 范围。 */
    pub composing: Option<Range<usize>>,
    /** 定位候选窗所用的光标矩形。 */
    pub caret_bounds: Option<Bounds>,
    /** 是否按密码规则隐藏原文。 */
    pub obscured: bool,
    /** 焦点不变时也可响应键盘类型的更改。 */
    pub keyboard: KeyboardType,
}

/** 仅由显式粘贴、复制或剪切操作访问的宿主纯文本服务。 */
pub trait Clipboard {
    /** 读取普通文字。剪贴板为空、格式不支持或平台不允许访问时返回空值。 */
    fn read_text(&mut self) -> Option<String>;
    /** 写入完成后才返回真。失败时调用者必须保留原选区。 */
    fn write_text(&mut self, text: &str) -> bool;
}

/** 剪贴板操作按当前编辑会话分发，调用者无须换算 UTF-16 选区。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardAction {
    /** 复制非密码字段中已经提交的选中文字。 */
    Copy,
    /** 成功复制后在原编辑会话内删除选区。 */
    Cut,
    /** 将剪贴板文字交给控件原有的过滤、长度限制与撤销逻辑。 */
    Paste,
}

impl TextInputState {
    /** 按 UTF-16 选区取出可复制的完整字素。密码、空选区和预编辑期间返回空值。 */
    pub fn selected_text(&self) -> Option<&str> {
        if self.obscured || self.composing.is_some() || self.anchor == self.caret {
            return None;
        }
        let start = utf16_to_byte(&self.text, self.anchor.min(self.caret));
        let end = utf16_to_byte(&self.text, self.anchor.max(self.caret));
        self.text.get(start..end).filter(|text| !text.is_empty())
    }
}

/** 从字符串左侧取最近的合法光标位置。 */
pub fn grapheme_floor(text: &str, offset: usize) -> usize {
    if offset >= text.len() {
        return text.len();
    }
    text.grapheme_indices(true)
        .take_while(|(index, _)| *index <= offset)
        .last()
        .map_or(0, |(index, _)| index)
}

/** 由宿主的 UTF-16 下标得到字素边界。落在代理对内部时向前靠齐。 */
pub fn utf16_to_byte(text: &str, offset: usize) -> usize {
    let mut remaining = offset;
    for (start, cluster) in text.grapheme_indices(true) {
        let units = cluster.encode_utf16().count();
        if units > remaining {
            return start;
        }
        remaining -= units;
    }
    text.len()
}

/** 删除长度不足一个字素时仍向外扩展到完整字素，防止拆开代理对、组合字符和 ZWJ。 */
pub fn surrounding_range(
    text: &str,
    selection: Range<usize>,
    before: usize,
    after: usize,
    unit: TextUnit,
) -> Range<usize> {
    let count = |cluster: &str| match unit {
        TextUnit::Utf16 => cluster.encode_utf16().count(),
        TextUnit::CodePoints => cluster.chars().count(),
        TextUnit::Graphemes => 1,
    };
    let mut start = grapheme_floor(text, selection.start);
    let mut end = grapheme_floor(text, selection.end).max(start);
    let mut left = before;
    let mut right = after;
    for (offset, cluster) in text[..start].grapheme_indices(true).rev() {
        if left == 0 {
            break;
        }
        start = offset;
        left = left.saturating_sub(count(cluster));
    }
    for cluster in text[end..].graphemes(true) {
        if right == 0 {
            break;
        }
        end += cluster.len();
        right = right.saturating_sub(count(cluster));
    }
    start..end
}

/** 标签与编辑器共用的软换行。回调测量整段候选文字，包含首尾墨迹和字间距。
 *
 * 返回原文的字节范围，不吞空白。指数扩张再二分，避免长行逐字重复测量所有前缀。
 * 若一个字素就超过可用宽度，也保持整个字素并保证本次换行前进。
 */
pub fn wrap_text(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut boundaries = vec![0];
    let mut breaks = vec![0];
    let mut opportunity = 0;
    let mut previous = None;
    for (offset, cluster) in text.grapheme_indices(true) {
        if matches!(cluster, "\r\n" | "\r" | "\n" | "\u{2028}" | "\u{2029}") {
            wrap_paragraph(text, width, &measure, &boundaries, &breaks, &mut lines);
            boundaries.truncate(1);
            boundaries[0] = offset + cluster.len();
            breaks.truncate(1);
            opportunity = 0;
            previous = None;
            continue;
        }
        if let Some(before) = previous {
            if soft_break(before, cluster) {
                opportunity = boundaries.len() - 1;
            }
            *breaks.last_mut().unwrap() = opportunity;
        }
        previous = Some(cluster);
        boundaries.push(offset + cluster.len());
        breaks.push(opportunity);
    }
    wrap_paragraph(text, width, &measure, &boundaries, &breaks, &mut lines);
    lines
}

/** 中文、日文允许在字间换行。避开行末的左括号和行首的句读，西文先保留单词。 */
fn soft_break(before: &str, after: &str) -> bool {
    let left = before.chars().next().unwrap_or_default();
    let right = after.chars().next().unwrap_or_default();
    if "（《「『【〔〈“‘(".contains(left)
        || "，。！？、：；）》」』】〕〉”’…,.!?;:)".contains(right)
    {
        return false;
    }
    if matches!(left, '\u{a0}' | '\u{202f}' | '\u{2060}')
        || matches!(right, '\u{a0}' | '\u{202f}' | '\u{2060}')
    {
        return false;
    }
    let ideographic = |character| matches!(character,'\u{2e80}'..='\u{30ff}'|'\u{31f0}'..='\u{31ff}'|'\u{3400}'..='\u{9fff}'|'\u{f900}'..='\u{faff}'|'\u{20000}'..='\u{323af}');
    left.is_whitespace()
        || "-/、。，！？：；）”’".contains(left)
        || ideographic(left)
        || ideographic(right)
}

/** 只在硬换行之间寻找切点。优先保留完整单词，超长片段按扩展字素拆开。 */
fn wrap_paragraph(
    text: &str,
    width: f32,
    measure: &impl Fn(&str) -> f32,
    boundaries: &[usize],
    breaks: &[usize],
    lines: &mut Vec<Range<usize>>,
) {
    let end = boundaries.len() - 1;
    if end == 0 || width == f32::INFINITY {
        lines.push(boundaries[0]..boundaries[end]);
        return;
    }
    let mut start = 0;
    while start < end {
        let fits = |to: usize| measure(&text[boundaries[start]..boundaries[to]]) <= width;
        let mut low = start + 1;
        let mut high = (start + 16).min(end);
        while high > low && fits(high) {
            low = high;
            high = (start + 2 * (high - start)).min(end);
        }
        while high > low + 1 {
            let middle = low + (high - low) / 2;
            if fits(middle) {
                low = middle;
            } else {
                high = middle;
            }
        }
        let split = if low < end && breaks[low] > start {
            breaks[low]
        } else {
            low
        };
        lines.push(boundaries[start]..boundaries[split]);
        start = split;
    }
}

/** 已提交文本和选择快照。密码不记录历史，超长字段也不保留完整副本。 */
struct Snapshot {
    /** 编辑发生前保存的原文。 */
    value: String,
    /** 快照中的选区起点字节偏移。 */
    anchor: usize,
    /** 快照中的活动光标字节偏移。 */
    caret: usize,
}

/** 输入法候选依附于开始输入时的业务值，外部替换后不再显示过期候选。 */
struct Preedit {
    /** 开始预编辑时的业务原文，用于识别外部修改。 */
    value: String,
    /** 尚未写入绑定的候选文字。 */
    text: String,
    /** 候选文字内对齐到字素的字节位置。 */
    cursor: usize,
}

/** 控件可复用的编辑状态。绑定值仍归应用持有，只有提交才会产生新值。 */
#[derive(Default)]
pub struct EditBuffer {
    /** 选区固定端的字节偏移，缺省时跟随光标。 */
    anchor: Option<usize>,
    /** 活动端的字节偏移，缺省时在文本末尾。 */
    caret: Option<usize>,
    /** 仅参与显示的输入法候选状态。 */
    preedit: Option<Preedit>,
    /** 可撤销的非私密编辑快照。 */
    history: std::collections::VecDeque<Snapshot>,
    /** 撤销后仍可重做的编辑快照。 */
    future: Vec<Snapshot>,
    /** 上次编辑产生的文本，用于识别外部替换。 */
    expected: Option<String>,
}

/** 一次排版可见的候选文本、光标及选区，索引全部为 UTF-8 字节。 */
pub struct EditingText {
    /** 合并候选文字后交给排版器的文本。 */
    pub text: String,
    /** 显示文本中选区固定端的字节偏移。 */
    pub anchor: usize,
    /** 显示文本中选区活动端的字节偏移。 */
    pub caret: usize,
    /** 显示文本中候选文字的字节范围。 */
    pub composing: Option<Range<usize>>,
}

impl EditingText {
    /** 按从小到大的顺序返回当前选区的字节范围。 */
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    /** 转为宿主使用的 UTF-16 下标，密码不回传真实文本和字符的编码长度。 */
    pub fn platform_state(&self, obscured: bool, caret_bounds: Option<Bounds>) -> TextInputState {
        let offset = |end: usize| {
            if obscured {
                self.text[..end].graphemes(true).count()
            } else {
                self.text[..end].encode_utf16().count()
            }
        };
        TextInputState {
            session: 0,
            text: if obscured {
                "•".repeat(self.text.graphemes(true).count())
            } else {
                self.text.clone()
            },
            anchor: offset(self.anchor),
            caret: offset(self.caret),
            composing: self
                .composing
                .as_ref()
                .map(|range| offset(range.start)..offset(range.end)),
            caret_bounds,
            obscured,
            keyboard: KeyboardType::Text,
        }
    }
}

impl EditBuffer {
    /** 外部值可能缩短，光标按完整字素重新夹紧。 */
    pub fn caret(&self, text: &str) -> usize {
        grapheme_floor(text, self.caret.unwrap_or(text.len()))
    }
    /** 将选区固定端对齐到当前文本的合法字素边界。 */
    pub fn anchor(&self, text: &str) -> usize {
        grapheme_floor(text, self.anchor.unwrap_or_else(|| self.caret(text)))
    }
    /** 按从小到大的顺序返回当前选区的字节范围。 */
    pub fn selection(&self, text: &str) -> Range<usize> {
        let anchor = self.anchor(text);
        let caret = self.caret(text);
        anchor.min(caret)..anchor.max(caret)
    }

    /** 记录固定端和活动端，允许反向选择。 */
    pub fn select(&mut self, anchor: usize, caret: usize) {
        self.preedit = None;
        self.anchor = Some(anchor);
        self.caret = Some(caret);
    }
    /** 将光标移到指定字节位置并折叠选区。 */
    pub fn relocate(&mut self, caret: usize) {
        self.select(caret, caret)
    }

    /** 输入法给出的选区在候选内部时仅移动候选光标。 */
    pub fn select_platform(&mut self, value: &str, anchor: usize, caret: usize, obscured: bool) {
        let visible = self.presentation(value.to_owned());
        let offset = |index| {
            if obscured {
                visible
                    .text
                    .grapheme_indices(true)
                    .nth(index)
                    .map_or(visible.text.len(), |(start, _)| start)
            } else {
                utf16_to_byte(&visible.text, index)
            }
        };
        let (anchor, caret) = (offset(anchor), offset(caret));
        if let Some(range) = visible.composing {
            if anchor == caret && (range.start..=range.end).contains(&caret) {
                if let Some(preedit) = self.preedit.as_mut() {
                    preedit.cursor = caret - range.start;
                }
                return;
            }
            let original = self.selection(value);
            let map = |index: usize| {
                if index < range.start {
                    index
                } else if index <= range.end {
                    original.start
                } else {
                    index - range.end + original.end
                }
            };
            self.select(map(anchor), map(caret));
        } else {
            self.select(anchor, caret);
        }
    }

    /** 更新输入法候选文字和候选内光标，不改变业务绑定。 */
    pub fn set_preedit(&mut self, value: String, text: &str, cursor: Option<usize>) -> bool {
        if text.is_empty() {
            return self.cancel_preedit();
        }
        let cursor = grapheme_floor(text, cursor.unwrap_or(text.len()));
        self.preedit = Some(Preedit {
            value,
            text: text.to_owned(),
            cursor,
        });
        true
    }
    /** 清空预编辑并返回原先是否存在候选文字。 */
    pub fn cancel_preedit(&mut self) -> bool {
        self.preedit.take().is_some()
    }
    /** 取出仍与当前原文匹配的候选文字，避免覆盖外部变更。 */
    pub fn take_preedit(&mut self, value: &str) -> Option<String> {
        self.preedit
            .take()
            .filter(|pending| pending.value == value)
            .map(|pending| pending.text)
    }

    /** 在候选中退格不写绑定。调用者可在没有候选时处理普通删除。 */
    pub fn delete_preedit(
        &mut self,
        value: &str,
        before: usize,
        after: usize,
        unit: TextUnit,
    ) -> bool {
        let Some(preedit) = self
            .preedit
            .as_mut()
            .filter(|pending| pending.value == value)
        else {
            return false;
        };
        let range = surrounding_range(
            &preedit.text,
            preedit.cursor..preedit.cursor,
            before,
            after,
            unit,
        );
        preedit.cursor = range.start;
        preedit.text.replace_range(range, "");
        if preedit.text.is_empty() {
            self.preedit = None
        }
        true
    }

    /** 合并预编辑和原文，生成排版及光标定位共用的文本。 */
    pub fn presentation(&self, mut text: String) -> EditingText {
        if let Some(preedit) = self
            .preedit
            .as_ref()
            .filter(|pending| pending.value == text)
        {
            let replace = self.selection(&text);
            let start = replace.start;
            text.replace_range(replace, &preedit.text);
            let caret = start + preedit.cursor;
            return EditingText {
                text,
                anchor: caret,
                caret,
                composing: Some(start..start + preedit.text.len()),
            };
        }
        EditingText {
            anchor: self.anchor(&text),
            caret: self.caret(&text),
            text,
            composing: None,
        }
    }

    /** 在修改内容前记录原文和当前选区。 */
    fn snapshot(&self, value: &str) -> Snapshot {
        Snapshot {
            value: value.to_owned(),
            anchor: self.anchor(value),
            caret: self.caret(value),
        }
    }

    /** 记录原值及原选区，最多保存 32 次、每次不超过 8 KiB。 */
    pub fn replace(&mut self, old: &str, new: &str, caret: usize, private: bool) {
        if old != new {
            if self.expected.as_deref() != Some(old) {
                self.history.clear();
            }
            self.future.clear();
            if !private && old.len().max(new.len()) <= 8192 {
                if self.history.len() == 32 {
                    self.history.pop_front();
                }
                self.history.push_back(self.snapshot(old));
                self.expected = Some(new.to_owned());
            } else {
                self.clear_history();
            }
        }
        self.relocate(grapheme_floor(new, caret));
    }

    /** 同时丢弃撤销、重做和上次写入的预期值。 */
    pub fn clear_history(&mut self) {
        self.future.clear();
        self.history.clear();
        self.expected = None;
    }

    /** 业务侧改写文本后，过时的撤销栈不能覆盖新值。 */
    pub fn restore(&mut self, value: &str, redo: bool) -> Option<String> {
        if self.expected.as_deref() != Some(value) {
            self.clear_history();
            return None;
        }
        let snapshot = if redo {
            self.future.pop()?
        } else {
            self.history.pop_back()?
        };
        let current = self.snapshot(value);
        if redo {
            self.history.push_back(current)
        } else {
            self.future.push(current)
        }
        self.select(snapshot.anchor, snapshot.caret);
        self.expected = Some(snapshot.value.clone());
        Some(snapshot.value)
    }
}

/** 验证字素编辑、换行和省略规则。 */
#[cfg(test)]
mod tests {
    use super::*;
    /** 按 UTF-16 单元、码点或字素检查表情删除行为。 */
    #[test]
    fn delete_emoji_by_utf16_codepoint_or_grapheme() {
        for (unit, n) in [
            (TextUnit::Utf16, 2),
            (TextUnit::Utf16, 1),
            (TextUnit::Graphemes, 1),
            (TextUnit::CodePoints, 1),
        ] {
            let text = "A😀";
            assert_eq!(
                surrounding_range(text, text.len()..text.len(), n, 0, unit),
                1..text.len()
            );
        }
        let text = "e\u{301}👨‍👨‍👧‍👧好";
        assert_eq!(utf16_to_byte(text, 1), 0);
        assert_eq!(utf16_to_byte(text, 3), 3);
        assert_eq!(
            surrounding_range(text, 3..3, 1, 1, TextUnit::CodePoints),
            0..text.len() - 3
        );
    }

    /** 检查换行标签和省略算法都计入字形外伸。 */
    #[test]
    fn wrapped_labels_include_the_glyph_overhang_that_ellipsis_uses() {
        let source = "let count=Some(15_u32);";
        let measure = |run: &str| run.len() as f32 + 0.75;
        let lines = wrap_text(source, 8., measure);
        assert!(
            lines
                .iter()
                .all(|range| measure(&source[range.clone()]) <= 8.)
        );
        assert_eq!(
            lines
                .into_iter()
                .map(|range| &source[range])
                .collect::<String>(),
            source
        );
    }

    /** 核对中文换行避免孤立标点并保留完整词语。 */
    #[test]
    fn chinese_wrap_avoids_orphan_punctuation_and_keeps_words() {
        let split = |text: &str, width: f32| {
            wrap_text(text, width, |s| s.graphemes(true).count() as f32)
                .into_iter()
                .map(|r| text[r].to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(split("坐标显示。", 4.), ["坐标显", "示。"]);
        assert_eq!(split("选择（开启）", 3.), ["选择", "（开", "启）"]);
        assert_eq!(split("版本Ore UI", 4.), ["版本", "Ore ", "UI"]);
        assert_eq!(split("声音、图标与动画。", 5.), ["声音、图标", "与动画。"]);
        assert_eq!(split("字。", 1.), ["字", "。"]);
    }

    /** 验证软换行保留单词、复杂字素与空行。 */
    #[test]
    fn soft_wrap_prefers_words_and_keeps_complex_graphemes_and_blank_lines() {
        let text = "aa bbb\r\ne\u{301}👩‍💻汉\n";
        let lines = wrap_text(text, 4., |run| run.graphemes(true).count() as f32);
        assert_eq!(
            lines
                .iter()
                .map(|range| &text[range.clone()])
                .collect::<Vec<_>>(),
            ["aa ", "bbb", "e\u{301}👩‍💻汉", ""]
        );
        assert_eq!(wrap_text("👩‍💻好", 0.2, |_| 1.), [0..11, 11..14]);
    }
}
