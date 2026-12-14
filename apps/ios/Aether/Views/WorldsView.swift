//
//  WorldsView.swift
//  Aether — world list with delete/backup (via the core)
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import SwiftUI

struct WorldsView: View {
    @EnvironmentObject private var store: AetherStore

    @State private var showCreate = false
    @State private var pendingDelete: WorldDescriptor?
    @State private var notice: String?

    var body: some View {
        NavigationStack {
            Group {
                if store.worlds.isEmpty {
                    emptyState
                } else {
                    worldList
                }
            }
            .background(AetherTheme.background.ignoresSafeArea())
            .navigationTitle("Worlds")
            .toolbar {
                ToolbarItem(placement: .primaryAction) {
                    Button {
                        showCreate = true
                    } label: {
                        Label("New world", systemImage: "plus")
                    }
                }
            }
            .sheet(isPresented: $showCreate) {
                CreateWorldView()
            }
            .onAppear { store.reloadWorlds() }
            .refreshable { store.reloadWorlds() }
            .confirmationDialog(
                "Delete world?",
                isPresented: Binding(
                    get: { pendingDelete != nil },
                    set: { if !$0 { pendingDelete = nil } }
                ),
                titleVisibility: .visible
            ) {
                if let world = pendingDelete {
                    Button("Delete “\(world.name)”", role: .destructive) {
                        store.deleteWorld(world)
                    }
                }
                Button("Cancel", role: .cancel) {}
            } message: {
                Text("The world's files are removed from the app container. This cannot be undone — back it up first if you care about it.")
            }
            .alert("Worlds", isPresented: Binding(
                get: { notice != nil },
                set: { if !$0 { notice = nil } }
            )) {
                Button("OK", role: .cancel) {}
            } message: {
                Text(notice ?? "")
            }
        }
    }

    // MARK: List

    private var worldList: some View {
        List {
            ForEach(store.worlds) { world in
                WorldRow(world: world)
                    .swipeActions(edge: .trailing, allowsFullSwipe: false) {
                        Button(role: .destructive) {
                            pendingDelete = world
                        } label: {
                            Label("Delete", systemImage: "trash")
                        }
                        Button {
                            store.backupWorld(world)
                            notice = "Backup queued for “\(world.name)”. The core writes it into the world's directory tree."
                        } label: {
                            Label("Backup", systemImage: "externaldrive")
                        }
                        .tint(.aetherAccent)
                    }
                    .listRowBackground(AetherTheme.surface)
            }
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
    }

    private var emptyState: some View {
        VStack(spacing: 14) {
            Image(systemName: "globe")
                .font(.system(size: 40))
                .foregroundStyle(.aetherAccent)
            Text("No worlds yet")
                .font(.headline)
            Text("Create one to start playing. Worlds live under the app's Aether storage root and are managed entirely by the shared Rust core.")
                .font(.footnote)
                .foregroundStyle(AetherTheme.textSecondary)
                .multilineTextAlignment(.center)
                .padding(.horizontal, 32)
            Button {
                showCreate = true
            } label: {
                Label("Create world", systemImage: "plus.circle.fill")
                    .font(.subheadline.weight(.semibold))
                    .frame(minWidth: 160, minHeight: 44)
            }
            .buttonStyle(.borderedProminent)
            .tint(.aetherAccent)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

// MARK: - Row

private struct WorldRow: View {
    let world: WorldDescriptor

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: "globe.americas.fill")
                .font(.title3)
                .foregroundStyle(.aetherAccent)
                .frame(width: 36, height: 36)
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 8) {
                    Text(world.name)
                        .font(.body.weight(.semibold))
                    if world.gameMode != .custom {
                        PillBadge(text: world.gameMode.displayName, tint: AetherTheme.textSecondary)
                    }
                }
                HStack(spacing: 10) {
                    if let seed = world.seed {
                        Text("seed \(seed)")
                            .font(.caption2)
                            .foregroundStyle(AetherTheme.textSecondary)
                    }
                    Text("played \(HumanFormat.relative(unix: world.lastPlayedUnix ?? world.createdUnix))")
                        .font(.caption2)
                        .foregroundStyle(AetherTheme.textSecondary)
                    if let size = world.sizeBytes, size > 0 {
                        Text(HumanFormat.bytes(size))
                            .font(.caption2)
                            .foregroundStyle(AetherTheme.textSecondary)
                    }
                }
                if let format = world.format, !format.isEmpty {
                    Text("format: \(format)")
                        .font(.caption2)
                        .foregroundStyle(AetherTheme.textSecondary)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(.vertical, 4)
    }
}
