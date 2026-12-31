import AppKit
import SwiftUI

/// The content reaches up to the top edge, the title bar is only there for its buttons.
public final class WholeView<Content: View>: NSHostingView<Content> {
    /// Someone who works in another window ends the session with one click, not with two. The question is the exception:
    /// a click that was meant for something else must not answer it.
    public var takesFirstClick: () -> Bool = { true }

    public required init(rootView: Content) { super.init(rootView: rootView) }
    @available(*, unavailable) public required init?(coder: NSCoder) { fatalError("not used") }

    public override func acceptsFirstMouse(for event: NSEvent?) -> Bool { takesFirstClick() }
    public override var safeAreaInsets: NSEdgeInsets { NSEdgeInsets(top: 0, left: 0, bottom: 0, right: 0) }
}
