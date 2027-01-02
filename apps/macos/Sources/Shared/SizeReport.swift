import SwiftUI

extension View {
    /// Tells how large the view is, at the start and after every change, so that its window can follow. Measured
    /// directly: with a preference the size never arrived and the windows kept the height they were made with.
    public func reportsSize(_ onSize: @escaping @MainActor (CGSize) -> Void) -> some View {
        background(GeometryReader { space in
            Color.clear
                .onAppear { report(space.size, onSize) }
                .onChange(of: space.size) { _, size in report(size, onSize) }
        })
    }

    private func report(_ size: CGSize, _ onSize: @escaping @MainActor (CGSize) -> Void) {
        // Not in the middle of the layout.
        DispatchQueue.main.async { onSize(size) }
    }
}
