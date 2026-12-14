//
//  PerformanceView.swift
//  Aether — live performance dashboard
//
//  FPS, 1% low, frame-time avg/max, RSS, thermal state with label, plus a
//  Canvas line chart of the last 120 FPS samples (30 s at poll cadence) and
//  the in-session overlay toggle.
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import SwiftUI

struct PerformanceView: View {
    @EnvironmentObject private var store: AetherStore

    private static let sampleCapacity = 120

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 16) {
                    sessionBanner
                    statGrid
                    chartCard
                    overlayToggleCard
                }
                .padding(.horizontal)
                .padding(.bottom, 24)
            }
            .background(AetherTheme.background.ignoresSafeArea())
            .navigationTitle("Performance")
        }
    }

    // MARK: Banner

    private var sessionBanner: some View {
        HStack(spacing: 10) {
            Circle()
                .fill(store.sessionPhase.isActive ? Color.aetherAccent : Color(hex: 0xF5C26B))
                .frame(width: 8, height: 8)
            Text(store.sessionPhase.isActive
                 ? "Session live — sampling at 4 Hz"
                 : "No active session — showing the last snapshot")
                .font(.footnote)
                .foregroundStyle(AetherTheme.textSecondary)
            Spacer()
        }
        .card(padding: 12)
    }

    // MARK: Stats

    private var statGrid: some View {
        VStack(spacing: 10) {
            HStack(spacing: 10) {
                StatTile(title: "FPS", value: HumanFormat.fps(store.perf.fps),
                         sublabel: "avg over window")
                StatTile(title: "1% low", value: HumanFormat.fps(store.perf.onePercentLowFps),
                         sublabel: "1000 / p99 frame time")
            }
            HStack(spacing: 10) {
                StatTile(title: "Frame avg", value: String(format: "%.1f ms", store.perf.frameTimeAvgMs),
                         sublabel: "mean frame time", tint: .white)
                StatTile(title: "Frame max", value: String(format: "%.1f ms", store.perf.frameTimeMaxMs),
                         sublabel: "worst in window", tint: .white)
            }
            HStack(spacing: 10) {
                StatTile(title: "Memory", value: String(format: "%.0f MB", store.perf.rssMB),
                         sublabel: "resident set size", tint: .white)
                StatTile(title: "Thermal", value: store.perf.thermalLabel,
                         sublabel: "render distance \(store.perf.renderDistance)",
                         tint: AetherTheme.thermalColor(store.perf.thermalState))
            }
        }
    }

    // MARK: Chart

    private var chartCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionHeading(title: "FPS history", subtitle: "Last \(PerformanceView.sampleCapacity) samples (≈30 s)")
            if store.fpsSamples.count < 2 {
                ZStack {
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .fill(AetherTheme.surfaceElevated)
                        .frame(height: 160)
                    Text("No samples yet")
                        .font(.footnote)
                        .foregroundStyle(AetherTheme.textSecondary)
                }
            } else {
                FpsChart(samples: store.fpsSamples)
                    .frame(height: 160)
                    .background(
                        RoundedRectangle(cornerRadius: 12, style: .continuous)
                            .fill(AetherTheme.surfaceElevated)
                    )
                HStack {
                    Text("peak \(peakLabel)")
                    Spacer()
                    Text("\(store.fpsSamples.count) samples")
                }
                .font(.caption2)
                .foregroundStyle(AetherTheme.textSecondary)
            }
        }
        .card()
    }

    private var peakLabel: String {
        guard let peak = store.fpsSamples.max() else { return "—" }
        return HumanFormat.fps(peak) + " fps"
    }

    // MARK: Overlay toggle

    private var overlayToggleCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionHeading(title: "In-session overlay", subtitle: "Perf chip over the game surface")
            Toggle("Show performance overlay during sessions", isOn: $store.showPerfOverlay)
            Text("When enabled, a compact chip with FPS and thermal state floats over the session view. It draws from the same 4 Hz poll — no extra sampling cost.")
                .font(.caption2)
                .foregroundStyle(AetherTheme.textSecondary)
        }
        .card()
    }
}

// MARK: - Canvas line chart

private struct FpsChart: View {
    let samples: [Double]

    var body: some View {
        Canvas { context, size in
            let values = samples
            guard values.count > 1 else { return }

            // Scale: reference at least 120 fps so a 60-capped stream does
            // not fill the whole chart.
            let reference = max(values.max() ?? 0, 60) * 1.1
            let stepX = size.width / CGFloat(values.count - 1)

            var path = Path()
            var area = Path()
            for (index, sample) in values.enumerated() {
                let x = CGFloat(index) * stepX
                let clamped = min(sample / reference, 1.0)
                let y = size.height * (1.0 - CGFloat(clamped))
                if index == 0 {
                    path.move(to: CGPoint(x: x, y: y))
                    area.move(to: CGPoint(x: x, y: size.height))
                    area.addLine(to: CGPoint(x: x, y: y))
                } else {
                    path.addLine(to: CGPoint(x: x, y: y))
                    area.addLine(to: CGPoint(x: x, y: y))
                }
            }
            area.addLine(to: CGPoint(x: size.width, y: size.height))
            area.closeSubpath()

            context.fill(area, with: .color(.aetherAccent.opacity(0.12)))
            context.stroke(path, with: .color(.aetherAccent), lineWidth: 2)

            // 60 fps reference line (the default limiter).
            if reference > 60 {
                let y60 = size.height * (1.0 - CGFloat(60.0 / reference))
                var dash = Path()
                dash.move(to: CGPoint(x: 0, y: y60))
                dash.addLine(to: CGPoint(x: size.width, y: y60))
                context.stroke(dash, with: .color(.white.opacity(0.25)), lineWidth: 1)
            }
        }
        .accessibilityLabel("FPS history line chart")
    }
}
