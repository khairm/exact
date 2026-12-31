package exact.android

internal const val STICKY = true

/** A box with `position: sticky` and `top: 0`: its scroller, its place in the content and how far it can go. */
internal class Stuck(private val scene: SceneState, private val port: SceneNode, private val top: Float, private val room: Float) {
    val shift get() = (scene.shownScrollY(port) - top).coerceIn(0f, room)
}

open class StickyNode : AccessSetNode() {
    internal var stuck: Stuck? = null
}

/** How far below its place in the content the box is now. */
internal val SceneNode.stuckY: Float get() = stuck?.shift ?: 0f

internal class StickyBoxes {
    val ids = HashSet<Int>()
    /** The boxes between a sticky one and its scroller, which no recording can hold. */
    val around = HashSet<Int>()
}

/** Bit 2 of the byte before a node's clip marks a sticky box. Returns whether that changed. */
internal fun SceneState.readSticky(node: SceneNode, clip: Int): Boolean =
    if (clip and 4 != 0) sticky.ids.add(node.id) else removeSticky(node)

internal fun SceneState.removeSticky(node: SceneNode): Boolean {
    node.stuck = null
    return sticky.ids.remove(node.id)
}

/** Finds the scrollers again after a change of the scene. */
internal fun SceneState.placeSticky() {
    if (sticky.ids.isEmpty() && sticky.around.isEmpty()) return
    sticky.around.clear()
    for (id in sticky.ids) {
        val node = nodes.getValue(id)
        val parent = nodes[node.parentId]
        var port = parent
        var top = node.y
        while (port != null && !port.isScrollable) {
            top += port.y
            port = if (port.isDialogRoot) null else nodes[port.parentId]
        }
        var box = parent
        while (port != null && box != null && box !== port) {
            sticky.around.add(box.id)
            box = nodes[box.parentId]
        }
        node.stuck = port?.let {
            val end = if (it === parent) it.contentHeight else parent!!.height
            Stuck(this, it, top, (end - node.y - node.height).coerceAtLeast(0f))
        }
    }
}

internal fun SceneState.holdsSticky(node: SceneNode) = node.id in sticky.around
