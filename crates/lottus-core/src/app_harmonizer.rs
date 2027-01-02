//! **Lottus App Harmonizer (Layer 3)** — Safe, reversible per-application visual compatibility
//! engine (`#![forbid(unsafe_code)]`).
//!
//! Operates strictly in user space:
//! - Native & `AppImage` desktop entries: creates/updates controlled overrides in
//!   `~/.local/share/applications/<id>.desktop` tagged with `# Managed by Lottus App Harmonizer`
//!   (and backs up user-only `.desktop` files before rewriting so 1-click `reset` restores them).
//! - `Flatpak` applications: writes reversible overrides in
//!   `~/.local/share/flatpak/overrides/<app-id>` tagged with `# Managed by Lottus App Harmonizer`
//!   (backing up any prior user override so `reset` restores the exact previous state).
//! - **NEVER** mutates `/usr/bin/*` or `/usr/share/applications/*`, and **NEVER** forces global
//!   `Wayland` environment variables across the whole system.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{CoreResult, PlatformError};

/// Header marker identifying files owned and safely removable by **Lottus App Harmonizer**.
pub const HARMONIZER_MANAGED_MARKER: &str = "# Managed by Lottus App Harmonizer";

const HARMONIZER_PROFILE_PREFIX: &str = "# Lottus-Harmonizer-Profile:";
const HARMONIZER_ORIGIN_PREFIX: &str = "# Lottus-Harmonizer-Origin:";

/// Target display rendering backend for a single application override.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RenderBackend {
    /// Respect the system and application default behavior.
    #[default]
    Auto,
    /// Prefer native `Wayland` rendering for sharper `HiDPI` text and lower latency.
    Wayland,
    /// Run under `X11` / `XWayland` compatibility mode for legacy apps that flicker or mis-size.
    X11,
}

impl RenderBackend {
    /// Canonical CLI/JSON slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Wayland => "wayland",
            Self::X11 => "x11",
        }
    }

    /// Human-readable Portuguese label for UI and CLI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automático",
            Self::Wayland => "Wayland Nativo",
            Self::X11 => "Compatibilidade X11",
        }
    }

    /// Parses a CLI or profile slug cleanly.
    #[must_use]
    pub fn from_slug(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" | "default" | "automatico" | "automático" => Some(Self::Auto),
            "wayland" | "native-wayland" => Some(Self::Wayland),
            "x11" | "xwayland" | "xcb" => Some(Self::X11),
            _ => None,
        }
    }
}

/// Per-application UI scale factor override.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AppScaleFactor {
    /// Inherit desktop compositor / toolkit scaling automatically.
    #[default]
    #[serde(rename = "auto")]
    Auto,
    /// Force `100%` (`1.0x`) scaling.
    #[serde(rename = "100")]
    Scale100,
    /// Force `125%` (`1.25x`) scaling.
    #[serde(rename = "125")]
    Scale125,
    /// Force `150%` (`1.5x`) scaling.
    #[serde(rename = "150")]
    Scale150,
    /// Force `175%` (`1.75x`) scaling.
    #[serde(rename = "175")]
    Scale175,
    /// Force `200%` (`2.0x`) scaling.
    #[serde(rename = "200")]
    Scale200,
}

impl AppScaleFactor {
    /// Canonical CLI/JSON slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Scale100 => "100",
            Self::Scale125 => "125",
            Self::Scale150 => "150",
            Self::Scale175 => "175",
            Self::Scale200 => "200",
        }
    }

    /// Human-readable Portuguese label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automática",
            Self::Scale100 => "100%",
            Self::Scale125 => "125%",
            Self::Scale150 => "150%",
            Self::Scale175 => "175%",
            Self::Scale200 => "200%",
        }
    }

    /// Decimal multiplier passed to `Electron` / `Qt` / `GTK` scale variables.
    #[must_use]
    pub const fn multiplier(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Scale100 => Some("1"),
            Self::Scale125 => Some("1.25"),
            Self::Scale150 => Some("1.5"),
            Self::Scale175 => Some("1.75"),
            Self::Scale200 => Some("2"),
        }
    }

    /// Parses a CLI or profile slug cleanly (accepts `"125"` or `"125%"`).
    #[must_use]
    pub fn from_slug(raw: &str) -> Option<Self> {
        let cleaned = raw.trim().trim_end_matches('%').to_ascii_lowercase();
        match cleaned.as_str() {
            "auto" | "automatica" | "automática" => Some(Self::Auto),
            "100" | "1" | "1.0" => Some(Self::Scale100),
            "125" | "1.25" => Some(Self::Scale125),
            "150" | "1.5" | "1.50" => Some(Self::Scale150),
            "175" | "1.75" => Some(Self::Scale175),
            "200" | "2" | "2.0" => Some(Self::Scale200),
            _ => None,
        }
    }
}

/// Visual appearance override mode for a single application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppAppearanceMode {
    /// Inherit desktop defaults.
    #[default]
    Auto,
    /// Reinforce dark **Purple Obsidian** color scheme, `KDE` portals, and `WhiteSur` cursor hints.
    PurpleObsidian,
}

impl AppAppearanceMode {
    /// Canonical CLI/JSON slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::PurpleObsidian => "purple-obsidian",
        }
    }

    /// Human-readable Portuguese label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Padrão do Sistema",
            Self::PurpleObsidian => "Purple Obsidian",
        }
    }

    /// Parses a CLI or profile slug cleanly.
    #[must_use]
    pub fn from_slug(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" | "default" | "padrao" | "padrão" => Some(Self::Auto),
            "purple-obsidian" | "purple_obsidian" | "obsidian" | "dark" => {
                Some(Self::PurpleObsidian)
            }
            _ => None,
        }
    }
}

/// Packaging origin of a discovered desktop application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppKind {
    /// Native system package or user-installed `AppImage` / `.desktop` entry.
    NativeDesktop,
    /// Sandboxed `Flatpak` application managed via `~/.local/share/flatpak/overrides/`.
    Flatpak,
}

impl AppKind {
    /// Machine-readable slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::NativeDesktop => "native",
            Self::Flatpak => "flatpak",
        }
    }

    /// Localized Portuguese badge label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NativeDesktop => "Nativo",
            Self::Flatpak => "Flatpak",
        }
    }
}

/// Best-effort UI toolkit hint used to inject clean, toolkit-appropriate flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppToolkit {
    /// `Electron` / `Chromium` / `CEF` application.
    Electron,
    /// `Qt` 5 or `Qt` 6 application.
    Qt,
    /// `GTK` 3, `GTK` 4, or `Libadwaita` application.
    Gtk,
    /// `Java` / `Swing` / `AWT` application.
    Java,
    /// `Wine` / `Proton` / `Steam` launcher or Windows app.
    Wine,
    /// Generic or unknown toolkit.
    Generic,
}

impl AppToolkit {
    /// Machine-readable slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Electron => "electron",
            Self::Qt => "qt",
            Self::Gtk => "gtk",
            Self::Java => "java",
            Self::Wine => "wine",
            Self::Generic => "generic",
        }
    }

    /// Human-readable label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Electron => "Electron / Chromium",
            Self::Qt => "Qt / KDE",
            Self::Gtk => "GTK / Libadwaita",
            Self::Java => "Java / Swing",
            Self::Wine => "Wine / Proton",
            Self::Generic => "Genérico",
        }
    }
}

/// Selected per-application compatibility profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HarmonizerProfile {
    /// Display backend override (`auto`, `wayland`, `x11`).
    pub backend: RenderBackend,
    /// UI scaling factor (`auto`, `100`..`200`).
    pub scale: AppScaleFactor,
    /// Visual appearance reinforcement (`auto`, `purple-obsidian`).
    pub appearance: AppAppearanceMode,
}

impl HarmonizerProfile {
    /// Returns `true` when all settings are set to `Auto` (no custom override needed).
    #[must_use]
    pub const fn is_default(self) -> bool {
        matches!(self.backend, RenderBackend::Auto)
            && matches!(self.scale, AppScaleFactor::Auto)
            && matches!(self.appearance, AppAppearanceMode::Auto)
    }

    /// Formats a compact human-readable Portuguese summary.
    #[must_use]
    pub fn summary_label(self) -> String {
        if self.is_default() {
            return "Padrão do sistema (Camadas 1 e 2 ativas)".to_owned();
        }
        format!(
            "{} · Escala {} · {}",
            self.backend.label(),
            self.scale.label(),
            self.appearance.label()
        )
    }

    fn encode_meta(self) -> String {
        format!(
            "backend={};scale={};appearance={}",
            self.backend.slug(),
            self.scale.slug(),
            self.appearance.slug()
        )
    }

    fn decode_meta(raw: &str) -> Option<Self> {
        let mut backend = RenderBackend::Auto;
        let mut scale = AppScaleFactor::Auto;
        let mut appearance = AppAppearanceMode::Auto;
        let mut matched = false;
        for part in raw.split(';') {
            let Some((k, v)) = part.trim().split_once('=') else {
                continue;
            };
            match k.trim() {
                "backend" => {
                    backend = RenderBackend::from_slug(v)?;
                    matched = true;
                }
                "scale" => {
                    scale = AppScaleFactor::from_slug(v)?;
                    matched = true;
                }
                "appearance" => {
                    appearance = AppAppearanceMode::from_slug(v)?;
                    matched = true;
                }
                _ => {}
            }
        }
        matched.then_some(Self {
            backend,
            scale,
            appearance,
        })
    }
}

/// Curated recommended profile shipped in `lottus-core` for well-known desktop applications.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuratedAppRecommendation {
    /// Canonical recommendation slug.
    pub id: String,
    /// Friendly application name.
    pub name: String,
    /// Case-insensitive desktop/Flatpak ID patterns matched by this entry.
    pub match_patterns: Vec<String>,
    /// Known toolkit family.
    pub toolkit: AppToolkit,
    /// Recommended safe compatibility profile.
    pub recommended: HarmonizerProfile,
    /// Concise Portuguese explanation shown in the UI and CLI.
    pub reason: String,
}

/// Discovered desktop or `Flatpak` application and its current harmonization status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonizedAppEntry {
    /// Stable application identifier (desktop ID without `.desktop`, or `Flatpak` app ID).
    pub id: String,
    /// Display name parsed from `.desktop`.
    pub name: String,
    /// Short description parsed from `.desktop`.
    pub comment: String,
    /// Icon name or path parsed from `.desktop`.
    pub icon: String,
    /// Packaging kind (`native` or `flatpak`).
    pub kind: AppKind,
    /// Localized kind badge.
    pub kind_label: String,
    /// Detected toolkit family.
    pub toolkit: AppToolkit,
    /// Localized toolkit badge.
    pub toolkit_label: String,
    /// Path to the base `.desktop` entry.
    pub source_desktop_path: String,
    /// Active user override file path, if currently managed by **Lottus App Harmonizer**.
    pub override_path: Option<String>,
    /// `true` when an active user-space override managed by `LottusOS` is applied.
    pub managed_by_lottus: bool,
    /// Active profile (`Auto` when unmanaged).
    pub active_profile: HarmonizerProfile,
    /// Optional curated recommendation for this application.
    pub curated_profile: Option<HarmonizerProfile>,
    /// Optional explanation for the curated recommendation.
    pub curated_reason: Option<String>,
    /// Concise Portuguese status summary.
    pub summary: String,
}

/// Result returned after applying or resetting a per-application profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonizerMutationReport {
    /// Operation performed (`"apply"` or `"reset"`).
    pub action: String,
    /// Updated application status snapshot.
    pub app: HarmonizedAppEntry,
    /// User-space override file path written or removed.
    pub override_path: Option<String>,
    /// Clear Portuguese feedback message.
    pub message: String,
}

/// Injectable directory layout enabling deterministic offline unit tests and clean host probes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarmonizerPaths {
    /// Read-only system desktop application directories (e.g. `/usr/share/applications`).
    pub system_desktop_dirs: Vec<PathBuf>,
    /// Writable user desktop override directory (`~/.local/share/applications`).
    pub user_desktop_dir: PathBuf,
    /// Exported `Flatpak` `.desktop` directories (system & user).
    pub flatpak_desktop_dirs: Vec<PathBuf>,
    /// Writable user `Flatpak` overrides directory (`~/.local/share/flatpak/overrides`).
    pub flatpak_user_overrides_dir: PathBuf,
    /// Backup directory preserving user-only `.desktop` or pre-existing `Flatpak` overrides for 1-click reset.
    pub backup_dir: PathBuf,
}

impl HarmonizerPaths {
    /// Resolves standard XDG/Linux user-space paths for the running user.
    #[must_use]
    pub fn host() -> Self {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from);
        let xdg_data_home = std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map_or_else(|| home.join(".local/share"), PathBuf::from);

        Self {
            system_desktop_dirs: vec![
                PathBuf::from("/usr/share/applications"),
                PathBuf::from("/usr/local/share/applications"),
            ],
            user_desktop_dir: xdg_data_home.join("applications"),
            flatpak_desktop_dirs: vec![
                PathBuf::from("/var/lib/flatpak/exports/share/applications"),
                xdg_data_home.join("flatpak/exports/share/applications"),
            ],
            flatpak_user_overrides_dir: xdg_data_home.join("flatpak/overrides"),
            backup_dir: xdg_data_home.join("lottus/harmonizer-backups"),
        }
    }
}

/// Returns the built-in catalog of curated safe recommendations for popular desktop apps.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn curated_recommendations() -> Vec<CuratedAppRecommendation> {
    vec![
        CuratedAppRecommendation {
            id: "discord".to_owned(),
            name: "Discord".to_owned(),
            match_patterns: vec![
                "discord".to_owned(),
                "com.discordapp.discord".to_owned(),
                "vesktop".to_owned(),
                "dev.vencord.vesktop".to_owned(),
            ],
            toolkit: AppToolkit::Electron,
            recommended: HarmonizerProfile {
                backend: RenderBackend::Wayland,
                scale: AppScaleFactor::Auto,
                appearance: AppAppearanceMode::PurpleObsidian,
            },
            reason: "Ativa Wayland nativo para texto nítido sem borrado e integração limpa de tela.".to_owned(),
        },
        CuratedAppRecommendation {
            id: "vscode".to_owned(),
            name: "Visual Studio Code".to_owned(),
            match_patterns: vec![
                "code".to_owned(),
                "code-oss".to_owned(),
                "visual-studio-code".to_owned(),
                "com.visualstudio.code".to_owned(),
                "com.vscodium.codium".to_owned(),
            ],
            toolkit: AppToolkit::Electron,
            recommended: HarmonizerProfile {
                backend: RenderBackend::Wayland,
                scale: AppScaleFactor::Auto,
                appearance: AppAppearanceMode::PurpleObsidian,
            },
            reason: "Usa Ozone Wayland nativo para fontes cristalinas em telas HiDPI e 4K.".to_owned(),
        },
        CuratedAppRecommendation {
            id: "obsidian".to_owned(),
            name: "Obsidian".to_owned(),
            match_patterns: vec!["obsidian".to_owned(), "md.obsidian.obsidian".to_owned()],
            toolkit: AppToolkit::Electron,
            recommended: HarmonizerProfile {
                backend: RenderBackend::Wayland,
                scale: AppScaleFactor::Auto,
                appearance: AppAppearanceMode::PurpleObsidian,
            },
            reason: "Nitidez nativa em Wayland com aparência escura Purple Obsidian consistente.".to_owned(),
        },
        CuratedAppRecommendation {
            id: "spotify".to_owned(),
            name: "Spotify".to_owned(),
            match_patterns: vec![
                "spotify".to_owned(),
                "spotify-launcher".to_owned(),
                "com.spotify.client".to_owned(),
            ],
            toolkit: AppToolkit::Electron,
            recommended: HarmonizerProfile {
                backend: RenderBackend::Wayland,
                scale: AppScaleFactor::Auto,
                appearance: AppAppearanceMode::PurpleObsidian,
            },
            reason: "Evita interface borrada no XWayland usando renderização Wayland nativa.".to_owned(),
        },
        CuratedAppRecommendation {
            id: "heroic".to_owned(),
            name: "Heroic Games Launcher".to_owned(),
            match_patterns: vec![
                "heroic".to_owned(),
                "heroic-games-launcher".to_owned(),
                "com.heroicgameslauncher.hgl".to_owned(),
            ],
            toolkit: AppToolkit::Electron,
            recommended: HarmonizerProfile {
                backend: RenderBackend::Wayland,
                scale: AppScaleFactor::Auto,
                appearance: AppAppearanceMode::PurpleObsidian,
            },
            reason: "Mantém a loja e biblioteca nítidas em Wayland preservando Wine/Proton intactos.".to_owned(),
        },
        CuratedAppRecommendation {
            id: "obs-studio".to_owned(),
            name: "OBS Studio".to_owned(),
            match_patterns: vec![
                "com.obsproject.studio".to_owned(),
                "obs".to_owned(),
                "obs-studio".to_owned(),
            ],
            toolkit: AppToolkit::Qt,
            recommended: HarmonizerProfile {
                backend: RenderBackend::Wayland,
                scale: AppScaleFactor::Auto,
                appearance: AppAppearanceMode::PurpleObsidian,
            },
            reason: "Prioriza Qt Wayland nativo para captura PipeWire sem artefatos e tema KDE integrado.".to_owned(),
        },
        CuratedAppRecommendation {
            id: "steam".to_owned(),
            name: "Steam".to_owned(),
            match_patterns: vec![
                "steam".to_owned(),
                "steam-native".to_owned(),
                "com.valvesoftware.steam".to_owned(),
            ],
            toolkit: AppToolkit::Wine,
            recommended: HarmonizerProfile {
                backend: RenderBackend::X11,
                scale: AppScaleFactor::Auto,
                appearance: AppAppearanceMode::Auto,
            },
            reason: "Mantém o cliente Steam estável em XWayland (evita menus fora de posição na NVIDIA).".to_owned(),
        },
        CuratedAppRecommendation {
            id: "gimp".to_owned(),
            name: "GIMP".to_owned(),
            match_patterns: vec!["gimp".to_owned(), "org.gimp.gimp".to_owned()],
            toolkit: AppToolkit::Gtk,
            recommended: HarmonizerProfile {
                backend: RenderBackend::X11,
                scale: AppScaleFactor::Auto,
                appearance: AppAppearanceMode::PurpleObsidian,
            },
            reason: "Modo X11 estável para diálogos flutuantes e mesas digitalizadoras com aparência escura.".to_owned(),
        },
    ]
}

fn harmonizer_err(message: impl Into<String>) -> PlatformError {
    PlatformError::Backend {
        backend: "app_harmonizer",
        message: message.into(),
    }
}

fn io_err(path: &Path, err: &std::io::Error) -> PlatformError {
    harmonizer_err(format!("{}: {err}", path.display()))
}

/// Discovers installed desktop and `Flatpak` applications along with their harmonization state.
#[must_use]
pub fn list_installed_apps(paths: &HarmonizerPaths) -> Vec<HarmonizedAppEntry> {
    let curated = curated_recommendations();
    let mut apps_by_id: BTreeMap<String, HarmonizedAppEntry> = BTreeMap::new();

    // 1. System native .desktop entries
    for dir in &paths.system_desktop_dirs {
        collect_desktop_dir(
            dir,
            AppKind::NativeDesktop,
            false,
            paths,
            &curated,
            &mut apps_by_id,
        );
    }

    // 2. Flatpak exported .desktop entries (system + user)
    for dir in &paths.flatpak_desktop_dirs {
        collect_desktop_dir(
            dir,
            AppKind::Flatpak,
            false,
            paths,
            &curated,
            &mut apps_by_id,
        );
    }

    // 3. User-level ~/.local/share/applications/ entries (overrides or AppImages)
    collect_desktop_dir(
        &paths.user_desktop_dir,
        AppKind::NativeDesktop,
        true,
        paths,
        &curated,
        &mut apps_by_id,
    );

    let mut list: Vec<HarmonizedAppEntry> = apps_by_id.into_values().collect();
    list.sort_by(|a, b| {
        b.managed_by_lottus
            .cmp(&a.managed_by_lottus)
            .then_with(|| {
                b.curated_profile
                    .is_some()
                    .cmp(&a.curated_profile.is_some())
            })
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
            .then_with(|| a.id.cmp(&b.id))
    });
    list
}

/// Convenience wrapper inspecting applications on the current host.
#[must_use]
pub fn list_host_installed_apps() -> Vec<HarmonizedAppEntry> {
    list_installed_apps(&HarmonizerPaths::host())
}

/// Looks up one installed application by exact ID, `.desktop` filename, or case-insensitive name.
#[must_use]
pub fn get_app_status(paths: &HarmonizerPaths, app_query: &str) -> Option<HarmonizedAppEntry> {
    let apps = list_installed_apps(paths);
    find_app_match(&apps, app_query).cloned()
}

/// Convenience wrapper querying one application on the current host.
#[must_use]
pub fn get_host_app_status(app_query: &str) -> Option<HarmonizedAppEntry> {
    get_app_status(&HarmonizerPaths::host(), app_query)
}

/// Applies a reversible user-space compatibility profile to the requested application.
///
/// If `profile.is_default()` (`auto` + `auto` + `auto`), this cleanly delegates to
/// [`reset_app_profile`] so no unnecessary override file remains on disk.
pub fn apply_app_profile(
    paths: &HarmonizerPaths,
    app_query: &str,
    profile: HarmonizerProfile,
) -> CoreResult<HarmonizerMutationReport> {
    let needle = validate_app_query(app_query)?;
    let apps = list_installed_apps(paths);
    let Some(target) = find_app_match(&apps, needle).cloned() else {
        return Err(PlatformError::NotFound {
            resource: "application",
            id: needle.to_owned(),
        });
    };

    if profile.is_default() {
        return reset_app_profile(paths, &target.id);
    }

    let override_path = match target.kind {
        AppKind::NativeDesktop => apply_native_desktop_override(paths, &target, profile)?,
        AppKind::Flatpak => apply_flatpak_override(paths, &target, profile)?,
    };

    let updated = get_app_status(paths, &target.id).unwrap_or_else(|| {
        let mut copy = target.clone();
        copy.managed_by_lottus = true;
        copy.active_profile = profile;
        copy.override_path = Some(override_path.to_string_lossy().into_owned());
        copy.summary = profile.summary_label();
        copy
    });

    Ok(HarmonizerMutationReport {
        action: "apply".to_owned(),
        message: format!(
            "Perfil aplicado para '{}' ({}) em espaço do usuário. Reabra o aplicativo para efetivar.",
            updated.name,
            profile.summary_label()
        ),
        override_path: Some(override_path.to_string_lossy().into_owned()),
        app: updated,
    })
}

/// Convenience wrapper applying a profile on the current host.
pub fn apply_host_app_profile(
    app_query: &str,
    profile: HarmonizerProfile,
) -> CoreResult<HarmonizerMutationReport> {
    apply_app_profile(&HarmonizerPaths::host(), app_query, profile)
}

/// Removes ONLY a Lottus-managed user-space override and restores the application to its original state.
pub fn reset_app_profile(
    paths: &HarmonizerPaths,
    app_query: &str,
) -> CoreResult<HarmonizerMutationReport> {
    let needle = validate_app_query(app_query)?;
    let apps = list_installed_apps(paths);
    let Some(target) = find_app_match(&apps, needle).cloned() else {
        return Err(PlatformError::NotFound {
            resource: "application",
            id: needle.to_owned(),
        });
    };

    let removed_path = match target.kind {
        AppKind::NativeDesktop => reset_native_desktop_override(paths, &target)?,
        AppKind::Flatpak => reset_flatpak_override(paths, &target)?,
    };

    let updated = get_app_status(paths, &target.id).unwrap_or_else(|| {
        let mut copy = target.clone();
        copy.managed_by_lottus = false;
        copy.active_profile = HarmonizerProfile::default();
        copy.override_path = None;
        copy.summary = HarmonizerProfile::default().summary_label();
        copy
    });

    let message = if removed_path.is_some() {
        format!(
            "Configuração padrão restaurada para '{}'. Override do Lottus App Harmonizer removido com segurança.",
            updated.name
        )
    } else {
        format!(
            "'{}' já está usando a configuração padrão do sistema.",
            updated.name
        )
    };

    Ok(HarmonizerMutationReport {
        action: "reset".to_owned(),
        app: updated,
        override_path: removed_path.map(|p| p.to_string_lossy().into_owned()),
        message,
    })
}

/// Convenience wrapper resetting an application on the current host.
pub fn reset_host_app_profile(app_query: &str) -> CoreResult<HarmonizerMutationReport> {
    reset_app_profile(&HarmonizerPaths::host(), app_query)
}

fn validate_app_query(raw: &str) -> CoreResult<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(harmonizer_err("informe o ID ou nome do aplicativo"));
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains("..") {
        return Err(harmonizer_err(format!(
            "identificador de aplicativo inválido: '{trimmed}'"
        )));
    }
    Ok(trimmed)
}

fn find_app_match<'a>(
    apps: &'a [HarmonizedAppEntry],
    raw_query: &str,
) -> Option<&'a HarmonizedAppEntry> {
    let trimmed = raw_query.trim().trim_end_matches(".desktop");
    let lower = trimmed.to_ascii_lowercase();

    apps.iter()
        .find(|app| app.id.eq_ignore_ascii_case(trimmed))
        .or_else(|| {
            apps.iter()
                .find(|app| app.name.eq_ignore_ascii_case(trimmed))
        })
        .or_else(|| {
            apps.iter().find(|app| {
                app.id.to_ascii_lowercase().ends_with(&format!(".{lower}"))
                    || app.name.to_ascii_lowercase().contains(&lower)
            })
        })
}

fn collect_desktop_dir(
    dir: &Path,
    kind: AppKind,
    is_user_dir: bool,
    paths: &HarmonizerPaths,
    curated: &[CuratedAppRecommendation],
    out: &mut BTreeMap<String, HarmonizedAppEntry>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("desktop"))
        .collect();
    files.sort();

    for path in files {
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let id = stem.to_owned();
        if id.is_empty() || id.contains('/') || id.contains("..") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let Some(meta) = parse_desktop_metadata(&content) else {
            continue;
        };
        let is_managed_desktop = is_user_dir && is_managed_content(&content);
        if (meta.no_display || meta.hidden) && !is_managed_desktop {
            continue;
        }

        let effective_kind = if kind == AppKind::Flatpak
            || (!is_user_dir && is_flatpak_exec(&meta.exec))
            || out
                .get(&id)
                .is_some_and(|existing| existing.kind == AppKind::Flatpak)
        {
            AppKind::Flatpak
        } else {
            AppKind::NativeDesktop
        };

        let curated_match = find_curated_match(&id, &meta.name, &meta.exec, curated);
        let toolkit = curated_match.map_or_else(
            || infer_toolkit(&id, &meta.exec, &meta.categories),
            |c| c.toolkit,
        );

        let (managed_by_lottus, active_profile, override_path) = match effective_kind {
            AppKind::NativeDesktop => {
                if is_managed_desktop {
                    let prof = parse_profile_header(&content).unwrap_or_default();
                    (true, prof, Some(path.to_string_lossy().into_owned()))
                } else {
                    (false, HarmonizerProfile::default(), None)
                }
            }
            AppKind::Flatpak => {
                let fp_override = paths.flatpak_user_overrides_dir.join(&id);
                if let Ok(fp_content) = fs::read_to_string(&fp_override)
                    && is_managed_content(&fp_content)
                {
                    let prof = parse_profile_header(&fp_content).unwrap_or_default();
                    (true, prof, Some(fp_override.to_string_lossy().into_owned()))
                } else {
                    (false, HarmonizerProfile::default(), None)
                }
            }
        };

        let source_desktop_path = if is_managed_desktop {
            out.get(&id).map_or_else(
                || path.to_string_lossy().into_owned(),
                |prev| prev.source_desktop_path.clone(),
            )
        } else {
            path.to_string_lossy().into_owned()
        };

        let entry = HarmonizedAppEntry {
            id: id.clone(),
            name: meta.name,
            comment: meta.comment,
            icon: meta.icon,
            kind: effective_kind,
            kind_label: effective_kind.label().to_owned(),
            toolkit,
            toolkit_label: toolkit.label().to_owned(),
            source_desktop_path,
            override_path,
            managed_by_lottus,
            active_profile,
            curated_profile: curated_match.map(|c| c.recommended),
            curated_reason: curated_match.map(|c| c.reason.clone()),
            summary: active_profile.summary_label(),
        };

        // Keep Flatpak entries from being downgraded by unrelated native lookups,
        // while allowing managed user overrides to update native entries cleanly.
        if let Some(existing) = out.get(&id)
            && existing.kind == AppKind::Flatpak
            && effective_kind == AppKind::NativeDesktop
            && !is_managed_desktop
        {
            continue;
        }
        out.insert(id, entry);
    }
}

#[derive(Debug, Clone)]
struct DesktopMetadata {
    name: String,
    comment: String,
    icon: String,
    exec: String,
    categories: String,
    no_display: bool,
    hidden: bool,
}

fn parse_desktop_metadata(content: &str) -> Option<DesktopMetadata> {
    let mut in_desktop_entry = false;
    let mut entry_type = String::new();
    let mut name = String::new();
    let mut name_pt_br = String::new();
    let mut comment = String::new();
    let mut comment_pt_br = String::new();
    let mut generic_name = String::new();
    let mut icon = String::new();
    let mut exec = String::new();
    let mut categories = String::new();
    let mut no_display = false;
    let mut hidden = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let k = key.trim();
        let v = value.trim();
        match k {
            "Type" => v.clone_into(&mut entry_type),
            "Name" => v.clone_into(&mut name),
            "Name[pt_BR]" => v.clone_into(&mut name_pt_br),
            "Comment" => v.clone_into(&mut comment),
            "Comment[pt_BR]" => v.clone_into(&mut comment_pt_br),
            "GenericName" | "GenericName[pt_BR]" if generic_name.is_empty() => {
                v.clone_into(&mut generic_name);
            }
            "Icon" => v.clone_into(&mut icon),
            "Exec" => v.clone_into(&mut exec),
            "Categories" => v.clone_into(&mut categories),
            "NoDisplay" => no_display = v.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = v.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }

    if !entry_type.eq_ignore_ascii_case("Application") || exec.is_empty() {
        return None;
    }

    let resolved_name = if !name_pt_br.is_empty() {
        name_pt_br
    } else if !name.is_empty() {
        name
    } else {
        return None;
    };

    let resolved_comment = if !comment_pt_br.is_empty() {
        comment_pt_br
    } else if !comment.is_empty() {
        comment
    } else {
        generic_name
    };

    Some(DesktopMetadata {
        name: resolved_name,
        comment: resolved_comment,
        icon,
        exec,
        categories,
        no_display,
        hidden,
    })
}

fn is_managed_content(content: &str) -> bool {
    content
        .lines()
        .take(6)
        .any(|l| l.trim() == HARMONIZER_MANAGED_MARKER)
}

fn parse_profile_header(content: &str) -> Option<HarmonizerProfile> {
    for line in content.lines().take(6) {
        if let Some(rest) = line.trim().strip_prefix(HARMONIZER_PROFILE_PREFIX) {
            return HarmonizerProfile::decode_meta(rest.trim());
        }
    }
    None
}

fn is_user_only_origin(content: &str) -> bool {
    content.lines().take(6).any(|l| {
        l.trim()
            .strip_prefix(HARMONIZER_ORIGIN_PREFIX)
            .is_some_and(|v| v.trim() == "user-only")
    })
}

fn is_flatpak_exec(exec: &str) -> bool {
    let lower = exec.to_ascii_lowercase();
    lower.contains("flatpak run") || lower.contains("/bin/flatpak run")
}

fn find_curated_match<'a>(
    id: &str,
    name: &str,
    exec: &str,
    curated: &'a [CuratedAppRecommendation],
) -> Option<&'a CuratedAppRecommendation> {
    let id_l = id.to_ascii_lowercase();
    let name_l = name.to_ascii_lowercase();
    let exec_l = exec.to_ascii_lowercase();
    curated.iter().find(|rec| {
        rec.match_patterns.iter().any(|pat| {
            let p = pat.to_ascii_lowercase();
            id_l == p
                || id_l.ends_with(&format!(".{p}"))
                || name_l == rec.name.to_ascii_lowercase()
                || exec_l
                    .split_whitespace()
                    .any(|tok| tok.trim_matches('"').ends_with(&format!("/{p}")) || tok == p)
        })
    })
}

fn infer_toolkit(id: &str, exec: &str, categories: &str) -> AppToolkit {
    let hay = format!(
        "{} {} {}",
        id.to_ascii_lowercase(),
        exec.to_ascii_lowercase(),
        categories.to_ascii_lowercase()
    );
    if hay.contains("electron")
        || hay.contains("chromium")
        || hay.contains("discord")
        || hay.contains("vesktop")
        || hay.contains("obsidian")
        || hay.contains("spotify")
        || hay.contains("heroic")
        || hay.contains("vscode")
        || hay.contains("/code")
        || hay.contains("codium")
    {
        AppToolkit::Electron
    } else if hay.contains("java")
        || hay.contains(".jar")
        || hay.contains("jetbrains")
        || hay.contains("minecraft")
    {
        AppToolkit::Java
    } else if hay.contains("wine")
        || hay.contains("proton")
        || hay.contains("steam")
        || hay.contains("lutris")
        || hay.contains("bottles")
    {
        AppToolkit::Wine
    } else if hay.contains("qt")
        || hay.contains("kde")
        || hay.contains("org.kde.")
        || hay.contains("obs")
        || hay.contains("kdenlive")
        || hay.contains("lottus-")
        || hay.contains("haruna")
        || hay.contains("elisa")
    {
        AppToolkit::Qt
    } else if hay.contains("gtk")
        || hay.contains("gnome")
        || hay.contains("org.gnome.")
        || hay.contains("gimp")
        || hay.contains("inkscape")
        || hay.contains("firefox")
    {
        AppToolkit::Gtk
    } else {
        AppToolkit::Generic
    }
}

fn apply_native_desktop_override(
    paths: &HarmonizerPaths,
    target: &HarmonizedAppEntry,
    profile: HarmonizerProfile,
) -> CoreResult<PathBuf> {
    let user_file = paths
        .user_desktop_dir
        .join(format!("{}.desktop", target.id));
    let backup_file = paths
        .backup_dir
        .join("desktop")
        .join(format!("{}.desktop", target.id));

    let system_source = paths
        .system_desktop_dirs
        .iter()
        .map(|d| d.join(format!("{}.desktop", target.id)))
        .find(|p| p.is_file());

    let (base_content, origin_tag) = if let Some(sys_path) = system_source {
        (
            fs::read_to_string(&sys_path).map_err(|e| io_err(&sys_path, &e))?,
            "system",
        )
    } else if backup_file.is_file() {
        (
            fs::read_to_string(&backup_file).map_err(|e| io_err(&backup_file, &e))?,
            "user-only",
        )
    } else if user_file.is_file() {
        let existing = fs::read_to_string(&user_file).map_err(|e| io_err(&user_file, &e))?;
        if !is_managed_content(&existing) {
            if let Some(parent) = backup_file.parent() {
                fs::create_dir_all(parent).map_err(|e| io_err(parent, &e))?;
            }
            fs::write(&backup_file, &existing).map_err(|e| io_err(&backup_file, &e))?;
        }
        (existing, "user-only")
    } else {
        let src_path = Path::new(&target.source_desktop_path);
        (
            fs::read_to_string(src_path).map_err(|e| io_err(src_path, &e))?,
            "system",
        )
    };

    let rewritten = rewrite_desktop_content(&base_content, target.toolkit, profile, origin_tag);
    fs::create_dir_all(&paths.user_desktop_dir).map_err(|e| io_err(&paths.user_desktop_dir, &e))?;
    fs::write(&user_file, rewritten).map_err(|e| io_err(&user_file, &e))?;
    Ok(user_file)
}

fn reset_native_desktop_override(
    paths: &HarmonizerPaths,
    target: &HarmonizedAppEntry,
) -> CoreResult<Option<PathBuf>> {
    let user_file = paths
        .user_desktop_dir
        .join(format!("{}.desktop", target.id));
    if !user_file.is_file() {
        return Ok(None);
    }
    let existing = fs::read_to_string(&user_file).map_err(|e| io_err(&user_file, &e))?;
    if !is_managed_content(&existing) {
        return Err(harmonizer_err(format!(
            "o arquivo '{}' não foi criado pelo Lottus App Harmonizer e foi preservado intacto",
            user_file.display()
        )));
    }

    let backup_file = paths
        .backup_dir
        .join("desktop")
        .join(format!("{}.desktop", target.id));
    if is_user_only_origin(&existing) && backup_file.is_file() {
        let original = fs::read_to_string(&backup_file).map_err(|e| io_err(&backup_file, &e))?;
        fs::write(&user_file, original).map_err(|e| io_err(&user_file, &e))?;
        let _ = fs::remove_file(&backup_file);
    } else {
        fs::remove_file(&user_file).map_err(|e| io_err(&user_file, &e))?;
    }

    Ok(Some(user_file))
}

fn apply_flatpak_override(
    paths: &HarmonizerPaths,
    target: &HarmonizedAppEntry,
    profile: HarmonizerProfile,
) -> CoreResult<PathBuf> {
    let override_file = paths.flatpak_user_overrides_dir.join(&target.id);
    let backup_file = paths.backup_dir.join("flatpak").join(&target.id);

    if override_file.is_file() {
        let existing =
            fs::read_to_string(&override_file).map_err(|e| io_err(&override_file, &e))?;
        if !is_managed_content(&existing) && !backup_file.exists() {
            if let Some(parent) = backup_file.parent() {
                fs::create_dir_all(parent).map_err(|e| io_err(parent, &e))?;
            }
            fs::write(&backup_file, existing).map_err(|e| io_err(&backup_file, &e))?;
        }
    }

    let content = build_flatpak_override_content(target.toolkit, profile);
    fs::create_dir_all(&paths.flatpak_user_overrides_dir)
        .map_err(|e| io_err(&paths.flatpak_user_overrides_dir, &e))?;
    fs::write(&override_file, content).map_err(|e| io_err(&override_file, &e))?;
    Ok(override_file)
}

fn reset_flatpak_override(
    paths: &HarmonizerPaths,
    target: &HarmonizedAppEntry,
) -> CoreResult<Option<PathBuf>> {
    let override_file = paths.flatpak_user_overrides_dir.join(&target.id);
    if !override_file.is_file() {
        return Ok(None);
    }
    let existing = fs::read_to_string(&override_file).map_err(|e| io_err(&override_file, &e))?;
    if !is_managed_content(&existing) {
        return Err(harmonizer_err(format!(
            "o override Flatpak '{}' não foi criado pelo Lottus App Harmonizer e foi preservado intacto",
            override_file.display()
        )));
    }

    let backup_file = paths.backup_dir.join("flatpak").join(&target.id);
    if backup_file.is_file() {
        let original = fs::read_to_string(&backup_file).map_err(|e| io_err(&backup_file, &e))?;
        fs::write(&override_file, original).map_err(|e| io_err(&override_file, &e))?;
        let _ = fs::remove_file(&backup_file);
    } else {
        fs::remove_file(&override_file).map_err(|e| io_err(&override_file, &e))?;
    }

    Ok(Some(override_file))
}

/// Generates a clean, safe `Flatpak` user override keyfile (`~/.local/share/flatpak/overrides/<id>`).
#[must_use]
pub fn build_flatpak_override_content(toolkit: AppToolkit, profile: HarmonizerProfile) -> String {
    let mut lines = vec![
        HARMONIZER_MANAGED_MARKER.to_owned(),
        format!("{HARMONIZER_PROFILE_PREFIX} {}", profile.encode_meta()),
    ];

    let mut context_lines: Vec<String> = Vec::new();
    match profile.backend {
        RenderBackend::Auto => {}
        RenderBackend::Wayland => {
            context_lines.push("sockets=wayland;fallback-x11;".to_owned());
        }
        RenderBackend::X11 => {
            context_lines.push("sockets=!wayland;x11;".to_owned());
        }
    }
    if matches!(profile.appearance, AppAppearanceMode::PurpleObsidian) {
        context_lines.push(
            "filesystems=xdg-config/gtk-3.0:ro;xdg-config/gtk-4.0:ro;xdg-data/icons:ro;xdg-data/themes:ro;/usr/share/fonts:ro;".to_owned(),
        );
    }

    if !context_lines.is_empty() {
        lines.push(String::new());
        lines.push("[Context]".to_owned());
        lines.extend(context_lines);
    }

    let (envs, _) = build_override_env_and_flags(toolkit, profile);
    if !envs.is_empty() {
        lines.push(String::new());
        lines.push("[Environment]".to_owned());
        for (k, v) in envs {
            lines.push(format!("{k}={v}"));
        }
    }

    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Rewrites all `Exec=` lines in a `.desktop` file idempotently, preserving `%U`/`%F`,
/// quoted paths with spaces, and multiple `[Desktop Action ...]` sections.
#[must_use]
pub fn rewrite_desktop_content(
    original: &str,
    toolkit: AppToolkit,
    profile: HarmonizerProfile,
    origin_tag: &str,
) -> String {
    let mut out_lines: Vec<String> = vec![
        HARMONIZER_MANAGED_MARKER.to_owned(),
        format!("{HARMONIZER_PROFILE_PREFIX} {}", profile.encode_meta()),
        format!("{HARMONIZER_ORIGIN_PREFIX} {origin_tag}"),
    ];

    let mut in_exec_section = false;
    for raw_line in original.lines() {
        let trimmed = raw_line.trim();
        if trimmed == HARMONIZER_MANAGED_MARKER
            || trimmed.starts_with(HARMONIZER_PROFILE_PREFIX)
            || trimmed.starts_with(HARMONIZER_ORIGIN_PREFIX)
        {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_exec_section =
                trimmed == "[Desktop Entry]" || trimmed.starts_with("[Desktop Action ");
            out_lines.push(raw_line.to_owned());
            continue;
        }
        if in_exec_section && let Some(exec_val) = raw_line.strip_prefix("Exec=") {
            let rewritten = rewrite_exec_line(exec_val, toolkit, profile);
            out_lines.push(format!("Exec={rewritten}"));
        } else {
            out_lines.push(raw_line.to_owned());
        }
    }

    let mut out = out_lines.join("\n");
    out.push('\n');
    out
}

/// Rewrites one `.desktop` `Exec=` value idempotently, preserving field codes (`%U`, `%F`, etc.)
/// and quoted executable/argument paths containing spaces.
#[must_use]
pub fn rewrite_exec_line(
    raw_exec: &str,
    toolkit: AppToolkit,
    profile: HarmonizerProfile,
) -> String {
    let tokens = tokenize_desktop_exec(raw_exec);
    if tokens.is_empty() {
        return raw_exec.trim().to_owned();
    }

    // 1. Peel any leading `env` wrapper and separate pre-existing non-Lottus env vars
    let managed_env_keys = managed_env_key_set();
    let mut kept_env: Vec<String> = Vec::new();
    let mut idx = 0;
    if tokens
        .first()
        .is_some_and(|t| t == "env" || t == "/usr/bin/env")
    {
        idx = 1;
        while idx < tokens.len() {
            let tok = &tokens[idx];
            if let Some((k, _)) = tok.split_once('=')
                && is_env_var_name(k)
            {
                if !managed_env_keys.contains(k) {
                    kept_env.push(tok.clone());
                }
                idx += 1;
                continue;
            }
            break;
        }
    }

    if idx >= tokens.len() {
        return raw_exec.trim().to_owned();
    }

    let executable = tokens[idx].clone();
    let rest_args: Vec<String> = tokens[idx + 1..]
        .iter()
        .filter(|arg| !is_managed_cli_flag(arg))
        .cloned()
        .collect();

    let (new_envs, new_flags) = build_override_env_and_flags(toolkit, profile);
    let mut final_tokens: Vec<String> = Vec::new();

    if !kept_env.is_empty() || !new_envs.is_empty() {
        final_tokens.push("env".to_owned());
        final_tokens.extend(kept_env);
        for (k, v) in new_envs {
            final_tokens.push(format!("{k}={v}"));
        }
    }

    final_tokens.push(executable);

    // Insert extra toolkit flags right after the executable (before `%U`/`%F` field codes)
    let first_field_pos = rest_args
        .iter()
        .position(|a| is_desktop_field_code(a))
        .unwrap_or(rest_args.len());
    final_tokens.extend(rest_args[..first_field_pos].iter().cloned());
    final_tokens.extend(new_flags);
    final_tokens.extend(rest_args[first_field_pos..].iter().cloned());

    final_tokens
        .into_iter()
        .map(|tok| format_desktop_exec_token(&tok))
        .collect::<Vec<_>>()
        .join(" ")
}

fn build_override_env_and_flags(
    toolkit: AppToolkit,
    profile: HarmonizerProfile,
) -> (Vec<(String, String)>, Vec<String>) {
    let mut envs: Vec<(String, String)> = Vec::new();
    let mut flags: Vec<String> = Vec::new();

    // 1. Render backend (strictly per-app override)
    match profile.backend {
        RenderBackend::Auto => {}
        RenderBackend::Wayland => match toolkit {
            AppToolkit::Electron => {
                envs.push((
                    "ELECTRON_OZONE_PLATFORM_HINT".to_owned(),
                    "wayland".to_owned(),
                ));
                flags.push("--ozone-platform=wayland".to_owned());
            }
            AppToolkit::Qt => {
                envs.push(("QT_QPA_PLATFORM".to_owned(), "wayland;xcb".to_owned()));
            }
            AppToolkit::Gtk => {
                envs.push(("GDK_BACKEND".to_owned(), "wayland,x11".to_owned()));
            }
            AppToolkit::Java => {
                envs.push(("_JAVA_AWT_WM_NONREPARENTING".to_owned(), "1".to_owned()));
            }
            AppToolkit::Wine => {
                envs.push(("PROTON_ENABLE_WAYLAND".to_owned(), "1".to_owned()));
            }
            AppToolkit::Generic => {
                envs.push((
                    "ELECTRON_OZONE_PLATFORM_HINT".to_owned(),
                    "wayland".to_owned(),
                ));
                envs.push(("QT_QPA_PLATFORM".to_owned(), "wayland;xcb".to_owned()));
                envs.push(("GDK_BACKEND".to_owned(), "wayland,x11".to_owned()));
            }
        },
        RenderBackend::X11 => match toolkit {
            AppToolkit::Electron => {
                envs.push(("ELECTRON_OZONE_PLATFORM_HINT".to_owned(), "x11".to_owned()));
                flags.push("--ozone-platform=x11".to_owned());
            }
            AppToolkit::Qt => {
                envs.push(("QT_QPA_PLATFORM".to_owned(), "xcb".to_owned()));
            }
            AppToolkit::Gtk => {
                envs.push(("GDK_BACKEND".to_owned(), "x11".to_owned()));
            }
            AppToolkit::Java => {
                envs.push(("_JAVA_AWT_WM_NONREPARENTING".to_owned(), "1".to_owned()));
                envs.push(("GDK_BACKEND".to_owned(), "x11".to_owned()));
            }
            AppToolkit::Wine => {
                envs.push(("SDL_VIDEODRIVER".to_owned(), "x11".to_owned()));
            }
            AppToolkit::Generic => {
                envs.push(("QT_QPA_PLATFORM".to_owned(), "xcb".to_owned()));
                envs.push(("GDK_BACKEND".to_owned(), "x11".to_owned()));
                envs.push(("ELECTRON_OZONE_PLATFORM_HINT".to_owned(), "x11".to_owned()));
            }
        },
    }

    // 2. Per-app scale factor
    if let Some(mult) = profile.scale.multiplier() {
        match toolkit {
            AppToolkit::Electron => {
                flags.push(format!("--force-device-scale-factor={mult}"));
            }
            AppToolkit::Qt => {
                envs.push(("QT_SCALE_FACTOR".to_owned(), mult.to_owned()));
            }
            AppToolkit::Gtk | AppToolkit::Wine => {
                envs.push(("GDK_DPI_SCALE".to_owned(), mult.to_owned()));
            }
            AppToolkit::Java | AppToolkit::Generic => {
                envs.push(("QT_SCALE_FACTOR".to_owned(), mult.to_owned()));
                envs.push(("GDK_DPI_SCALE".to_owned(), mult.to_owned()));
            }
        }
    }

    // 3. Appearance reinforcement (Libadwaita-safe dark & KDE portal hints — never injects widget-breaking GTK4 themes)
    if matches!(profile.appearance, AppAppearanceMode::PurpleObsidian) {
        envs.push((
            "ADW_DEBUG_COLOR_SCHEME".to_owned(),
            "prefer-dark".to_owned(),
        ));
        envs.push(("QT_QPA_PLATFORMTHEME".to_owned(), "kde".to_owned()));
        envs.push(("GTK_USE_PORTAL".to_owned(), "1".to_owned()));
        envs.push(("XCURSOR_THEME".to_owned(), "WhiteSur-cursors".to_owned()));
        envs.push(("XCURSOR_SIZE".to_owned(), "24".to_owned()));
    }

    (envs, flags)
}

fn managed_env_key_set() -> HashSet<&'static str> {
    HashSet::from([
        "ELECTRON_OZONE_PLATFORM_HINT",
        "QT_QPA_PLATFORM",
        "GDK_BACKEND",
        "SDL_VIDEODRIVER",
        "PROTON_ENABLE_WAYLAND",
        "_JAVA_AWT_WM_NONREPARENTING",
        "QT_SCALE_FACTOR",
        "GDK_DPI_SCALE",
        "ADW_DEBUG_COLOR_SCHEME",
        "QT_QPA_PLATFORMTHEME",
        "GTK_USE_PORTAL",
        "XCURSOR_THEME",
        "XCURSOR_SIZE",
    ])
}

fn is_managed_cli_flag(arg: &str) -> bool {
    arg.starts_with("--ozone-platform=")
        || arg.starts_with("--ozone-platform-hint=")
        || arg.starts_with("--force-device-scale-factor=")
}

fn is_desktop_field_code(arg: &str) -> bool {
    matches!(
        arg,
        "%f" | "%F" | "%u" | "%U" | "%i" | "%c" | "%k" | "%d" | "%D" | "%n" | "%N"
    )
}

fn is_env_var_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn tokenize_desktop_exec(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;

    for ch in input.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && !in_single {
            escaped = true;
            continue;
        }
        if ch == '"' && !in_single {
            in_double = !in_double;
            continue;
        }
        if ch == '\'' && !in_double {
            in_single = !in_single;
            continue;
        }
        if ch.is_whitespace() && !in_double && !in_single {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            continue;
        }
        current.push(ch);
    }

    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn format_desktop_exec_token(tok: &str) -> String {
    if tok.chars().any(|c| {
        c.is_whitespace() || matches!(c, '"' | '\'' | ';' | '&' | '|' | '<' | '>' | '$' | '`')
    }) {
        let escaped = tok.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\"")
    } else {
        tok.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(1);

    fn temp_harmonizer_paths(label: &str) -> (PathBuf, HarmonizerPaths) {
        let n = NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "lottus-harmonizer-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let sys_apps = root.join("sys/applications");
        let usr_apps = root.join("home/.local/share/applications");
        let fp_apps = root.join("var/lib/flatpak/exports/share/applications");
        let fp_overrides = root.join("home/.local/share/flatpak/overrides");
        let backup_dir = root.join("home/.local/share/lottus/harmonizer-backups");
        fs::create_dir_all(&sys_apps).expect("create sys apps");
        fs::create_dir_all(&fp_apps).expect("create fp apps");
        (
            root,
            HarmonizerPaths {
                system_desktop_dirs: vec![sys_apps],
                user_desktop_dir: usr_apps,
                flatpak_desktop_dirs: vec![fp_apps],
                flatpak_user_overrides_dir: fp_overrides,
                backup_dir,
            },
        )
    }

    #[test]
    fn desktop_exec_rewriter_preserves_quotes_spaces_field_codes_and_is_idempotent() {
        let raw = "\"/opt/My App/my-app\" --profile \"Main User\" %U";
        let prof1 = HarmonizerProfile {
            backend: RenderBackend::Wayland,
            scale: AppScaleFactor::Scale125,
            appearance: AppAppearanceMode::PurpleObsidian,
        };
        let once = rewrite_exec_line(raw, AppToolkit::Electron, prof1);
        assert!(once.starts_with("env "));
        assert!(once.contains("ELECTRON_OZONE_PLATFORM_HINT=wayland"));
        assert!(once.contains("ADW_DEBUG_COLOR_SCHEME=prefer-dark"));
        assert!(once.contains("\"/opt/My App/my-app\""));
        assert!(once.contains("\"Main User\""));
        assert!(once.contains("--ozone-platform=wayland"));
        assert!(once.contains("--force-device-scale-factor=1.25"));
        assert!(once.ends_with(" %U"));

        // Re-applying with a different profile must NOT stack `env` or old flags.
        let prof2 = HarmonizerProfile {
            backend: RenderBackend::X11,
            scale: AppScaleFactor::Scale150,
            appearance: AppAppearanceMode::Auto,
        };
        let twice = rewrite_exec_line(&once, AppToolkit::Electron, prof2);
        assert_eq!(twice.matches("env ").count(), 1);
        assert!(twice.contains("ELECTRON_OZONE_PLATFORM_HINT=x11"));
        assert!(twice.contains("--ozone-platform=x11"));
        assert!(twice.contains("--force-device-scale-factor=1.5"));
        assert!(!twice.contains("--ozone-platform=wayland"));
        assert!(!twice.contains("1.25"));
        assert!(!twice.contains("ADW_DEBUG_COLOR_SCHEME"));
        assert!(twice.ends_with(" %U"));

        // Idempotency check
        let thrice = rewrite_exec_line(&twice, AppToolkit::Electron, prof2);
        assert_eq!(twice, thrice);
    }

    #[test]
    fn desktop_content_rewrites_multiple_actions_and_preserves_custom_env() {
        let original = "\
[Desktop Entry]
Type=Application
Name=Visual Studio Code
Comment=Code Editing
Icon=code
Exec=env FOO=bar /usr/bin/code %F

[Desktop Action new-empty-window]
Name=New Empty Window
Exec=/usr/bin/code --new-window %F
";
        let prof = HarmonizerProfile {
            backend: RenderBackend::Wayland,
            scale: AppScaleFactor::Scale125,
            appearance: AppAppearanceMode::PurpleObsidian,
        };
        let rewritten = rewrite_desktop_content(original, AppToolkit::Electron, prof, "system");
        assert!(rewritten.starts_with(HARMONIZER_MANAGED_MARKER));
        assert!(rewritten.contains("FOO=bar"));
        assert_eq!(rewritten.matches("--ozone-platform=wayland").count(), 2);
        assert_eq!(
            rewritten
                .matches("--force-device-scale-factor=1.25")
                .count(),
            2
        );
        assert_eq!(rewritten.matches(" %F").count(), 2);
    }

    #[test]
    fn native_apply_status_and_reset_cycle_never_touches_system_desktop() {
        let (root, paths) = temp_harmonizer_paths("native-cycle");
        let sys_desktop = paths.system_desktop_dirs[0].join("code.desktop");
        let original_sys = "\
[Desktop Entry]
Type=Application
Name=Visual Studio Code
Comment=Editor
Icon=code
Exec=/usr/bin/code %F
";
        fs::write(&sys_desktop, original_sys).expect("write sys desktop");

        let listed = list_installed_apps(&paths);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, "code");
        assert_eq!(listed[0].kind, AppKind::NativeDesktop);
        assert!(!listed[0].managed_by_lottus);
        assert!(listed[0].curated_profile.is_some());

        let prof = HarmonizerProfile {
            backend: RenderBackend::Wayland,
            scale: AppScaleFactor::Scale125,
            appearance: AppAppearanceMode::PurpleObsidian,
        };
        let applied = apply_app_profile(&paths, "code", prof).expect("apply native override");
        assert_eq!(applied.action, "apply");
        assert!(applied.app.managed_by_lottus);
        assert_eq!(applied.app.active_profile, prof);

        // System file MUST remain untouched byte-for-byte
        assert_eq!(
            fs::read_to_string(&sys_desktop).expect("read sys"),
            original_sys
        );

        let user_override = paths.user_desktop_dir.join("code.desktop");
        assert!(user_override.is_file());
        let override_txt = fs::read_to_string(&user_override).expect("read override");
        assert!(override_txt.contains(HARMONIZER_MANAGED_MARKER));
        assert!(override_txt.contains("--ozone-platform=wayland"));

        // Reset removes ONLY the managed user override and restores default state
        let reset = reset_app_profile(&paths, "code").expect("reset native override");
        assert_eq!(reset.action, "reset");
        assert!(!reset.app.managed_by_lottus);
        assert!(reset.app.active_profile.is_default());
        assert!(!user_override.exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn user_only_appimage_desktop_is_backed_up_and_restored_cleanly_on_reset() {
        let (root, paths) = temp_harmonizer_paths("appimage-backup");
        fs::create_dir_all(&paths.user_desktop_dir).expect("create user desktop dir");
        let appimage_file = paths.user_desktop_dir.join("my-tool.desktop");
        let original = "\
[Desktop Entry]
Type=Application
Name=My Custom Tool
Exec=\"/home/user/Applications/My Tool.AppImage\" %U
";
        fs::write(&appimage_file, original).expect("write appimage desktop");

        let prof = HarmonizerProfile {
            backend: RenderBackend::X11,
            scale: AppScaleFactor::Scale150,
            appearance: AppAppearanceMode::Auto,
        };
        let applied = apply_app_profile(&paths, "my-tool", prof).expect("apply appimage");
        assert!(applied.app.managed_by_lottus);

        let reset = reset_app_profile(&paths, "my-tool").expect("reset appimage");
        assert!(!reset.app.managed_by_lottus);
        assert!(appimage_file.is_file());
        assert_eq!(
            fs::read_to_string(&appimage_file).expect("read restored"),
            original
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn flatpak_override_apply_readback_and_reset_preserves_preexisting_user_override() {
        let (root, paths) = temp_harmonizer_paths("flatpak-cycle");
        let fp_desktop = paths.flatpak_desktop_dirs[0].join("com.discordapp.Discord.desktop");
        fs::write(
            &fp_desktop,
            "\
[Desktop Entry]
Type=Application
Name=Discord
Comment=Voice and Text Chat
Icon=com.discordapp.Discord
Exec=/usr/bin/flatpak run --branch=stable com.discordapp.Discord %U
",
        )
        .expect("write fp desktop");

        // Pre-existing user override NOT created by Lottus
        fs::create_dir_all(&paths.flatpak_user_overrides_dir).expect("create fp overrides dir");
        let fp_override = paths
            .flatpak_user_overrides_dir
            .join("com.discordapp.Discord");
        let preexisting = "[Context]\nfilesystems=~/Downloads:ro;\n";
        fs::write(&fp_override, preexisting).expect("write preexisting fp override");

        // Reset must REFUSE to delete an unmanaged user override
        assert!(reset_app_profile(&paths, "com.discordapp.Discord").is_err());

        // Apply backs up preexisting override and writes managed Flatpak override
        let prof = HarmonizerProfile {
            backend: RenderBackend::Wayland,
            scale: AppScaleFactor::Scale125,
            appearance: AppAppearanceMode::PurpleObsidian,
        };
        let applied = apply_app_profile(&paths, "com.discordapp.Discord", prof)
            .expect("apply flatpak override");
        assert_eq!(applied.app.kind, AppKind::Flatpak);
        assert!(applied.app.managed_by_lottus);
        let fp_txt = fs::read_to_string(&fp_override).expect("read fp override");
        assert!(fp_txt.contains(HARMONIZER_MANAGED_MARKER));
        assert!(fp_txt.contains("sockets=wayland;fallback-x11;"));
        assert!(fp_txt.contains("xdg-config/gtk-4.0:ro"));
        assert!(fp_txt.contains("ELECTRON_OZONE_PLATFORM_HINT=wayland"));

        // Reset restores the exact preexisting user override
        let reset =
            reset_app_profile(&paths, "com.discordapp.Discord").expect("reset flatpak override");
        assert!(!reset.app.managed_by_lottus);
        assert_eq!(
            fs::read_to_string(&fp_override).expect("read restored fp override"),
            preexisting
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn curated_recommendations_cover_core_apps_and_parse_slugs_cleanly() {
        let curated = curated_recommendations();
        assert!(curated.len() >= 8);
        for slug in [
            "discord",
            "vscode",
            "obsidian",
            "spotify",
            "heroic",
            "obs-studio",
            "steam",
            "gimp",
        ] {
            assert!(
                curated.iter().any(|c| c.id == slug),
                "Missing curated recommendation for {slug}"
            );
        }

        assert_eq!(
            RenderBackend::from_slug("wayland"),
            Some(RenderBackend::Wayland)
        );
        assert_eq!(RenderBackend::from_slug("x11"), Some(RenderBackend::X11));
        assert_eq!(
            AppScaleFactor::from_slug("125%"),
            Some(AppScaleFactor::Scale125)
        );
        assert_eq!(
            AppScaleFactor::from_slug("200"),
            Some(AppScaleFactor::Scale200)
        );
        assert_eq!(
            AppAppearanceMode::from_slug("purple-obsidian"),
            Some(AppAppearanceMode::PurpleObsidian)
        );
    }
}
