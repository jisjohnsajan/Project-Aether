//
//  ControlsEditorView.swift
//  Aether — visual control-profile editor
//
//  Renders the active ControlProfile on a phone-shaped canvas: buttons are
//  draggable circles (DragGesture), the joystick is draggable too; a
//  per-element inspector edits size/opacity/shape/label/action; handedness
//  mirroring flips every x coordinate; sensitivity saves into input
//  settings. All interactive elements guarantee a 44 pt minimum hit
//  target. Save/reset go through aether_save_control_profile /
//  aether_reset_control_profile via the store.
//
//  Coordinates are normalized 0–1, origin top-left — the same space
//  aether_send_touch consumes.
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import SwiftUI

struct ControlsEditorView: View {
    @EnvironmentObject private var store: AetherStore

    /// Local editable copy; committed on Save.
    @State private var profile = ControlProfile.defaultProfile()
    @State private var selection: Selection?
    @State private var mirrorLayout = false
    @State private var sensitivity: Double = 1.0
    @State private var showResetConfirmation = false

    enum Selection: Hashable {
        case joystick
        case button(UUID)
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 16) {
                    layoutCanvas
                    if let selection {
                        inspector(for: selection)
                    } else {
                        helpCard
                    }
                    globalControls
                    actionButtons
                }
                .padding(.horizontal)
                .padding(.bottom, 24)
            }
            .background(AetherTheme.background.ignoresSafeArea())
            .navigationTitle("Controls")
        }
        .onAppear { syncFromStore() }
        .onChange(of: store.controlProfile) { _, _ in
            syncFromStore()
        }
        .confirmationDialog("Reset control layout?", isPresented: $showResetConfirmation,
                            titleVisibility: .visible) {
            Button("Reset to defaults", role: .destructive) {
                store.resetControlProfile()   // local copy syncs via onChange
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("Restores the core's saved default layout for the “\(store.controlProfileName)” profile.")
        }
    }

    // MARK: Sync

    private func syncFromStore() {
        profile = store.controlProfile
        selection = nil
        sensitivity = store.settings.input.sensitivity
        mirrorLayout = store.settings.input.handedness == .left
    }

    // MARK: Canvas

    private var layoutCanvas: some View {
        GeometryReader { geo in
            ZStack {
                // Phone silhouette.
                RoundedRectangle(cornerRadius: 36, style: .continuous)
                    .fill(AetherTheme.surfaceElevated)
                    .overlay(
                        RoundedRectangle(cornerRadius: 36, style: .continuous)
                            .strokeBorder(AetherTheme.stroke, lineWidth: 1)
                    )

                // Look surface hint (visual only in the editor).
                Text("look area")
                    .font(.caption2)
                    .foregroundStyle(AetherTheme.textSecondary.opacity(0.6))
                    .position(x: geo.size.width / 2, y: geo.size.height * 0.32)

                joystickPreview(in: geo)

                ForEach(profile.buttons) { spec in
                    buttonPreview(spec, in: geo)
                }
            }
            .coordinateSpace(name: "canvas")
        }
        .aspectRatio(9.0 / 19.5, contentMode: .fit)
        .padding(.horizontal, 40)
        .accessibilityLabel("Control layout canvas")
    }

    private func joystickPreview(in geo: GeometryProxy) -> some View {
        let diameter = max(88, profile.joystick.size * geo.size.width)
        let center = CGPoint(x: profile.joystick.x * geo.size.width,
                             y: profile.joystick.y * geo.size.height)
        let isSelected = selection == .joystick
        return ZStack {
            Circle()
                .fill(Color.aetherAccent.opacity(profile.joystick.opacity * 0.22))
            Circle()
                .strokeBorder(
                    isSelected ? Color.aetherAccent : Color.white.opacity(0.35),
                    lineWidth: isSelected ? 2.5 : 1.5
                )
            Circle()
                .fill(Color.aetherAccent.opacity(profile.joystick.opacity))
                .frame(width: diameter * 0.42, height: diameter * 0.42)
            Text(profile.joystick.label ?? "Move")
                .font(.caption2.weight(.semibold))
                .foregroundStyle(.white.opacity(0.85))
        }
        .frame(width: diameter, height: diameter, alignment: .center)
        .frame(minWidth: 44, minHeight: 44)   // ≥44 pt hit target
        .contentShape(Rectangle())             // hit the full (possibly larger) frame
        .position(x: center.x, y: center.y)
        .gesture(
            DragGesture(minimumDistance: 0, coordinateSpace: .named("canvas"))
                .onChanged { value in
                    selection = .joystick
                    profile.joystick.x = clampedNorm(value.location.x / geo.size.width)
                    profile.joystick.y = clampedNorm(value.location.y / geo.size.height)
                }
        )
        .accessibilityLabel("Movement joystick placement")
    }

    private func buttonPreview(_ spec: ButtonSpec, in geo: GeometryProxy) -> some View {
        let diameter = max(44, spec.size * geo.size.width)
        let center = CGPoint(x: spec.x * geo.size.width, y: spec.y * geo.size.height)
        let isSelected = selection == .button(spec.id)
        let shape = RoundedRectangle(cornerRadius: diameter * 0.3, style: .continuous)

        return ZStack {
            if spec.shape == .square {
                shape
                    .fill(Color.aetherAccent.opacity(spec.opacity * 0.28))
                shape
                    .strokeBorder(isSelected ? Color.aetherAccent : Color.white.opacity(0.35),
                                  lineWidth: isSelected ? 2.5 : 1.5)
            } else {
                Circle()
                    .fill(Color.aetherAccent.opacity(spec.opacity * 0.28))
                Circle()
                    .strokeBorder(isSelected ? Color.aetherAccent : Color.white.opacity(0.35),
                                  lineWidth: isSelected ? 2.5 : 1.5)
            }
            Text(spec.label ?? spec.action.displayName)
                .font(.system(size: diameter * 0.26, weight: .semibold, design: .rounded))
                .foregroundStyle(.white.opacity(0.92))
                .minimumScaleFactor(0.5)
                .lineLimit(1)
        }
        .frame(width: diameter, height: diameter)
        .frame(minWidth: 44, minHeight: 44)   // ≥44 pt hit target
        .contentShape(Rectangle())             // hit the full (possibly larger) frame
        .position(x: center.x, y: center.y)
        .gesture(
            DragGesture(minimumDistance: 0, coordinateSpace: .named("canvas"))
                .onChanged { value in
                    selection = .button(spec.id)
                    if let index = profile.buttons.firstIndex(where: { $0.id == spec.id }) {
                        profile.buttons[index].x = clampedNorm(value.location.x / geo.size.width)
                        profile.buttons[index].y = clampedNorm(value.location.y / geo.size.height)
                    }
                }
        )
        .accessibilityLabel("\(spec.action.displayName) button placement")
    }

    private func clampedNorm(_ value: Double) -> Double {
        min(max(value, 0.02), 0.98)
    }

    // MARK: Inspector

    @ViewBuilder
    private func inspector(for selection: Selection) -> some View {
        switch selection {
        case .joystick:
            joystickInspector
        case .button(let id):
            if let index = profile.buttons.firstIndex(where: { $0.id == id }) {
                buttonInspector(index: index)
            } else {
                helpCard
            }
        }
    }

    private var joystickInspector: some View {
        VStack(alignment: .leading, spacing: 14) {
            SectionHeading(title: "Joystick", subtitle: "Movement stick placement and size")
            LabeledContent("Size") {
                Slider(value: joystickSizeBinding, in: 0.12...0.30, step: 0.01)
                    .frame(maxWidth: 260)
            }
            LabeledContent("Opacity") {
                Slider(value: joystickOpacityBinding, in: 0.25...1.0, step: 0.05)
                    .frame(maxWidth: 260)
            }
            LabeledContent("Position") {
                Text(String(format: "%.2f, %.2f", profile.joystick.x, profile.joystick.y))
                    .font(.caption.monospaced())
                    .foregroundStyle(AetherTheme.textSecondary)
            }
        }
        .card()
    }

    private var joystickSizeBinding: Binding<Double> {
        Binding(
            get: { profile.joystick.size },
            set: { profile.joystick.size = $0 }
        )
    }

    private var joystickOpacityBinding: Binding<Double> {
        Binding(
            get: { profile.joystick.opacity },
            set: { profile.joystick.opacity = $0 }
        )
    }

    private func buttonInspector(index: Int) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            SectionHeading(title: "Button", subtitle: profile.buttons[index].action.displayName)

            LabeledContent("Action") {
                Picker("Action", selection: buttonActionBinding(index: index)) {
                    ForEach(ControlAction.allCases, id: \.self) { action in
                        Label(action.displayName, systemImage: action.symbolName)
                            .tag(action)
                    }
                }
                .pickerStyle(.menu)
                .labelsHidden()
            }

            LabeledContent("Size") {
                Slider(value: buttonSizeBinding(index: index), in: 0.05...0.18, step: 0.005)
                    .frame(maxWidth: 260)
            }

            LabeledContent("Opacity") {
                Slider(value: buttonOpacityBinding(index: index), in: 0.25...1.0, step: 0.05)
                    .frame(maxWidth: 260)
            }

            LabeledContent("Shape") {
                Picker("Shape", selection: buttonShapeBinding(index: index)) {
                    ForEach(ControlShape.allCases, id: \.self) { shape in
                        Text(shape.displayName).tag(shape)
                    }
                }
                .pickerStyle(.segmented)
                .frame(maxWidth: 200)
            }

            LabeledContent("Label") {
                TextField("Label", text: buttonLabelBinding(index: index))
                    .textFieldStyle(.roundedBorder)
                    .frame(maxWidth: 160)
                    .autocorrectionDisabled()
            }

            HStack {
                Button(role: .destructive) {
                    let id = profile.buttons[index].id
                    profile.buttons.removeAll { $0.id == id }
                    selection = nil
                } label: {
                    Label("Remove button", systemImage: "trash")
                        .font(.subheadline.weight(.semibold))
                        .frame(minHeight: 44)
                }
                .buttonStyle(.bordered)
                .tint(Color(hex: 0xFF5D5D))
                Spacer()
            }
        }
        .card()
    }

    private func buttonActionBinding(index: Int) -> Binding<ControlAction> {
        Binding(
            get: { profile.buttons[index].action },
            set: { profile.buttons[index].action = $0 }
        )
    }

    private func buttonSizeBinding(index: Int) -> Binding<Double> {
        Binding(
            get: { profile.buttons[index].size },
            set: { profile.buttons[index].size = $0 }
        )
    }

    private func buttonOpacityBinding(index: Int) -> Binding<Double> {
        Binding(
            get: { profile.buttons[index].opacity },
            set: { profile.buttons[index].opacity = $0 }
        )
    }

    private func buttonShapeBinding(index: Int) -> Binding<ControlShape> {
        Binding(
            get: { profile.buttons[index].shape },
            set: { profile.buttons[index].shape = $0 }
        )
    }

    private func buttonLabelBinding(index: Int) -> Binding<String> {
        Binding(
            get: { profile.buttons[index].label ?? "" },
            set: { profile.buttons[index].label = $0.isEmpty ? nil : $0 }
        )
    }

    private var helpCard: some View {
        VStack(alignment: .leading, spacing: 10) {
            SectionHeading(title: "Layout editor", subtitle: nil)
            Text("Drag the joystick or any button to reposition it. Tap one to edit its size, opacity, shape, label and action. Buttons send touch + logical key events during a session; the joystick drives movement; the rest of the screen is the look area.")
                .font(.footnote)
                .foregroundStyle(AetherTheme.textSecondary)
        }
        .card()
    }

    // MARK: Global controls

    private var globalControls: some View {
        VStack(alignment: .leading, spacing: 14) {
            SectionHeading(title: "Global", subtitle: "Handedness and camera sensitivity")

            Toggle(isOn: $mirrorLayout) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Left-handed layout")
                    Text("Mirrors every element's x position (x → 1 − x).")
                        .font(.caption2)
                        .foregroundStyle(AetherTheme.textSecondary)
                }
            }
            .onChange(of: mirrorLayout) { _, isOn in
                profile.mirrorX()
            }

            LabeledContent("Look sensitivity") {
                HStack {
                    Slider(value: $sensitivity, in: 0.2...3.0, step: 0.1)
                        .frame(maxWidth: 200)
                    Text(String(format: "%.1f×", sensitivity))
                        .font(.caption.monospaced())
                        .foregroundStyle(AetherTheme.textSecondary)
                }
            }

            Button {
                let newButton = ButtonSpec(action: .jump, x: 0.5, y: 0.5, size: 0.10, opacity: 0.85)
                profile.buttons.append(newButton)
                selection = .button(newButton.id)
            } label: {
                Label("Add button", systemImage: "plus.circle")
                    .font(.subheadline.weight(.semibold))
                    .frame(minHeight: 44)
            }
            .buttonStyle(.bordered)
            .tint(.aetherAccent)
        }
        .card()
    }

    // MARK: Actions

    private var actionButtons: some View {
        HStack(spacing: 12) {
            Button {
                store.saveControlProfileAndInput(
                    profile,
                    sensitivity: sensitivity,
                    handedness: mirrorLayout ? .left : .right
                )
            } label: {
                Label("Save layout", systemImage: "square.and.arrow.down")
                    .font(.body.weight(.semibold))
                    .frame(maxWidth: .infinity, minHeight: 44)
            }
            .buttonStyle(.borderedProminent)
            .tint(.aetherAccent)

            Button(role: .destructive) {
                showResetConfirmation = true
            } label: {
                Label("Reset", systemImage: "arrow.counterclockwise")
                    .font(.body.weight(.semibold))
                    .frame(maxWidth: .infinity, minHeight: 44)
            }
            .buttonStyle(.bordered)
            .tint(Color(hex: 0xFF5D5D))
        }
    }
}
