# 贡献与代码规范

按修改内容选择入口，并用同一个场景检查声明、状态、绘制和输入。分层约束见 [架构](docs/architecture.md)，源码位置可查阅 [完整目录](docs/PROJECT-TREE.txt)。

| 要做的事 | 从这里开始 | 同时检查 |
| --- | --- | --- |
| 封装一个业务 View | [Gallery 组合](apps/gallery/ui/src/views/) | [自定义 View 指南](docs/component-architecture.md)、窗口宽度、事件次数和卸载 |
| 增加通用 Ore UI 控件 | [控件分组](components/src/)、[DSL](components/src/dsl/) | 构造器与 DSL 一致、直接调用与绑定、键盘、焦点、音效、两种语言 |
| 修改布局或输入 | [运行时](core/runtime/src/) | 完整与增量结果、命中、隐藏、重排、滚动和 IME |
| 变更宿主 | [应用入口](include/src/)、[平台实现](core/) | 窗口销毁与恢复、失效返回、帧结果和资源回收 |
| 修改公开 API | [迁移工具](tools/migrate/)、[迁移说明](docs/MIGRATION.md) | 旧版样例编译运行、默认值、代码预览和 rustdoc |

## 命名跟着语义走

| 对象 | 约定 | 例子 |
| --- | --- | --- |
| 公开 Ore 控件、专属配置、枚举和事件 | `Minecraft` 前缀，`UpperCamelCase` | `MinecraftSlider`、`MinecraftButtonVariant::Primary` |
| 文件和 DSL | `minecraft_` 文件名前缀，完整单词对应同一类型 | `minecraft_text_area.rs`、`MinecraftTextArea`、`ui.text_area()` |
| 私有类型 | 所属控件和职责 | `SliderState` |
| 通用运行时 | 按通用职责命名 | `Signal<T>`、`Scene`、`FocusRequester` |
| 函数和字段 | `snake_case`，上下文统一写 `context`，常用缩写 `ui`、`id`、`x`、`y` 与泛型 `T` 可保留 | `audio_fields`、`volume_percent` |
| 查询、数量和单位 | 区分身份、下标、数量和值的单位 | `has_focus`、`index_by_id`、`item_count`、`elapsed_ms` |
| 常量 | `SCREAMING_SNAKE_CASE` | `DEFAULT_ICON_SIZE` |

## 状态与事件

- 静态声明用自动身份，可重排记录以稳定业务键传入 `ui.key`。显示文案、测试标签、资源名称、选项值和快照键分别管理。
- 初值用 `default_*`，受控读取用属性本名，可写绑定用 `bind_*`。同一值保持一个来源。控件的直接构造与 DSL 入口共用默认值、测量和事件逻辑。
- 激活用 `on_activate`，变更用 `on_change`，提交用 `on_commit`，可拒绝请求用 `on_*_request`。业务组合按调用者需要定义 `on_save` 或事件枚举。不要让父子命中重复提交同一次动作。
- `ui.state`、`ui.remember` 管理局部值。订阅、文件请求、剪贴板回调和音效队列随所属实例或窗口失效。保存快照只选可恢复且有稳定键的轻量值。
- 布局尺寸使用逻辑单位。在渲染与平台边界换算物理像素。对 RTL 优先用逻辑起止方向，方向图标按需镜像。

## 注释应解释可观察行为

Rust 文件顶部用 `/*! … */` 说明模块职责。结构体、字段、枚举、变体、方法使用简体中文 `/** … */`，覆盖私有声明和宏生成项。函数体内的说明用 `/* … */`。示例和测试遵守同一套命名与文档习惯。

```rust
/** 保存本次编辑的音量，取消时直接释放。 */
struct AudioDraft {
    /** 应用到所有通道的音量，范围为 0 到 100。 */
    volume_percent: u8,
}

impl AudioDraft {
    /** 将输入限制到有效范围。返回 true 时才需要刷新预览。 */
    fn set_volume_percent(&mut self, volume_percent: u8) -> bool {
        let next = volume_percent.min(100);
        if self.volume_percent == next {
            return false;
        }
        self.volume_percent = next;
        true
    }
}

let mut draft = AudioDraft { volume_percent: 60 };
assert!(draft.set_volume_percent(120));
assert_eq!(draft.volume_percent, 100);
assert!(!draft.set_volume_percent(101));
```

结构体说明所有权和生命周期，字段写清范围与单位，方法解释返回值、默认行为、失败处理和副作用。宏在声明处提供文档并转发给生成项。公开不安全接口说明 `# Safety` 契约，原生调用记录线程、有效期、长度与所有权依据。对可恢复错误给出处理路径，`expect` 要写清不变量。

## 维护同一份可运行示例

1. 在 [Gallery 示例](apps/gallery/ui/src/examples/) 或 [展示页](apps/gallery/ui/src/showcase/) 修改真实声明。业务 View 直接在 [views](apps/gallery/ui/src/views/) 内实现。
2. 同步 [页面目录](apps/gallery/ui/src/showcase/catalog.rs)、[本地化资源](apps/gallery/ui/locales/) 和 [默认值资料](docs/src/defaults.json) 中受影响的项。默认值应由构造器或条件行为用例证明，实际继承值写明来源。
3. [生成脚本](scripts/Generate-Api.mjs) 从公开文档和编译的 Rust 源生成站点与 Markdown。只修改来源，避免手改 `target` 中的产物。README、迁移与 View 指南内的 Rust 示例由 [独立使用方](scripts/Test-Consumer.ps1) 直接编译。
4. 对视觉和交互的变动，在窄屏、宽屏、长文案、键盘和触摸情形下检查可达性。报告测试环境、复现步骤与尚未核验的平台。

提交前检查 `git diff --check` 并保留无关的工作区修改。涉及发行时单独确认版本、变更说明、许可、设备结果和签名。

## 提交前检查

在仓库根目录运行 `.\scripts\Check.ps1 -Offline`，检查分层、格式、Clippy、用例和文档。内部实现按调用范围使用私有、`pub(super)` 或 `pub(crate)`。Clippy 会检查外部无法访问的 `pub` 声明和多余的 `clone()`。新增、移动或删除文件后，先用 `-WriteTree` 显式更新目录清单。首次准备依赖、真机操作和全平台构建范围见 [验证指南](docs/VERIFICATION.md)。

更新版本时先修改 [Cargo.toml](Cargo.toml) 的工作区版本，然后同步 [Android 显示版本和构建号](ainqh.json) 与 [iOS 显示版本](apps/gallery/ios/MinecraftUI/Info.plist)。通过 Cargo 刷新锁文件并审查变更。补丁号为零时，面向用户的版本可省略末尾的 `.0`。文档生成和各包检查都会核对版本。配置文件顶层的 `version` 是 Ainqh 配置格式版本，保留其原值。
