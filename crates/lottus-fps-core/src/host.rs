//! OS-isolated overlay host backends (`WindowsPreviewOverlay` vs `LinuxWaylandOverlay`),
//! `Khronos` `Vulkan` implicit layer manifest validation, and deterministic Linux/Vulkan
//! environment planning for **`LottusGame Center`**.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::config::{OverlayConfig, OverlayLayout};
use crate::error::{FpsError, FpsResult};

/// Canonical `Khronos` `Vulkan` implicit layer name exported by `LottusFPS`.
pub const LOTTUS_FPS_VK_LAYER_NAME: &str = "VK_LAYER_LOTTUS_fps";

/// Canonical `Vulkan` implicit layer manifest filename shipped in `packaging/vulkan/`.
pub const LOTTUS_FPS_VK_LAYER_FILENAME: &str = "lottus_fps_layer.json";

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

/// Typed representation of a `Khronos` `Vulkan` implicit layer JSON manifest (`lottus_fps_layer.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VulkanLayerManifest {
    /// `Khronos` manifest schema version (e.g. `"1.1.2"`).
    pub file_format_version: String,
    /// Layer metadata block.
    pub layer: VulkanLayerDescriptor,
}

/// Inner `layer` object of a `Khronos` `Vulkan` layer manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VulkanLayerDescriptor {
    /// Layer name (`VK_LAYER_LOTTUS_fps`).
    pub name: String,
    /// Layer scope (`"GLOBAL"`).
    #[serde(rename = "type")]
    pub layer_type: String,
    /// Shared library path loaded by the `Vulkan` loader.
    pub library_path: String,
    /// Target `Vulkan` API version (e.g. `"1.3.290"`).
    pub api_version: String,
    /// Layer implementation revision.
    pub implementation_version: String,
    /// Human-readable description.
    pub description: String,
    /// Environment variable(s) enabling this implicit layer.
    #[serde(default)]
    pub enable_environment: BTreeMap<String, String>,
    /// Environment variable(s) disabling this implicit layer.
    #[serde(default)]
    pub disable_environment: BTreeMap<String, String>,
}

/// Validates a `Khronos` `Vulkan` layer manifest JSON payload for `VK_LAYER_LOTTUS_fps`.
pub fn validate_vulkan_layer_manifest_json(raw: &str) -> FpsResult<VulkanLayerManifest> {
    let manifest: VulkanLayerManifest =
        serde_json::from_str(raw).map_err(|err| FpsError::InvalidConfig(err.to_string()))?;

    if manifest.file_format_version.trim().is_empty() {
        return Err(FpsError::InvalidConfig(
            "file_format_version cannot be empty".to_owned(),
        ));
    }
    if manifest.layer.name != LOTTUS_FPS_VK_LAYER_NAME {
        return Err(FpsError::InvalidConfig(format!(
            "unexpected Vulkan layer name '{}', expected '{LOTTUS_FPS_VK_LAYER_NAME}'",
            manifest.layer.name
        )));
    }
    if manifest.layer.library_path.trim().is_empty() || manifest.layer.api_version.trim().is_empty()
    {
        return Err(FpsError::InvalidConfig(
            "Vulkan layer library_path and api_version must be non-empty".to_owned(),
        ));
    }
    if manifest
        .layer
        .enable_environment
        .get("ENABLE_VK_LAYER_LOTTUS_FPS")
        .map(String::as_str)
        != Some("1")
    {
        return Err(FpsError::InvalidConfig(
            "Vulkan layer manifest must set enable_environment.ENABLE_VK_LAYER_LOTTUS_FPS = \"1\""
                .to_owned(),
        ));
    }

    Ok(manifest)
}

/// Active Linux overlay delivery mode resolved from `Wayland` and `Vulkan` environment probes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinuxOverlayMode {
    /// Both `Wayland` session socket and `VK_LAYER_LOTTUS_fps` manifest are present.
    WaylandAndVulkanLayer,
    /// `Wayland` session is active, while native `VK_LAYER_LOTTUS_fps` is pending (using `MangoHud` or `wlr-layer-shell` fallback).
    WaylandFallback,
    /// Valid `VK_LAYER_LOTTUS_fps` manifest found without an active `Wayland` display socket.
    VulkanLayerOnly,
    /// Headless environment (e.g., Arch Linux CI container) — graceful non-panicking fallback.
    HeadlessFallback,
}

impl LinuxOverlayMode {
    /// Concise human-readable description.
    pub const fn label(self) -> &'static str {
        match self {
            Self::WaylandAndVulkanLayer => "Wayland wlr-layer-shell + VK_LAYER_LOTTUS_fps",
            Self::WaylandFallback => "Wayland wlr-layer-shell (Fallback Compatível)",
            Self::VulkanLayerOnly => "VK_LAYER_LOTTUS_fps (Sem Sessão Wayland)",
            Self::HeadlessFallback => "Fallback Headless (Sem Wayland/Layer)",
        }
    }
}

/// Probed Linux `Wayland` + `Vulkan` overlay environment used by `LinuxWaylandOverlay`
/// and **`LottusGame Center`** fallback planning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinuxOverlayEnvironment {
    /// Value of `WAYLAND_DISPLAY`, when present.
    pub wayland_display: Option<String>,
    /// Value of `XDG_RUNTIME_DIR`, when present.
    pub xdg_runtime_dir: Option<PathBuf>,
    /// `true` when the `Wayland` socket path actually exists on disk.
    pub wayland_socket_present: bool,
    /// Detected path to `lottus_fps_layer.json`, if installed.
    pub vulkan_layer_manifest: Option<PathBuf>,
    /// `true` when `lottus_fps_layer.json` parsed and passed `Khronos` schema validation.
    pub vulkan_layer_valid: bool,
    /// `true` when `mangohud` is available on `$PATH` as an optional fallback HUD.
    pub mangohud_fallback_available: bool,
    /// Resolved delivery mode.
    pub mode: LinuxOverlayMode,
    /// Actionable Portuguese diagnostic note.
    pub diagnostic_note: String,
}

/// Probes `Wayland` session variables, `lottus_fps_layer.json`, and `MangoHud` fallback
/// using explicit injectable inputs (100% pure Rust, deterministic on Windows and Linux).
pub fn detect_linux_overlay_env_with_inputs(
    wayland_display: Option<&str>,
    xdg_runtime_dir: Option<&Path>,
    layer_search_dirs: &[PathBuf],
    path_dirs: &[PathBuf],
) -> LinuxOverlayEnvironment {
    let wayland_display_clean = wayland_display
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let wayland_socket_present = wayland_display_clean.as_deref().is_some_and(|disp| {
        let disp_path = Path::new(disp);
        if disp_path.is_absolute() {
            disp_path.exists()
        } else {
            xdg_runtime_dir.is_some_and(|rt| rt.join(disp).exists())
        }
    });

    let (vulkan_layer_manifest, vulkan_layer_valid) = find_valid_layer_manifest(layer_search_dirs);
    let mangohud_fallback_available = path_dirs.iter().any(|dir| dir.join("mangohud").is_file());

    let mode = match (wayland_socket_present, vulkan_layer_valid) {
        (true, true) => LinuxOverlayMode::WaylandAndVulkanLayer,
        (true, false) => LinuxOverlayMode::WaylandFallback,
        (false, true) => LinuxOverlayMode::VulkanLayerOnly,
        (false, false) => LinuxOverlayMode::HeadlessFallback,
    };

    let diagnostic_note = match mode {
        LinuxOverlayMode::WaylandAndVulkanLayer => format!(
            "Wayland ({}) e manifesto VK_LAYER_LOTTUS_fps prontos.",
            wayland_display_clean.as_deref().unwrap_or("wayland-0")
        ),
        LinuxOverlayMode::WaylandFallback => {
            if mangohud_fallback_available {
                "Sessão Wayland ativa; VK_LAYER_LOTTUS_fps ausente — fallback MangoHud pronto para LottusGame Center.".to_owned()
            } else {
                "Sessão Wayland ativa; manifesto VK_LAYER_LOTTUS_fps pendente (pronto para Fase 5)."
                    .to_owned()
            }
        }
        LinuxOverlayMode::VulkanLayerOnly => {
            "Manifesto VK_LAYER_LOTTUS_fps válido detectado (ambiente sem sessão Wayland ativa)."
                .to_owned()
        }
        LinuxOverlayMode::HeadlessFallback => {
            if mangohud_fallback_available {
                "Ambiente headless sem Wayland; fallback MangoHud disponível no PATH.".to_owned()
            } else {
                "Ambiente headless sem Wayland nem VK_LAYER_LOTTUS_fps (fallback silencioso seguro)."
                    .to_owned()
            }
        }
    };

    LinuxOverlayEnvironment {
        wayland_display: wayland_display_clean,
        xdg_runtime_dir: xdg_runtime_dir.map(Path::to_path_buf),
        wayland_socket_present,
        vulkan_layer_manifest,
        vulkan_layer_valid,
        mangohud_fallback_available,
        mode,
        diagnostic_note,
    }
}

/// Probes the current host environment for Linux `Wayland` + `VK_LAYER_LOTTUS_fps` readiness.
pub fn detect_linux_overlay_env() -> LinuxOverlayEnvironment {
    let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
    let xdg_runtime_dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    let path_dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|raw| std::env::split_paths(&raw).collect())
        .unwrap_or_default();

    let mut layer_dirs = vec![
        PathBuf::from("/usr/share/vulkan/implicit_layer.d"),
        PathBuf::from("/etc/vulkan/implicit_layer.d"),
        PathBuf::from("packaging/vulkan"),
    ];
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        layer_dirs.insert(0, home.join(".local/share/vulkan/implicit_layer.d"));
    }

    detect_linux_overlay_env_with_inputs(
        wayland_display.as_deref(),
        xdg_runtime_dir.as_deref(),
        &layer_dirs,
        &path_dirs,
    )
}

fn find_valid_layer_manifest(search_dirs: &[PathBuf]) -> (Option<PathBuf>, bool) {
    for dir in search_dirs {
        let candidate = dir.join(LOTTUS_FPS_VK_LAYER_FILENAME);
        if !candidate.is_file() {
            continue;
        }
        let valid = std::fs::read_to_string(&candidate)
            .is_ok_and(|raw| validate_vulkan_layer_manifest_json(&raw).is_ok());
        return (Some(candidate), valid);
    }
    (None, false)
}

/// Deterministic environment and `Vulkan`/`Wayland` layer launch plan compatible with
/// `lottus-games-core` (`LOTTUS_FPS_OVERLAY=1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayRuntimePlan {
    /// Target layer / compositor stack description.
    pub layer_stack: String,
    /// Ordered environment variable pairs (`KEY`, `VALUE`).
    pub env: Vec<(String, String)>,
    /// Default configuration file path read by the Linux `Vulkan`/`Wayland` layer.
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

/// Generates a validated Linux/`Wayland` + `Vulkan` implicit layer environment plan from [`OverlayConfig`].
///
/// Always includes `LOTTUS_FPS_OVERLAY=1` so **`LottusGame Center`** can pass these variables
/// straight into `umu-launcher` without duplicating configuration schemas.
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

/// Generates a game-ready overlay environment plan enriched with live [`LinuxOverlayEnvironment`]
/// detection (adding `VK_LAYER_PATH` when a custom manifest dir is found, or `MANGOHUD=1` fallback
/// when requested on Linux without `VK_LAYER_LOTTUS_fps` installed yet).
pub fn build_game_overlay_env_plan(
    config: &OverlayConfig,
    env: &LinuxOverlayEnvironment,
) -> FpsResult<OverlayRuntimePlan> {
    let mut plan = build_overlay_env_plan(config)?;
    env.mode.label().clone_into(&mut plan.layer_stack);

    if env.vulkan_layer_valid {
        if let Some(parent) = env
            .vulkan_layer_manifest
            .as_deref()
            .and_then(Path::parent)
            .filter(|dir| {
                *dir != Path::new("/usr/share/vulkan/implicit_layer.d")
                    && *dir != Path::new("/etc/vulkan/implicit_layer.d")
            })
        {
            plan.env.push((
                "VK_LAYER_PATH".to_owned(),
                parent.to_string_lossy().into_owned(),
            ));
        }
    } else if env.mangohud_fallback_available {
        plan.env
            .push(("LOTTUS_FPS_FALLBACK".to_owned(), "mangohud".to_owned()));
        plan.env.push(("MANGOHUD".to_owned(), "1".to_owned()));
    } else {
        plan.env
            .push(("LOTTUS_FPS_FALLBACK".to_owned(), "headless".to_owned()));
    }

    Ok(plan)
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

/// Linux `Wayland` + `VK_LAYER_LOTTUS_fps` overlay host with live session detection and safe fallback.
#[cfg(target_os = "linux")]
#[derive(Debug)]
pub struct LinuxWaylandOverlay {
    env: LinuxOverlayEnvironment,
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
    /// Creates a [`LinuxWaylandOverlay`] probing the live `Wayland` session and `VK_LAYER_LOTTUS_fps`.
    pub fn new() -> Self {
        Self::from_env(detect_linux_overlay_env())
    }

    /// Creates a [`LinuxWaylandOverlay`] from a pre-probed [`LinuxOverlayEnvironment`].
    pub fn from_env(env: LinuxOverlayEnvironment) -> Self {
        let status = OverlayHostStatus {
            backend_label: "Linux Wayland Overlay (wlr-layer-shell + VK_LAYER_LOTTUS_fps)",
            mode: OverlayWindowMode::StudioPreview,
            always_on_top: true,
            input_passthrough_supported: env.wayland_socket_present,
            note: env.diagnostic_note.clone(),
        };
        Self {
            env,
            state: Mutex::new(status),
        }
    }

    /// Returns the probed [`LinuxOverlayEnvironment`] snapshot.
    pub const fn environment(&self) -> &LinuxOverlayEnvironment {
        &self.env
    }
}

#[cfg(target_os = "linux")]
impl OverlayHostBackend for LinuxWaylandOverlay {
    fn backend_label(&self) -> &'static str {
        "Linux Wayland Overlay (wlr-layer-shell + VK_LAYER_LOTTUS_fps)"
    }

    fn status(&self) -> OverlayHostStatus {
        self.state.lock().map_or_else(
            |_| OverlayHostStatus {
                backend_label: self.backend_label(),
                mode: OverlayWindowMode::StudioPreview,
                always_on_top: true,
                input_passthrough_supported: self.env.wayland_socket_present,
                note: self.env.diagnostic_note.clone(),
            },
            |guard| guard.clone(),
        )
    }

    fn apply_config(&self, config: &OverlayConfig) -> FpsResult<OverlayRuntimePlan> {
        let plan = build_game_overlay_env_plan(config, &self.env)?;
        if let Ok(mut guard) = self.state.lock() {
            guard.note = format!(
                "{} • Preset {} ({}) aplicado.",
                self.env.mode.label(),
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
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::config::{OverlayCorner, OverlayThemeStyle};

    const SHIPPED_VULKAN_MANIFEST: &str =
        include_str!("../../../packaging/vulkan/lottus_fps_layer.json");

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!(
            "lottus-fps-host-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn shipped_vulkan_layer_manifest_json_is_valid_khronos_descriptor() {
        let manifest = validate_vulkan_layer_manifest_json(SHIPPED_VULKAN_MANIFEST)
            .expect("packaging/vulkan/lottus_fps_layer.json must be valid");
        assert_eq!(manifest.file_format_version, "1.1.2");
        assert_eq!(manifest.layer.name, LOTTUS_FPS_VK_LAYER_NAME);
        assert_eq!(manifest.layer.layer_type, "GLOBAL");
        assert_eq!(
            manifest
                .layer
                .enable_environment
                .get("ENABLE_VK_LAYER_LOTTUS_FPS")
                .map(String::as_str),
            Some("1")
        );
        assert_eq!(
            manifest
                .layer
                .disable_environment
                .get("DISABLE_VK_LAYER_LOTTUS_FPS")
                .map(String::as_str),
            Some("1")
        );
    }

    #[test]
    fn linux_overlay_probe_detects_wayland_vulkan_layer_and_mangohud_fallback() {
        let root = unique_temp_dir("probe");
        let runtime_dir = root.join("run-user-1000");
        let layer_dir = root.join("vulkan/implicit_layer.d");
        let bin_dir = root.join("bin");
        fs::create_dir_all(&runtime_dir).expect("runtime dir");
        fs::create_dir_all(&layer_dir).expect("layer dir");
        fs::create_dir_all(&bin_dir).expect("bin dir");

        fs::write(runtime_dir.join("wayland-0"), "sock").expect("wayland socket");
        fs::write(
            layer_dir.join(LOTTUS_FPS_VK_LAYER_FILENAME),
            SHIPPED_VULKAN_MANIFEST,
        )
        .expect("manifest copy");

        let full_env = detect_linux_overlay_env_with_inputs(
            Some("wayland-0"),
            Some(&runtime_dir),
            std::slice::from_ref(&layer_dir),
            std::slice::from_ref(&bin_dir),
        );
        assert!(full_env.wayland_socket_present);
        assert!(full_env.vulkan_layer_valid);
        assert_eq!(full_env.mode, LinuxOverlayMode::WaylandAndVulkanLayer);

        let cfg = OverlayConfig::default();
        let full_plan = build_game_overlay_env_plan(&cfg, &full_env).expect("full plan");
        assert!(full_plan.env_value("VK_LAYER_PATH").is_some());
        assert_eq!(full_plan.env_value("MANGOHUD"), None);

        // Missing Vulkan layer + MangoHud present -> clean compatible fallback.
        fs::write(bin_dir.join("mangohud"), "#!/bin/sh\n").expect("mangohud");
        let fallback_env = detect_linux_overlay_env_with_inputs(
            Some("wayland-0"),
            Some(&runtime_dir),
            &[root.join("missing-layers")],
            &[bin_dir],
        );
        assert!(fallback_env.wayland_socket_present);
        assert!(!fallback_env.vulkan_layer_valid);
        assert!(fallback_env.mangohud_fallback_available);
        assert_eq!(fallback_env.mode, LinuxOverlayMode::WaylandFallback);

        let fallback_plan =
            build_game_overlay_env_plan(&cfg, &fallback_env).expect("fallback plan");
        assert_eq!(
            fallback_plan.env_value("LOTTUS_FPS_FALLBACK"),
            Some("mangohud")
        );
        assert_eq!(fallback_plan.env_value("MANGOHUD"), Some("1"));

        let _ = fs::remove_dir_all(&root);
    }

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
