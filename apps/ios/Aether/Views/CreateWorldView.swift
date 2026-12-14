//
//  CreateWorldView.swift
//  Aether — create-world form (aether_create_world via the store)
//
//  Mirrors the core's create JSON:
//  {"name":"My world","game_mode":"Survival","seed":1234} — seed optional.
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import SwiftUI

struct CreateWorldView: View {
    @EnvironmentObject private var store: AetherStore
    @Environment(\.dismiss) private var dismiss

    @State private var name: String = "New World"
    @State private var gameMode: GameMode = .survival
    @State private var seedText: String = ""
    @State private var randomizeSeed = true

    private var parsedSeed: Int64? {
        let trimmed = seedText.trimmingCharacters(in: .whitespaces)
        guard !trimmed.isEmpty else { return nil }
        return Int64(trimmed)   // nil (invalid) means "not set" -> random
    }

    var body: some View {
        NavigationStack {
            Form {
                Section("World") {
                    TextField("Name", text: $name)
                    Picker("Game mode", selection: $gameMode) {
                        ForEach(GameMode.allCases.filter { $0 != .custom }, id: \.self) { mode in
                            Text(mode.displayName).tag(mode)
                        }
                    }
                    .pickerStyle(.menu)
                }
                Section {
                    Toggle("Random seed", isOn: $randomizeSeed)
                    if !randomizeSeed {
                        TextField("Seed (optional)", text: $seedText)
                            .keyboardType(.numbersAndPunctuation)
                            .autocorrectionDisabled()
                    }
                } header: {
                    Text("Seed")
                } footer: {
                    Text("Leave empty for a random seed. An invalid entry falls back to a random seed as well.")
                }
                Section {
                    Button {
                        createWorld()
                    } label: {
                        Label("Create world", systemImage: "plus.circle.fill")
                            .font(.body.weight(.semibold))
                            .frame(minHeight: 44)
                    }
                    .disabled(trimmedName.isEmpty)
                } footer: {
                    Text("The shared Rust core creates the world directory tree under the app's Aether root.")
                }
            }
            .navigationTitle("New World")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }

    private var trimmedName: String { name.trimmingCharacters(in: .whitespaces) }

    private func createWorld() {
        guard !trimmedName.isEmpty else { return }
        let seed = randomizeSeed ? nil : parsedSeed
        if store.createWorld(name: trimmedName, gameMode: gameMode, seed: seed) {
            dismiss()
        }
        // On failure the store surfaces the AetherError via the global alert.
    }
}
