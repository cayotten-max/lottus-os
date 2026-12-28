//! 165Hz macOS Big Sur-inspired magnetic Dock physics, pinned **`LottusOS`** app catalog,
//! running indicators, notification badges, and cross-platform workspace/system binary launching.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use lottus_motion::{RestThresholds, Spring, SpringConfig};
use serde::{Deserialize, Serialize};

/// Application entry pinned or running inside the **`lottus-shell`** magnetic Dock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockAppEntry {
    /// Stable application identifier (e.g., `lottus-files`, `lottus-games`).
    pub id: String,
    /// Localized display name shown in Dock tooltips and Spotlight.
    pub name: String,
    /// Concise description used by Spotlight search.
    pub summary: String,
    /// Short icon glyph rendered inside the glass tile.
    pub glyph: String,
    /// Target executable name (`lottus-files`, `lottus-games`, etc.).
    pub binary_name: String,
    /// Signature RGB accent color matching Purple Obsidian glassmorphism.
    pub accent_rgb: [u8; 3],
    /// Whether this app currently has an active window / running instance.
    pub running: bool,
    /// Whether this app is permanently pinned to the Dock.
    pub pinned: bool,
    /// Optional numeric notification badge (e.g., pending updates or downloads).
    pub badge_count: Option<u32>,
}

/// Parameters controlling the macOS-style cosine magnification curve across Dock slots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockMagnificationCurve {
    /// Resting icon tile size in logical pixels.
    pub base_icon_px: f32,
    /// Peak scale factor when the pointer rests directly over an icon (`>= 1.0`).
    pub max_scale: f32,
    /// Maximum icon vertical lift in logical pixels at peak magnification.
    pub max_lift_px: f32,
    /// Distance in Dock slot indices beyond which magnification decays cleanly to `1.0`.
    pub influence_radius_slots: f32,
}

impl Default for DockMagnificationCurve {
    fn default() -> Self {
        Self {
            base_icon_px: 52.0,
            max_scale: 1.46,
            max_lift_px: 14.0,
            influence_radius_slots: 2.2,
        }
    }
}

impl DockMagnificationCurve {
    /// Computes deterministic magnification scale (`1.0..=max_scale`) for an icon at `distance_slots`.
    pub fn target_scale_for_distance(self, distance_slots: f32) -> f32 {
        let radius = self.influence_radius_slots.max(0.1);
        let dist = distance_slots.abs();
        if dist >= radius {
            return 1.0;
        }
        let normalized = (dist / radius).clamp(0.0, 1.0);
        let smooth = f32::midpoint(1.0, (std::f32::consts::PI * normalized).cos());
        1.0 + (self.max_scale - 1.0).max(0.0) * smooth
    }

    /// Computes vertical hover lift in logical pixels (`0.0..=max_lift_px`) for `distance_slots`.
    pub fn target_lift_for_distance(self, distance_slots: f32) -> f32 {
        let max_delta = (self.max_scale - 1.0).max(0.001);
        let factor =
            ((self.target_scale_for_distance(distance_slots) - 1.0) / max_delta).clamp(0.0, 1.0);
        self.max_lift_px.max(0.0) * factor
    }
}

/// Outcome returned when activating an app from the Dock or Spotlight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockLaunchOutcome {
    /// Application identifier activated.
    pub app_id: String,
    /// Resolved executable path when an external binary was found and spawned.
    pub spawned_binary: Option<PathBuf>,
    /// Spawned OS process ID, if an external binary was launched.
    pub pid: Option<u32>,
    /// Concise Portuguese status message displayed in the shell.
    pub message: String,
}

/// Complete 165Hz spring-driven state of the floating magnetic Dock.
#[derive(Debug, Clone)]
pub struct MagneticDockState {
    apps: Vec<DockAppEntry>,
    scale_springs: Vec<Spring>,
    lift_springs: Vec<Spring>,
    hovered_slot: Option<f32>,
    curve: DockMagnificationCurve,
}

impl Default for MagneticDockState {
    fn default() -> Self {
        Self::default_lottus_dock()
    }
}

impl MagneticDockState {
    /// Creates the canonical **`LottusOS`** Dock pre-populated with all 7 native Rust apps.
    pub fn default_lottus_dock() -> Self {
        let apps = vec![
            DockAppEntry {
                id: "lottus-files".to_owned(),
                name: "Lottus Files".to_owned(),
                summary: "Gerenciador de arquivos Big Sur Purple com QuickLook instantâneo"
                    .to_owned(),
                glyph: "📁".to_owned(),
                binary_name: "lottus-files".to_owned(),
                accent_rgb: [0x9D, 0x4E, 0xDD],
                running: true,
                pinned: true,
                badge_count: None,
            },
            DockAppEntry {
                id: "lottus-music".to_owned(),
                name: "Lottus Music".to_owned(),
                summary: "Player Hi-Fi bit-perfect PipeWire/WASAPI com suporte MPRIS2".to_owned(),
                glyph: "♫".to_owned(),
                binary_name: "lottus-music".to_owned(),
                accent_rgb: [0xC7, 0x7D, 0xFF],
                running: true,
                pinned: true,
                badge_count: None,
            },
            DockAppEntry {
                id: "lottus-view".to_owned(),
                name: "Lottus View".to_owned(),
                summary: "Visualizador instantâneo 165Hz de fotos e GIFs em VRAM".to_owned(),
                glyph: "🖼".to_owned(),
                binary_name: "lottus-view".to_owned(),
                accent_rgb: [0x7B, 0x2C, 0xBF],
                running: false,
                pinned: true,
                badge_count: None,
            },
            DockAppEntry {
                id: "lottus-store".to_owned(),
                name: "LottusStore".to_owned(),
                summary: "Loja unificada Arch/Chaotic-AUR, Flathub e AUR em SQLite".to_owned(),
                glyph: "◈".to_owned(),
                binary_name: "lottus-store".to_owned(),
                accent_rgb: [0x5A, 0x18, 0x9A],
                running: false,
                pinned: true,
                badge_count: Some(2),
            },
            DockAppEntry {
                id: "lottus-games".to_owned(),
                name: "LottusGame Center".to_owned(),
                summary: "Biblioteca unificada Proton-CachyOS, umu-launcher e Modo Seguro Online"
                    .to_owned(),
                glyph: "🎮".to_owned(),
                binary_name: "lottus-games".to_owned(),
                accent_rgb: [0xE0, 0xAA, 0xFF],
                running: true,
                pinned: true,
                badge_count: None,
            },
            DockAppEntry {
                id: "lottus-control".to_owned(),
                name: "Lottus Control".to_owned(),
                summary: "Painel de telemetria RTX 3060 NVML, 4K HDR, sched_ext e IA Local"
                    .to_owned(),
                glyph: "⚙".to_owned(),
                binary_name: "lottus-control".to_owned(),
                accent_rgb: [0x8B, 0x5C, 0xF6],
                running: false,
                pinned: true,
                badge_count: None,
            },
            DockAppEntry {
                id: "lottus-fps".to_owned(),
                name: "LottusFPS".to_owned(),
                summary: "Overlay Vulkan/Wayland minimalista 165Hz (FPS, 1% Low, frametime)"
                    .to_owned(),
                glyph: "⚡".to_owned(),
                binary_name: "lottus-fps".to_owned(),
                accent_rgb: [0x22, 0xC5, 0x5E],
                running: false,
                pinned: true,
                badge_count: None,
            },
        ];

        Self::from_entries(apps, DockMagnificationCurve::default())
    }

    /// Creates a [`MagneticDockState`] with explicit entries and magnification curve.
    pub fn from_entries(apps: Vec<DockAppEntry>, curve: DockMagnificationCurve) -> Self {
        let cfg = dock_spring_config();
        let len = apps.len();
        Self {
            apps,
            scale_springs: (0..len).map(|_| Spring::new(1.0, cfg)).collect(),
            lift_springs: (0..len).map(|_| Spring::new(0.0, cfg)).collect(),
            hovered_slot: None,
            curve,
        }
    }

    /// Returns all Dock entries in display order.
    pub fn apps(&self) -> &[DockAppEntry] {
        &self.apps
    }

    /// Returns the active magnification curve parameters.
    pub const fn curve(&self) -> DockMagnificationCurve {
        self.curve
    }

    /// Returns the currently hovered slot coordinate, if any.
    pub const fn hovered_slot(&self) -> Option<f32> {
        self.hovered_slot
    }

    /// Appends a custom application entry to the Dock.
    pub fn add_custom_app(&mut self, entry: DockAppEntry) {
        let cfg = dock_spring_config();
        self.apps.push(entry);
        self.scale_springs.push(Spring::new(1.0, cfg));
        self.lift_springs.push(Spring::new(0.0, cfg));
        self.refresh_targets();
    }

    /// Updates the hovered pointer position (in fractional slot index space) and sets smooth
    /// 165Hz spring targets preserving existing velocities without jumping.
    pub fn set_hover_slot(&mut self, slot: Option<f32>) {
        self.hovered_slot = slot;
        self.refresh_targets();
    }

    /// Advances every Dock magnification and lift spring by `dt` (clamped safely by `lottus-motion`).
    pub fn step(&mut self, dt: Duration) {
        for spring in &mut self.scale_springs {
            spring.step(dt);
        }
        for spring in &mut self.lift_springs {
            spring.step(dt);
        }
    }

    /// Returns how many Dock springs are currently animating (returns `0` when settled in `GPU Idle`).
    pub fn active_spring_count(&self) -> usize {
        self.scale_springs
            .iter()
            .chain(self.lift_springs.iter())
            .filter(|s| s.is_active())
            .count()
    }

    /// Returns the current interpolated scale (`1.0..=max_scale`) for icon `index`.
    pub fn icon_scale(&self, index: usize) -> f32 {
        self.scale_springs
            .get(index)
            .map_or(1.0, Spring::value)
            .clamp(0.85, self.curve.max_scale + 0.15)
    }

    /// Returns the current interpolated logical size in pixels (`base_icon_px * scale`) for icon `index`.
    pub fn icon_size_px(&self, index: usize) -> f32 {
        (self.curve.base_icon_px * self.icon_scale(index)).round()
    }

    /// Returns the current interpolated vertical lift in pixels for icon `index`.
    pub fn icon_lift_px(&self, index: usize) -> f32 {
        self.lift_springs
            .get(index)
            .map_or(0.0, Spring::value)
            .clamp(0.0, self.curve.max_lift_px + 4.0)
    }

    /// Marks `app_id` as running or stopped in the Dock indicator dots.
    pub fn set_running(&mut self, app_id: &str, running: bool) {
        if let Some(app) = self.apps.iter_mut().find(|a| a.id == app_id) {
            app.running = running;
        }
    }

    /// Updates the numeric notification badge for `app_id`.
    pub fn set_badge(&mut self, app_id: &str, count: Option<u32>) {
        if let Some(app) = self.apps.iter_mut().find(|a| a.id == app_id) {
            app.badge_count = count;
        }
    }

    /// Looks up a Dock entry by stable `app_id`.
    pub fn find(&self, app_id: &str) -> Option<&DockAppEntry> {
        self.apps.iter().find(|a| a.id == app_id)
    }

    fn refresh_targets(&mut self) {
        for idx in 0..self.apps.len() {
            let (target_scale, target_lift) = match self.hovered_slot {
                Some(slot) => {
                    #[allow(clippy::cast_precision_loss)]
                    let dist = (idx as f32 - slot).abs();
                    (
                        self.curve.target_scale_for_distance(dist),
                        self.curve.target_lift_for_distance(dist),
                    )
                }
                None => (1.0, 0.0),
            };
            if let Some(s) = self.scale_springs.get_mut(idx) {
                s.set_target(target_scale);
            }
            if let Some(l) = self.lift_springs.get_mut(idx) {
                l.set_target(target_lift);
            }
        }
    }
}

fn dock_spring_config() -> SpringConfig {
    let mut cfg = SpringConfig::dock_bounce();
    cfg.rest = RestThresholds::new(0.002, 0.008);
    cfg
}

/// Resolves a local `LottusOS` app binary across explicit search directories.
///
/// Checks `<binary>.exe` first on Windows, then `<binary>` cleanly on all platforms.
pub fn resolve_binary_in_dirs(binary_name: &str, search_dirs: &[PathBuf]) -> Option<PathBuf> {
    if binary_name.trim().is_empty() {
        return None;
    }

    let direct = Path::new(binary_name);
    if direct.is_absolute() && direct.is_file() {
        return Some(direct.to_path_buf());
    }

    for dir in search_dirs {
        #[cfg(target_os = "windows")]
        {
            let with_exe = dir.join(format!("{binary_name}.exe"));
            if with_exe.is_file() {
                return Some(with_exe);
            }
        }

        let plain = dir.join(binary_name);
        if plain.is_file() {
            return Some(plain);
        }
    }

    None
}

/// Returns standard binary search directories for `LottusOS` native apps (current executable sibling,
/// workspace `target/debug` / `target/release`, `/usr/bin`, `~/.local/bin`, and `$PATH`).
pub fn default_binary_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        dirs.push(parent.to_path_buf());
    }
    dirs.push(PathBuf::from("target/release"));
    dirs.push(PathBuf::from("target/debug"));

    #[cfg(target_os = "linux")]
    {
        dirs.push(PathBuf::from("/usr/bin"));
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            dirs.push(home.join(".local/bin"));
        }
    }

    if let Some(path_var) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path_var));
    }

    dirs
}

/// Attempts to launch `entry.binary_name` if compiled/installed locally, otherwise returns a clean
/// virtual preview activation outcome so the desktop shell never errors out in dev mode.
pub fn activate_dock_app(entry: &DockAppEntry, spawn_external: bool) -> DockLaunchOutcome {
    if !spawn_external {
        return DockLaunchOutcome {
            app_id: entry.id.clone(),
            spawned_binary: None,
            pid: None,
            message: format!("{} focado no workspace ativo.", entry.name),
        };
    }

    let dirs = default_binary_search_dirs();
    if let Some(bin_path) = resolve_binary_in_dirs(&entry.binary_name, &dirs) {
        match Command::new(&bin_path).spawn() {
            Ok(child) => {
                let pid = child.id();
                return DockLaunchOutcome {
                    app_id: entry.id.clone(),
                    spawned_binary: Some(bin_path),
                    pid: Some(pid),
                    message: format!("{} iniciado nativamente (PID {pid}).", entry.name),
                };
            }
            Err(err) => {
                return DockLaunchOutcome {
                    app_id: entry.id.clone(),
                    spawned_binary: None,
                    pid: None,
                    message: format!(
                        "{} aberto na prévia do desktop (spawn externo indisponível: {err}).",
                        entry.name
                    ),
                };
            }
        }
    }

    DockLaunchOutcome {
        app_id: entry.id.clone(),
        spawned_binary: None,
        pid: None,
        message: format!(
            "{} aberto na prévia do desktop (compile com `cargo build -p {}` para lançamento externo).",
            entry.name, entry.binary_name
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use lottus_core::FRAME_BUDGET_165HZ;

    use super::*;

    #[test]
    fn dock_magnification_curve_is_symmetric_peak_at_zero_and_decays_to_unity() {
        let curve = DockMagnificationCurve::default();
        let center = curve.target_scale_for_distance(0.0);
        let adj = curve.target_scale_for_distance(1.0);
        let far = curve.target_scale_for_distance(2.0);
        let outside = curve.target_scale_for_distance(3.0);

        assert!((center - curve.max_scale).abs() < 0.001);
        assert!(center > adj && adj > far && far > 1.0);
        assert!((outside - 1.0).abs() < f32::EPSILON);
        assert!((curve.target_scale_for_distance(-1.0) - adj).abs() < f32::EPSILON);
    }

    #[test]
    fn magnetic_dock_springs_animate_at_165hz_and_settle_to_zero_active_springs() {
        let mut dock = MagneticDockState::default_lottus_dock();
        assert_eq!(dock.apps().len(), 7);
        assert_eq!(dock.active_spring_count(), 0);

        dock.set_hover_slot(Some(4.0));
        assert!(dock.active_spring_count() > 0);

        let dt = FRAME_BUDGET_165HZ;
        for _ in 0..400 {
            dock.step(dt);
        }
        assert_eq!(dock.active_spring_count(), 0);
        assert!(dock.icon_scale(4) > dock.icon_scale(3));
        assert!(dock.icon_scale(3) > dock.icon_scale(0));
        assert!(dock.icon_lift_px(4) > 10.0);

        // Leaving Dock returns smoothly to rest (scale 1.0, lift 0.0, 0 active springs).
        dock.set_hover_slot(None);
        assert!(dock.active_spring_count() > 0);
        for _ in 0..400 {
            dock.step(dt);
        }
        assert_eq!(dock.active_spring_count(), 0);
        assert!((dock.icon_scale(4) - 1.0).abs() < 0.01);
        assert!(dock.icon_lift_px(4) < 0.1);
    }

    #[test]
    fn binary_resolver_finds_workspace_or_system_executable_cleanly() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir =
            std::env::temp_dir().join(format!("lottus-dock-bin-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp bin dir");

        let filename = if cfg!(target_os = "windows") {
            "lottus-files.exe"
        } else {
            "lottus-files"
        };
        let expected = dir.join(filename);
        fs::write(&expected, b"stub").expect("write stub bin");

        let resolved = resolve_binary_in_dirs("lottus-files", std::slice::from_ref(&dir));
        assert_eq!(resolved, Some(expected));
        assert_eq!(
            resolve_binary_in_dirs("missing-app", std::slice::from_ref(&dir)),
            None
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
