package exact.android;

import android.content.Context;
import android.content.res.AssetManager;
import exact.android.images.ImageStore;
import kotlin.Unit;
import static exact.android.SceneKt.*;

// A list of 1000 shows 300 of it. Its bar starts at 100, in a section from 50 to 450.
final class StickyTest {
    private final SceneState scene = new SceneState();
    private final SceneNode list = node(2, 1, KIND_SCROLL, 0, 300, 3);
    private final SceneNode section = node(3, 2, KIND_BOX, 50, 400, 4);
    private final SceneNode bar = node(4, 3, KIND_BOX, 50, 40);
    private final ExactCanvasView canvas;

    private StickyTest() {
        node(1, 0, KIND_BOX, 0, 300, 2);
        scene.setRoots(new int[]{1});
        list.setFlags(FLAG_SCROLLS);
        list.setContentHeight(1000);
        bar.setFlags(FLAG_PRESSABLE);
        StickyKt.readSticky(scene, bar, 4);
        StickyKt.placeSticky(scene);
        var context = new Context();
        context.getResources().getDisplayMetrics().density = 1f;
        canvas = new ExactCanvasView(context, scene, new TextMeasurer(1, null, null),
                new ImageStore(), new ExactVectorRenderer(new AssetManager()), new ExactThemeState(),
                (revision, id, generation) -> Unit.INSTANCE, (id, y) -> Unit.INSTANCE,
                (revision, id, generation, kind, value) -> Unit.INSTANCE, () -> Unit.INSTANCE);
        canvas.setSizeForTest(400, 300);
    }

    private SceneNode node(int id, int parent, int kind, float y, float height, int... children) {
        var node = new SceneNode(id);
        node.setParentId(parent);
        node.setKind(kind);
        node.setY(y);
        node.setWidth(400);
        node.setHeight(height);
        node.setChildren(children);
        scene.getNodes().put(id, node);
        return node;
    }

    /** The bar takes a press from {@code top} down for its height, and not above or below. */
    private void barAt(float scroll, int top) {
        list.setScrollY(scroll);
        for (int y : new int[]{top - 1, top + 1, top + 39, top + 41}) {
            boolean inside = y >= 0 && y > top && y < top + 40;
            boolean hit = y >= 0 && CanvasPointerKt.hitTest(canvas, 200, y, 0, false).getPressableId() == 4;
            if (hit != inside) throw new AssertionError("scrolled " + scroll + ": pressed at " + y + ", " + hit);
        }
    }

    static void run() {
        var test = new StickyTest();
        test.barAt(0, 100);
        test.barAt(60, 40);
        test.barAt(100, 0);
        test.barAt(300, 0);
        // The end of its section pushes the bar out.
        test.barAt(430, -20);
        if (!StickyKt.holdsSticky(test.scene, test.section)) throw new AssertionError("a recording holds the bar");

        // A dialog around the bar has no scroller of its own.
        test.section.setFlags(FLAG_DIALOG_ROOT);
        StickyKt.placeSticky(test.scene);
        if (StickyKt.getStuckY(test.bar) != 0 || StickyKt.holdsSticky(test.scene, test.section)) {
            throw new AssertionError("the bar of a dialog follows the page");
        }
        test.section.setFlags(0);

        // Seeded: a box that is not sticky scrolls away.
        StickyKt.readSticky(test.scene, test.bar, 0);
        StickyKt.placeSticky(test.scene);
        test.barAt(60, 40);
        test.barAt(100, 0);
        test.barAt(120, -20);
        System.out.println("StickyTest passed");
    }
}
