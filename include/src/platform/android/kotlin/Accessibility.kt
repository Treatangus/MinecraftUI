package dev.minecraftui.android

import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeProvider
import kotlin.math.roundToInt

/** 将可见控件投影为 Android 虚拟节点，沿用 Android 8 支持的节点和事件接口。 */
@Suppress("DEPRECATION")
internal class Accessibility(
    /** 提供屏幕位置并承载虚拟节点的视图。 */
    private val host: View,
    /** 按需向原生窗口请求当前可见的语义节点。 */
    private val snapshot: () -> Array<String>?,
    /** 按节点编号和操作编号激活控件或执行滚动。 */
    private val perform: (Int, Int) -> Boolean,
) : AccessibilityNodeProvider() {
    /** 用于查询无障碍服务和触摸探索的启用状态。 */
    private val manager = host.context.getSystemService(AccessibilityManager::class.java)
    /** 按绘制顺序缓存的可见节点，布局变化后按需重建。 */
    private var cached: Map<Int, Item>? = null
    /** 无障碍服务当前聚焦的节点编号。 */
    private var focus = NONE
    /** 触摸探索当前停留的节点编号。 */
    private var hover = NONE
    /** 是否已经排队等待发送内容变化通知。 */
    private var pending = false
    /** 仅在宿主可见且服务启用时发送窗口内容变化事件。 */
    private val notifyChange = Runnable {
        pending = false
        if (manager?.isEnabled == true && host.isShown) {
            host.sendAccessibilityEvent(AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED)
        }
    }

    /** 普通绘制仅清空旧快照，等待系统查询时再通过 JNI 更新。 */
    fun invalidateSnapshot() {
        cached = null
    }

    /** 使节点缓存失效，并将短时间内的变化合并为一次通知。 */
    fun changed() {
        invalidateSnapshot()
        if (!pending && manager?.isEnabled == true && host.isAttachedToWindow) {
            pending = host.postDelayed(notifyChange, 100L)
        }
    }

    /** 撤销待发通知并清空节点缓存、焦点与悬停状态。 */
    fun clear() {
        host.removeCallbacks(notifyChange)
        pending = false
        cached = null
        focus = NONE
        hover = NONE
    }

    /** 从一次原生快照解析出的可见控件及其无障碍状态。 */
    private data class Item(
        /** 虚拟节点在当前窗口中的编号。 */
        val id: Int,
        /** 对应的 Android 控件角色名称。 */
        val role: String,
        /** 裁剪到宿主视图范围内的物理像素矩形。 */
        val bounds: Rect,
        /** 控件是否具有应用内的输入焦点。 */
        val focused: Boolean,
        /** 控件是否可接受操作。 */
        val enabled: Boolean,
        /** 负值表示不可选，零表示未选，一表示已选，二表示部分选中。 */
        val checked: Int,
        /** 供无障碍服务朗读的控件说明。 */
        val label: String,
    ) {
        /** 滑动条和滚动容器支持前进与后退操作。 */
        val scrollable get() = role == "SeekBar" || role == "ScrollView"
        /** 文本和可滚动角色不暴露点击操作。 */
        val clickable get() = role != "TextView" && !scrollable
        /** 系统用于识别控件角色的完整类名。 */
        val widget get() = "android.widget.$role"
    }

    /** 惰性解析节点并裁剪不可见区域，同时清除已离开视口的焦点。 */
    private fun nodes(): Map<Int, Item> {
        cached?.let { return it }
        val scale = host.resources.displayMetrics.density
        val items = linkedMapOf<Int, Item>()
        for (row in snapshot().orEmpty()) {
            val parts = row.split('\t', limit = 10)
            if (parts.size != 10) continue
            val id = parts[0].toIntOrNull() ?: continue
            /** 将语义快照指定列的逻辑坐标换算为物理像素。 */
            fun pixel(i: Int) = (parts[i].toFloat() * scale).roundToInt()
            val bounds = Rect(pixel(2), pixel(3), pixel(4), pixel(5))
            if (!bounds.intersect(0, 0, host.width, host.height)) continue
            items[id] = Item(id, parts[1], bounds, parts[6] == "1", parts[7] == "0", parts[8].toInt(), parts[9])
        }
        if (focus !in items) focus = NONE
        if (hover !in items) hover = NONE
        cached = items
        return items
    }

    /** 构造宿主根节点或指定虚拟子节点，并登记该节点支持的操作。 */
    override fun createAccessibilityNodeInfo(virtualViewId: Int): AccessibilityNodeInfo? {
        if (virtualViewId == HOST_VIEW_ID) {
            val root = AccessibilityNodeInfo.obtain(host)
            host.onInitializeAccessibilityNodeInfo(root)
            for (id in nodes().keys) root.addChild(host, id)
            return root
        }
        val item = nodes()[virtualViewId] ?: return null
        val location = IntArray(2)
        host.getLocationOnScreen(location)
        val screen = Rect(item.bounds).apply { offset(location[0], location[1]) }
        return AccessibilityNodeInfo.obtain(host, item.id).apply {
            setParent(host)
            packageName = host.context.packageName
            className = item.widget
            contentDescription = item.label
            setBoundsInParent(item.bounds)
            setBoundsInScreen(screen)
            isVisibleToUser = host.isShown
            isEnabled = item.enabled
            if (item.checked >= 0) {
                isCheckable = true
                if (item.checked == 2 && Build.VERSION.SDK_INT >= 36) {
                    setChecked(AccessibilityNodeInfo.CHECKED_STATE_PARTIAL)
                } else {
                    setChecked(item.checked == 1)
                }
            }
            isFocused = item.focused
            isFocusable = item.enabled && (item.clickable || item.scrollable)
            isClickable = item.enabled && item.clickable
            isScrollable = item.enabled && item.scrollable
            isAccessibilityFocused = focus == item.id
            addAction(if (isAccessibilityFocused) {
                AccessibilityNodeInfo.ACTION_CLEAR_ACCESSIBILITY_FOCUS
            } else {
                AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS
            })
            if (isClickable) addAction(AccessibilityNodeInfo.ACTION_CLICK)
            if (isScrollable) {
                addAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)
                addAction(AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD)
            }
        }
    }

    /** 分别查找无障碍焦点和应用输入焦点。 */
    override fun findFocus(focusType: Int): AccessibilityNodeInfo? {
        val id = when (focusType) {
            AccessibilityNodeInfo.FOCUS_ACCESSIBILITY -> focus
            AccessibilityNodeInfo.FOCUS_INPUT -> nodes().values.find { it.focused }?.id
            else -> null
        } ?: return null
        return if (id == NONE) null else createAccessibilityNodeInfo(id)
    }

    /** 在宿主维护探索焦点，将有效的点击和滚动交给原生控件。 */
    override fun performAction(virtualViewId: Int, action: Int, arguments: Bundle?): Boolean {
        if (virtualViewId == HOST_VIEW_ID) return host.performAccessibilityAction(action, arguments)
        val item = nodes()[virtualViewId] ?: return false
        val operation = when (action) {
            AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS -> {
                if (focus == item.id) return false
                send(focus, AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUS_CLEARED)
                focus = item.id
                send(focus, AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUSED)
                return true
            }
            AccessibilityNodeInfo.ACTION_CLEAR_ACCESSIBILITY_FOCUS -> {
                if (focus != item.id) return false
                focus = NONE
                send(item.id, AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUS_CLEARED)
                return true
            }
            AccessibilityNodeInfo.ACTION_CLICK -> if (item.clickable) 0 else return false
            AccessibilityNodeInfo.ACTION_SCROLL_FORWARD -> if (item.scrollable) 1 else return false
            AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD -> if (item.scrollable) 2 else return false
            else -> return false
        }
        if (!item.enabled || !perform(item.id, operation)) return false
        if (operation == 0) send(item.id, AccessibilityEvent.TYPE_VIEW_CLICKED)
        changed()
        return true
    }

    /** 以最后绘制的命中节点为目标，成对发送悬停离开和进入事件。 */
    fun explore(event: MotionEvent): Boolean {
        if (manager?.isTouchExplorationEnabled != true) return false
        val next = when (event.actionMasked) {
            MotionEvent.ACTION_HOVER_EXIT -> NONE
            MotionEvent.ACTION_HOVER_ENTER, MotionEvent.ACTION_HOVER_MOVE ->
                nodes().values.lastOrNull {
                    it.bounds.contains(event.x.toInt(), event.y.toInt())
                }?.id ?: NONE
            else -> return false
        }
        if (hover != next) {
            send(hover, AccessibilityEvent.TYPE_VIEW_HOVER_EXIT)
            hover = next
            send(hover, AccessibilityEvent.TYPE_VIEW_HOVER_ENTER)
        }
        return true
    }

    /** 为仍然可见的节点填充并转发系统无障碍事件。 */
    private fun send(id: Int, type: Int) {
        if (id == NONE || manager?.isEnabled != true) return
        val item = nodes()[id] ?: return
        val event = AccessibilityEvent.obtain(type)
        event.setSource(host, id)
        event.packageName = host.context.packageName
        event.className = item.widget
        event.contentDescription = item.label
        event.isEnabled = item.enabled
        event.isChecked = item.checked == 1
        host.parent?.requestSendAccessibilityEvent(host, event)
    }

    /** 保存虚拟节点标识的特殊取值。 */
    private companion object {
        /** 没有焦点或悬停目标时使用的占位编号。 */
        const val NONE = Int.MIN_VALUE
    }
}
