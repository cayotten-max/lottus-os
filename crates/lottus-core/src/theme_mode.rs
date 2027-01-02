//! **Lottus Liquid Glass & Obsidian Solid** visual mode switcher (Stage 6.1).
//!
//! Pure Safe Rust (`#![forbid(unsafe_code)]`) manager for toggling between:
//! - [`VisualThemeMode::LiquidGlass`]: default translucent `Plasma` 6 desktop theme
//!   (`Lottus-LiquidGlass-Obsidian`) with native `KWin` 6 `blurEnabled=true` and
//!   `contrastEnabled=true`, plus frosted-glass window blur in all native `Qt` 6 apps.
//! - [`VisualThemeMode::ObsidianSolid`]: opaque high-contrast `Plasma` 6 theme
//!   (`Lottus-Obsidian-Solid`) with `blurEnabled=false` and `contrastEnabled=false`
//!   for maximum legibility, battery savings on laptops, or low-overhead VMs.
//!
//! Never modifies gaming (`AllowTearing`, `LatencyPolicy`, `AdaptiveSync`), window
//! chrome (`ButtonsOnRight=XIA`), or motion (`magiclampEnabled`, `scaleEnabled`)
//! keys inside `kwinrc`.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{CoreResult, PlatformError};

/// Official default translucent `Plasma` 6 desktop theme name.
pub const LIQUID_GLASS_THEME_NAME: &str = "Lottus-LiquidGlass-Obsidian";

/// Official opaque high-contrast `Plasma` 6 desktop theme name.
pub const OBSIDIAN_SOLID_THEME_NAME: &str = "Lottus-Obsidian-Solid";

/// Supported visual rendering profiles for `LottusOS` 1.0 Obsidian.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VisualThemeMode {
    /// Translucent Purple Obsidian glass (`Lottus-LiquidGlass-Obsidian`) + native `KWin` blur.
    LiquidGlass,
    /// Opaque high-contrast Purple Obsidian (`Lottus-Obsidian-Solid`), zero blur overhead.
    ObsidianSolid,
}

impl VisualThemeMode {
    /// Canonical CLI slug (`liquid-glass` or `obsidian-solid`).
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::LiquidGlass => "liquid-glass",
            Self::ObsidianSolid => "obsidian-solid",
        }
    }

    /// Localized Portuguese display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::LiquidGlass => "Liquid Glass (Vidro Translúcido)",
            Self::ObsidianSolid => "Obsidian Solid (Opaco Alto Contraste)",
        }
    }

    /// Corresponding `Plasma` 6 desktop theme directory name.
    #[must_use]
    pub const fn plasma_theme_name(self) -> &'static str {
        match self {
            Self::LiquidGlass => LIQUID_GLASS_THEME_NAME,
            Self::ObsidianSolid => OBSIDIAN_SOLID_THEME_NAME,
        }
    }

    /// Whether native `KWin` `blurEnabled` and `contrastEnabled` should be enabled.
    #[must_use]
    pub const fn uses_blur(self) -> bool {
        matches!(self, Self::LiquidGlass)
    }

    /// Parses a CLI slug or `Plasma` theme identifier cleanly.
    #[must_use]
    pub fn from_slug(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "liquid-glass"
            | "liquid_glass"
            | "glass"
            | "liquid"
            | "lottus-liquidglass-obsidian" => Some(Self::LiquidGlass),
            "obsidian-solid" | "obsidian_solid" | "solid" | "opaque" | "lottus-obsidian-solid" => {
                Some(Self::ObsidianSolid)
            }
            _ => None,
        }
    }
}

/// Snapshot describing the active `LottusOS` visual theme, `KWin` effects, and gaming safety.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct VisualThemeStatus {
    /// Active visual mode enum.
    pub mode: VisualThemeMode,
    /// Canonical CLI slug (`liquid-glass` or `obsidian-solid`).
    pub mode_slug: String,
    /// Localized Portuguese display label.
    pub mode_label: String,
    /// Active `Plasma` 6 desktop theme name (`Lottus-LiquidGlass-Obsidian` or `Lottus-Obsidian-Solid`).
    pub plasma_theme: String,
    /// Whether `KWin` native `blurEnabled` is active.
    pub blur_enabled: bool,
    /// Whether `KWin` native `contrastEnabled` (`Background Contrast`) is active.
    pub contrast_enabled: bool,
    /// Whether `KWin` native `magiclampEnabled` (minimize to dock) is active.
    pub magic_lamp_enabled: bool,
    /// Whether `KWin` native `scaleEnabled` (window open/close) is active.
    pub scale_enabled: bool,
    /// Global `kdeglobals` `AnimationDurationFactor` string (default `"0.8"`).
    pub animation_duration_factor: String,
    /// Confirms fullscreen gaming Direct Scanout flags (`AllowTearing=true`, `AdaptiveSync!=Never`) are preserved.
    pub gaming_direct_scanout_safe: bool,
    /// How the current configuration was read or applied.
    pub applied_via: String,
    /// Concise human-readable summary in Portuguese.
    pub summary: String,
}

/// Injectable configuration paths for deterministic probing and unit testing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualThemePaths {
    /// User `plasmarc` (`~/.config/plasmarc`).
    pub plasmarc_path: PathBuf,
    /// User `kwinrc` (`~/.config/kwinrc`).
    pub kwinrc_path: PathBuf,
    /// User `kdeglobals` (`~/.config/kdeglobals`).
    pub kdeglobals_path: PathBuf,
    /// System skeleton `plasmarc` (`/etc/skel/.config/plasmarc`).
    pub skel_plasmarc_path: PathBuf,
    /// System skeleton `kwinrc` (`/etc/skel/.config/kwinrc`).
    pub skel_kwinrc_path: PathBuf,
    /// System skeleton `kdeglobals` (`/etc/skel/.config/kdeglobals`).
    pub skel_kdeglobals_path: PathBuf,
    /// When `true`, attempts live `kwriteconfig6` / `plasma-apply-desktoptheme` / `KWin` reconfigure if a graphical session is active.
    pub apply_live: bool,
}

impl VisualThemePaths {
    /// Resolves standard host user and `/etc/skel` `KDE` configuration paths.
    #[must_use]
    pub fn host_default() -> Self {
        let config_dir = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|h| PathBuf::from(h).join(".config"))
            })
            .unwrap_or_else(|| PathBuf::from("/tmp/.config"));

        Self {
            plasmarc_path: config_dir.join("plasmarc"),
            kwinrc_path: config_dir.join("kwinrc"),
            kdeglobals_path: config_dir.join("kdeglobals"),
            skel_plasmarc_path: PathBuf::from("/etc/skel/.config/plasmarc"),
            skel_kwinrc_path: PathBuf::from("/etc/skel/.config/kwinrc"),
            skel_kdeglobals_path: PathBuf::from("/etc/skel/.config/kdeglobals"),
            apply_live: cfg!(target_os = "linux"),
        }
    }
}

/// Probes the active host visual theme using [`VisualThemePaths::host_default`].
#[must_use]
pub fn probe_host_visual_theme() -> VisualThemeStatus {
    probe_visual_theme(&VisualThemePaths::host_default())
}

/// Applies the requested [`VisualThemeMode`] to the host user's `Plasma` 6 / `KWin` 6 config.
///
/// # Errors
///
/// Returns [`PlatformError::Backend`] if writing user configuration files fails.
pub fn apply_host_visual_theme(mode: VisualThemeMode) -> CoreResult<VisualThemeStatus> {
    apply_visual_theme(&VisualThemePaths::host_default(), mode)
}

/// Probes visual theme status from explicit [`VisualThemePaths`].
#[must_use]
pub fn probe_visual_theme(paths: &VisualThemePaths) -> VisualThemeStatus {
    let plasmarc =
        read_first_existing(&[&paths.plasmarc_path, &paths.skel_plasmarc_path]).unwrap_or_default();
    let kwinrc =
        read_first_existing(&[&paths.kwinrc_path, &paths.skel_kwinrc_path]).unwrap_or_default();
    let kdeglobals = read_first_existing(&[&paths.kdeglobals_path, &paths.skel_kdeglobals_path])
        .unwrap_or_default();

    let plasma_theme = read_ini_value(&plasmarc, "Theme", "name")
        .unwrap_or_else(|| LIQUID_GLASS_THEME_NAME.to_owned());

    let mode = if plasma_theme.eq_ignore_ascii_case(OBSIDIAN_SOLID_THEME_NAME) {
        VisualThemeMode::ObsidianSolid
    } else {
        VisualThemeMode::LiquidGlass
    };

    let blur_enabled = read_ini_bool(&kwinrc, "Plugins", "blurEnabled").unwrap_or(mode.uses_blur());
    let contrast_enabled =
        read_ini_bool(&kwinrc, "Plugins", "contrastEnabled").unwrap_or(mode.uses_blur());
    let magic_lamp_enabled = read_ini_bool(&kwinrc, "Plugins", "magiclampEnabled").unwrap_or(true);
    let scale_enabled = read_ini_bool(&kwinrc, "Plugins", "scaleEnabled").unwrap_or(true);
    let animation_duration_factor = read_ini_value(&kdeglobals, "KDE", "AnimationDurationFactor")
        .unwrap_or_else(|| "0.8".to_owned());

    let allow_tearing = read_ini_bool(&kwinrc, "Compositing", "AllowTearing").unwrap_or(true);
    let adaptive_sync = read_ini_value(&kwinrc, "Wayland", "AdaptiveSync")
        .unwrap_or_else(|| "Automatic".to_owned());
    let gaming_direct_scanout_safe = allow_tearing && !adaptive_sync.eq_ignore_ascii_case("never");

    let summary = build_summary(
        mode,
        blur_enabled && contrast_enabled,
        magic_lamp_enabled,
        gaming_direct_scanout_safe,
    );

    VisualThemeStatus {
        mode,
        mode_slug: mode.slug().to_owned(),
        mode_label: mode.label().to_owned(),
        plasma_theme,
        blur_enabled,
        contrast_enabled,
        magic_lamp_enabled,
        scale_enabled,
        animation_duration_factor,
        gaming_direct_scanout_safe,
        applied_via: "config-probe".to_owned(),
        summary,
    }
}

/// Persists the selected [`VisualThemeMode`] cleanly to `plasmarc` and `kwinrc` without
/// disturbing any unrelated user or gaming preferences.
///
/// # Errors
///
/// Returns [`PlatformError::Backend`] if parent directories cannot be created or config files cannot
/// be written.
pub fn apply_visual_theme(
    paths: &VisualThemePaths,
    mode: VisualThemeMode,
) -> CoreResult<VisualThemeStatus> {
    let base_plasmarc =
        read_first_existing(&[&paths.plasmarc_path, &paths.skel_plasmarc_path]).unwrap_or_default();
    let updated_plasmarc =
        upsert_ini_value(&base_plasmarc, "Theme", "name", mode.plasma_theme_name());
    write_text_atomic(&paths.plasmarc_path, &updated_plasmarc)?;

    let base_kwinrc =
        read_first_existing(&[&paths.kwinrc_path, &paths.skel_kwinrc_path]).unwrap_or_default();
    let bool_str = if mode.uses_blur() { "true" } else { "false" };
    let updated_kwinrc = upsert_ini_value(&base_kwinrc, "Plugins", "blurEnabled", bool_str);
    let updated_kwinrc = upsert_ini_value(&updated_kwinrc, "Plugins", "contrastEnabled", bool_str);
    write_text_atomic(&paths.kwinrc_path, &updated_kwinrc)?;

    let applied_via = if paths.apply_live {
        apply_live_kde_session(mode)
    } else {
        "config-files".to_owned()
    };

    let mut status = probe_visual_theme(paths);
    status.applied_via = applied_via;
    Ok(status)
}

fn build_summary(
    mode: VisualThemeMode,
    glass_effects: bool,
    magic_lamp: bool,
    gaming_safe: bool,
) -> String {
    let blur_lbl = if glass_effects {
        "Blur + Contraste ativos"
    } else {
        "Blur desativado (opaco)"
    };
    let motion_lbl = if magic_lamp {
        "Lâmpada Mágica + Scale"
    } else {
        "Animações padrão"
    };
    let game_lbl = if gaming_safe {
        "Direct Scanout / VRR intactos"
    } else {
        "Verifique kwinrc Gaming"
    };
    format!(
        "{} • {} • {} • {}",
        mode.label(),
        blur_lbl,
        motion_lbl,
        game_lbl
    )
}

fn read_first_existing(candidates: &[&Path]) -> Option<String> {
    for path in candidates {
        if let Ok(content) = fs::read_to_string(path) {
            return Some(content);
        }
    }
    None
}

fn write_text_atomic(path: &Path, content: &str) -> CoreResult<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|err| PlatformError::Backend {
            backend: "theme_mode",
            message: format!("failed to create {}: {err}", parent.display()),
        })?;
    }
    let normalized = content.replace("\r\n", "\n");
    fs::write(path, normalized).map_err(|err| PlatformError::Backend {
        backend: "theme_mode",
        message: format!("failed to write {}: {err}", path.display()),
    })
}

/// Reads a single `key=value` entry from an INI `[section]`.
#[must_use]
pub fn read_ini_value(content: &str, section: &str, key: &str) -> Option<String> {
    let target_header = format!("[{section}]");
    let mut in_section = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_section = line == target_header;
            continue;
        }
        if in_section
            && let Some((k, v)) = line.split_once('=')
            && k.trim() == key
        {
            return Some(v.trim().to_owned());
        }
    }
    None
}

fn read_ini_bool(content: &str, section: &str, key: &str) -> Option<bool> {
    let val = read_ini_value(content, section, key)?;
    match val.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => Some(true),
        "false" | "0" | "no" => Some(false),
        _ => None,
    }
}

/// Updates or inserts `key=value` inside `[section]` while preserving all other sections,
/// comments, and unrelated keys byte-for-byte.
#[must_use]
pub fn upsert_ini_value(content: &str, section: &str, key: &str, value: &str) -> String {
    let target_header = format!("[{section}]");
    let replacement = format!("{key}={value}");
    let normalized = content.replace("\r\n", "\n");
    let mut lines: Vec<String> = if normalized.is_empty() {
        Vec::new()
    } else {
        normalized.lines().map(str::to_owned).collect()
    };

    let mut section_start: Option<usize> = None;
    let mut section_end: usize = lines.len();
    let mut key_index: Option<usize> = None;

    for (idx, raw) in lines.iter().enumerate() {
        let trimmed = raw.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if section_start.is_some() {
                section_end = idx;
                break;
            }
            if trimmed == target_header {
                section_start = Some(idx);
            }
        } else if section_start.is_some()
            && !trimmed.starts_with('#')
            && !trimmed.starts_with(';')
            && let Some((k, _)) = trimmed.split_once('=')
            && k.trim() == key
        {
            key_index = Some(idx);
            break;
        }
    }

    if let Some(idx) = key_index {
        lines[idx] = replacement;
    } else if let Some(start) = section_start {
        let mut insert_at = section_end;
        while insert_at > start + 1 && lines[insert_at - 1].trim().is_empty() {
            insert_at -= 1;
        }
        lines.insert(insert_at, replacement);
    } else {
        if !lines.is_empty() && !lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push(target_header);
        lines.push(replacement);
    }

    let mut out = lines.join("\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

#[cfg(target_os = "linux")]
fn apply_live_kde_session(mode: VisualThemeMode) -> String {
    use std::process::Command;

    let has_graphical = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
        || std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty());

    let bool_str = if mode.uses_blur() { "true" } else { "false" };
    let mut actions: Vec<&'static str> = Vec::new();

    if Command::new("kwriteconfig6")
        .args([
            "--file",
            "plasmarc",
            "--group",
            "Theme",
            "--key",
            "name",
            mode.plasma_theme_name(),
        ])
        .status()
        .is_ok_and(|s| s.success())
    {
        let _ = Command::new("kwriteconfig6")
            .args([
                "--file",
                "kwinrc",
                "--group",
                "Plugins",
                "--key",
                "blurEnabled",
                bool_str,
            ])
            .status();
        let _ = Command::new("kwriteconfig6")
            .args([
                "--file",
                "kwinrc",
                "--group",
                "Plugins",
                "--key",
                "contrastEnabled",
                bool_str,
            ])
            .status();
        actions.push("kwriteconfig6");
    }

    if has_graphical {
        if Command::new("plasma-apply-desktoptheme")
            .arg(mode.plasma_theme_name())
            .status()
            .is_ok_and(|s| s.success())
        {
            actions.push("plasma-apply-desktoptheme");
        }
        if Command::new("qdbus6")
            .args(["org.kde.KWin", "/KWin", "reconfigure"])
            .status()
            .is_ok_and(|s| s.success())
        {
            actions.push("kwin-reconfigure");
        }
    }

    if actions.is_empty() {
        "config-files".to_owned()
    } else {
        actions.join("+")
    }
}

#[cfg(not(target_os = "linux"))]
fn apply_live_kde_session(_mode: VisualThemeMode) -> String {
    "config-files".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths(tag: &str) -> VisualThemePaths {
        let root =
            std::env::temp_dir().join(format!("lottus-theme-mode-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let user_cfg = root.join("user");
        let skel_cfg = root.join("skel");
        let _ = fs::create_dir_all(&user_cfg);
        let _ = fs::create_dir_all(&skel_cfg);
        VisualThemePaths {
            plasmarc_path: user_cfg.join("plasmarc"),
            kwinrc_path: user_cfg.join("kwinrc"),
            kdeglobals_path: user_cfg.join("kdeglobals"),
            skel_plasmarc_path: skel_cfg.join("plasmarc"),
            skel_kwinrc_path: skel_cfg.join("kwinrc"),
            skel_kdeglobals_path: skel_cfg.join("kdeglobals"),
            apply_live: false,
        }
    }

    #[test]
    fn slug_parsing_handles_aliases_and_rejects_unknown() {
        assert_eq!(
            VisualThemeMode::from_slug("liquid-glass"),
            Some(VisualThemeMode::LiquidGlass)
        );
        assert_eq!(
            VisualThemeMode::from_slug("Lottus-LiquidGlass-Obsidian"),
            Some(VisualThemeMode::LiquidGlass)
        );
        assert_eq!(
            VisualThemeMode::from_slug("obsidian-solid"),
            Some(VisualThemeMode::ObsidianSolid)
        );
        assert_eq!(
            VisualThemeMode::from_slug("solid"),
            Some(VisualThemeMode::ObsidianSolid)
        );
        assert_eq!(VisualThemeMode::from_slug("latte"), None);
    }

    #[test]
    fn probe_defaults_to_liquid_glass_from_skel_with_gaming_safe_flags() {
        let paths = temp_paths("skel-default");
        fs::write(
            &paths.skel_plasmarc_path,
            "[Theme]\nname=Lottus-LiquidGlass-Obsidian\n",
        )
        .expect("write skel plasmarc");
        fs::write(
            &paths.skel_kwinrc_path,
            "[Compositing]\nAllowTearing=true\nLatencyPolicy=Low\n\n\
             [Plugins]\nblurEnabled=true\ncontrastEnabled=true\nmagiclampEnabled=true\nscaleEnabled=true\n\n\
             [Wayland]\nAdaptiveSync=Automatic\n",
        )
        .expect("write skel kwinrc");
        fs::write(
            &paths.skel_kdeglobals_path,
            "[KDE]\nAnimationDurationFactor=0.8\n",
        )
        .expect("write skel kdeglobals");

        let status = probe_visual_theme(&paths);
        assert_eq!(status.mode, VisualThemeMode::LiquidGlass);
        assert_eq!(status.plasma_theme, LIQUID_GLASS_THEME_NAME);
        assert!(status.blur_enabled);
        assert!(status.contrast_enabled);
        assert!(status.magic_lamp_enabled);
        assert!(status.scale_enabled);
        assert_eq!(status.animation_duration_factor, "0.8");
        assert!(status.gaming_direct_scanout_safe);
    }

    #[test]
    fn apply_switches_to_obsidian_solid_and_back_preserving_all_kwin_keys() {
        let paths = temp_paths("toggle");
        fs::write(
            &paths.skel_plasmarc_path,
            "[Theme]\nname=Lottus-LiquidGlass-Obsidian\n",
        )
        .expect("write skel plasmarc");
        fs::write(
            &paths.skel_kwinrc_path,
            "[Compositing]\nAllowTearing=true\nLatencyPolicy=Low\n\n\
             [Effect-magiclamp]\nAnimationDuration=180\n\n\
             [Plugins]\nblurEnabled=true\ncontrastEnabled=true\nmagiclampEnabled=true\nscaleEnabled=true\n\n\
             [Wayland]\nAdaptiveSync=Automatic\n\n\
             [org.kde.kdecoration2]\nButtonsOnLeft=\nButtonsOnRight=XIA\n",
        )
        .expect("write skel kwinrc");

        let solid = apply_visual_theme(&paths, VisualThemeMode::ObsidianSolid)
            .expect("apply obsidian-solid");
        assert_eq!(solid.mode, VisualThemeMode::ObsidianSolid);
        assert_eq!(solid.plasma_theme, OBSIDIAN_SOLID_THEME_NAME);
        assert!(!solid.blur_enabled);
        assert!(!solid.contrast_enabled);
        assert!(solid.magic_lamp_enabled);
        assert!(solid.gaming_direct_scanout_safe);

        let kwin_after_solid = fs::read_to_string(&paths.kwinrc_path).expect("read kwinrc");
        assert!(kwin_after_solid.contains("AllowTearing=true"));
        assert!(kwin_after_solid.contains("LatencyPolicy=Low"));
        assert!(kwin_after_solid.contains("AdaptiveSync=Automatic"));
        assert!(kwin_after_solid.contains("ButtonsOnRight=XIA"));
        assert!(kwin_after_solid.contains("AnimationDuration=180"));
        assert!(kwin_after_solid.contains("blurEnabled=false"));
        assert!(kwin_after_solid.contains("contrastEnabled=false"));

        let glass =
            apply_visual_theme(&paths, VisualThemeMode::LiquidGlass).expect("apply liquid-glass");
        assert_eq!(glass.mode, VisualThemeMode::LiquidGlass);
        assert_eq!(glass.plasma_theme, LIQUID_GLASS_THEME_NAME);
        assert!(glass.blur_enabled);
        assert!(glass.contrast_enabled);
        assert!(glass.gaming_direct_scanout_safe);
    }

    #[test]
    fn apply_is_idempotent_and_never_duplicates_ini_keys() {
        let paths = temp_paths("idempotent");
        apply_visual_theme(&paths, VisualThemeMode::ObsidianSolid).expect("first");
        apply_visual_theme(&paths, VisualThemeMode::ObsidianSolid).expect("second");
        apply_visual_theme(&paths, VisualThemeMode::LiquidGlass).expect("third");
        apply_visual_theme(&paths, VisualThemeMode::LiquidGlass).expect("fourth");

        let plasmarc = fs::read_to_string(&paths.plasmarc_path).expect("plasmarc");
        let kwinrc = fs::read_to_string(&paths.kwinrc_path).expect("kwinrc");
        assert_eq!(plasmarc.matches("name=").count(), 1);
        assert_eq!(kwinrc.matches("blurEnabled=").count(), 1);
        assert_eq!(kwinrc.matches("contrastEnabled=").count(), 1);
    }

    #[test]
    fn upsert_ini_value_handles_missing_sections_and_existing_keys_cleanly() {
        let created = upsert_ini_value("", "Theme", "name", LIQUID_GLASS_THEME_NAME);
        assert_eq!(created, "[Theme]\nname=Lottus-LiquidGlass-Obsidian\n");

        let appended = upsert_ini_value(&created, "Plugins", "blurEnabled", "true");
        assert_eq!(
            appended,
            "[Theme]\nname=Lottus-LiquidGlass-Obsidian\n\n[Plugins]\nblurEnabled=true\n"
        );

        let updated = upsert_ini_value(&appended, "Plugins", "blurEnabled", "false");
        assert_eq!(
            updated,
            "[Theme]\nname=Lottus-LiquidGlass-Obsidian\n\n[Plugins]\nblurEnabled=false\n"
        );
    }
}
