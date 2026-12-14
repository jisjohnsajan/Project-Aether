//
//  AboutView.swift
//  Aether — core version, doctor JSON, honest capability notes,
//  disclaimers and license notes
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import SwiftUI

struct AboutView: View {
    @EnvironmentObject private var store: AetherStore

    private var prettyDoctorJSON: String {
        guard let data = store.doctor.rawJSON.data(using: .utf8),
              let object = (try? JSONSerialization.jsonObject(with: data, options: [])),
              let pretty = (try? JSONSerialization.data(withJSONObject: object,
                                                        options: [.prettyPrinted, .sortedKeys])),
              let text = String(data: pretty, encoding: .utf8) else {
            return store.doctor.rawJSON
        }
        return text
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 16) {
                    identityCard
                    renderingCard
                    doctorCard
                    disclaimerCard
                    licenseCard
                }
                .padding(.horizontal)
                .padding(.bottom, 24)
            }
            .background(AetherTheme.background.ignoresSafeArea())
            .navigationTitle("About")
        }
    }

    // MARK: Identity

    private var identityCard: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 12) {
                Image(systemName: "circle.hexagongrid.fill")
                    .font(.system(size: 30))
                    .foregroundStyle(.aetherAccent)
                VStack(alignment: .leading, spacing: 2) {
                    Text("Project Aether")
                        .font(.title3.weight(.semibold))
                    Text("Mobile-first Minecraft Java Edition compatibility on a shared Rust core")
                        .font(.caption)
                        .foregroundStyle(AetherTheme.textSecondary)
                }
            }
            Divider()
            LabeledContent("Core version") {
                Text(store.coreVersion)
                    .font(.caption.monospaced())
                    .foregroundStyle(AetherTheme.textSecondary)
                    .textSelection(.enabled)
            }
            LabeledContent("ABI version") {
                Text(store.doctor.abiVersion.map(String.init) ?? "reported by doctor (see below)")
                    .font(.caption.monospaced())
                    .foregroundStyle(AetherTheme.textSecondary)
            }
        }
        .card()
    }

    // MARK: Rendering — honest status

    private var renderingCard: some View {
        VStack(alignment: .leading, spacing: 10) {
            SectionHeading(title: "Rendering", subtitle: "Where the pixels come from")
            Label {
                Text("The rendering ABI is deliberately not part of the C boundary: the engine owns its graphics surface and will create its wgpu Metal surface over the session view's CAMetalLayer during the engine-integration milestone.")
                    .font(.footnote)
                    .foregroundStyle(AetherTheme.textSecondary)
            } icon: {
                Image(systemName: "cpu")
                    .foregroundStyle(.aetherAccent)
            }
            Label {
                Text("Until that milestone lands, the session surface shows a clear color plus live status — it never fakes 3D output.")
                    .font(.footnote)
                    .foregroundStyle(AetherTheme.textSecondary)
            } icon: {
                Image(systemName: "camera.metering.unknown")
                    .foregroundStyle(Color(hex: 0xF5C26B))
            }
            if let backend = store.selectedEngine?.capabilities?.renderingBackend {
                PillBadge(text: backend.name)
            }
        }
        .card()
    }

    // MARK: Doctor

    private var doctorCard: some View {
        VStack(alignment: .leading, spacing: 10) {
            SectionHeading(title: "Environment report (doctor)", subtitle: "Raw JSON from the core")
            ScrollView(.horizontal, showsIndicators: false) {
                Text(prettyDoctorJSON)
                    .font(.system(size: 11, weight: .regular, design: .monospaced))
                    .foregroundStyle(AetherTheme.textSecondary)
                    .textSelection(.enabled)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(12)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(AetherTheme.surfaceElevated)
            )
        }
        .card()
    }

    // MARK: Disclaimer

    private var disclaimerCard: some View {
        VStack(alignment: .leading, spacing: 10) {
            SectionHeading(title: "Disclaimer", subtitle: nil)
            Text("Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.")
                .font(.footnote.weight(.semibold))
            Text("Aether is an independent compatibility project. You are responsible for supplying your own legally obtained game files before playing, and for complying with the terms that govern them.")
                .font(.caption)
                .foregroundStyle(AetherTheme.textSecondary)
        }
        .card()
    }

    // MARK: Licenses

    private var licenseCard: some View {
        VStack(alignment: .leading, spacing: 10) {
            SectionHeading(title: "License notes", subtitle: nil)
            Text("The Project Aether app and core sources are released under the project's license — see the LICENSE files at the repository root.")
                .font(.footnote)
            Text("The Rust core embeds third-party crates (wgpu and friends) under their own MIT / Apache-2.0 terms; the full notice set is produced for release builds. This app contains no Mojang assets.")
                .font(.caption)
                .foregroundStyle(AetherTheme.textSecondary)
        }
        .card()
    }
}
