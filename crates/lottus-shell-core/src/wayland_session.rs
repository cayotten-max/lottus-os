//! Pure, deterministic `Wayland` NVIDIA + 4K HDR session environment generator and host detector.

use std::path::{Path, PathBuf};

use lottus_core::{DisplayInfo, HdrStatus};
use serde::{Deserialize, Serialize};

/// Target Rust `Wayland` compositor hosting the **`lottus-shell`** desktop session on Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompositorBackend {
    /// `niri` — mature Smithay-based scrollable-tiling Rust `Wayland` compositor with native VRR/HDR/NVIDIA support.
    #[default]
    Niri,
    /// `cosmic-comp` — mature Smithay-based Rust `Wayland` compositor from System76 COSMIC.
    CosmicComp,
    /// Clean standalone fallback when running inside an already-active `Wayland` session or Windows Dev preview.
    FallbackWayland,
}

impl CompositorBackend {
    /// Human-readable label shown in `lottus shell status` and Quick Settings.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Niri => "niri (Rust/Smithay Wayland)",
            Self::CosmicComp => "cosmic-comp (Rust/Smithay Wayland)",
            Self::FallbackWayland => "Fallback Wayland / Preview",
        }
    }

    /// Executable binary name probed on Linux `$PATH`.
    pub const fn binary_name(self) -> &'static str {
        match self {
            Self::Niri => "niri",
            Self::CosmicComp => "cosmic-comp",
            Self::FallbackWayland => "lottus-shell",
        }
    }
}

/// Complete deterministic `Wayland` session plan for NVIDIA RTX 3060 + 2 monitors + 4K HDR.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaylandSessionPlan {
    /// Selected Rust `Wayland` compositor backend.
    pub compositor: CompositorBackend,
    /// Ordered environment variables required for NVIDIA Explicit Sync + `Wayland` 4K HDR.
    pub env: Vec<(String, String)>,
    /// Configured multi-monitor output layout.
    pub displays: Vec<DisplayInfo>,
    /// Whether any configured output enables `HDR10` (`wp-color-management-v1`).
    pub hdr_enabled: bool,
    /// Peak configured refresh rate across monitors (typically `165` Hz).
    pub target_refresh_hz: u32,
}

impl WaylandSessionPlan {
    /// Looks up a generated environment variable by key.
    pub fn env_value(&self, key: &str) -> Option<&str> {
        self.env
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Renders `export KEY="VALUE"` lines suitable for shell session scripts or diagnostics.
    pub fn export_lines(&self) -> Vec<String> {
        self.env
            .iter()
            .map(|(k, v)| format!("export {k}=\"{v}\""))
            .collect()
    }
}

/// Generates the canonical NVIDIA + 4K HDR `Wayland` session environment plan.
pub fn build_wayland_session_plan(
    compositor: CompositorBackend,
    displays: &[DisplayInfo],
) -> WaylandSessionPlan {
    let hdr_enabled = displays
        .iter()
        .any(|d| matches!(d.hdr, HdrStatus::Enabled { .. }));
    let target_refresh_hz = displays
        .iter()
        .map(|d| d.refresh_rate_hz)
        .max()
        .unwrap_or(165);

    let env = vec![
        ("XDG_SESSION_TYPE".to_owned(), "wayland".to_owned()),
        ("XDG_CURRENT_DESKTOP".to_owned(), "Lottus".to_owned()),
        ("XDG_SESSION_DESKTOP".to_owned(), "lottus".to_owned()),
        ("GBM_BACKEND".to_owned(), "nvidia-drm".to_owned()),
        ("__GLX_VENDOR_LIBRARY_NAME".to_owned(), "nvidia".to_owned()),
        ("ENABLE_HDR_WSI".to_owned(), "1".to_owned()),
        ("DXVK_HDR".to_owned(), "1".to_owned()),
        ("WLR_RENDERER".to_owned(), "vulkan".to_owned()),
        ("ELECTRON_OZONE_PLATFORM_HINT".to_owned(), "auto".to_owned()),
        ("QT_QPA_PLATFORM".to_owned(), "wayland".to_owned()),
        ("MOZ_ENABLE_WAYLAND".to_owned(), "1".to_owned()),
    ];

    WaylandSessionPlan {
        compositor,
        env,
        displays: displays.to_vec(),
        hdr_enabled,
        target_refresh_hz,
    }
}

/// Live or probed status of the **`lottus-shell`** `Wayland` desktop session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaylandSessionStatus {
    /// Active OS identifier (`"linux"` or `"windows"`).
    pub platform_os: String,
    /// `true` when running inside a live Linux `Wayland` session socket.
    pub wayland_session_active: bool,
    /// Value of `WAYLAND_DISPLAY`, when present.
    pub wayland_display: Option<String>,
    /// Selected compositor backend (`niri`, `cosmic-comp`, or fallback).
    pub target_compositor: CompositorBackend,
    /// Detected compositor binaries installed on `$PATH`.
    pub detected_compositors: Vec<String>,
    /// `true` when the `lottus-shell` executable was found in system or workspace dirs.
    pub shell_binary_available: bool,
    /// Concise HDR + refresh summary (e.g., `4K HDR10 • 165Hz`).
    pub hdr_profile_label: String,
    /// Peak refresh rate across configured displays.
    pub target_refresh_hz: u32,
    /// Number of configured monitors.
    pub display_count: usize,
    /// Human-readable Portuguese diagnostic summary.
    pub note: String,
}

/// Probes `Wayland` session readiness, installed Rust compositors (`niri`, `cosmic-comp`),
/// and `lottus-shell` availability using injectable inputs (pure Rust, cross-platform testable).
pub fn probe_wayland_session_with_inputs(
    wayland_display: Option<&str>,
    xdg_runtime_dir: Option<&Path>,
    path_dirs: &[PathBuf],
    displays: &[DisplayInfo],
) -> WaylandSessionStatus {
    let wayland_display_clean = wayland_display
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let wayland_session_active = wayland_display_clean.as_deref().is_some_and(|disp| {
        let p = Path::new(disp);
        if p.is_absolute() {
            p.exists()
        } else {
            xdg_runtime_dir.is_some_and(|rt| rt.join(disp).exists())
        }
    });

    let mut detected_compositors = Vec::new();
    for candidate in [CompositorBackend::Niri, CompositorBackend::CosmicComp] {
        if path_dirs
            .iter()
            .any(|dir| dir.join(candidate.binary_name()).is_file())
        {
            detected_compositors.push(candidate.binary_name().to_owned());
        }
    }

    let target_compositor = if detected_compositors.iter().any(|c| c == "niri") {
        CompositorBackend::Niri
    } else if detected_compositors.iter().any(|c| c == "cosmic-comp") {
        CompositorBackend::CosmicComp
    } else {
        CompositorBackend::FallbackWayland
    };

    let shell_binary_available = path_dirs
        .iter()
        .any(|dir| dir.join("lottus-shell").is_file() || dir.join("lottus-shell.exe").is_file());

    let hdr_enabled = displays
        .iter()
        .any(|d| matches!(d.hdr, HdrStatus::Enabled { .. }));
    let target_refresh_hz = displays
        .iter()
        .map(|d| d.refresh_rate_hz)
        .max()
        .unwrap_or(165);
    let hdr_profile_label = if hdr_enabled {
        format!("4K HDR10 • {target_refresh_hz}Hz")
    } else {
        format!("SDR • {target_refresh_hz}Hz")
    };

    let note = if wayland_session_active {
        format!(
            "Sessão Wayland ativa ({}) • Compositor alvo: {}.",
            wayland_display_clean.as_deref().unwrap_or("wayland-0"),
            target_compositor.label()
        )
    } else if !detected_compositors.is_empty() {
        format!(
            "Compositor {} instalado e pronto para sessão Wayland 4K HDR (ambiente atual sem socket Wayland).",
            target_compositor.label()
        )
    } else {
        "Sem sessão Wayland ativa (pronto para niri/cosmic-comp no boot Linux ou prévia ao vivo no Windows)."
            .to_owned()
    };

    WaylandSessionStatus {
        platform_os: std::env::consts::OS.to_owned(),
        wayland_session_active,
        wayland_display: wayland_display_clean,
        target_compositor,
        detected_compositors,
        shell_binary_available,
        hdr_profile_label,
        target_refresh_hz,
        display_count: displays.len(),
        note,
    }
}

/// Probes the current host `Wayland` session status safely on both Windows Dev and Linux.
pub fn probe_host_wayland_session(displays: &[DisplayInfo]) -> WaylandSessionStatus {
    #[cfg(target_os = "linux")]
    {
        let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
        let xdg_runtime_dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        let path_dirs = crate::dock::default_binary_search_dirs();
        probe_wayland_session_with_inputs(
            wayland_display.as_deref(),
            xdg_runtime_dir.as_deref(),
            &path_dirs,
            displays,
        )
    }

    #[cfg(target_os = "windows")]
    {
        let hdr_enabled = displays
            .iter()
            .any(|d| matches!(d.hdr, HdrStatus::Enabled { .. }));
        let target_refresh_hz = displays
            .iter()
            .map(|d| d.refresh_rate_hz)
            .max()
            .unwrap_or(165);
        let dirs = crate::dock::default_binary_search_dirs();
        let shell_binary_available =
            crate::dock::resolve_binary_in_dirs("lottus-shell", &dirs).is_some();

        WaylandSessionStatus {
            platform_os: "windows".to_owned(),
            wayland_session_active: false,
            wayland_display: None,
            target_compositor: CompositorBackend::Niri,
            detected_compositors: Vec::new(),
            shell_binary_available,
            hdr_profile_label: if hdr_enabled {
                format!("4K HDR10 • {target_refresh_hz}Hz (Prévia Windows)")
            } else {
                format!("SDR • {target_refresh_hz}Hz (Prévia Windows)")
            },
            target_refresh_hz,
            display_count: displays.len(),
            note: "Modo Prévia Desktop Windows Dev (execução Wayland nativa via niri/lottus-session no Arch Linux)."
                .to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::workspace::MultiMonitorManager;

    #[test]
    fn wayland_session_plan_emits_all_nvidia_and_4k_hdr_env_vars() {
        let mgr = MultiMonitorManager::default_dual_monitor();
        let displays = mgr.displays();
        let plan = build_wayland_session_plan(CompositorBackend::Niri, &displays);

        assert!(plan.hdr_enabled);
        assert_eq!(plan.target_refresh_hz, 165);
        for (key, val) in [
            ("XDG_SESSION_TYPE", "wayland"),
            ("XDG_CURRENT_DESKTOP", "Lottus"),
            ("XDG_SESSION_DESKTOP", "lottus"),
            ("GBM_BACKEND", "nvidia-drm"),
            ("__GLX_VENDOR_LIBRARY_NAME", "nvidia"),
            ("ENABLE_HDR_WSI", "1"),
            ("DXVK_HDR", "1"),
            ("WLR_RENDERER", "vulkan"),
            ("ELECTRON_OZONE_PLATFORM_HINT", "auto"),
            ("QT_QPA_PLATFORM", "wayland"),
            ("MOZ_ENABLE_WAYLAND", "1"),
        ] {
            assert_eq!(
                plan.env_value(key),
                Some(val),
                "missing or mismatched Wayland env var {key}"
            );
        }
        assert!(
            plan.export_lines()
                .iter()
                .any(|l| l.contains("ENABLE_HDR_WSI=\"1\""))
        );
    }

    #[test]
    fn wayland_session_probe_detects_niri_socket_and_shell_binary() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "lottus-wayland-probe-{}-{nanos}",
            std::process::id()
        ));
        let runtime_dir = root.join("run");
        let bin_dir = root.join("bin");
        fs::create_dir_all(&runtime_dir).expect("runtime dir");
        fs::create_dir_all(&bin_dir).expect("bin dir");
        fs::write(runtime_dir.join("wayland-1"), "sock").expect("socket");
        fs::write(bin_dir.join("niri"), "#!/bin/sh\n").expect("niri");
        fs::write(bin_dir.join("lottus-shell"), "#!/bin/sh\n").expect("shell");

        let displays = MultiMonitorManager::default_dual_monitor().displays();
        let status = probe_wayland_session_with_inputs(
            Some("wayland-1"),
            Some(&runtime_dir),
            &[bin_dir],
            &displays,
        );
        assert!(status.wayland_session_active);
        assert_eq!(status.target_compositor, CompositorBackend::Niri);
        assert!(status.shell_binary_available);
        assert_eq!(status.display_count, 2);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn shipped_wayland_session_packaging_files_are_valid_and_rule4_clean() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let wayland_dir = repo_root.join("packaging").join("wayland");
        let systemd_dir = repo_root.join("packaging").join("systemd");

        let desktop = fs::read_to_string(wayland_dir.join("lottus.desktop"))
            .expect("read packaging/wayland/lottus.desktop");
        let session = fs::read_to_string(wayland_dir.join("lottus-session"))
            .expect("read packaging/wayland/lottus-session");
        let shell_launch = fs::read_to_string(wayland_dir.join("lottus-shell-launch"))
            .expect("read packaging/wayland/lottus-shell-launch");
        let kdl = fs::read_to_string(wayland_dir.join("lottus-compositor.kdl"))
            .expect("read packaging/wayland/lottus-compositor.kdl");
        let unit = fs::read_to_string(systemd_dir.join("lottus-shell.service"))
            .expect("read packaging/systemd/lottus-shell.service");
        assert!(wayland_dir.join("obsidian-lotus-wallpaper.png").is_file());

        assert!(desktop.contains("[Desktop Entry]"));
        assert!(desktop.contains("Name=LottusOS (Wayland 4K HDR)"));
        assert!(desktop.contains("Exec=/usr/bin/lottus-session"));
        assert!(desktop.contains("DesktopNames=Lottus"));

        for required_env in [
            "XDG_SESSION_TYPE=wayland",
            "XDG_CURRENT_DESKTOP=Lottus",
            "XDG_SESSION_DESKTOP=lottus",
            "GBM_BACKEND=nvidia-drm",
            "__GLX_VENDOR_LIBRARY_NAME=nvidia",
            "ENABLE_HDR_WSI=1",
            "DXVK_HDR=1",
            "ELECTRON_OZONE_PLATFORM_HINT=auto",
            "QT_QPA_PLATFORM=wayland",
            "MOZ_ENABLE_WAYLAND=1",
            "/tmp/lottus-session.log",
            "niri validate",
            "lottusd-user.service",
            "lottus-shell",
        ] {
            assert!(
                session.contains(required_env),
                "packaging/wayland/lottus-session missing `{required_env}`"
            );
        }

        assert!(shell_launch.contains("/tmp/lottus-shell.log"));
        assert!(shell_launch.contains("ICED_BACKEND=tiny-skia"));
        assert!(shell_launch.contains("foot"));
        assert!(!shell_launch.contains('\r'));

        assert!(kdl.contains("output \"DP-1\""));
        assert!(kdl.contains("output \"HDMI-A-1\""));
        assert!(kdl.contains("background-color \"#0B0714\""));
        assert!(kdl.contains("backdrop-color \"#0B0714\""));
        assert!(kdl.contains("swaybg"));
        assert!(kdl.contains("Mod+Return { spawn \"foot\"; }"));
        assert!(kdl.contains("Mod+T { spawn \"foot\"; }"));
        assert!(kdl.contains("#9D4EDD"));
        assert!(kdl.contains("lottus-shell-launch"));

        assert!(unit.contains("PartOf=graphical-session.target"));
        assert!(unit.contains("ExecStart=/usr/bin/lottus-shell"));

        // Rule 4 audit: ZERO gpu-unlock references inside Wayland packaging.
        for (name, content) in [
            ("lottus.desktop", &desktop),
            ("lottus-session", &session),
            ("lottus-shell-launch", &shell_launch),
            ("lottus-compositor.kdl", &kdl),
            ("lottus-shell.service", &unit),
        ] {
            assert!(!content.contains('\r'), "CRLF found in {name}");
            let lower = content.to_ascii_lowercase();
            assert!(
                !lower.contains("gpu-unlock") && !lower.contains("gpu_unlock"),
                "Rule 4 violation in {name}"
            );
        }
    }
}
