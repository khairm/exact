package exact.android

internal const val STICKY = false
typealias StickyNode = AccessSetNode
internal typealias StickyBoxes = Any

internal inline val SceneNode.stuckY: Float get() = 0f

internal fun SceneState.readSticky(@Suppress("UNUSED_PARAMETER") node: SceneNode, @Suppress("UNUSED_PARAMETER") clip: Int) = false
internal fun SceneState.removeSticky(@Suppress("UNUSED_PARAMETER") node: SceneNode) = false
internal fun SceneState.placeSticky() {}
internal inline fun SceneState.holdsSticky(@Suppress("UNUSED_PARAMETER") node: SceneNode) = false
