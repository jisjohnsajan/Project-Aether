//
//  SettingsView.swift
//  Aether — graphics / audio / input / diagnostics settings
//
//  Edits a local copy; the Save action persists through
//  aether_save_settings. Memory-conscious defaults (60 fps limit, render
//  distance 8) suit the iPhone XR class (A12, 3 GB RAM).
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import SwiftUI

struct SettingsView: View {
    @EnvironmentObject private var store: AetherStore

    @State private var settings = Settings.defaults
    @State private var fpsTag = 60   // 0 == unlimited

    private var isDirty: Bool { settings != store.settings || fpsTag != fpsTagFromStore }

    var body: some View {
        NavigationStack {
            Form {
                graphicsSection
                audioSection
                inputSection
                diagnosticsSection
                deviceNoteSection
            }
            .scrollContentBackground(.hidden)
            .background(AetherTheme.background.ignoresSafeArea())
            .navigationTitle("Settings")
            .toolbar {
                ToolbarItem(placement: .primaryAction) {
                    Button {
                        save()
                    } label: {
                        Text(isDirty ? "Save" : "Saved")
                    }
                    .disabled(!isDirty)
                }
            }
            .onAppear { syncFromStore() }
        }
    }

    // MARK: Sync

    private func syncFromStore() {
        settings = store.settings
        fpsTag = fpsTagFromStore
    }

    private var fpsTagFromStore: Int {
        settings.graphics.fpsLimit ?? 0
    }

    private func save() {
        var updated = settings
        updated.graphics.fpsLimit = fpsTag == 0 ? nil : fpsTag
        store.saveSettings(updated)
        // Keep the local copy in sync so the dirty flag clears.
        settings = updated
    }

    // MARK: Graphics

    private var graphicsSection: some View {
        Section {
            LabeledContent("Render distance") {
                HStack {
                    Slider(value: renderDistanceBinding, in: 2...32, step: 1)
                        .frame(maxWidth: 190)
                    Text("\(settings.graphics.renderDistance) chunks")
                        .font(.caption.monospaced())
                        .foregroundStyle(AetherTheme.textSecondary)
                        .frame(minWidth: 70, alignment: .trailing)
                }
            }

            LabeledContent("Resolution scale") {
                HStack {
                    Slider(value: resolutionScaleBinding, in: 0.5...1.0, step: 0.05)
                        .frame(maxWidth: 190)
                    Text(String(format: "%.0f%%", settings.graphics.resolutionScale * 100))
                        .font(.caption.monospaced())
                        .foregroundStyle(AetherTheme.textSecondary)
                        .frame(minWidth: 70, alignment: .trailing)
                }
            }

            Picker("Frame limit", selection: $fpsTag) {
                Text("30 fps").tag(30)
                Text("60 fps").tag(60)
                Text("120 fps").tag(120)
                Text("Unlimited").tag(0)
            }
            .pickerStyle(.menu)

            Picker("Preset", selection: presetBinding) {
                ForEach(GraphicsPreset.allCases, id: \.self) { preset in
                    Text(preset.displayName).tag(preset)
                }
            }
            .pickerStyle(.menu)

            Picker("Particles", selection: particlesBinding) {
                ForEach(ParticlesSetting.allCases, id: \.self) { value in
                    Text(value.displayName).tag(value)
                }
            }
            .pickerStyle(.menu)

            Toggle("V-Sync", isOn: vsyncBinding)
        } header: {
            Text("Graphics")
        } footer: {
            Text("Render distance 2–32 chunks. 60 fps + 8 chunks is the memory-conscious default for iPhone XR-class hardware.")
        }
    }

    private var renderDistanceBinding: Binding<Double> {
        Binding(
            get: { Double(settings.graphics.renderDistance) },
            set: { settings.graphics.renderDistance = Int($0.rounded()) }
        )
    }

    private var resolutionScaleBinding: Binding<Double> {
        Binding(
            get: { settings.graphics.resolutionScale },
            set: { settings.graphics.resolutionScale = $0 }
        )
    }

    private var presetBinding: Binding<GraphicsPreset> {
        Binding(
            get: { settings.graphics.preset },
            set: { settings.graphics.preset = $0 }
        )
    }

    private var particlesBinding: Binding<ParticlesSetting> {
        Binding(
            get: { settings.graphics.particles },
            set: { settings.graphics.particles = $0 }
        )
    }

    private var vsyncBinding: Binding<Bool> {
        Binding(
            get: { settings.graphics.vsync },
            set: { settings.graphics.vsync = $0 }
        )
    }

    // MARK: Audio

    private var audioSection: some View {
        Section {
            volumeSlider("Master", value: masterVolumeBinding)
            volumeSlider("Music", value: musicVolumeBinding)
            volumeSlider("Effects", value: sfxVolumeBinding)
        } header: {
            Text("Audio")
        }
    }

    private func volumeSlider(_ title: String, value: Binding<Double>) -> some View {
        LabeledContent(title) {
            HStack {
                Slider(value: value, in: 0...1, step: 0.05)
                    .frame(maxWidth: 190)
                Text(String(format: "%.0f%%", value.wrappedValue * 100))
                    .font(.caption.monospaced())
                    .foregroundStyle(AetherTheme.textSecondary)
                    .frame(minWidth: 70, alignment: .trailing)
            }
        }
    }

    private var masterVolumeBinding: Binding<Double> {
        Binding(get: { settings.audio.masterVolume }, set: { settings.audio.masterVolume = $0 })
    }

    private var musicVolumeBinding: Binding<Double> {
        Binding(get: { settings.audio.musicVolume }, set: { settings.audio.musicVolume = $0 })
    }

    private var sfxVolumeBinding: Binding<Double> {
        Binding(get: { settings.audio.sfxVolume }, set: { settings.audio.sfxVolume = $0 })
    }

    // MARK: Input

    private var inputSection: some View {
        Section {
            LabeledContent("Look sensitivity") {
                HStack {
                    Slider(value: sensitivityBinding, in: 0.2...3.0, step: 0.1)
                        .frame(maxWidth: 190)
                    Text(String(format: "%.1f×", settings.input.sensitivity))
                        .font(.caption.monospaced())
                        .foregroundStyle(AetherTheme.textSecondary)
                        .frame(minWidth: 70, alignment: .trailing)
                }
            }
            Toggle("Invert look Y axis", isOn: invertLookYBinding)
        } header: {
            Text("Input")
        } footer: {
            Text("Sensitivity is applied by the core's control layer (aether_send_look passes raw normalized deltas).")
        }
    }

    private var sensitivityBinding: Binding<Double> {
        Binding(get: { settings.input.sensitivity }, set: { settings.input.sensitivity = $0 })
    }

    private var invertLookYBinding: Binding<Bool> {
        Binding(get: { settings.input.invertLookY }, set: { settings.input.invertLookY = $0 })
    }

    // MARK: Diagnostics

    private var diagnosticsSection: some View {
        Section {
            Toggle("Share anonymous diagnostics", isOn: shareDiagnosticsBinding)
            Toggle("Attach logs to reports", isOn: includeLogsBinding)
        } header: {
            Text("Diagnostics")
        } footer: {
            Text("Both off by default; reports are opt-in only.")
        }
    }

    private var shareDiagnosticsBinding: Binding<Bool> {
        Binding(get: { settings.diagnostics.shareDiagnostics }, set: { settings.diagnostics.shareDiagnostics = $0 })
    }

    private var includeLogsBinding: Binding<Bool> {
        Binding(get: { settings.diagnostics.includeLogs }, set: { settings.diagnostics.includeLogs = $0 })
    }

    // MARK: Device note

    private var deviceNoteSection: some View {
        Section {
            VStack(alignment: .leading, spacing: 8) {
                Label("Tuned for iPhone XR-class devices", systemImage: "iphone")
                    .font(.footnote.weight(.semibold))
                Text("Defaults keep the frame limiter at 60 fps and render distance at 8 chunks to stay inside 3 GB of RAM under sustained thermals. Raising render distance past ~12 or disabling the limiter may trigger thermal throttling on A12 hardware.")
                    .font(.caption2)
                    .foregroundStyle(AetherTheme.textSecondary)
            }
            .padding(.vertical, 4)
        } footer: {
            Text("Settings persist through the core (aether_save_settings) and apply to new sessions.")
        }
    }
}
