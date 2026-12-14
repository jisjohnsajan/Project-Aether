//
//  App.swift
//  Aether — application entry point and root composition
//
//  SwiftUI lifecycle (@main App). Root is a TabView (Home, Worlds,
//  Controls, Settings, About); the game session is presented as a
//  full-screen cover; first-run onboarding overlays everything until
//  completed. One global alert surfaces user-facing AetherError messages so
//  no FFI failure ever crashes or silently bricks the UI.
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import SwiftUI

@main
struct AetherApp: App {
    @StateObject private var store = AetherStore()
    @AppStorage("hasCompletedOnboarding") private var hasCompletedOnboarding = false

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(store)
                .preferredColorScheme(.dark)   // dark-first
                .tint(.aetherAccent)
                .fullScreenCover(isPresented: Binding(
                    get: { !hasCompletedOnboarding },
                    set: { _ in }
                )) {
                    WelcomeView()
                }
        }
    }
}

// MARK: - Root composition

struct RootView: View {
    @EnvironmentObject private var store: AetherStore

    var body: some View {
        ZStack {
            switch store.appState {
            case .booting:
                BootSplashView()

            case .failed(let message):
                BootFailureView(message: message)

            case .ready:
                TabView {
                    HomeView()
                        .tabItem { Label("Home", systemImage: "house.fill") }
                    WorldsView()
                        .tabItem { Label("Worlds", systemImage: "globe") }
                    ControlsEditorView()
                        .tabItem { Label("Controls", systemImage: "gamecontroller.fill") }
                    SettingsView()
                        .tabItem { Label("Settings", systemImage: "gearshape.fill") }
                    AboutView()
                        .tabItem { Label("About", systemImage: "info.circle.fill") }
                }
                .fullScreenCover(isPresented: $store.sessionVisible) {
                    GameSessionView()
                }
                // Single global error alert — every store failure funnels here.
                .alert("Something went wrong",
                       isPresented: Binding(
                        get: { store.lastUserError != nil },
                        set: { if !$0 { store.lastUserError = nil } }
                       )) {
                    Button("OK", role: .cancel) {}
                } message: {
                    Text(store.lastUserError ?? "")
                }
            }
        }
    }
}

// MARK: - Boot states

private struct BootSplashView: View {
    var body: some View {
        ZStack {
            AetherTheme.background.ignoresSafeArea()
            VStack(spacing: 14) {
                Image(systemName: "circle.hexagongrid.fill")
                    .font(.system(size: 44))
                    .foregroundStyle(.aetherAccent)
                Text("Aether")
                    .font(.system(.title2, design: .rounded).weight(.semibold))
                ProgressView()
                    .tint(.aetherAccent)
            }
        }
    }
}

private struct BootFailureView: View {
    let message: String

    var body: some View {
        ZStack {
            AetherTheme.background.ignoresSafeArea()
            VStack(spacing: 16) {
                Image(systemName: "exclamationmark.triangle.fill")
                    .font(.system(size: 34))
                    .foregroundStyle(Color(hex: 0xF5C26B))
                Text("The Aether core failed to start")
                    .font(.headline)
                Text(message)
                    .font(.footnote)
                    .foregroundStyle(AetherTheme.textSecondary)
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, 24)
                Text("Relaunch the app after addressing the issue above (see the About tab notes in README.md).")
                    .font(.caption)
                    .foregroundStyle(AetherTheme.textSecondary)
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, 24)
            }
        }
    }
}
