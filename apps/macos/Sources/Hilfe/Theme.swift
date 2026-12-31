import AppKit
import SwiftUI

/// Colours of the Self programs, the same as in apps/windows.
enum Theme {
    static let card = both(0x0D1117, 0xFFFFFF)
    static let field = both(0x1C2333, 0xF1F4F8)
    static let fieldHover = both(0x252E42, 0xE6EBF2)
    static let fieldPressed = both(0x2D384F, 0xD9E0EA)
    static let border = both(0x2F3944, 0xC2CBD6)
    static let divider = both(0x1A2129, 0xD6DDE6)
    static let text = both(0xEEF4F7, 0x1A2230)
    static let quiet = both(0x8A9CAA, 0x56616F)
    static let onAccent = both(0x05110D, 0x05110D)
    static let accent = both(0x33A78C, 0x0A9D8C)
    static let accentHover = both(0x43D3AD, 0x12B09E)
    static let accentPressed = both(0x2A8E77, 0x088878)
    static let accentText = both(0x43D3AD, 0x08776A)
    static let accentSoft = both(0x122627, 0xE3F4F1)
    static let wordmark = both(0xBCD9E9, 0x4F7389)
    static let online = both(0x3FB950, 0x1A7F37)
    static let neutral = both(0x6B7D8B, 0x8A97A5)
    static let danger = both(0xFF6F68, 0xCF2F26)
    static let dangerBorder = both(0x5E2B30, 0xEDB3AF)
    static let dangerSoft = both(0x22141A, 0xFDEFEE)
    static let warn = both(0xD29922, 0xA8780F)
    static let warnSoft = both(0x221C12, 0xFFF6DE)

    // The names inside the font files, see ATSApplicationFontsPath in the Info.plist.
    static func font(_ size: CGFloat, _ weight: Font.Weight = .regular) -> Font {
        .custom(weight == .bold ? "Exo2-Bold" : weight == .semibold ? "Exo2-SemiBold" : "Exo2-Regular", size: size)
    }
    static func mono(_ size: CGFloat) -> Font { .custom("IBMPlexMono-Medium", size: size) }
    static func mark(_ size: CGFloat) -> Font { .custom("SelfWordmark-Bold", size: size) }

    static let logo = Bundle.main.image(forResource: "Logo") ?? NSImage()

    private static func both(_ dark: Int, _ light: Int) -> Color {
        Color(nsColor: NSColor(name: nil) { look in
            color(look.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light)
        })
    }

    private static func color(_ hex: Int) -> NSColor {
        NSColor(srgbRed: CGFloat(hex >> 16 & 255) / 255, green: CGFloat(hex >> 8 & 255) / 255,
                blue: CGFloat(hex & 255) / 255, alpha: 1)
    }
}

struct MainButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        Pressable(label: configuration.label, isPressed: configuration.isPressed, text: Theme.onAccent,
                  fill: Theme.accent, hover: Theme.accentHover, pressed: Theme.accentPressed, border: .clear)
    }
}

struct PlainButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        Pressable(label: configuration.label, isPressed: configuration.isPressed, text: Theme.text,
                  fill: Theme.field, hover: Theme.fieldHover, pressed: Theme.fieldPressed, border: Theme.border)
    }
}

private struct Pressable<Label: View>: View {
    let label: Label
    let isPressed: Bool
    let text: Color
    let fill: Color
    let hover: Color
    let pressed: Color
    let border: Color
    @State private var isHovered = false
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        label
            .font(Theme.font(15, .semibold))
            .foregroundStyle(text)
            .frame(maxWidth: .infinity, minHeight: 46)
            .background(isPressed ? pressed : isHovered ? hover : fill, in: RoundedRectangle(cornerRadius: 8))
            .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(border))
            .contentShape(RoundedRectangle(cornerRadius: 8))
            .opacity(isEnabled ? 1 : 0.45)
            .onHover { isHovered = $0 }
    }
}

struct EndButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(Theme.font(14, .semibold))
            .foregroundStyle(Theme.danger)
            .padding(.horizontal, 16)
            .frame(minHeight: 38)
            .background(Theme.dangerSoft, in: RoundedRectangle(cornerRadius: 8))
            .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Theme.dangerBorder))
            .contentShape(RoundedRectangle(cornerRadius: 8))
            .opacity(configuration.isPressed ? 0.7 : 1)
    }
}
