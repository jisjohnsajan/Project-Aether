//
//  Theme.swift
//  Aether — shared design tokens and small components
//
//  Premium-minimal, dark-first visual language. Accent is a teal/cyan
//  (#58C5F0); surfaces are deep navy; no Minecraft-themed visuals and no
//  proprietary assets are used anywhere in the app.
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import SwiftUI

// MARK: - Colors

extension Color {
    init(hex: UInt32) {
        let r = Double((hex >> 16) & 0xFF) / 255.0
        let g = Double((hex >> 8) & 0xFF) / 255.0
        let b = Double(hex & 0xFF) / 255.0
        self.init(.sRGB, red: r, green: g, blue: b, opacity: 1)
    }

    /// Accent: #58C5F0.
    static let aetherAccent = Color(hex: 0x58C5F0)
}

enum AetherTheme {
    static let background = Color(hex: 0x0A0F1A)
    static let surface = Color(hex: 0x121A2A)
    static let surfaceElevated = Color(hex: 0x1A2438)
    static let stroke = Color.white.opacity(0.08)
    static let textSecondary = Color.white.opacity(0.62)

    // Thermal palette (0 unknown / 1 nominal / 2 fair / 3 serious / 4 critical).
    static func thermalColor(_ state: Int32) -> Color {
        switch state {
        case 1: return Color(hex: 0x58C5F0)     // nominal — accent
        case 2: return Color(hex: 0xF5C26B)      // fair — amber
        case 3: return Color(hex: 0xF08B5D)     // serious — orange
        case 4: return Color(hex: 0xFF5D5D)      // critical — red
        default: return Color.white.opacity(0.4)
        }
    }
}

// MARK: - Card chrome

struct CardModifier: ViewModifier {
    var padding: CGFloat = 16

    func body(content: Content) -> some View {
        content
            .padding(padding)
            .background(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .fill(AetherTheme.surface)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .strokeBorder(AetherTheme.stroke, lineWidth: 1)
            )
    }
}

extension View {
    func card(padding: CGFloat = 16) -> some View {
        modifier(CardModifier(padding: padding))
    }
}

// MARK: - Section heading

struct SectionHeading: View {
    let title: String
    let subtitle: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title)
                .font(.headline.weight(.semibold))
            if let subtitle {
                Text(subtitle)
                    .font(.footnote)
                    .foregroundStyle(AetherTheme.textSecondary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

// MARK: - Stat tile

struct StatTile: View {
    let title: String
    let value: String
    var sublabel: String?
    var tint: Color = .aetherAccent

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title)
                .font(.caption)
                .foregroundStyle(AetherTheme.textSecondary)
                .textCase(.uppercase)
            Text(value)
                .font(.system(.title2, design: .rounded).weight(.semibold))
                .foregroundStyle(tint)
                .lineLimit(1)
                .minimumScaleFactor(0.6)
            if let sublabel {
                Text(sublabel)
                    .font(.caption2)
                    .foregroundStyle(AetherTheme.textSecondary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(14)
        .background(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .fill(AetherTheme.surfaceElevated)
        )
    }
}

// MARK: - Pill badge

struct PillBadge: View {
    let text: String
    var tint: Color = .aetherAccent

    var body: some View {
        Text(text)
            .font(.caption2.weight(.semibold))
            .foregroundStyle(tint)
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .background(Capsule().fill(tint.opacity(0.16)))
    }
}

// MARK: - Formatting helpers

enum HumanFormat {
    static func bytes(_ value: Int64?) -> String {
        guard let value else { return "—" }
        return ByteCountFormatter.string(fromByteCount: value, countStyle: .file)
    }

    static func relative(unix: Int64?) -> String {
        guard let unix, unix > 0 else { return "—" }
        let date = Date(timeIntervalSince1970: TimeInterval(unix))
        return RelativeDateTimeFormatter().localizedString(for: date, relativeTo: Date())
    }

    static func fps(_ value: Double) -> String {
        "\(Int(value.rounded()))"
    }
}
