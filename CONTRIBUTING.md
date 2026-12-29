# 贡献与代码规范

先读[模块边界](docs/architecture.md)，再定位最小改动范围。开始前检查工作区中的已有修改。文件位置以[目录树](docs/PROJECT-TREE.txt)为准。

## 新增或修改控件

1. 应用组合放在 [Gallery](apps/gallery/ui/src/)。优先写接收 `&mut Ui` 的函数，复用原生控件。只有新的测量、命中或绘制行为才需要实现底层组件。
2. 可复用的 Ore UI 控件放在 [core/components/src](core/components/src/)。普通控件保留单文件，把属性、默认值、状态、交互与绘制放在一起。保留直接构造和 DSL 的一致性。
3. 各控件独立决定范围、步长、提交和反馈。语义独立的少量重复可以保留。只有契约一致且确实需要一起变化的代码才提取共用机制。需要跨控件共享规则时让调用者显式传入同一个 `IntField`。
4. [运行时](core/runtime/src/)只实现通用行为。外部数据、资源预算、并发及原生句柄在边界处检查。内部使用已验证的值，避免逐层重复纠正同一输入。保留安全前提、溢出检查、生命周期和设备失效处理。
5. 对外接口经 [include](include/src/lib.rs) 导出。改动构造器、属性、默认值或事件时，同步更新运行用例、[Gallery 示例](apps/gallery/ui/src/examples/)、[可验证默认值](docs/src/defaults.json)和[迁移说明](docs/MIGRATION.md)。同时核对中英文展示。

## 命名与文档注释

| 声明 | 约定 |
| --- | --- |
| Ore 控件及专属公开类型 | `MinecraftSlider`、`MinecraftButtonVariant`。文件用 `minecraft_slider.rs`，调用用 `ui.slider()` |
| 通用类型与私有状态 | `Scene`、`Signal`、`SliderState`。名称应说明职责 |
| 字段、函数和常量 | `snake_case` 与 `SCREAMING_SNAKE_CASE`。时间和容量标明单位，如 `elapsed_ms` |
| 属性与事件 | 初值用 `default_*`，受控读取用属性名，写入用 `bind_*`。区分 `on_activate`、`on_change`、`on_commit` 和可拒绝的请求 |

自维护注释使用简体中文。模块、类型、特征、枚举及成员、字段、属性、常量、全局变量、函数、构造器、方法和其他独立接口声明都用 `/** 说明 */`。公开、私有、条件编译和测试代码执行同一规则。说明使用者需要知道的单位、默认值、所有权、限制或触发时机，避免重复名称。

```rust
/** 一次提交的处理结果。 */
enum Outcome {
    /** 新值已写入，调用方可以关闭编辑器。 */
    Saved,
    /** 保留草稿，让用户修正输入。 */
    Rejected,
}

/** 接收本次草稿，空白名称不能提交。 */
fn submit(name: &str) -> Outcome {
    if name.trim().is_empty() { Outcome::Rejected } else { Outcome::Saved }
}

assert!(matches!(submit(" "), Outcome::Rejected));
```

Rust 文件开头用 `/*! 模块职责 */`。实现内部用 `/* … */` 解释必要的原因，`unsafe` 块旁写明安全前提。Kotlin、Swift、C 头文件和 JavaScript 使用块文档。PowerShell、Shell 和配置文件使用各自支持的注释。第三方许可、外部协议名称及原始迁移输入保持原样。[声明检查](include/tests/conventions.rs)解析 Rust 源码，覆盖未在本机启用的平台分支。

## 状态与交互

- 可重排记录用 `ui.key` 绑定稳定业务键。`test_tag` 只用于测试定位。局部状态用 `ui.state` 或 `ui.remember`，持久化只登记轻量、可恢复的值。
- 检查鼠标、触摸、键盘与辅助操作。一次动作只提交一次，装饰子控件不再重复命中。检查卸载、换绑与异步回复失效后的行为。
- 布局使用逻辑单位，宿主边界换算物理像素。核对窄屏、长文本、从右向左排版和缩放。
- 按最小可见范围选择私有、`pub(super)` 或 `pub(crate)`。平台专属声明放在相应的条件模块中。

## 验证改动

在仓库根目录执行 `cargo fmt --all`。目录调整后运行 `.\scripts\Check.ps1 -Offline -WriteTree`，再运行 `.\scripts\Check.ps1 -Offline` 和 `git diff --check`。已准备本地工具链和 Vulkan 设备时可用 `-All`。Android 使用项目 Ainqh。编译、模拟器和设备结果分别写入[验证记录](docs/VERIFICATION.md)。构建缓存、证书与本机工具链路径留在版本管理之外。
