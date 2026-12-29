/** Gallery 的 iOS 入口，连接 UIKit 窗口、输入法、音频与 Rust 界面。 */
import AVFoundation
import UIKit

/** 为每个新连接的窗口场景选择代理。 */
@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    /** 根据系统请求的会话角色配置场景。 */
    func application(
        _ application: UIApplication,
        configurationForConnecting session: UISceneSession,
        options: UIScene.ConnectionOptions
    ) -> UISceneConfiguration {
        let configuration = UISceneConfiguration(name: nil, sessionRole: session.role)
        configuration.delegateClass = SceneDelegate.self
        return configuration
    }
}

/** 管理单个窗口及其前后台切换。 */
final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    /** 当前场景持有的应用窗口。 */
    var window: UIWindow?
    /** 随窗口内容一起释放的展示视图。 */
    private weak var gallery: GalleryView?

    /** 创建展示视图，按安全区和屏幕键盘位置约束可见区域。 */
    func scene(
        _ scene: UIScene,
        willConnectTo session: UISceneSession,
        options: UIScene.ConnectionOptions
    ) {
        guard let scene = scene as? UIWindowScene else { return }
        let controller = UIViewController()
        controller.view.backgroundColor = UIColor(
            red: 72.0 / 255, green: 73.0 / 255, blue: 74.0 / 255, alpha: 1
        )
        let gallery = GalleryView(frame: .zero)
        gallery.translatesAutoresizingMaskIntoConstraints = false
        controller.view.addSubview(gallery)
        let safe = controller.view.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            gallery.topAnchor.constraint(equalTo: safe.topAnchor),
            gallery.leadingAnchor.constraint(equalTo: safe.leadingAnchor),
            gallery.bottomAnchor.constraint(equalTo: controller.view.keyboardLayoutGuide.topAnchor),
            gallery.trailingAnchor.constraint(equalTo: safe.trailingAnchor),
        ])
        let window = UIWindow(windowScene: scene)
        window.rootViewController = controller
        self.gallery = gallery
        self.window = window
        window.makeKeyAndVisible()
    }

    /** 场景恢复交互时重新请求绘制。 */
    func sceneDidBecomeActive(_ scene: UIScene) {
        gallery?.resume()
    }

    /** 场景失去活动状态时暂停输入和绘制。 */
    func sceneWillResignActive(_ scene: UIScene) {
        gallery?.pause()
    }
}

/** 转发屏幕刷新事件，避免显示链接强引用展示视图。 */
private final class FrameTicker: NSObject {
    /** 接收下一帧请求的视图。 */
    weak var gallery: GalleryView?

    /** 每次屏幕刷新时安排一次重绘。 */
    @objc func step() {
        gallery?.requestFrame()
    }
}

/** 借助原生输入框保留输入法的组合文本和候选词。 */
private final class GalleryTextInput: UITextField, UITextFieldDelegate {
    /** 接收按键与已确认文本的视图。 */
    weak var gallery: GalleryView?

    /** 关闭自动更正并监听输入法提交的文本。 */
    override init(frame: CGRect) {
        super.init(frame: frame)
        delegate = self
        autocapitalizationType = .none
        autocorrectionType = .no
        spellCheckingType = .no
        returnKeyType = .done
        isAccessibilityElement = false
        addTarget(self, action: #selector(commitText), for: .editingChanged)
    }

    /** 输入代理仅支持通过代码创建。 */
    required init?(coder: NSCoder) { nil }

    /** 交由系统处理输入，再检查是否已有可提交的文本。 */
    override func insertText(_ text: String) {
        super.insertText(text)
        commitText()
    }

    /** 结束输入法组合状态后同步已确认的文字。 */
    override func unmarkText() {
        super.unmarkText()
        commitText()
    }

    /** 优先删除输入法缓冲区内容，缓冲区为空时通知场景退格。 */
    override func deleteBackward() {
        // 输入法的组合文本归 UIKit 管理，空缓冲区的删除发给 Rust。
        if markedTextRange != nil || !(text ?? "").isEmpty {
            super.deleteBackward()
        } else {
            gallery?.deleteText()
        }
    }

    /** 保留组合输入的按键处理，其余按键尝试交给当前编辑器。 */
    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let unhandled = presses.filter { press in
            markedTextRange != nil || !(gallery?.handlePress(press, editing: true) ?? false)
        }
        if !unhandled.isEmpty {
            super.pressesBegan(unhandled, with: event)
        }
    }

    /** 点击完成键时提交剩余文字并结束编辑。 */
    func textFieldShouldReturn(_ textField: UITextField) -> Bool {
        commitText()
        gallery?.finishTextInput()
        return false
    }

    /** 仅在组合输入结束后清空缓冲区，并向场景提交一次文本。 */
    @objc private func commitText() {
        // 组合输入结束后只转发已提交的文字，实际编辑内容由 Rust 保存。
        guard markedTextRange == nil, let committed = text, !committed.isEmpty else { return }
        text = ""
        gallery?.commitText(committed)
    }
}

/** 管理 Rust 宿主的生命周期、按需绘制、输入转发和交互音效。 */
final class GalleryView: UIView {
    /** 指针事件编码，声明顺序与 Rust 桥接接口一致。 */
    private enum Pointer: UInt8 {
        /** 按下并开始跟踪。 */
        case down
        /** 更新跟踪位置。 */
        case move
        /** 抬起并结束操作。 */
        case up
        /** 系统中断当前手势。 */
        case cancel
    }

    /** 场景支持的硬件键码，声明顺序与 Rust 桥接接口一致。 */
    private enum Key: UInt8 {
        /** 移到下一个焦点。 */
        case tab
        /** 移到上一个焦点。 */
        case backTab
        /** 回车确认。 */
        case enter
        /** 空格键。 */
        case space
        /** 向左移动。 */
        case left
        /** 向右移动。 */
        case right
        /** 向上移动。 */
        case up
        /** 向下移动。 */
        case down
        /** 移到起点。 */
        case home
        /** 移到终点。 */
        case end
        /** 取消操作或结束编辑。 */
        case escape
        /** 删除光标前的文字。 */
        case backspace
        /** 删除光标后的文字。 */
        case delete

        /** 将 UIKit 按键转换为场景键码，系统组合键继续交给 UIKit 处理。 */
        init?(_ key: UIKey) {
            guard key.modifierFlags.intersection([.command, .control, .alternate]).isEmpty else {
                return nil
            }
            switch key.keyCode {
            case .keyboardTab: self = key.modifierFlags.contains(.shift) ? .backTab : .tab
            case .keyboardReturnOrEnter, .keypadEnter: self = .enter
            case .keyboardSpacebar: self = .space
            case .keyboardLeftArrow: self = .left
            case .keyboardRightArrow: self = .right
            case .keyboardUpArrow: self = .up
            case .keyboardDownArrow: self = .down
            case .keyboardHome: self = .home
            case .keyboardEnd: self = .end
            case .keyboardEscape: self = .escape
            case .keyboardDeleteOrBackspace: self = .backspace
            case .keyboardDeleteForward: self = .delete
            default: return nil
            }
        }
    }

    /** 当前视图独占的 Rust 窗口句柄。 */
    private let host = minecraftui_ios_create()
    /** 宿主毫秒时间戳的单调时钟起点。 */
    private let start = CACurrentMediaTime()
    /** 屏幕刷新事件的弱引用代理。 */
    private let ticker = FrameTicker()
    /** 接收系统键盘与输入法事件的零尺寸输入框。 */
    private let textInput = GalleryTextInput(frame: .zero)
    /** 串行准备内置音效数据的后台队列。 */
    private let audioQueue = DispatchQueue(label: "minecraftUI.audio", qos: .userInitiated)
    /** 在视图尺寸不变时复用的 RGBA 像素缓冲区。 */
    private var pixels = Data()
    /** 连续动画期间跟随屏幕刷新率安排绘制。 */
    private var displayLink: CADisplayLink?
    /** 尚未执行且可以取消的定时重绘任务。 */
    private var delayedFrame: DispatchWorkItem?
    /** 场景是否正在前台接收输入与重绘请求。 */
    private var active = false
    /** 每次暂停时递增，防止播放上一活动周期的音效。 */
    private var soundGeneration: UInt64 = 0
    /** 等待加载的最新音效编号及音量。 */
    private var queuedSound: UInt16?
    /** 后台是否正在准备音效数据。 */
    private var loadingSound = false
    /** 用于播放当前音效的原生播放器。 */
    private var player: AVAudioPlayer?
    /** 当前由场景跟踪的单个触点。 */
    private weak var touch: UITouch?

    /** 连接输入代理与帧回调，初始化系统语言和字号。 */
    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = true
        isMultipleTouchEnabled = false
        contentMode = .redraw
        ticker.gallery = self
        textInput.gallery = self
        // 输入代理保留系统键盘和候选词能力，零尺寸不拦截自绘界面的触摸。
        addSubview(textInput)
        syncFontScale()
        NotificationCenter.default.addObserver(
            self, selector: #selector(trimMemory(_:)),
            name: UIApplication.didReceiveMemoryWarningNotification, object: nil
        )
        if let host = host {
            if let tag = Locale.preferredLanguages.first {
                let bytes = Array(tag.utf8)
                bytes.withUnsafeBufferPointer { buffer in
                    if let base = buffer.baseAddress {
                        minecraftui_ios_set_locale(host, base, buffer.count)
                    }
                }
            }
            minecraftui_ios_set_frame_waker(
                host,
                { context in
                    guard let context = context else { return }
                    let view = Unmanaged<GalleryView>.fromOpaque(context).takeUnretainedValue()
                    view.requestFrame()
                },
                Unmanaged.passUnretained(self).toOpaque()
            )
        }
    }

    /** 展示视图仅支持通过代码创建。 */
    required init?(coder: NSCoder) { nil }

    /** 取消系统通知和帧回调后释放 Rust 宿主。 */
    deinit {
        NotificationCenter.default.removeObserver(self)
        displayLink?.invalidate()
        delayedFrame?.cancel()
        if let host = host {
            // 先断开 Rust 回调，再释放它借用的视图上下文。
            minecraftui_ios_set_frame_waker(host, nil, nil)
            minecraftui_ios_destroy(host)
        }
    }

    /** 允许视图在没有文本焦点时直接接收硬件按键。 */
    override var canBecomeFirstResponder: Bool { true }

    /** 系统字体类别变化后同步缩放并重绘。 */
    override func traitCollectionDidChange(_ previousTraitCollection: UITraitCollection?) {
        super.traitCollectionDidChange(previousTraitCollection)
        if previousTraitCollection?.preferredContentSizeCategory != traitCollection.preferredContentSizeCategory {
            syncFontScale()
            requestFrame()
        }
    }

    /** 按正文首选字号计算界面文字的缩放倍数。 */
    private func syncFontScale() {
        guard let host = host else { return }
        // 以系统正文的标准字号为基准，屏幕像素比例仍由 contentScaleFactor 处理。
        let body = UIFont.preferredFont(forTextStyle: .body, compatibleWith: traitCollection)
        minecraftui_ios_set_font_scale(host, Float(body.pointSize / 17))
    }

    /** 收到内存警告时回收像素缓冲区与可重建的渲染资源。 */
    @objc private func trimMemory(_ notification: Notification) {
        pixels = Data()
        if let host = host { minecraftui_ios_trim(host) }
    }

    /** 恢复输入焦点并请求第一帧。 */
    func resume() {
        active = true
        if let host = host { syncTextInput(host) }
        requestFrame()
    }

    /** 中止手势和输入，停止渲染调度及音效播放。 */
    func pause() {
        active = false
        touch = nil
        if let host = host {
            _ = minecraftui_ios_pointer(host, Pointer.cancel.rawValue, 0, 0, now, false)
            if minecraftui_ios_accepts_text(host) {
                _ = minecraftui_ios_key(host, Key.escape.rawValue, now)
            }
            minecraftui_ios_trim(host)
        }
        _ = textInput.resignFirstResponder()
        _ = resignFirstResponder()
        displayLink?.invalidate()
        displayLink = nil
        delayedFrame?.cancel()
        delayedFrame = nil
        pixels = Data()
        soundGeneration &+= 1
        queuedSound = nil
        player?.stop()
        player = nil
    }

    /** 随连续动画的开始与结束创建或注销显示链接。 */
    private func updateDisplayLink(animate: Bool) {
        // 只有动画需要下一帧时才保持显示链接，静止时交给 UIKit 按需重绘。
        if animate {
            if displayLink == nil {
                let link = CADisplayLink(target: ticker, selector: #selector(FrameTicker.step))
                link.add(to: .main, forMode: .common)
                displayLink = link
            }
        } else {
            displayLink?.invalidate()
            displayLink = nil
        }
    }

    /** 请求按需重绘，并取消已有的延迟重绘任务。 */
    fileprivate func requestFrame() {
        delayedFrame?.cancel()
        delayedFrame = nil
        // UIKit 合并重绘请求，在原生回调返回后绘制。
        if active { setNeedsDisplay() }
    }

    /** 按屏幕像素密度绘制当前帧，并根据宿主的等待时间安排下一帧。 */
    override func draw(_ rect: CGRect) {
        guard active, let host = host else { return }
        delayedFrame?.cancel()
        delayedFrame = nil
        let scale = contentScaleFactor
        let width = Int((bounds.width * scale).rounded())
        let height = Int((bounds.height * scale).rounded())
        guard width > 0, height > 0 else {
            updateDisplayLink(animate: false)
            return
        }
        let (row, rowOverflow) = width.multipliedReportingOverflow(by: 4)
        let (length, lengthOverflow) = row.multipliedReportingOverflow(by: height)
        guard !rowOverflow, !lengthOverflow, length <= 256 * 1024 * 1024 else {
            updateDisplayLink(animate: false)
            return
        }
        if pixels.count != length {
            pixels = Data(count: length)
        }
        let timestamp = now
        var animated = false
        // Rust 在同一帧更新动画并生成像素，同时返回是否需要下一帧。
        let drawn = pixels.withUnsafeMutableBytes { bytes in
            guard let address = bytes.bindMemory(to: UInt8.self).baseAddress else { return false }
            return minecraftui_ios_render(
                host, address, width, height, row, length, Float(scale), timestamp, &animated
            )
        }
        if touch == nil { syncTextInput(host) }
        playPendingSound(host)
        let delay = drawn && animated ? minecraftui_ios_frame_delay(host) : -1
        updateDisplayLink(animate: delay == 0)
        if delay > 0 {
            let frame = DispatchWorkItem { [weak self] in self?.requestFrame() }
            delayedFrame = frame
            DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(Int(delay)), execute: frame)
        }
        guard drawn,
              let provider = CGDataProvider(data: pixels as CFData),
              let colorSpace = CGColorSpace(name: CGColorSpace.sRGB),
              let image = CGImage(
                  width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32,
                  bytesPerRow: row, space: colorSpace,
                  bitmapInfo: [.byteOrder32Big, CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue)],
                  provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent
              ) else { return }
        UIImage(cgImage: image, scale: scale, orientation: .up).draw(in: bounds)
    }

    /** 选取首个触点并向场景发送按下事件。 */
    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard touch == nil, let current = touches.first else { return }
        touch = current
        send(.down, current)
    }

    /** 仅转发当前跟踪触点的移动。 */
    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let current = touch, touches.contains(current) else { return }
        send(.move, current)
    }

    /** 清除当前触点并通知场景手势正常结束。 */
    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let current = touch, touches.contains(current) else { return }
        touch = nil
        send(.up, current)
    }

    /** 系统接管手势时取消场景内的指针操作。 */
    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let current = touch, touches.contains(current) else { return }
        touch = nil
        send(.cancel, current)
    }

    /** 文本代理未持有焦点时处理场景快捷键。 */
    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let unhandled = textInput.isFirstResponder ? presses : presses.filter {
            !handlePress($0, editing: false)
        }
        if !unhandled.isEmpty {
            super.pressesBegan(unhandled, with: event)
        }
    }

    /** 按编辑状态决定按键由场景还是系统输入框接收。 */
    fileprivate func handlePress(_ press: UIPress, editing: Bool) -> Bool {
        guard let native = press.key, let key = Key(native) else { return false }
        // 空格与完成键走原生输入框。物理退格跳过 UIKit 缓冲区的空文本判断。
        if editing {
            if key == .space || key == .enter { return false }
            if key == .backspace {
                deleteText()
                return true
            }
        }
        return sendKey(key)
    }

    /** 使用 UTF-8 编码将已确认的文字交给当前编辑器。 */
    fileprivate func commitText(_ text: String) {
        guard active, let host = host else { return }
        let inserted = Array(text.utf8).withUnsafeBufferPointer { bytes in
            guard let address = bytes.baseAddress else { return false }
            return minecraftui_ios_input_text(host, address, bytes.count, now)
        }
        if inserted { update(host) }
    }

    /** 向当前编辑器发送退格键。 */
    fileprivate func deleteText() {
        _ = sendKey(.backspace)
    }

    /** 通知场景退出文本编辑状态。 */
    fileprivate func finishTextInput() {
        _ = sendKey(.escape)
    }

    /** 从视图创建起经过的毫秒数。 */
    private var now: UInt64 { UInt64((CACurrentMediaTime() - start) * 1_000) }

    /** 转发视图内的逻辑坐标，并在手势结束后同步键盘焦点。 */
    private func send(_ kind: Pointer, _ touch: UITouch) {
        guard active, let host = host else { return }
        let point = touch.location(in: self)
        if minecraftui_ios_pointer(
            host, kind.rawValue, Float(point.x), Float(point.y), now, touch.type == .direct
        ) {
            update(host)
        }
        // 等触摸结束再调整键盘，避免布局变化打断指针手势。
        if kind == .up || kind == .cancel { syncTextInput(host) }
    }

    /** 转交键码并同步焦点，返回按键是否已处理。 */
    private func sendKey(_ key: Key) -> Bool {
        guard active, let host = host else { return false }
        let handled = minecraftui_ios_key(host, key.rawValue, now)
        if handled { update(host) }
        syncTextInput(host)
        return handled
    }

    /** 根据 Rust 场景的焦点选择原生输入框或展示视图作为第一响应者。 */
    private func syncTextInput(_ host: OpaquePointer) {
        if minecraftui_ios_accepts_text(host) {
            if !textInput.isFirstResponder { _ = textInput.becomeFirstResponder() }
        } else {
            if textInput.isFirstResponder { _ = textInput.resignFirstResponder() }
            if !isFirstResponder { _ = becomeFirstResponder() }
        }
    }

    /** 在交互生效后安排重绘并读取音效请求。 */
    private func update(_ host: OpaquePointer) {
        requestFrame()
        playPendingSound(host)
    }

    /** 从场景取出最新的待播放音效。 */
    private func playPendingSound(_ host: OpaquePointer) {
        let sound = minecraftui_ios_take_sound(host)
        guard sound != 0 else { return }
        queuedSound = sound
        loadPendingSound()
    }

    /** 后台读取 WAV 数据，仅在主线程播放仍然有效的最新请求。 */
    private func loadPendingSound() {
        guard active, !loadingSound, let sound = queuedSound else { return }
        queuedSound = nil
        loadingSound = true
        let generation = soundGeneration
        audioQueue.async { [weak self] in
            var length = 0
            let kind = UInt8(truncatingIfNeeded: sound)
            let data = minecraftui_ios_sound_wave(kind, &length).map { Data(bytes: $0, count: length) }
            DispatchQueue.main.async { [weak self] in
                guard let self = self else { return }
                // 忽略暂停前开始解码的音效，避免它在恢复后突然播放。
                self.loadingSound = false
                if self.active, self.soundGeneration == generation, self.queuedSound == nil, let data = data {
                    self.player?.stop()
                    self.player = try? AVAudioPlayer(data: data)
                    self.player?.volume = Float(sound >> 8) / 100
                    self.player?.play()
                }
                self.loadPendingSound()
            }
        }
    }
}
