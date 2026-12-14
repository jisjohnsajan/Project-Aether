//! graphics-core — renderer compatibility selection for running desktop GL
//! Minecraft on mobile GPUs.
//!
//! Research facts encoded here (see docs/GRAPHICS_COMPATIBILITY.md for the
//! full audit):
//! * **gl4es** (ptitSeb, MIT): translates desktop OpenGL 1.x-2.1 (plus parts
//!   of 3.x) onto OpenGL ES 2.0/1.1 — the proven default for MC 1.12.2-era.
//! * **LTW — "Large Thin Wrapper"** (MojoLauncher/LTW): a thin *OpenGL core
//!   profile* -> OpenGL ES wrapper intended primarily for Minecraft; the
//!   renderer-plugin path (also used by FCL) for MC 1.17+ which requires
//!   GL 3.2 core.
//! * Vanilla Minecraft itself is migrating to a Vulkan renderer (announced
//!   2026), which changes the target for future versions.
//!
//! The selection model reports unsupported features explicitly — it never
//! silently assumes a desktop GL call is available on GLES.

use aether_foundation::Arch;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RendererKind {
    /// gl4es: desktop GL -> GLES translation.
    Gl4Es,
    /// LTW: OpenGL core profile wrapper over ES/Vulkan-capable devices.
    LtwVulkan,
    /// Direct GLES (no translation) — only for GLES-native content.
    NativeGles,
    /// No GPU surface (headless CI / desktop smoke tests).
    Headless,
}

#[derive(Debug, Clone)]
pub struct GraphicsCapabilities {
    pub supports_gles2: bool,
    pub supports_gles3: bool,
    pub supports_vulkan: bool,
    pub max_texture_size: u32,
}

impl Default for GraphicsCapabilities {
    fn default() -> Self {
        GraphicsCapabilities { supports_gles2: false, supports_gles3: false, supports_vulkan: false, max_texture_size: 0 }
    }
}

/// GL generation a Minecraft version requires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlGeneration {
    /// Fixed-function / GL 1.x-2.x era (MC <= 1.12.x, LWJGL 2).
    Fixed1x2x,
    /// GL 2.1-ish with core-profile use (MC 1.13 - 1.16.5, LWJGL 3).
    Gl21Core,
    /// Desktop GL 3.2 core profile (MC 1.17+).
    Core32,
}

pub fn gl_generation_for(version_id: &str) -> GlGeneration {
    let parts: Vec<u64> = version_id.split('.').filter_map(|p| p.parse().ok()).collect();
    if parts.len() >= 2 && parts[0] == 1 {
        let minor = parts[1];
        return match minor {
            0..=12 => GlGeneration::Fixed1x2x,
            13..=16 => GlGeneration::Gl21Core,
            _ => GlGeneration::Core32,
        };
    }
    // snapshots: treat recent (18w+) as core 3.2 era
    let b = version_id.as_bytes();
    if b.len() >= 5 && b[2] == b'w' && b[0].is_ascii_digit() {
        let yy: u32 = version_id[0..2].parse().unwrap_or(0);
        if yy >= 18 {
            return GlGeneration::Core32;
        }
        if yy == 17 {
            return GlGeneration::Gl21Core;
        }
        return GlGeneration::Fixed1x2x;
    }
    GlGeneration::Fixed1x2x
}

#[derive(Debug, Clone)]
pub struct RendererSelection {
    pub renderer: RendererKind,
    pub warnings: Vec<String>,
    pub unsupported_features: Vec<String>,
}

/// Select the renderer for a device + Minecraft version. Preference order:
/// 1. GL 3.2-core era on a Vulkan-capable device -> LTW (with caveats),
///    because gl4es' 3.x coverage is partial;
/// 2. otherwise gl4es over GLES;
/// 3. nothing available -> Headless with an explicit warning.
pub fn select_renderer(
    caps: &GraphicsCapabilities,
    version_id: &str,
    _arch: Arch,
) -> RendererSelection {
    let gen = gl_generation_for(version_id);

    if !caps.supports_gles2 && !caps.supports_gles3 && !caps.supports_vulkan {
        return RendererSelection {
            renderer: RendererKind::Headless,
            warnings: vec![
                "no GLES or Vulkan surface available (headless system / smoke test)".to_string(),
            ],
            unsupported_features: vec![],
        };
    }

    let mut warnings = Vec::new();
    let mut unsupported: Vec<String> = Vec::new();

    if gen == GlGeneration::Core32 {
        if caps.supports_vulkan {
            warnings.push(
                "LTW (OpenGL core -> ES wrapper) selected for GL 3.2-core era content; \
                 verify device-specific behavior before claiming support"
                    .to_string(),
            );
            unsupported.push(
                "GL 4.x features (compute shaders, SSBO paths used by shader mods) are not covered by LTW"
                    .to_string(),
            );
            return RendererSelection { renderer: RendererKind::LtwVulkan, warnings, unsupported_features: unsupported };
        }
        warnings.push(
            "Minecraft 1.17+ requires desktop GL 3.2 core; gl4es only partially covers GL 3.x over ES 2.0/3.0 — \
             expect reduced mod compatibility and possible visual glitches"
                .to_string(),
        );
        unsupported.push("GL 3.2 core-profile geometry/tessellation features beyond gl4es coverage".to_string());
        if !caps.supports_gles3 {
            warnings.push("device is GLES2-only: GL 3.2-core content may fail to run".to_string());
        }
        if caps.max_texture_size > 0 && caps.max_texture_size < 4096 {
            warnings.push(format!(
                "max texture size {} may limit high-resolution resource packs",
                caps.max_texture_size
            ));
        }
        return RendererSelection { renderer: RendererKind::Gl4Es, warnings, unsupported_features: unsupported };
    }

    // Older generations: gl4es is the proven path.
    if gen == GlGeneration::Gl21Core {
        unsupported.push("GL 3.x+ features used by some mods are beyond gl4es 2.1 coverage".to_string());
    }
    if caps.max_texture_size > 0 && caps.max_texture_size < 4096 {
        warnings.push(format!(
            "max texture size {} may limit high-resolution resource packs",
            caps.max_texture_size
        ));
    }
    RendererSelection { renderer: RendererKind::Gl4Es, warnings, unsupported_features: unsupported }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use aether_foundation::Arch;

    fn gles3_device() -> GraphicsCapabilities {
        GraphicsCapabilities { supports_gles2: true, supports_gles3: true, supports_vulkan: false, max_texture_size: 8192 }
    }

    #[test]
    fn old_versions_get_gl4es_without_core_warning() {
        let sel = select_renderer(&gles3_device(), "1.8.9", Arch::Aarch64);
        assert_eq!(sel.renderer, RendererKind::Gl4Es);
        assert!(sel.warnings.is_empty());
        let sel = select_renderer(&gles3_device(), "1.16.5", Arch::Aarch64);
        assert_eq!(sel.renderer, RendererKind::Gl4Es);
    }

    #[test]
    fn modern_versions_prefer_ltw_on_vulkan_devices() {
        let caps = GraphicsCapabilities { supports_gles2: true, supports_gles3: true, supports_vulkan: true, max_texture_size: 8192 };
        let sel = select_renderer(&caps, "1.20.4", Arch::Aarch64);
        assert_eq!(sel.renderer, RendererKind::LtwVulkan);
        assert!(!sel.unsupported_features.is_empty()); // GL 4.x mods explicitly reported
    }

    #[test]
    fn modern_versions_on_gles_only_fall_back_with_warning() {
        let sel = select_renderer(&gles3_device(), "1.21.1", Arch::Aarch64);
        assert_eq!(sel.renderer, RendererKind::Gl4Es);
        assert!(sel.warnings.iter().any(|w| w.contains("GL 3.2 core")));
        // GLES2-only device gets an extra warning
        let caps2 = GraphicsCapabilities { supports_gles2: true, supports_gles3: false, supports_vulkan: false, max_texture_size: 2048 };
        let sel2 = select_renderer(&caps2, "1.21.1", Arch::Aarch64);
        assert!(sel2.warnings.iter().any(|w| w.contains("GLES2-only")));
        assert!(sel2.warnings.iter().any(|w| w.contains("max texture size")));
    }

    #[test]
    fn headless_is_reported_not_assumed() {
        let sel = select_renderer(&GraphicsCapabilities::default(), "1.20.4", Arch::X86_64);
        assert_eq!(sel.renderer, RendererKind::Headless);
        assert!(sel.warnings.iter().any(|w| w.contains("no GLES or Vulkan")));
    }

    #[test]
    fn gl_generation_boundaries() {
        assert_eq!(gl_generation_for("1.12.2"), GlGeneration::Fixed1x2x);
        assert_eq!(gl_generation_for("1.13"), GlGeneration::Gl21Core);
        assert_eq!(gl_generation_for("1.16.5"), GlGeneration::Gl21Core);
        assert_eq!(gl_generation_for("1.17"), GlGeneration::Core32);
        assert_eq!(gl_generation_for("1.20.4"), GlGeneration::Core32);
        assert_eq!(gl_generation_for("18w31a"), GlGeneration::Core32);
    }
}
