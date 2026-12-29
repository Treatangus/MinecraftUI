/*! 仅保存应用显式标记的轻量界面值。快照交给宿主，不读写磁盘。 */
use crate::{ScrollAnchor, Signal};
use serde_json::{Value, json};
use std::{any::Any, cell::RefCell, collections::VecDeque, sync::Arc};

/** 当前可识别的快照格式版本。 */
const VERSION: u64 = 1;
/** 一份界面快照允许占用的最大字节数。 */
pub(crate) const MAX_BYTES: usize = 128 * 1024;
/** 一个窗口可保存的轻量条目上限。 */
const MAX_ENTRIES: usize = 256;
/** 持久化键允许的最大字节数。 */
const MAX_KEY: usize = 256;
/** 单段可恢复文字允许的最大字节数。 */
const MAX_TEXT: usize = 4096;

/** 检查稳定标识是否可作为持久化键使用。 */
fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_KEY
}

/** 一个带版本的、与声明位置无关的界面快照。没有指针、闭包、任务或控件对象。 */
#[derive(Clone, Debug, PartialEq)]
pub struct UiSnapshot {
    /** 保留宿主传入的原文，便于直接写回。 */
    json: Arc<str>,
    /** 已通过版本与数量检查的条目，多个恢复目标可共用同一份解析结果。 */
    values: Arc<[Value]>,
}

/** 窗口快照和导航页使用同一份版本及条目上限。调用方在解析前限制总字节数。 */
fn checked_values(data: &Value) -> Option<&[Value]> {
    let values = data.get("values")?.as_array()?;
    (data.get("version")?.as_u64()? == VERSION && values.len() <= MAX_ENTRIES)
        .then_some(values.as_slice())
}

impl UiSnapshot {
    /** 无效、超限或新版本数据返回 None，宿主可直接采用默认状态。 */
    pub fn from_json(text: &str) -> Option<Self> {
        if text.len() > MAX_BYTES {
            return None;
        }
        let mut data: Value = serde_json::from_str(text).ok()?;
        checked_values(&data)?;
        let values = std::mem::take(data.get_mut("values")?.as_array_mut()?);
        Some(Self {
            json: text.into(),
            values: values.into(),
        })
    }

    /** UTF-8 数据，按最近访问次序保存，最多 128 KiB。 */
    pub fn as_json(&self) -> &str {
        &self.json
    }
}

/** 密封接口只允许基础数值、布尔值、短文本和滚动锚点，不接受任意序列化类型。 */
pub trait Saveable: codec::Codec + Clone + 'static {}
impl<T: codec::Codec + Clone + 'static> Saveable for T {}

/** 限定可保存的轻量类型，并验证恢复时的类型和数值范围。 */
mod codec {
    use super::*;
    /** 只允许内置轻量类型在快照与运行值之间转换。 */
    pub trait Codec: Sized {
        /** 区分不同快照值的数据类型标记。 */
        const KIND: &'static str;
        /** 根据类型限制生成可持久化的值，无法安全保存时跳过。 */
        fn encode(&self) -> Option<Value>;
        /** 验证快照中的值并尝试恢复为对应的轻量类型。 */
        fn decode(value: &Value) -> Option<Self>;
    }
    /** 为整数类型生成带范围检查的快照编解码实现。 */
    macro_rules! number {
        ($get:ident,$($ty:ty),+) => {$(
            impl Codec for $ty {
                /** 使用整数类型名称区分位宽和符号。 */
                const KIND: &'static str = stringify!($ty);
                /** 直接保存整数，不经过浮点转换。 */
                fn encode(&self) -> Option<Value> {
                    Some(json!(self))
                }
                /** 按目标整数类型读取，超出表示范围时丢弃该条目。 */
                fn decode(value: &Value) -> Option<Self> {
                    Self::try_from(value.$get()?).ok()
                }
            }
        )+};
    }
    number!(as_u64, u8, u16, u32, u64, usize);
    number!(as_i64, i8, i16, i32, i64, isize);
    impl Codec for bool {
        /** 布尔值在快照中的类型标记。 */
        const KIND: &'static str = "bool";
        /** 把开关状态保存为布尔值。 */
        fn encode(&self) -> Option<Value> {
            Some(Value::Bool(*self))
        }
        /** 仅接受快照中的布尔值。 */
        fn decode(value: &Value) -> Option<Self> {
            value.as_bool()
        }
    }
    impl Codec for f32 {
        /** 单精度浮点数在快照中的类型标记。 */
        const KIND: &'static str = "f32";
        /** 只保存可以用快照格式表示的有限浮点数。 */
        fn encode(&self) -> Option<Value> {
            self.is_finite().then(|| json!(self))
        }
        /** 从数值恢复并检查转换后的结果是否有效。 */
        fn decode(value: &Value) -> Option<Self> {
            let value = value.as_f64()? as f32;
            value.is_finite().then_some(value)
        }
    }
    impl Codec for f64 {
        /** 双精度浮点数在快照中的类型标记。 */
        const KIND: &'static str = "f64";
        /** 只保存可以用快照格式表示的有限浮点数。 */
        fn encode(&self) -> Option<Value> {
            self.is_finite().then(|| json!(self))
        }
        /** 从数值恢复并检查转换后的结果是否有效。 */
        fn decode(value: &Value) -> Option<Self> {
            value.as_f64().filter(|n| n.is_finite())
        }
    }
    impl Codec for String {
        /** 文本在快照中的类型标记。 */
        const KIND: &'static str = "text";
        /** 在写入快照前限制字符串长度。 */
        fn encode(&self) -> Option<Value> {
            (self.len() <= MAX_TEXT).then(|| Value::String(self.clone()))
        }
        /** 仅接收符合长度约束的文本。 */
        fn decode(value: &Value) -> Option<Self> {
            let text = value.as_str()?;
            (text.len() <= MAX_TEXT).then(|| text.to_owned())
        }
    }
    impl Codec for ScrollAnchor {
        /** 滚动锚点在快照中的类型标记。 */
        const KIND: &'static str = "anchor";
        /** 保存稳定键、索引和项内偏移，拒绝无效标识和非有限位置。 */
        fn encode(&self) -> Option<Value> {
            if self.key.as_deref().is_some_and(|s| !valid_key(s)) || !self.within.is_finite() {
                return None;
            }
            Some(json!([self.key, self.index, self.within]))
        }
        /** 从合法的键、索引和偏移重建滚动锚点。 */
        fn decode(value: &Value) -> Option<Self> {
            let key = match value.get(0)? {
                Value::Null => None,
                Value::String(key) if valid_key(key) => Some(key.clone()),
                _ => return None,
            };
            Some(Self {
                key,
                index: usize::decode(value.get(1)?)?,
                within: f32::decode(value.get(2)?)?.max(0.),
            })
        }
    }
}

/** 为已经恢复成信号的不同值提供统一的存储接口。 */
trait LiveValue: Any {
    /** 按该值的编码规则取得快照内容，不把保存过程登记成界面依赖。 */
    fn save(&self) -> Option<Value>;
    /** 判断是否还有界面对象持有此信号，避免回收活跃值。 */
    fn in_use(&self) -> bool;
}
impl<T: Saveable> LiveValue for Signal<T> {
    /** 按该值的编码规则取得快照内容，不把保存过程登记成界面依赖。 */
    fn save(&self) -> Option<Value> {
        Some(json!([T::KIND, self.peek().encode()?]))
    }
    /** 判断是否还有界面对象持有此信号，避免回收活跃值。 */
    fn in_use(&self) -> bool {
        self.has_other_owners()
    }
}

/** 尚未使用的快照数据或界面已经持有的活动信号。 */
enum Entry {
    /** 已读入、尚未绑定到本次界面实例的快照值。 */
    Saved(/** 尚未恢复的轻量数据。 */ Value),
    /** 已经被声明获取并可继续变化的信号。 */
    Live(/** 按原类型保存的可观察值。 */ Box<dyn LiveValue>),
}
impl Entry {
    /** 取得当前可保存的快照表示。 */
    fn value(&self) -> Option<Value> {
        match self {
            Self::Saved(raw) => Some(raw.clone()),
            Self::Live(signal) => signal.save(),
        }
    }
    /** 仅在类型匹配时复用已存在的信号。 */
    fn signal<T: Saveable>(&self) -> Option<Signal<T>> {
        match self {
            Self::Saved(raw) if raw.get(0)?.as_str()? == T::KIND => {
                Some(Signal::new(T::decode(raw.get(1)?)?))
            }
            Self::Live(value) => (value.as_ref() as &dyn Any)
                .downcast_ref::<Signal<T>>()
                .cloned(),
            _ => None,
        }
    }
}

/** 每个窗口或显式子树独享。已卸载的值按最近访问顺序淘汰，仍在使用的信号不会被替换。 */
#[derive(Default)]
pub struct UiState {
    /** 以应用提供的稳定键索引的恢复值和活动信号。 */
    entries: RefCell<VecDeque<(String, Entry)>>,
}

impl UiState {
    /** 延迟解码，类型不再匹配或单项损坏时只丢弃该项。 */
    pub fn restore(snapshot: &UiSnapshot) -> Self {
        Self::from_values(&snapshot.values)
    }

    /** 直接读取导航历史中的页面数据，避免逐页重新编码和解析。 */
    pub(crate) fn restore_page(data: &Value) -> Option<Self> {
        Some(Self::from_values(checked_values(data)?))
    }

    /** 跳过缺少键或值的条目，保留原有访问次序。 */
    fn from_values(values: &[Value]) -> Self {
        let entries = values
            .iter()
            .filter_map(|item| {
                let key = item.get(0)?.as_str().filter(|key| valid_key(key))?;
                Some((key.to_owned(), Entry::Saved(item.get(1)?.clone())))
            })
            .collect();
        Self {
            entries: RefCell::new(entries),
        }
    }

    /** 初始化包到达较晚时只补齐尚未声明的键，不覆盖已经打开的编辑器。 */
    pub fn restore_pending(&self, snapshot: &UiSnapshot) {
        let restored = Self::restore(snapshot);
        let mut current = self.entries.borrow_mut();
        for (key, entry) in restored.entries.into_inner().into_iter().rev() {
            if current.len() >= MAX_ENTRIES {
                break;
            }
            if !current.iter().any(|(existing, _)| existing == &key) {
                current.push_front((key, entry));
            }
        }
    }

    /** 同一作用域内相同键和类型共享一个信号。业务实体应把记录标识写入键。 */
    pub fn signal<T: Saveable>(&self, key: impl Into<String>, initial: T) -> Signal<T> {
        let key = key.into();
        assert!(valid_key(&key), "界面恢复键必须为 1 到 {MAX_KEY} 字节");
        let mut entries = self.entries.borrow_mut();
        let old = entries
            .iter()
            .position(|(id, _)| id == &key)
            .and_then(|i| entries.remove(i));
        let signal = old
            .and_then(|(_, entry)| entry.signal())
            .unwrap_or_else(|| Signal::new(initial));
        entries.push_back((key, Entry::Live(Box::new(signal.clone()))));
        while entries.len() > MAX_ENTRIES {
            let Some(position) = entries
                .iter()
                .position(|(_, entry)| !matches!(entry,Entry::Live(v) if v.in_use()))
            else {
                break;
            };
            entries.remove(position);
        }
        signal
    }

    /** 生成一致快照，不订阅信号。过大的值、非有限数以及未显式登记的值不会写入。 */
    pub fn snapshot(&self) -> UiSnapshot {
        let mut bytes = 64;
        let mut encoded = Vec::new();
        let mut values = Vec::new();
        for (key, entry) in self.entries.borrow().iter().rev() {
            if values.len() == MAX_ENTRIES {
                break;
            }
            let Some(value) = entry.value() else { continue };
            let pair = json!([key, value]);
            let text = pair.to_string();
            let size = text.len() + 1;
            if bytes + size <= MAX_BYTES {
                encoded.push(text);
                values.push(pair);
                bytes += size;
            }
        }
        values.reverse();
        encoded.reverse();
        let json = format!(
            r#"{{"values":[{}],"version":{VERSION}}}"#,
            encoded.join(",")
        );
        UiSnapshot {
            json: json.into(),
            values: values.into(),
        }
    }

    /** 检查当前窗口是否尚未登记任何可保存值。 */
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.borrow().is_empty()
    }
}
