# 项目结构与模块边界

应用通过 [include](../include/src/lib.rs) 引入 `minecraftui`。工作区的 11 个包分别负责公共入口、五项核心能力、四个 Gallery 包和迁移工具。下图列出常用位置，完整文件名见[生成的目录树](PROJECT-TREE.txt)。

```text
MinecraftUI/
├── Cargo.toml                     工作区成员、版本、内部依赖与构建配置
├── include/                       minecraftui 主包
│   ├── src/
│   │   ├── lib.rs                 根导出、特性与平台条件
│   │   ├── prelude.rs             常用类型
│   │   ├── application.rs         每个逻辑窗口的状态、调度及宿主配置
│   │   └── platform/
│   │       ├── desktop/           winit、剪贴板、手柄和文件选择
│   │       └── android/           Kotlin、JNI、原生窗口与生命周期
│   └── tests/                     应用可观察的行为和源码规范
├── core/
│   ├── runtime/                   minecraftui-runtime
│   │   └── src/
│   │       ├── component/         组合、组件身份和挂载
│   │       ├── state/             信号、派发和快照
│   │       ├── layout/            约束、测量、摆放与虚拟列表
│   │       ├── input/             键盘、指针、手势和焦点接口
│   │       ├── scene/             事件分发、语义与帧调度
│   │       ├── graphics/          几何、绘制命令和缓存
│   │       └── text/              文字测量、编辑和段落几何
│   ├── components/                minecraftui-components，Ore UI 控件和 DSL
│   │   └── src/
│   │       ├── basic/、forms/ …   单文件控件，按用途归类
│   │       ├── design/            主题、密度、外框和绘制风格
│   │       ├── dsl/               Ui、Builder 和 Modifier
│   │       └── resources/         资源注册和图片缓存
│   ├── renderer/                  minecraftui-renderer，Skia、CPU 与 Vulkan
│   ├── audio/                     minecraftui-audio，混音和设备输出
│   └── i18n/                      minecraftui-i18n，语言匹配和文案
├── apps/gallery/
│   ├── ui/                        minecraftui-gallery，页面与应用组合
│   ├── desktop/                   minecraftui-gallery-desktop
│   ├── android/                   minecraftui-gallery-android
│   └── ios/                       minecraftui-gallery-ios
├── assets/                        字体、图标、音效和许可
├── tools/
│   ├── consumer/                  供独立应用执行的接入用例
│   ├── profile.rs                 Gallery 性能采样入口
│   └── migrate/                   minecraftui-migrate，旧语法迁移
├── scripts/                       检查、文档生成和 Ainqh 构建
└── docs/                          开发指南、迁移说明和验证记录
```

## 如何决定修改位置

| 需求 | 位置 | 约束 |
| --- | --- | --- |
| 修改滑块刻度、键盘步进或手势 | [MinecraftSlider](../core/components/src/basic/minecraft_slider.rs) | 默认值、事件和输入规则归这个控件。修改后一起检查其他输入来源 |
| 实现带标题、说明和多个操作的设置行 | [Gallery 组合](../apps/gallery/ui/src/views/) | 用接收 `&mut Ui` 的函数表达布局和业务动作 |
| 注册图标、字体、图片和音效 | [资源注册](../core/components/src/resources/) | 应用选择内容和共享范围，渲染器按预算管理设备资源 |
| 修改跨控件的布局、焦点或恢复机制 | [运行时](../core/runtime/src/) | 只处理通用行为，独立于具体控件和绘制后端 |
| 处理表面变化、窗口关闭或设备丢失 | [平台宿主](../include/src/platform/) 与[渲染器](../core/renderer/src/) | 宿主管理窗口寿命，渲染器管理设备、目标和交换链 |

`apps/gallery/ui` 只依赖公开包。`core/components` 的工作区依赖限于运行时与本地化，运行时没有工作区依赖。`core/` 内的包不能反向引用应用和平台入口。[结构检查](../scripts/Check-Structure.mjs) 从 Cargo 元数据核对这些依赖。

## 一次交互如何到达屏幕

1. `Application` 将声明挂到 `Scene`。同一窗口的组件按身份保留局部状态。重排集合用业务键区分记录，`test_tag` 只用于定位。
2. 宿主转发输入。场景按命中、焦点、模态层与语义定位目标。控件自行决定是否接受写入、何时回调及发出哪种反馈。
3. `Signal` 通知订阅读取的阶段。场景按需要重新组合、布局或绘制，输出与后端无关的 `Command`。动画和异步回复通过窗口唤醒请求后续帧。
4. 缓冲区模式可复用保留帧，Vulkan 离屏绘制需要读回像素。交换链模式直接绘制到待提交图像。Windows 与 Android 的默认选择和回退规则见[渲染设置](guide.md#选择渲染和提交方式)。

## 测试和示例如何复用

各包的 `tests/` 以外部调用者的权限检验公开行为。`include/tests/` 跨包验证完整场景。`apps/gallery/ui/src/examples/` 是运行中可查看的示例源码。`tools/consumer/` 由[消费工程检查](../scripts/Test-Consumer.ps1)复制到独立工作区，验证默认特性关闭、文档片段和纯运行时接入。离线手册直接读取这些源文件和 rustdoc 签名。
