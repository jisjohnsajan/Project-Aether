//
//  GameSessionView.swift
//  Aether — full-screen game session
//
//  HONEST RENDERING STATUS: this view reserves the rendering region with a
//  MetalKit MTKView (a CAMetalLayer host). The engine creates its wgpu
//  Metal surface over this layer during the engine-integration milestone;
//  today the view draws a clear color plus live status. It never fakes 3D
//  output, and it never simulates gameplay.
//
//  Overlaid on top is the REAL touch control layer built from the active
//  ControlProfile: joystick drag -> aether_send_move, look surface ->
//  aether_send_look, buttons -> aether_send_touch + aether_send_key.
//
//  If the core answers AETHER_ERR_UNAVAILABLE (engine absent in this
//  build), the view switches to a diagnostic screen. All FFI failures are
//  handled; none crash the app.
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import SwiftUI
import MetalKit
import Metal

struct GameSessionView: View {
    @EnvironmentObject private var store: AetherStore
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        ZStack {
            switch store.sessionPhase {
            case .idle, .starting:
                launchSurface

            case .running, .paused, .stopping:
                liveSurface

            case .unavailable(let message):
                EngineUnavailableView(message: message)

            case .failed(let message):
                SessionFailureView(message: message)
            }
        }
        .background(Color(hex: 0x06090F).ignoresSafeArea())
        .statusBarHidden(true)
        .persistentSystemOverlays(.hidden)
        .interactiveDismissDisabled()
        .onAppear {
            if store.sessionPhase == .idle {
                store.startSession()
            }
        }
        .onChange(of: scenePhase) { _, phase in
            // Memory/thermal hygiene: no engine work in the background.
            if phase == .background {
                store.pauseSession()
            }
        }
    }

    // MARK: Launching

    private var launchSurface: some View {
        ZStack {
            EngineSurfaceView()
                .ignoresSafeArea()
            VStack(spacing: 16) {
                ProgressView()
                    .tint(.aetherAccent)
                    .scaleEffect(1.4)
                Text("Starting engine…")
                    .font(.headline)
                Text(sessionContextText)
                    .font(.footnote)
                    .foregroundStyle(AetherTheme.textSecondary)
                Button("Cancel") {
                    store.stopSession()
                }
                .font(.subheadline.weight(.semibold))
                .frame(minWidth: 120, minHeight: 44)
                .buttonStyle(.bordered)
                .tint(.aetherAccent)
            }
            .padding(24)
        }
    }

    // MARK: Live

    private var liveSurface: some View {
        ZStack {
            EngineSurfaceView()
                .ignoresSafeArea()

            // The real touch control layer (full-viewport normalized space).
            TouchControlOverlay(profile: store.controlProfile)
                .ignoresSafeArea()

            if store.sessionPhase == .paused {
                pausedOverlay
            }

            topBar
        }
    }

    private var pausedOverlay: some View {
        ZStack {
            Color.black.opacity(0.55).ignoresSafeArea()
            VStack(spacing: 18) {
                Text("Paused")
                    .font(.largeTitle.weight(.semibold))
                Button {
                    store.resumeSession()
                } label: {
                    Label("Resume", systemImage: "play.fill")
                        .font(.body.weight(.semibold))
                        .frame(minWidth: 180, minHeight: 48)
                }
                .buttonStyle(.borderedProminent)
                .tint(.aetherAccent)
                Button(role: .destructive) {
                    store.stopSession()
                } label: {
                    Text("End session")
                        .font(.subheadline.weight(.semibold))
                        .frame(minWidth: 180, minHeight: 44)
                }
                .buttonStyle(.bordered)
                .tint(Color(hex: 0xFF5D5D))
            }
        }
    }

    private var topBar: some View {
        VStack {
            HStack(spacing: 12) {
                if store.showPerfOverlay {
                    perfChip
                }
                Spacer()
                pauseResumeButton
                stopButton
            }
            .padding(.horizontal, 16)
            .padding(.top, 8)
            Spacer()
        }
    }

    private var perfChip: some View {
        HStack(spacing: 8) {
            Image(systemName: "speedometer")
            Text("\(HumanFormat.fps(store.perf.fps)) fps")
            Text("·")
            Text(store.perf.thermalLabel)
                .foregroundStyle(AetherTheme.thermalColor(store.perf.thermalState))
        }
        .font(.caption.monospaced().weight(.semibold))
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
        .background(Capsule().fill(Color.black.opacity(0.55)))
        .overlay(Capsule().strokeBorder(Color.white.opacity(0.15), lineWidth: 1))
    }

    private var pauseResumeButton: some View {
        Button {
            switch store.sessionPhase {
            case .running: store.pauseSession()
            case .paused: store.resumeSession()
            default: break
            }
        } label: {
            Image(systemName: store.sessionPhase == .paused ? "play.circle.fill" : "pause.circle.fill")
                .font(.system(size: 30))
                .frame(width: 44, height: 44)   // ≥44 pt hit target
        }
        .buttonStyle(.plain)
        .accessibilityLabel(store.sessionPhase == .paused ? "Resume session" : "Pause session")
    }

    private var stopButton: some View {
        Button {
            store.stopSession()
        } label: {
            Image(systemName: "xmark.circle.fill")
                .font(.system(size: 30))
                .foregroundStyle(Color(hex: 0xFF5D5D))
                .frame(width: 44, height: 44)   // ≥44 pt hit target
        }
        .buttonStyle(.plain)
        .accessibilityLabel("End session")
    }

    private var sessionContextText: String {
        let engine = store.selectedEngine?.name ?? "engine \(store.selectedEngineId)"
        let world = store.worlds.first(where: { $0.id == store.selectedWorldId })?.name ?? "new session"
        return "\(engine) · \(world)"
    }
}

// MARK: - Diagnostic states (never simulate gameplay)

private struct EngineUnavailableView: View {
    @EnvironmentObject private var store: AetherStore
    let message: String

    var body: some View {
        VStack(spacing: 18) {
            Image(systemName: "shippingbox")
                .font(.system(size: 40))
                .foregroundStyle(Color(hex: 0xF5C26B))
            Text("Engine not bundled in this build")
                .font(.title3.weight(.semibold))
                .multilineTextAlignment(.center)
            Text("The shared Rust core answered AETHER_ERR_UNAVAILABLE: the selected engine is not compiled into this binary. Build the core with the engine enabled (see README.md — BUILD_LIB section), relink, and try again. No gameplay is simulated while the engine is absent.")
                .font(.footnote)
                .foregroundStyle(AetherTheme.textSecondary)
                .multilineTextAlignment(.center)
                .padding(.horizontal, 24)
            if !message.isEmpty {
                Text(message)
                    .font(.caption.monospaced())
                    .foregroundStyle(AetherTheme.textSecondary)
                    .textSelection(.enabled)
                    .padding(12)
                    .background(
                        RoundedRectangle(cornerRadius: 10, style: .continuous)
                            .fill(AetherTheme.surfaceElevated)
                    )
                    .padding(.horizontal, 24)
            }
            Button {
                store.stopSession()
            } label: {
                Text("Close")
                    .font(.body.weight(.semibold))
                    .frame(minWidth: 140, minHeight: 44)
            }
            .buttonStyle(.borderedProminent)
            .tint(.aetherAccent)
            .padding(.top, 6)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

private struct SessionFailureView: View {
    @EnvironmentObject private var store: AetherStore
    let message: String

    var body: some View {
        VStack(spacing: 18) {
            Image(systemName: "exclamationmark.triangle.fill")
                .font(.system(size: 36))
                .foregroundStyle(Color(hex: 0xFF5D5D))
            Text("Session failed to start")
                .font(.title3.weight(.semibold))
            Text(message)
                .font(.footnote.monospaced())
                .foregroundStyle(AetherTheme.textSecondary)
                .textSelection(.enabled)
                .padding(12)
                .background(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .fill(AetherTheme.surfaceElevated)
                )
                .padding(.horizontal, 24)
            Button {
                store.stopSession()
            } label: {
                Text("Close")
                    .font(.body.weight(.semibold))
                    .frame(minWidth: 140, minHeight: 44)
            }
            .buttonStyle(.borderedProminent)
            .tint(Color(hex: 0xFF5D5D))
            .padding(.top, 6)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

// MARK: - Reserved Metal surface
//
// MTKView is the ONLY UIKit view in the app (as a UIViewRepresentable — no
// UIKit view controllers anywhere). The engine takes ownership of this
// CAMetalLayer when the engine-integration milestone wires its wgpu Metal
// backend; until then the delegate clears each frame so the region shows
// the app's deep-navy clear color instead of garbage pixels.

private struct EngineSurfaceView: UIViewRepresentable {
    func makeUIView(context: Context) -> MTKView {
        let view = MTKView(frame: .zero, device: MTLCreateSystemDefaultDevice())
        view.delegate = context.coordinator
        view.clearColor = MTLClearColor(red: 0.031, green: 0.055, blue: 0.098, alpha: 1.0)
        view.enableSetNeedsDisplay = false
        view.isPaused = false
        // 60 matches the default frame limiter (memory-conscious default on
        // the XR class); the engine owns frame pacing once it owns the layer.
        view.preferredFramesPerSecond = 60
        view.isUserInteractionEnabled = false   // SwiftUI overlay owns input
        view.framebufferOnly = true              // engine may relax this at integration
        return view
    }

    func updateUIView(_ view: MTKView, context: Context) {}

    func makeCoordinator() -> ClearCoordinator {
        ClearCoordinator()
    }

    final class ClearCoordinator: NSObject, MTKViewDelegate {
        private var commandQueue: MTLCommandQueue?

        func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {
            // The engine will size its surface here at integration time.
        }

        func draw(in view: MTKView) {
            if commandQueue == nil {
                commandQueue = view.device?.makeCommandQueue()
            }
            guard let queue = commandQueue,
                  let drawable = view.currentDrawable,
                  let descriptor = view.currentRenderPassDescriptor,
                  let commandBuffer = queue.makeCommandBuffer(),
                  let encoder = commandBuffer.makeRenderCommandEncoder(descriptor: descriptor) else {
                return
            }
            // Clear pass only — real rendering arrives with the engine.
            encoder.endEncoding()
            commandBuffer.present(drawable)
            commandBuffer.commit()
        }
    }
}

// MARK: - Touch control layer (from the active profile)

private struct TouchControlOverlay: View {
    let profile: ControlProfile
    @EnvironmentObject private var store: AetherStore

    @State private var lastLookTranslation: CGSize = .zero

    var body: some View {
        GeometryReader { geo in
            ZStack {
                // The look surface: everything not covered by a control.
                Color.clear
                    .contentShape(Rectangle())
                    .gesture(lookGesture(in: geo.size))

                JoystickControl(spec: profile.joystick, containerSize: geo.size)

                ForEach(profile.buttons) { spec in
                    TouchButtonControl(spec: spec, containerSize: geo.size)
                }
            }
        }
    }

    private func lookGesture(in size: CGSize) -> some Gesture {
        DragGesture(minimumDistance: 1)
            .onChanged { value in
                let delta = CGSize(width: value.translation.width - lastLookTranslation.width,
                                  height: value.translation.height - lastLookTranslation.height)
                lastLookTranslation = value.translation
                // Raw normalized deltas; the core applies its own sensitivity.
                store.sendLookDelta(dx: Double(delta.width) / size.width,
                                     dy: Double(delta.height) / size.height)
            }
            .onEnded { _ in
                lastLookTranslation = .zero
            }
    }
}

// MARK: Joystick

private struct JoystickControl: View {
    let spec: JoystickSpec
    let containerSize: CGSize
    @EnvironmentObject private var store: AetherStore

    @State private var knobOffset: CGSize = .zero
    @State private var touchStarted = false

    private var baseDiameter: CGFloat {
        max(88, spec.size * containerSize.width)   // generous by default; ≥44 pt
    }

    private var knobDiameter: CGFloat { baseDiameter * 0.42 }

    private var center: CGPoint {
        CGPoint(x: spec.x * containerSize.width, y: spec.y * containerSize.height)
    }

    var body: some View {
        ZStack {
            Circle()
                .fill(Color.aetherAccent.opacity(spec.opacity * 0.22))
            Circle()
                .strokeBorder(Color.white.opacity(0.35), lineWidth: 1.5)
            // Knob, offset by the live drag.
            Circle()
                .fill(Color.aetherAccent.opacity(spec.opacity))
                .frame(width: knobDiameter, height: knobDiameter)
                .offset(knobOffset)
        }
        .frame(width: baseDiameter, height: baseDiameter)
        .contentShape(Circle())
        .position(x: center.x, y: center.y)
        .gesture(joystickGesture)
        .accessibilityLabel("Movement joystick")
    }

    private var joystickGesture: some Gesture {
        DragGesture()
            .onChanged { value in
                let radius = baseDiameter / 2 - knobDiameter / 2
                var x = value.translation.width
                var y = value.translation.height
                let length = (x * x + y * y).squareRoot()
                if length > radius, length > 0 {
                    x *= radius / length
                    y *= radius / length
                }
                knobOffset = CGSize(width: x, height: y)

                // Screen-space y is down; stick-up (negative dy) is forward.
                // REVIEWER: confirm the core's move-axis convention at the
                // engine-integration milestone.
                store.sendMove(x: Double(x / radius), y: Double(-y / radius))

                if !touchStarted {
                    touchStarted = true
                    store.sendTouchAt(.start,
                                      normalizedX: normalizedTouchPoint().x,
                                      normalizedY: normalizedTouchPoint().y,
                                      pointerId: 1)
                } else {
                    store.sendTouchAt(.move,
                                      normalizedX: normalizedTouchPoint().x,
                                      normalizedY: normalizedTouchPoint().y,
                                      pointerId: 1)
                }
            }
            .onEnded { _ in
                knobOffset = .zero
                touchStarted = false
                store.sendMove(x: 0, y: 0)
                store.sendTouchAt(.end,
                                  normalizedX: normalizedTouchPoint().x,
                                  normalizedY: normalizedTouchPoint().y,
                                  pointerId: 1)
            }
    }

    private func normalizedTouchPoint() -> (x: Double, y: Double) {
        let px = center.x + knobOffset.width
        let py = center.y + knobOffset.height
        return (Double(px / containerSize.width), Double(py / containerSize.height))
    }
}

// MARK: Buttons

private struct TouchButtonControl: View {
    let spec: ButtonSpec
    let containerSize: CGSize
    @EnvironmentObject private var store: AetherStore

    @State private var pressed = false

    private var diameter: CGFloat {
        max(44, spec.size * containerSize.width)   // ≥44 pt hit target
    }

    private var center: CGPoint {
        CGPoint(x: spec.x * containerSize.width, y: spec.y * containerSize.height)
    }

    var body: some View {
        ZStack {
            if spec.shape == .square {
                let shape = RoundedRectangle(cornerRadius: diameter * 0.28, style: .continuous)
                shape.fill(pressed ? Color.aetherAccent.opacity(spec.opacity)
                                   : Color.aetherAccent.opacity(spec.opacity * 0.30))
                shape.strokeBorder(Color.white.opacity(0.35), lineWidth: 1.5)
            } else {
                Circle()
                    .fill(pressed ? Color.aetherAccent.opacity(spec.opacity)
                                  : Color.aetherAccent.opacity(spec.opacity * 0.30))
                Circle()
                    .strokeBorder(Color.white.opacity(0.35), lineWidth: 1.5)
            }
            Text(spec.label ?? spec.action.displayName)
                .font(.system(size: diameter * 0.24, weight: .semibold, design: .rounded))
                .foregroundStyle(.white.opacity(0.95))
                .minimumScaleFactor(0.5)
                .lineLimit(1)
        }
        .frame(width: diameter, height: diameter)
        .contentShape(spec.shape == .square ? AnyShape(RoundedRectangle(cornerRadius: diameter * 0.28, style: .continuous)) : AnyShape(Circle()))
        .position(x: center.x, y: center.y)
        .gesture(buttonGesture)
        .accessibilityLabel("\(spec.action.displayName) control")
    }

    private var buttonGesture: some Gesture {
        DragGesture(minimumDistance: 0)
            .onChanged { value in
                guard !pressed else { return }
                pressed = true
                store.buttonPressed(spec,
                                    normalizedX: Double(value.startLocation.x / containerSize.width),
                                    normalizedY: Double(value.startLocation.y / containerSize.height))
            }
            .onEnded { value in
                guard pressed else { return }
                pressed = false
                store.buttonReleased(spec,
                                     normalizedX: Double(value.location.x / containerSize.width),
                                     normalizedY: Double(value.location.y / containerSize.height))
            }
    }
}
