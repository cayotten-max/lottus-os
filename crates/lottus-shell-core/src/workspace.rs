//! Independent 2-monitor & workspace management with 4K HDR10, VRR, and fractional scaling
//! built directly on top of `lottus-core` and `lottus-control-core`.

use lottus_control_core::{DisplayController, DisplayPreset};
use lottus_core::{ColorSpace, DisplayInfo, HdrStatus, SyncFeatures};
use serde::{Deserialize, Serialize};

/// Virtual or tracked application window living inside a monitor workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualWindow {
    /// Unique monotonically increasing window identifier.
    pub id: u64,
    /// Owning application slug (e.g., `lottus-games`, `lottus-files`).
    pub app_id: String,
    /// Window title bar caption.
    pub title: String,
    /// Whether this window holds input focus in its workspace.
    pub focused: bool,
    /// Accent RGB color for the glass titlebar tint.
    pub accent_rgb: [u8; 3],
    /// Concise runtime capability badge (`165Hz • wgpu`, `4K HDR`, `NVML Real`, etc.).
    pub status_tag: String,
}

/// Named desktop workspace belonging to a single physical monitor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopWorkspace {
    /// 1-based display index (`1..=4`).
    pub index: usize,
    /// Human-readable workspace label.
    pub name: String,
    /// Windows placed on this workspace.
    pub windows: Vec<VirtualWindow>,
}

/// Per-monitor display parameters plus its independent set of workspaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorWorkspaceState {
    /// Physical or simulated output configuration (`DisplayInfo`).
    pub display: DisplayInfo,
    /// 0-based active workspace index on this monitor.
    pub active_workspace: usize,
    /// Independent workspaces owned by this monitor.
    pub workspaces: Vec<DesktopWorkspace>,
}

impl MonitorWorkspaceState {
    /// Returns the currently active [`DesktopWorkspace`] on this monitor.
    pub fn current_workspace(&self) -> Option<&DesktopWorkspace> {
        self.workspaces.get(self.active_workspace)
    }

    /// Returns a mutable reference to the currently active [`DesktopWorkspace`].
    pub fn current_workspace_mut(&mut self) -> Option<&mut DesktopWorkspace> {
        self.workspaces.get_mut(self.active_workspace)
    }

    /// Formats a concise display status pill (`4K HDR10 • 165Hz • VRR • 150%`).
    pub fn hdr_refresh_badge(&self) -> String {
        let res_tag = if self.display.width_px >= 3840 {
            "4K"
        } else if self.display.width_px >= 2560 {
            "QHD"
        } else {
            "FHD"
        };
        let hdr_tag = match self.display.hdr {
            HdrStatus::Enabled { .. } => "HDR10",
            HdrStatus::SupportedDisabled => "HDR OFF",
            HdrStatus::Unsupported => "SDR",
        };
        let vrr_tag = if self.display.vrr_enabled {
            " • VRR"
        } else {
            ""
        };
        format!(
            "{res_tag} {hdr_tag} • {}Hz{vrr_tag} • {}%",
            self.display.refresh_rate_hz, self.display.scale_percent
        )
    }
}

/// Desktop preview layout mode for the multi-monitor stage inside **`lottus-shell`**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonitorViewMode {
    /// Focuses the active monitor across the full desktop stage.
    #[default]
    FocusedMonitor,
    /// Displays Monitor 1 (`4K HDR`) and Monitor 2 side-by-side simultaneously.
    SideBySideDual,
}

impl MonitorViewMode {
    /// Toggles between single-monitor focus and side-by-side dual-monitor preview.
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::FocusedMonitor => Self::SideBySideDual,
            Self::SideBySideDual => Self::FocusedMonitor,
        }
    }

    /// Localized label for toolbar badges.
    pub const fn label(self) -> &'static str {
        match self {
            Self::FocusedMonitor => "Monitor Focado",
            Self::SideBySideDual => "2 Monitores Lado a Lado",
        }
    }
}

/// Coordinates independent workspaces across 2 heterogeneous monitors (e.g., 4K HDR + 165Hz).
#[derive(Debug, Clone)]
pub struct MultiMonitorManager {
    monitors: Vec<MonitorWorkspaceState>,
    focused_monitor: usize,
    view_mode: MonitorViewMode,
    active_preset: DisplayPreset,
    next_window_id: u64,
}

impl Default for MultiMonitorManager {
    fn default() -> Self {
        Self::default_dual_monitor()
    }
}

impl MultiMonitorManager {
    /// Builds the default 2-monitor **`LottusOS`** workstation setup:
    /// - **Monitor 1 (`DP-1`)**: `3840×2160 @ 165Hz`, **HDR10** (`BT.2020 PQ`), `150%` fractional scale, `VRR`, Explicit Sync & Direct Scanout.
    /// - **Monitor 2 (`HDMI-A-1`)**: `2560×1440 @ 165Hz`, `SDR`, `100%` scale, independent workspaces.
    pub fn default_dual_monitor() -> Self {
        let displays = vec![
            DisplayInfo {
                id: "DP-1".to_owned(),
                name: "Monitor 1 — 4K HDR".to_owned(),
                width_px: 3840,
                height_px: 2160,
                refresh_rate_hz: 165,
                scale_percent: 150,
                vrr_enabled: true,
                sdr_brightness_nits: 280,
                position_x: 0,
                position_y: 0,
                color_space: ColorSpace::Bt2020Pq,
                hdr: HdrStatus::Enabled {
                    max_luminance_nits: 1000,
                },
                sync: SyncFeatures {
                    explicit_sync: true,
                    direct_scanout: true,
                },
                is_primary: true,
            },
            DisplayInfo {
                id: "HDMI-A-1".to_owned(),
                name: "Monitor 2 — Secundário".to_owned(),
                width_px: 2560,
                height_px: 1440,
                refresh_rate_hz: 165,
                scale_percent: 100,
                vrr_enabled: true,
                sdr_brightness_nits: 220,
                position_x: 2560,
                position_y: 0,
                color_space: ColorSpace::Srgb,
                hdr: HdrStatus::SupportedDisabled,
                sync: SyncFeatures {
                    explicit_sync: true,
                    direct_scanout: true,
                },
                is_primary: false,
            },
        ];

        Self::from_displays(displays, DisplayPreset::FourKHdr)
    }

    /// Initializes from an active [`DisplayController`], guaranteeing at least 2 logical outputs.
    pub fn from_controller(controller: &DisplayController) -> Self {
        let displays = controller.displays().unwrap_or_default();
        if displays.len() >= 2 {
            let preset = controller
                .active_preset()
                .unwrap_or(DisplayPreset::BalancedDual);
            Self::from_displays(displays, preset)
        } else {
            Self::default_dual_monitor()
        }
    }

    /// Initializes workspaces cleanly for each supplied [`DisplayInfo`].
    pub fn from_displays(displays: Vec<DisplayInfo>, preset: DisplayPreset) -> Self {
        let effective = if displays.is_empty() {
            Self::default_dual_monitor().displays()
        } else {
            displays
        };

        let mut next_id = 1_u64;
        let mut monitors = Vec::with_capacity(effective.len());
        for (mon_idx, display) in effective.into_iter().enumerate() {
            let mut workspaces = default_workspaces_for_monitor(mon_idx, &mut next_id);
            if workspaces.is_empty() {
                workspaces.push(DesktopWorkspace {
                    index: 1,
                    name: "Principal".to_owned(),
                    windows: Vec::new(),
                });
            }
            monitors.push(MonitorWorkspaceState {
                display,
                active_workspace: 0,
                workspaces,
            });
        }

        Self {
            monitors,
            focused_monitor: 0,
            view_mode: MonitorViewMode::FocusedMonitor,
            active_preset: preset,
            next_window_id: next_id,
        }
    }

    /// Returns all managed monitors and their workspace stacks.
    pub fn monitors(&self) -> &[MonitorWorkspaceState] {
        &self.monitors
    }

    /// Returns a cloned snapshot of all [`DisplayInfo`] entries.
    pub fn displays(&self) -> Vec<DisplayInfo> {
        self.monitors.iter().map(|m| m.display.clone()).collect()
    }

    /// Index of the currently focused monitor (`0`-based).
    pub const fn focused_monitor_index(&self) -> usize {
        self.focused_monitor
    }

    /// Returns the currently focused [`MonitorWorkspaceState`].
    pub fn focused_monitor(&self) -> Option<&MonitorWorkspaceState> {
        self.monitors.get(self.focused_monitor)
    }

    /// Current preview view mode (`FocusedMonitor` vs `SideBySideDual`).
    pub const fn view_mode(&self) -> MonitorViewMode {
        self.view_mode
    }

    /// Toggles single-monitor vs side-by-side 2-monitor stage layout.
    pub const fn toggle_view_mode(&mut self) -> MonitorViewMode {
        self.view_mode = self.view_mode.toggle();
        self.view_mode
    }

    /// Currently active coordinated [`DisplayPreset`].
    pub const fn active_preset(&self) -> DisplayPreset {
        self.active_preset
    }

    /// Switches keyboard/window focus to monitor `index` (clamped safely).
    pub fn select_monitor(&mut self, index: usize) {
        if index < self.monitors.len() {
            self.focused_monitor = index;
        }
    }

    /// Switches `monitor_idx` independently to workspace `ws_idx` without affecting other monitors.
    pub fn switch_workspace(&mut self, monitor_idx: usize, ws_idx: usize) {
        if let Some(mon) = self.monitors.get_mut(monitor_idx)
            && ws_idx < mon.workspaces.len()
        {
            mon.active_workspace = ws_idx;
            self.focused_monitor = monitor_idx;
        }
    }

    /// Opens a virtual window for `app_id` on the focused monitor's active workspace,
    /// or focuses the existing window if already present there.
    pub fn open_or_focus_app(
        &mut self,
        app_id: &str,
        title: &str,
        accent_rgb: [u8; 3],
        status_tag: &str,
    ) -> u64 {
        let mon_idx = self.focused_monitor;
        let Some(mon) = self.monitors.get_mut(mon_idx) else {
            return 0;
        };
        let Some(ws) = mon.current_workspace_mut() else {
            return 0;
        };

        if let Some(existing_idx) = ws.windows.iter().position(|w| w.app_id == app_id) {
            for (i, w) in ws.windows.iter_mut().enumerate() {
                w.focused = i == existing_idx;
            }
            return ws.windows[existing_idx].id;
        }

        for w in &mut ws.windows {
            w.focused = false;
        }

        let id = self.next_window_id;
        self.next_window_id = self.next_window_id.saturating_add(1);
        ws.windows.push(VirtualWindow {
            id,
            app_id: app_id.to_owned(),
            title: title.to_owned(),
            focused: true,
            accent_rgb,
            status_tag: status_tag.to_owned(),
        });
        id
    }

    /// Focuses an existing window inside `monitor_idx`'s active workspace.
    pub fn focus_window(&mut self, monitor_idx: usize, window_id: u64) {
        self.select_monitor(monitor_idx);
        if let Some(ws) = self
            .monitors
            .get_mut(monitor_idx)
            .and_then(MonitorWorkspaceState::current_workspace_mut)
        {
            for w in &mut ws.windows {
                w.focused = w.id == window_id;
            }
        }
    }

    /// Closes `window_id` on `monitor_idx`'s active workspace and promotes the last remaining window.
    pub fn close_window(&mut self, monitor_idx: usize, window_id: u64) -> Option<String> {
        let ws = self
            .monitors
            .get_mut(monitor_idx)
            .and_then(MonitorWorkspaceState::current_workspace_mut)?;
        let pos = ws.windows.iter().position(|w| w.id == window_id)?;
        let removed = ws.windows.remove(pos);
        if !ws.windows.iter().any(|w| w.focused)
            && let Some(last) = ws.windows.last_mut()
        {
            last.focused = true;
        }
        Some(removed.app_id)
    }

    /// Applies one of the coordinated multi-monitor [`DisplayPreset`] profiles cleanly.
    pub fn apply_preset(&mut self, preset: DisplayPreset) {
        self.active_preset = preset;
        for (idx, mon) in self.monitors.iter_mut().enumerate() {
            match preset {
                DisplayPreset::FourKHdr => {
                    if idx == 0 {
                        mon.display.width_px = 3840;
                        mon.display.height_px = 2160;
                        mon.display.refresh_rate_hz = 165;
                        mon.display.scale_percent = 150;
                        mon.display.vrr_enabled = true;
                        mon.display.sdr_brightness_nits = 280;
                        mon.display.color_space = ColorSpace::Bt2020Pq;
                        mon.display.hdr = HdrStatus::Enabled {
                            max_luminance_nits: 1000,
                        };
                    } else {
                        mon.display.scale_percent = 100;
                        mon.display.vrr_enabled = true;
                        mon.display.color_space = ColorSpace::Srgb;
                        mon.display.hdr = HdrStatus::SupportedDisabled;
                    }
                }
                DisplayPreset::Competitive165Hz => {
                    mon.display.refresh_rate_hz = 165;
                    mon.display.scale_percent = 100;
                    mon.display.vrr_enabled = true;
                    mon.display.color_space = ColorSpace::Srgb;
                    mon.display.hdr = HdrStatus::SupportedDisabled;
                    mon.display.sync.direct_scanout = true;
                }
                DisplayPreset::BalancedDual => {
                    if idx == 0 {
                        mon.display.width_px = 2560;
                        mon.display.height_px = 1440;
                        mon.display.refresh_rate_hz = 165;
                        mon.display.scale_percent = 100;
                        mon.display.vrr_enabled = true;
                        mon.display.color_space = ColorSpace::Srgb;
                        mon.display.hdr = HdrStatus::SupportedDisabled;
                    } else {
                        mon.display.width_px = 3840;
                        mon.display.height_px = 2160;
                        mon.display.refresh_rate_hz = 60;
                        mon.display.scale_percent = 150;
                        mon.display.vrr_enabled = false;
                        mon.display.sdr_brightness_nits = 260;
                        mon.display.color_space = ColorSpace::Bt2020Pq;
                        mon.display.hdr = HdrStatus::Enabled {
                            max_luminance_nits: 1000,
                        };
                    }
                }
            }
        }
    }

    /// Toggles **HDR10** on the currently focused monitor.
    pub fn toggle_focused_hdr(&mut self) -> bool {
        let Some(mon) = self.monitors.get_mut(self.focused_monitor) else {
            return false;
        };
        let enable = !matches!(mon.display.hdr, HdrStatus::Enabled { .. });
        if enable {
            mon.display.hdr = HdrStatus::Enabled {
                max_luminance_nits: 1000,
            };
            mon.display.color_space = ColorSpace::Bt2020Pq;
        } else {
            mon.display.hdr = HdrStatus::SupportedDisabled;
            mon.display.color_space = ColorSpace::Srgb;
        }
        enable
    }

    /// Returns `true` when any monitor currently has HDR10 enabled.
    pub fn any_hdr_enabled(&self) -> bool {
        self.monitors
            .iter()
            .any(|m| matches!(m.display.hdr, HdrStatus::Enabled { .. }))
    }

    /// Returns `true` when the currently focused monitor has HDR10 enabled.
    pub fn focused_hdr_enabled(&self) -> bool {
        self.focused_monitor()
            .is_some_and(|m| matches!(m.display.hdr, HdrStatus::Enabled { .. }))
    }

    /// Returns the title of the focused window on the active monitor/workspace.
    pub fn focused_window_title(&self) -> String {
        self.focused_monitor()
            .and_then(MonitorWorkspaceState::current_workspace)
            .and_then(|ws| ws.windows.iter().find(|w| w.focused).or(ws.windows.first()))
            .map_or_else(|| "Área de Trabalho".to_owned(), |w| w.title.clone())
    }

    /// Returns whether `app_id` has any open window across all monitors/workspaces.
    pub fn is_app_open_anywhere(&self, app_id: &str) -> bool {
        self.monitors.iter().any(|m| {
            m.workspaces
                .iter()
                .any(|ws| ws.windows.iter().any(|w| w.app_id == app_id))
        })
    }
}

fn default_workspaces_for_monitor(mon_idx: usize, next_id: &mut u64) -> Vec<DesktopWorkspace> {
    let mut alloc = || {
        let id = *next_id;
        *next_id = next_id.saturating_add(1);
        id
    };

    if mon_idx == 0 {
        vec![
            DesktopWorkspace {
                index: 1,
                name: "Principal".to_owned(),
                windows: vec![
                    VirtualWindow {
                        id: alloc(),
                        app_id: "lottus-files".to_owned(),
                        title: "Lottus Files — /home/lotus/Projetos".to_owned(),
                        focused: true,
                        accent_rgb: [0x9D, 0x4E, 0xDD],
                        status_tag: "QuickLook • 165Hz".to_owned(),
                    },
                    VirtualWindow {
                        id: alloc(),
                        app_id: "lottus-games".to_owned(),
                        title: "LottusGame Center — Proton-CachyOS".to_owned(),
                        focused: false,
                        accent_rgb: [0xE0, 0xAA, 0xFF],
                        status_tag: "4K HDR • NTSYNC".to_owned(),
                    },
                ],
            },
            DesktopWorkspace {
                index: 2,
                name: "Gaming".to_owned(),
                windows: vec![VirtualWindow {
                    id: alloc(),
                    app_id: "lottus-fps".to_owned(),
                    title: "LottusFPS — Direct Scanout 165Hz".to_owned(),
                    focused: true,
                    accent_rgb: [0x22, 0xC5, 0x5E],
                    status_tag: "VK_LAYER_LOTTUS_fps".to_owned(),
                }],
            },
            DesktopWorkspace {
                index: 3,
                name: "Código".to_owned(),
                windows: Vec::new(),
            },
            DesktopWorkspace {
                index: 4,
                name: "Mídia".to_owned(),
                windows: Vec::new(),
            },
        ]
    } else {
        vec![
            DesktopWorkspace {
                index: 1,
                name: "Telemetria".to_owned(),
                windows: vec![VirtualWindow {
                    id: alloc(),
                    app_id: "lottus-music".to_owned(),
                    title: "Lottus Music — PipeWire Bit-Perfect".to_owned(),
                    focused: true,
                    accent_rgb: [0xC7, 0x7D, 0xFF],
                    status_tag: "MPRIS2 • FLAC".to_owned(),
                }],
            },
            DesktopWorkspace {
                index: 2,
                name: "Monitoramento".to_owned(),
                windows: Vec::new(),
            },
            DesktopWorkspace {
                index: 3,
                name: "Loja".to_owned(),
                windows: Vec::new(),
            },
            DesktopWorkspace {
                index: 4,
                name: "Livre".to_owned(),
                windows: Vec::new(),
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dual_monitor_manager_maintains_independent_workspaces_and_hdr_presets() {
        let mut mgr = MultiMonitorManager::default_dual_monitor();
        assert_eq!(mgr.monitors().len(), 2);
        assert_eq!(mgr.monitors()[0].display.scale_percent, 150);
        assert_eq!(mgr.monitors()[1].display.scale_percent, 100);
        assert!(mgr.focused_hdr_enabled());

        // Switching workspace on Monitor 2 does not disturb Monitor 1's active workspace.
        mgr.switch_workspace(1, 2);
        assert_eq!(mgr.monitors()[0].active_workspace, 0);
        assert_eq!(mgr.monitors()[1].active_workspace, 2);
        assert_eq!(mgr.focused_monitor_index(), 1);

        // Open new app window on Monitor 2 Workspace 3 and close it cleanly.
        let win_id =
            mgr.open_or_focus_app("lottus-store", "LottusStore", [0x5A, 0x18, 0x9A], "SQLite");
        assert!(win_id > 0);
        assert_eq!(mgr.focused_window_title(), "LottusStore");
        let closed_app = mgr.close_window(1, win_id);
        assert_eq!(closed_app.as_deref(), Some("lottus-store"));

        // Competitive 165Hz disables HDR and sets 100% scale; 4K HDR re-enables HDR10 on Monitor 1.
        mgr.apply_preset(DisplayPreset::Competitive165Hz);
        assert!(!mgr.any_hdr_enabled());
        assert_eq!(mgr.monitors()[0].display.scale_percent, 100);

        mgr.apply_preset(DisplayPreset::FourKHdr);
        assert!(matches!(
            mgr.monitors()[0].display.hdr,
            HdrStatus::Enabled { .. }
        ));
        assert_eq!(mgr.monitors()[0].display.scale_percent, 150);
    }
}
