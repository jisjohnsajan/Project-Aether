//
//  WelcomeView.swift
//  Aether — first-run onboarding (3 pages)
//
//  Pages: (1) bring-your-own game files, (2) offline where permitted,
//  (3) disclaimers. Completion flips the @AppStorage flag that gates this
//  full-screen cover from App.swift.
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import SwiftUI

struct WelcomeView: View {
    @AppStorage("hasCompletedOnboarding") private var hasCompletedOnboarding = false

    var body: some View {
        VStack(spacing: 0) {
            TabView {
                welcomePage(
                    symbol: "square.and.arrow.down.on.square",
                    title: "Bring your own game files",
                    body: "Aether does not ship or download Minecraft Java Edition files. You supply your own legally obtained copy — the shared Rust core reads it from your app storage."
                )
                welcomePage(
                    symbol: "wifi.slash",
                    title: "Offline where permitted",
                    body: "Gameplay, world management and settings run entirely on-device against the local Rust core. Network access is never required to play; any future online feature will be clearly optional."
                )
                welcomePage(
                    symbol: "checkmark.shield",
                    title: "Independent project",
                    body: "Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft. Aether is an independent compatibility effort; you are responsible for complying with the terms that govern your game files."
                )
            }
            .tabViewStyle(.page(indexDisplayMode: .always))
            .indexViewStyle(.page(backgroundDisplayMode: .always))

            Button {
                hasCompletedOnboarding = true
            } label: {
                Text("Get started")
                    .font(.body.weight(.semibold))
                    .frame(maxWidth: .infinity, minHeight: 50)
            }
            .buttonStyle(.borderedProminent)
            .tint(.aetherAccent)
            .padding(.horizontal, 32)
            .padding(.bottom, 28)
        }
        .background(AetherTheme.background.ignoresSafeArea())
        .preferredColorScheme(.dark)
        .interactiveDismissDisabled()
    }

    private func welcomePage(symbol: String, title: String, body text: String) -> some View {
        VStack(spacing: 20) {
            Image(systemName: symbol)
                .font(.system(size: 44))
                .foregroundStyle(.aetherAccent)
            Text(title)
                .font(.title2.weight(.semibold))
                .multilineTextAlignment(.center)
            Text(text)
                .font(.footnote)
                .foregroundStyle(AetherTheme.textSecondary)
                .multilineTextAlignment(.center)
                .padding(.horizontal, 36)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
