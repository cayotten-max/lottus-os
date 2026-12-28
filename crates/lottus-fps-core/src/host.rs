//! OS-isolated overlay host backends (`WindowsPreviewOverlay` vs `LinuxWaylandOverlay`)
//! and deterministic Linux/Vulkan layer environment generator for `LottusGame Center`.

use std::sync::Mutex;

use crate::config::{OverlayConfig, OverlayLayout};
use crate::error::{FpsError, FpsResult};

/// Active preview / overlay presentation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlayWindowMode {
    /// Full studio configurator + live preview stage.
    #[default]
    StudioPreview,
    /// Minimal compact floating HUD preview window without configuration chrome.
    CompactHud,
}

impl OverlayWindowMode {
    /// Returns the toggled presentation mode.
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::StudioPreview => Self::CompactHud,
            Self::CompactHud => Self::StudioPreview,
        }
    }

    /// Returns `true` when running in compact HUD-only mode.
    pub const fn is_compact(self) -> bool {
        matches!(self, Self::CompactHud)
    }
}

/// Deterministic environment and Vulkan/Wayland layer launch plan compatible with
/// `lottus-games-core` (`LOTTUS_FPS_OVERLAY=1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayRuntimePlan {
    /// Target layer / compositor stack description.
    pub layer_stack: String,
    /// Ordered environment variable pairs (`KEY`, `VALUE`).
    pub env: Vec<(String, String)>,
    /// Default configuration file path read by the Linux Vulkan/Wayland layer.
    pub config_path_hint: String,
}

impl OverlayRuntimePlan {
    /// Looks up an environment variable value by key.
    pub fn env_value(&self, key: &str) -> Option<&str> {
        self.env
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Formats a clean POSIX shell prefix ready to prepend to `umu-run` or any game binary.
    pub fn shell_env_prefix(&self) -> String {
        self.env
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Generates a validated Linux/Wayland + Vulkan implicit layer environment plan from [`OverlayConfig`].
///
/// Always includes `LOTTUS_FPS_OVERLAY=1` so `LottusGame Center` can pass these variables
/// straight into `umu-launcher` in Stage 4.3 without duplicating configuration schemas.
pub fn build_overlay_env_plan(config: &OverlayConfig) -> FpsResult<OverlayRuntimePlan> {
    config.validate()?;

    let env = vec![
        ("LOTTUS_FPS_OVERLAY".to_owned(), "1".to_owned()),
        ("ENABLE_VK_LAYER_LOTTUS_FPS".to_owned(), "1".to_owned()),
        (
            "LOTTUS_FPS_PRESET".to_owned(),
            config.layout.env_key().to_owned(),
        ),
        (
            "LOTTUS_FPS_STYLE".to_owned(),
            config.style.env_key().to_owned(),
        ),
        (
            "LOTTUS_FPS_CORNER".to_owned(),
            config.corner.env_key().to_owned(),
        ),
        (
            "LOTTUS_FPS_OPACITY".to_owned(),
            format!("{:.2}", config.opacity),
        ),
        (
            "LOTTUS_FPS_SCALE".to_owned(),
            format!("{:.2}", config.scale),
        ),
        (
            "LOTTUS_FPS_METRICS".to_owned(),
            config.metrics.to_env_list(),
        ),
        (
            "LOTTUS_FPS_CONFIG".to_owned(),
            "$HOME/.config/lottus/lottus-fps.json".to_owned(),
        ),
    ];

    Ok(OverlayRuntimePlan {
        layer_stack: "Wayland wlr-layer-shell-v1 + VK_LAYER_LOTTUS_fps".to_owned(),
        env,
        config_path_hint: "~/.config/lottus/lottus-fps.json".to_owned(),
    })
}

/// Snapshot describing the active OS overlay host status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayHostStatus {
    /// Platform backend label.
    pub backend_label: &'static str,
    /// Active presentation mode (`StudioPreview` vs `CompactHud`).
    pub mode: OverlayWindowMode,
    /// Whether floating always-on-top preview is requested for compact mode.
    pub always_on_top: bool,
    /// Whether OS-level input passthrough is supported by this backend.
    pub input_passthrough_supported: bool,
    /// Concise runtime status note.
    pub note: String,
}

/// OS-isolated overlay host contract (`WindowsPreviewOverlay` vs `LinuxWaylandOverlay`).
pub trait OverlayHostBackend: Send + Sync {
    /// Human-readable backend identifier.
    fn backend_label(&self) -> &'static str;

    /// Returns the current host overlay status snapshot.
    fn status(&self) -> OverlayHostStatus;

    /// Validates and applies `config`, returning the generated runtime/layer plan.
    fn apply_config(&self, config: &OverlayConfig) -> FpsResult<OverlayRuntimePlan>;

    /// Switches between full studio preview and compact floating HUD mode.
    fn set_window_mode(&self, mode: OverlayWindowMode) -> FpsResult<OverlayHostStatus>;

    /// Computes recommended compact HUD window dimensions (`width`, `height`) for `config`.
    fn recommended_compact_size(&self, config: &OverlayConfig) -> (f32, f32) {
        let scale = config.scale.clamp(0.75, 1.50);
        let (base_w, base_h) = match config.layout {
            OverlayLayout::CompactPill => (280.0, 96.0),
            OverlayLayout::HorizontalBar => (760.0, 92.0),
            OverlayLayout::Standard => (360.0, 230.0),
            OverlayLayout::FullTelemetry => (420.0, 355.0),
        };
        ((base_w * scale).round(), (base_h * scale).round())
    }
}

/// Instantiates the platform-native [`OverlayHostBackend`].
pub fn default_overlay_host() -> Box<dyn OverlayHostBackend> {
    #[cfg(target_os = "windows")]
    {
        Box::new(WindowsPreviewOverlay::new())
    }

    #[cfg(target_os = "linux")]
    {
        Box::new(LinuxWaylandOverlay::new())
    }
}

/// Windows development overlay host controlling the live floating/compact preview window.
#[cfg(target_os = "windows")]
#[derive(Debug)]
pub struct WindowsPreviewOverlay {
    state: Mutex<OverlayHostStatus>,
}

#[cfg(target_os = "windows")]
impl Default for WindowsPreviewOverlay {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "windows")]
impl WindowsPreviewOverlay {
    /// Creates a new Windows floating preview overlay host in [`OverlayWindowMode::StudioPreview`].
    pub fn new() -> Self {
        Self {
            state: Mutex::new(OverlayHostStatus {
                backend_label: "Windows Preview Overlay (iced/wgpu)",
                mode: OverlayWindowMode::StudioPreview,
                always_on_top: false,
                input_passthrough_supported: false,
                note: "Prévia ao vivo ativa no Windows • Pressione O para Modo HUD Compacto."
                    .to_owned(),
            }),
        }
    }
}

#[cfg(target_os = "windows")]
impl OverlayHostBackend for WindowsPreviewOverlay {
    fn backend_label(&self) -> &'static str {
        "Windows Preview Overlay (iced/wgpu)"
    }

    fn status(&self) -> OverlayHostStatus {
        self.state.lock().map_or_else(
            |_| OverlayHostStatus {
                backend_label: self.backend_label(),
                mode: OverlayWindowMode::StudioPreview,
                always_on_top: false,
                input_passthrough_supported: false,
                note: "Estado padrão restaurado.".to_owned(),
            },
            |guard| guard.clone(),
        )
    }

    fn apply_config(&self, config: &OverlayConfig) -> FpsResult<OverlayRuntimePlan> {
        let plan = build_overlay_env_plan(config)?;
        if let Ok(mut guard) = self.state.lock() {
            guard.note = format!(
                "Preset {} ({}) aplicado em {}.",
                config.layout.label(),
                config.style.label(),
                config.corner.label()
            );
        }
        Ok(plan)
    }

    fn set_window_mode(&self, mode: OverlayWindowMode) -> FpsResult<OverlayHostStatus> {
        let mut guard = self.state.lock().map_err(|_| FpsError::Backend {
            backend: "windows-preview-overlay",
            message: "host status lock poisoned".to_owned(),
        })?;
        guard.mode = mode;
        guard.always_on_top = mode.is_compact();
        guard.note = match mode {
            OverlayWindowMode::StudioPreview => {
                "Modo Estúdio completo ativo (O para HUD Compacto).".to_owned()
            }
            OverlayWindowMode::CompactHud => {
                "Modo HUD Compacto flutuante ativo (O ou Esc para voltar).".to_owned()
            }
        };
        Ok(guard.clone())
    }
}

/// Linux production overlay host stub ready for `wlr-layer-shell` + `VK_LAYER_LOTTUS_fps` in Phase 4/5.
#[cfg(target_os = "linux")]
#[derive(Debug)]
pub struct LinuxWaylandOverlay {
    state: Mutex<OverlayHostStatus>,
}

#[cfg(target_os = "linux")]
impl Default for LinuxWaylandOverlay {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "linux")]
impl LinuxWaylandOverlay {
    /// Creates the Linux Wayland overlay stub ready for `wlr-layer-shell` integration.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(OverlayHostStatus {
                backend_label: "Linux Wayland Overlay (wlr-layer-shell Stub Fase 4/5)",
                mode: OverlayWindowMode::StudioPreview,
                always_on_top: true,
                input_passthrough_supported: true,
                note: "Stub wlr-layer-shell + VK_LAYER_LOTTUS_fps pronto para Fase 4/5.".to_owned(),
            }),
        }
    }
}

#[cfg(target_os = "linux")]
impl OverlayHostBackend for LinuxWaylandOverlay {
    fn backend_label(&self) -> &'static str {
        "Linux Wayland Overlay (wlr-layer-shell Stub Fase 4/5)"
    }

    fn status(&self) -> OverlayHostStatus {
        self.state.lock().map_or_else(
            |_| OverlayHostStatus {
                backend_label: self.backend_label(),
                mode: OverlayWindowMode::StudioPreview,
                always_on_top: true,
                input_passthrough_supported: true,
                note: "Stub Linux Wayland Overlay.".to_owned(),
            },
            |guard| guard.clone(),
        )
    }

    fn apply_config(&self, config: &OverlayConfig) -> FpsResult<OverlayRuntimePlan> {
        let plan = build_overlay_env_plan(config)?;
        if let Ok(mut guard) = self.state.lock() {
            guard.note = format!(
                "Plano Linux gerado ({}, {}) — camada real ativa na Fase 4/5.",
                config.layout.env_key(),
                config.corner.env_key()
            );
        }
        Ok(plan)
    }

    fn set_window_mode(&self, mode: OverlayWindowMode) -> FpsResult<OverlayHostStatus> {
        let mut guard = self.state.lock().map_err(|_| FpsError::Backend {
            backend: "linux-wayland-overlay",
            message: "host status lock poisoned".to_owned(),
        })?;
        guard.mode = mode;
        guard.always_on_top = true;
        Ok(guard.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{OverlayCorner, OverlayThemeStyle};

    #[test]
    fn linux_overlay_env_plan_matches_lottus_game_center_contract() {
        let mut cfg = OverlayConfig::from_preset(OverlayLayout::FullTelemetry);
        cfg.style = OverlayThemeStyle::PurpleObsidianGlass;
        cfg.corner = OverlayCorner::TopRight;
        cfg.opacity = 0.82;
        cfg.scale = 1.10;

        let plan = build_overlay_env_plan(&cfg).expect("env plan generation must succeed");
        assert_eq!(plan.env_value("LOTTUS_FPS_OVERLAY"), Some("1"));
        assert_eq!(plan.env_value("ENABLE_VK_LAYER_LOTTUS_FPS"), Some("1"));
        assert_eq!(plan.env_value("LOTTUS_FPS_PRESET"), Some("full"));
        assert_eq!(plan.env_value("LOTTUS_FPS_STYLE"), Some("obsidian"));
        assert_eq!(plan.env_value("LOTTUS_FPS_CORNER"), Some("top-right"));
        assert_eq!(plan.env_value("LOTTUS_FPS_OPACITY"), Some("0.82"));
        assert_eq!(plan.env_value("LOTTUS_FPS_SCALE"), Some("1.10"));
        assert!(
            plan.env_value("LOTTUS_FPS_METRICS")
                .is_some_and(|m| m.contains("fps") && m.contains("graph") && m.contains("vram"))
        );
        assert!(plan.shell_env_prefix().contains("LOTTUS_FPS_OVERLAY=1"));
        assert!(plan.layer_stack.contains("wlr-layer-shell"));
    }

    #[test]
    fn default_overlay_host_switches_modes_and_computes_compact_sizes() {
        let host = default_overlay_host();
        let cfg = OverlayConfig::from_preset(OverlayLayout::CompactPill);
        let plan = host
            .apply_config(&cfg)
            .expect("host must accept valid config");
        assert_eq!(plan.env_value("LOTTUS_FPS_PRESET"), Some("compact"));

        let compact = host
            .set_window_mode(OverlayWindowMode::CompactHud)
            .expect("switching to compact HUD must succeed");
        assert_eq!(compact.mode, OverlayWindowMode::CompactHud);
        assert!(compact.always_on_top);

        let (w, h) = host.recommended_compact_size(&cfg);
        assert!(w >= 200.0 && h >= 70.0);

        let restored = host
            .set_window_mode(OverlayWindowMode::StudioPreview)
            .expect("restoring studio mode must succeed");
        assert_eq!(restored.mode, OverlayWindowMode::StudioPreview);
    }
}
