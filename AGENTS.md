# 在 MinecraftUI 中工作

开始改动前查看 [项目边界与设计决议](docs/architecture.md) 和 [贡献与代码规范](CONTRIBUTING.md)。工作区可能已有尚未提交的迁移和应用修改，先确认相关文件现状。

- 运行时只实现通用行为。共用的 Ore UI 控件进入 `components`。应用业务组合和展示归 `apps/gallery/ui`。普通控件保持单文件，优先以接收 `&mut Ui` 的函数复用原生控件。
- 对外接口以 `include` 为准。更改构造器、属性、事件、默认值时同步更新相应的运行用例、Gallery 示例和迁移说明。
- Android 通过项目 Ainqh 构建。常规验证运行 `.\scripts\Check.ps1 -Offline`，已安装对应工具链时可加 `-All`。调整目录后执行 `.\scripts\Check.ps1 -Offline -WriteTree`。
- [验证记录](docs/VERIFICATION.md) 分开列出编译、模拟器和设备结论。构建缓存、工具链路径和证书不放入源码。
