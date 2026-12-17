package dev.minecraftui.gallery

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

// 最低支持 Android 8，沿用该版本已有的节点创建和事件接口。
@Suppress("DEPRECATION")
internal class GalleryAccessibility(
    private val host: View,
    private val snapshot: () -> Array<String>?,
    private val perform: (Int, Int) -> Boolean,
) : AccessibilityNodeProvider() {
    private val manager = host.context.getSystemService(AccessibilityManager::class.java)
    private var cached: Map<Int, Item>? = null
    private var focus = NONE
    private var hover = NONE
    private var pending = false
    private val notifyChange = Runnable {
        pending = false
        if (manager?.isEnabled == true && host.isShown) {
            host.sendAccessibilityEvent(AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED)
        }
    }

    // 普通绘制只丢弃旧快照。系统真正查询子节点时才通过 JNI 获取一次可见列表。
    fun invalidateSnapshot() {
        cached = null
    }

    fun changed() {
        invalidateSnapshot()
        if (!pending && manager?.isEnabled == true && host.isAttachedToWindow) {
            pending = host.postDelayed(notifyChange, 100L)
        }
    }

    fun clear() {
        host.removeCallbacks(notifyChange)
        pending = false
        cached = null
        focus = NONE
        hover = NONE
    }

    private data class Item(
        val id: Int,
        val role: String,
        val bounds: Rect,
        val focused: Boolean,
        val enabled: Boolean,
        val checked: Int,
        val label: String,
    ) {
        val scrollable get() = role == "SeekBar" || role == "ScrollView"
        val clickable get() = role != "TextView" && !scrollable
        val widget get() = "android.widget.$role"
    }

    private fun nodes(): Map<Int, Item> {
        cached?.let { return it }
        val scale = host.resources.displayMetrics.density
        val items = linkedMapOf<Int, Item>()
        for (row in snapshot().orEmpty()) {
            val parts = row.split('\t', limit = 10)
            if (parts.size != 10) continue
            val id = parts[0].toIntOrNull() ?: continue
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

    override fun findFocus(focusType: Int): AccessibilityNodeInfo? {
        val id = when (focusType) {
            AccessibilityNodeInfo.FOCUS_ACCESSIBILITY -> focus
            AccessibilityNodeInfo.FOCUS_INPUT -> nodes().values.find { it.focused }?.id
            else -> null
        } ?: return null
        return if (id == NONE) null else createAccessibilityNodeInfo(id)
    }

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

    private companion object {
        const val NONE = Int.MIN_VALUE
    }
}
