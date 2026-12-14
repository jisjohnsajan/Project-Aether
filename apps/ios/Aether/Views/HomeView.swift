//
//  HomeView.swift
//  Aether — play CTA, engine card, last world, storage summary, quick perf
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import SwiftUI

struct HomeView: View {
    @EnvironmentObject private var store: AetherStore

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 16) {
                    playCard
                    engineCard
                    lastWorldCard
                    storageCard
                    if store.sessionPhase.isActive {
                        quickPerfCard
                    }
                }
                .padding(.horizontal)
                .padding(.bottom, 24)
            }
            .background(AetherTheme.background.ignoresSafeArea())
            .navigationTitle("Aether")
        }
    }

    // MARK: Play CTA

    private var playCard: some View {
        Button {
            store.presentSession()
        } label: {
            HStack(spacing: 16) {
                VStack(alignment: .leading, spacing: 6) {
                    Text("Play")
                        .font(.system(.largeTitle, design: .rounded).weight(.bold))
                        .foregroundStyle(.aetherAccent)
                    Text(playSubtitle)
                        .font(.footnote)
                        .foregroundStyle(AetherTheme.textSecondary)
                        .lineLimit(2)
                }
                Spacer(minLength: 8)
                Image(systemName: "play.circle.fill")
                    .font(.system(size: 52))
                    .foregroundStyle(.aetherAccent)
            }
            .padding(20)
            .frame(maxWidth: .infinity)
            .background(
                RoundedRectangle(cornerRadius: 20, style: .continuous)
                    .fill(
                        LinearGradient(colors: [AetherTheme.surfaceElevated, AetherTheme.surface],
                                       startPoint: .topLeading, endPoint: .bottomTrailing)
                    )
            )
            .overlay(
                RoundedRectangle(cornerRadius: 20, style: .continuous)
                    .strokeBorder(Color.aetherAccent.opacity(0.35), lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Start playing with the selected engine and world")
    }

    private var playSubtitle: String {
        let engine = store.selectedEngine?.name ?? "No engine selected"
        let world = store.worlds.first(where: { $0.id == store.selectedWorldId })?.name
            ?? store.mostRecentWorld?.name ?? "New session"
        return "\(engine) · \(world)"
    }

    // MARK: Selected engine

    private var engineCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionHeading(title: "Engine", subtitle: "Determines which runtime drives the session")

            if store.engines.isEmpty {
                HStack(spacing: 10) {
                    Image(systemName: "exclamationmark.triangle")
                        .foregroundStyle(Color(hex: 0xF5C26B))
                    Text("No engines registered — the engine build is not bundled. Sessions will report “engine not bundled in this build”.")
                        .font(.footnote)
                        .foregroundStyle(AetherTheme.textSecondary)
                }
            } else {
                Picker("Engine", selection: $store.selectedEngineId) {
                    ForEach(store.engines) { engine in
                        Text(engine.name).tag(engine.id)
                    }
                }
                .pickerStyle(.menu)

                if let engine = store.selectedEngine {
                    HStack(spacing: 8) {
                        if let version = engine.version, !version.isEmpty {
                            PillBadge(text: version, tint: AetherTheme.textSecondary)
                        }
                        if let backend = engine.capabilities?.renderingBackend {
                            PillBadge(text: backend.name)
                        }
                    }
                    Text(renderingNote(for: engine))
                        .font(.caption2)
                        .foregroundStyle(AetherTheme.textSecondary)
                }
            }
        }
        .card()
    }

    /// Honest capability note: the ABI does not carry rendering; the engine
    /// draws through its own wgpu/Metal surface during the
    /// engine-integration milestone.
    private func renderingNote(for engine: EngineInfo) -> String {
        if let backend = engine.capabilities?.renderingBackend {
            return "Rendering: \(backend.name) via the engine's wgpu backend — the on-device surface is wired during the engine-integration milestone."
        }
        return "Rendering capability unspecified by this engine build."
    }

    // MARK: Last world

    private var lastWorldCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionHeading(title: "Last played world", subtitle: nil)
            if let world = store.mostRecentWorld {
                HStack(spacing: 12) {
                    Image(systemName: "globe.americas")
                        .font(.title3)
                        .foregroundStyle(.aetherAccent)
                    VStack(alignment: .leading, spacing: 4) {
                        Text(world.name)
                            .font(.body.weight(.semibold))
                        HStack(spacing: 8) {
                            PillBadge(text: world.gameMode.displayName, tint: AetherTheme.textSecondary)
                            Text("Last played \(HumanFormat.relative(unix: world.lastPlayedUnix ?? world.createdUnix))")
                                .font(.caption2)
                                .foregroundStyle(AetherTheme.textSecondary)
                        }
                    }
                    Spacer()
                    Button {
                        store.selectedWorldId = world.id
                        store.presentSession()
                    } label: {
                        Image(systemName: "play.fill")
                            .font(.body.weight(.bold))
                            .frame(width: 44, height: 44)   // ≥44 pt hit target
                            .background(Circle().fill(Color.aetherAccent.opacity(0.18)))
                            .foregroundStyle(.aetherAccent)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Play \(world.name)")
                }
            } else {
                Text("No worlds yet — create one on the Worlds tab.")
                    .font(.footnote)
                    .foregroundStyle(AetherTheme.textSecondary)
            }
        }
        .card()
    }

    // MARK: Storage

    private var storageCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionHeading(title: "Storage", subtitle: "From the core's doctor report")
            let storage = store.doctor.storage
            let free = HumanFormat.bytes(storage?.freeBytes)
            let total = HumanFormat.bytes(storage?.totalBytes)
            if storage?.freeBytes != nil || storage?.totalBytes != nil {
                HStack(spacing: 12) {
                    Image(systemName: "internaldrive.fill")
                        .foregroundStyle(.aetherAccent)
                    VStack(alignment: .leading, spacing: 2) {
                        Text("\(free) available")
                            .font(.body.weight(.semibold))
                        Text("of \(total) total")
                            .font(.caption2)
                            .foregroundStyle(AetherTheme.textSecondary)
                    }
                    Spacer()
                }
            } else {
                Text("Storage summary unavailable in this core build (see the About tab for the raw doctor report).")
                    .font(.footnote)
                    .foregroundStyle(AetherTheme.textSecondary)
            }
        }
        .card()
    }

    // MARK: Quick perf

    private var quickPerfCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionHeading(title: "Session in progress", subtitle: nil)
            HStack(spacing: 12) {
                StatTile(title: "FPS", value: HumanFormat.fps(store.perf.fps),
                          sublabel: "1% low \(HumanFormat.fps(store.perf.onePercentLowFps))")
                StatTile(title: "Memory", value: String(format: "%.0f MB", store.perf.rssMB),
                          sublabel: "RSS", tint: .white)
                StatTile(title: "Thermal", value: store.perf.thermalLabel,
                          sublabel: "state \(store.perf.thermalState)",
                          tint: AetherTheme.thermalColor(store.perf.thermalState))
            }
            Button {
                store.sessionVisible = true
            } label: {
                Label("Return to session", systemImage: "arrow.uturn.left")
                    .font(.subheadline.weight(.semibold))
                    .frame(maxWidth: .infinity, minHeight: 44)
            }
            .buttonStyle(.borderedProminent)
            .tint(.aetherAccent)
        }
        .card()
    }
}
