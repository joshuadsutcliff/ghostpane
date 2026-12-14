#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod other;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
use macos::PlatformGlassState;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
use other::PlatformGlassState;
#[cfg(target_os = "windows")]
use windows::PlatformGlassState;

use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Active platform backdrop implementation backing a NexusGlass window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum GlassBackendKind {
    MacOsLiquidGlass,
    MacOsVibrancy,
    WindowsDwmAcrylic,
    WindowsCapture,
    LinuxCompositor,
    #[default]
    Solid,
}

impl GlassBackendKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::MacOsLiquidGlass => "macOS Liquid Glass",
            Self::MacOsVibrancy => "macOS Vibrancy",
            Self::WindowsDwmAcrylic => "Windows DWM Acrylic",
            Self::WindowsCapture => "Windows Capture",
            Self::LinuxCompositor => "Linux Compositor",
            Self::Solid => "Solid",
        }
    }
}

/// User-facing NexusGlass tuning parameters (`0..=100` sliders + freeze-behind flag).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NexusGlassParams {
    pub frost: u8,
    pub tint: u8,
    pub refraction: u8,
    pub saturation: u8,
    pub surface_wash: u8,
    pub freeze_behind: bool,
}

impl NexusGlassParams {
    pub const DEFAULT_FROST: u8 = 52;
    pub const DEFAULT_TINT: u8 = 50;
    pub const DEFAULT_REFRACTION: u8 = 67;
    pub const DEFAULT_SATURATION: u8 = 62;
    pub const DEFAULT_SURFACE_WASH: u8 = 50;
    pub const DEFAULT_FREEZE_BEHIND: bool = false;

    pub fn reset_defaults(&mut self) {
        *self = Self::default();
    }

    pub fn clamped(self) -> Self {
        Self {
            frost: self.frost.min(100),
            tint: self.tint.min(100),
            refraction: self.refraction.min(100),
            saturation: self.saturation.min(100),
            surface_wash: self.surface_wash.min(100),
            freeze_behind: self.freeze_behind,
        }
    }
}

impl Default for NexusGlassParams {
    fn default() -> Self {
        Self {
            frost: Self::DEFAULT_FROST,
            tint: Self::DEFAULT_TINT,
            refraction: Self::DEFAULT_REFRACTION,
            saturation: Self::DEFAULT_SATURATION,
            surface_wash: Self::DEFAULT_SURFACE_WASH,
            freeze_behind: Self::DEFAULT_FREEZE_BEHIND,
        }
    }
}

/// Window and card surface wash alphas over live glass for `surface_wash` (`0..=100`).
/// At 50 (default): dark `(0.18, 0.22)` / light `(0.20, 0.35)`.
/// At 0: `(0.0, 0.0)`. At 100: dark `(0.40, 0.45)` / light `(0.30, 0.50)`.
pub fn glass_washes(is_dark: bool, surface_wash: u8) -> (f32, f32) {
    let ((w50, c50), (w100, c100)) = if is_dark {
        ((0.18, 0.22), (0.40, 0.45))
    } else {
        ((0.20, 0.35), (0.30, 0.50))
    };
    let v = f32::from(surface_wash.min(100));
    let lerp = |a: f32, b: f32, t: f32| a * (1.0 - t) + b * t;
    if v <= 50.0 {
        let t = v / 50.0;
        (lerp(0.0, w50, t), lerp(0.0, c50, t))
    } else {
        let t = (v - 50.0) / 50.0;
        (lerp(w50, w100, t), lerp(c50, c100, t))
    }
}

/// Sidebar / bar surface wash alpha over live glass (`0.40` at 0, `0.55` at 50, `0.70` at 100)
/// so navigation labels stay crisp against bright desktop backgrounds.
pub fn glass_bar_wash(_is_dark: bool, surface_wash: u8) -> f32 {
    0.40 + 0.30 * f32::from(surface_wash.min(100)) / 100.0
}

/// Captured behind-window desktop pixels (`BGRA8`) plus UV mapping into the padded crop texture.
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropFrame {
    pub width: u32,
    pub height: u32,
    pub uv_rect: [f32; 4],
    pub revision: u64,
    pub bgra: Vec<u8>,
}

/// Safe cross-platform controller managing the native backdrop layer for a window.
pub struct GlassWindowController {
    inner: PlatformGlassState,
}

impl Default for GlassWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl GlassWindowController {
    pub fn new() -> Self {
        Self {
            inner: PlatformGlassState::new(),
        }
    }

    pub fn apply(
        &mut self,
        handle: raw_window_handle::WindowHandle<'_>,
        enabled: bool,
        dark_mode: bool,
        corner_radius: f64,
    ) -> GlassBackendKind {
        self.inner.apply(handle, enabled, dark_mode, corner_radius)
    }

    pub fn poll_backdrop_frame(
        &mut self,
        handle: raw_window_handle::WindowHandle<'_>,
        enabled: bool,
        freeze_behind: bool,
        is_foreground: bool,
    ) -> Option<Arc<BackdropFrame>> {
        self.inner
            .poll_backdrop_frame(handle, enabled, freeze_behind, is_foreground)
    }

    pub fn shutdown(&mut self) {
        self.inner.shutdown();
    }

    pub fn kind(&self) -> GlassBackendKind {
        self.inner.kind()
    }
}

impl Drop for GlassWindowController {
    fn drop(&mut self) {
        self.inner.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nexusglass_params_defaults_and_reset() {
        let mut p = NexusGlassParams::default();
        assert_eq!(
            (
                p.frost,
                p.tint,
                p.refraction,
                p.saturation,
                p.surface_wash,
                p.freeze_behind
            ),
            (52, 50, 67, 62, 50, false)
        );
        p.frost = 99;
        p.tint = 200;
        p.freeze_behind = true;
        assert_eq!(p.clamped().tint, 100);
        p.reset_defaults();
        assert_eq!(p, NexusGlassParams::default());
    }

    #[test]
    fn nexusglass_params_and_backend_serde_round_trip() {
        let params = NexusGlassParams {
            frost: 80,
            tint: 35,
            refraction: 90,
            saturation: 40,
            surface_wash: 75,
            freeze_behind: true,
        };
        let json = serde_json::to_string(&params).expect("serialize params");
        let parsed: NexusGlassParams = serde_json::from_str(&json).expect("deserialize params");
        assert_eq!(parsed, params);

        let defaulted: NexusGlassParams =
            serde_json::from_str("{}").expect("deserialize empty json to defaults");
        assert_eq!(defaulted, NexusGlassParams::default());

        for kind in [
            GlassBackendKind::MacOsLiquidGlass,
            GlassBackendKind::MacOsVibrancy,
            GlassBackendKind::WindowsDwmAcrylic,
            GlassBackendKind::WindowsCapture,
            GlassBackendKind::LinuxCompositor,
            GlassBackendKind::Solid,
        ] {
            let k_json = serde_json::to_string(&kind).expect("serialize backend");
            let k_parsed: GlassBackendKind =
                serde_json::from_str(&k_json).expect("deserialize backend");
            assert_eq!(k_parsed, kind);
        }
    }

    #[test]
    fn glass_washes_and_bar_wash_bounds() {
        assert_eq!(glass_washes(true, 0), (0.0, 0.0));
        assert_eq!(glass_washes(false, 0), (0.0, 0.0));

        let (dw50, dc50) = glass_washes(true, 50);
        assert!((dw50 - 0.18).abs() < 1e-6 && (dc50 - 0.22).abs() < 1e-6);
        let (lw50, lc50) = glass_washes(false, 50);
        assert!((lw50 - 0.20).abs() < 1e-6 && (lc50 - 0.35).abs() < 1e-6);

        let (dw100, dc100) = glass_washes(true, 100);
        assert!((dw100 - 0.40).abs() < 1e-6 && (dc100 - 0.45).abs() < 1e-6);
        let (lw100, lc100) = glass_washes(false, 100);
        assert!((lw100 - 0.30).abs() < 1e-6 && (lc100 - 0.50).abs() < 1e-6);

        // Values above 100 clamp cleanly to the 100 ceiling.
        assert_eq!(glass_washes(true, 255), glass_washes(true, 100));
        assert_eq!(glass_washes(false, 255), glass_washes(false, 100));

        assert!((glass_bar_wash(true, 0) - 0.40).abs() < 1e-6);
        assert!((glass_bar_wash(true, 50) - 0.55).abs() < 1e-6);
        assert!((glass_bar_wash(false, 100) - 0.70).abs() < 1e-6);
        assert!((glass_bar_wash(false, 255) - 0.70).abs() < 1e-6);
    }

    #[test]
    fn backend_kind_labels_are_non_empty() {
        for kind in [
            GlassBackendKind::MacOsLiquidGlass,
            GlassBackendKind::MacOsVibrancy,
            GlassBackendKind::WindowsDwmAcrylic,
            GlassBackendKind::WindowsCapture,
            GlassBackendKind::LinuxCompositor,
            GlassBackendKind::Solid,
        ] {
            assert!(!kind.label().is_empty());
        }
        assert_eq!(GlassWindowController::new().kind(), GlassBackendKind::Solid);
    }
}
