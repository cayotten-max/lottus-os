//! Instant Spotlight search engine with relevance ranking across native **`LottusOS`** apps,
//! quick system actions, and pure-Rust XDG `.desktop` entry parsing.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::dock::DockAppEntry;

/// Parsed freedesktop XDG `.desktop` application entry (`[Desktop Entry]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopEntry {
    /// Stable filename stem (e.g., `firefox`, `obs-studio`).
    pub id: String,
    /// Localized display name (`Name=`).
    pub name: String,
    /// Optional one-line description (`Comment=`).
    pub comment: String,
    /// Sanitized launch command (`Exec=` with `%U`/`%F` field codes stripped).
    pub exec: String,
    /// Optional icon name (`Icon=`).
    pub icon: Option<String>,
    /// Semicolon-separated categories (`Categories=`).
    pub categories: Vec<String>,
    /// Source `.desktop` file path, when loaded from disk.
    pub source_path: Option<PathBuf>,
}

/// Built-in quick system commands executable directly from the Spotlight overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemQuickAction {
    /// Switch displays to **4K HDR10** (`3840×2160`, 150% scale, `BT.2020 PQ`).
    DisplayPresetFourKHdr,
    /// Switch displays to **Competitivo 165Hz** (VRR ON, HDR OFF, 100% scale).
    DisplayPresetCompetitive,
    /// Switch displays to **Dual Equilibrado**.
    DisplayPresetDual,
    /// Activate `scx_lavd` (`sched_ext`) ultra-low latency scheduler.
    SchedulerScxLavd,
    /// Activate `scx_rusty` (`sched_ext`) Xeon multi-core scheduler.
    SchedulerScxRusty,
    /// Activate `BORE` kernel burst scheduler.
    SchedulerBore,
    /// Toggle **Purple Obsidian (Dark)** / **Lotus Mist (Light)** at 165Hz.
    ToggleTheme,
    /// Cycle through the 4 authorial 4K SVG wallpapers.
    CycleWallpaper,
    /// Toggle between single-monitor focus and side-by-side 2-monitor preview.
    ToggleDualMonitorView,
    /// Open or close the Quick Settings glass panel.
    ToggleQuickSettings,
}

impl SystemQuickAction {
    /// All quick actions exposed inside Spotlight.
    pub const ALL: [Self; 10] = [
        Self::DisplayPresetFourKHdr,
        Self::DisplayPresetCompetitive,
        Self::DisplayPresetDual,
        Self::SchedulerScxLavd,
        Self::SchedulerScxRusty,
        Self::SchedulerBore,
        Self::ToggleTheme,
        Self::CycleWallpaper,
        Self::ToggleDualMonitorView,
        Self::ToggleQuickSettings,
    ];

    /// Display title shown in Spotlight results.
    pub const fn title(self) -> &'static str {
        match self {
            Self::DisplayPresetFourKHdr => "Perfil Display: 4K HDR (165Hz • BT.2020)",
            Self::DisplayPresetCompetitive => "Perfil Display: Competitivo 165Hz (VRR ON)",
            Self::DisplayPresetDual => "Perfil Display: Dual Equilibrado",
            Self::SchedulerScxLavd => "Escalonador: Ativar scx_lavd (Latência 165Hz)",
            Self::SchedulerScxRusty => "Escalonador: Ativar scx_rusty (Multi-Core Xeon)",
            Self::SchedulerBore => "Escalonador: Ativar BORE",
            Self::ToggleTheme => "Aparência: Alternar Tema Dark / Light",
            Self::CycleWallpaper => "Aparência: Trocar Wallpaper 4K LottusOS",
            Self::ToggleDualMonitorView => "Displays: Alternar Prévia 2 Monitores",
            Self::ToggleQuickSettings => "Sistema: Abrir Quick Settings",
        }
    }

    /// Searchable description and keywords.
    pub const fn keywords(self) -> &'static str {
        match self {
            Self::DisplayPresetFourKHdr => "display monitor 4k hdr hdr10 nits bt2020",
            Self::DisplayPresetCompetitive => "display monitor competitivo 165hz vrr gaming",
            Self::DisplayPresetDual => "display monitor dual equilibrado dois monitores",
            Self::SchedulerScxLavd => "scheduler escalonador sched_ext scx_lavd lavd cpu",
            Self::SchedulerScxRusty => "scheduler escalonador sched_ext scx_rusty rusty xeon cpu",
            Self::SchedulerBore => "scheduler escalonador bore kernel cpu",
            Self::ToggleTheme => "tema theme dark light purple obsidian lotus mist claro escuro",
            Self::CycleWallpaper => "wallpaper papel parede fundo 4k svg lotus",
            Self::ToggleDualMonitorView => "monitores dual side by side 2 monitores preview",
            Self::ToggleQuickSettings => "quick settings painel configuracoes rapidas",
        }
    }
}

/// Target payload executed when a Spotlight result is chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpotlightResultKind {
    /// Native **`LottusOS`** Rust desktop application.
    NativeApp {
        /// Stable app identifier (`lottus-files`, etc.).
        app_id: String,
        /// Target executable name.
        binary_name: String,
    },
    /// External Linux XDG `.desktop` application.
    DesktopApp(DesktopEntry),
    /// Instant system action (display profile, scheduler, theme, wallpaper).
    SystemAction(SystemQuickAction),
}

/// Ranked result item returned by [`SpotlightEngine::search`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpotlightResult {
    /// Unique stable key.
    pub id: String,
    /// Primary label.
    pub title: String,
    /// Secondary descriptive line.
    pub subtitle: String,
    /// Category badge (`LottusOS`, `Sistema`, `Aplicativo XDG`).
    pub category: String,
    /// Relevance score (higher ranks first).
    pub score: u32,
    /// Action triggered on Enter/click.
    pub kind: SpotlightResultKind,
}

/// Parses a single freedesktop XDG `.desktop` file into a [`DesktopEntry`].
///
/// Ignores `[Desktop Action ...]` sections, skips hidden / `NoDisplay=true` entries,
/// and strips standard field codes (`%U`, `%u`, `%F`, `%f`, `%i`, `%c`, `%k`).
pub fn parse_desktop_entry(
    contents: &str,
    fallback_id: &str,
    source_path: Option<PathBuf>,
) -> Option<DesktopEntry> {
    let mut in_main_section = false;
    let mut entry_type = String::new();
    let mut name = String::new();
    let mut comment = String::new();
    let mut exec_raw = String::new();
    let mut icon: Option<String> = None;
    let mut categories: Vec<String> = Vec::new();
    let mut hidden_or_nodisplay = false;

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_main_section = line == "[Desktop Entry]";
            continue;
        }
        if !in_main_section {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();

        match key {
            "Type" => value.clone_into(&mut entry_type),
            "Name" if name.is_empty() => value.clone_into(&mut name),
            "Comment" if comment.is_empty() => value.clone_into(&mut comment),
            "Exec" if exec_raw.is_empty() => value.clone_into(&mut exec_raw),
            "Icon" if icon.is_none() && !value.is_empty() => icon = Some(value.to_owned()),
            "Categories" => {
                categories = value
                    .split(';')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .collect();
            }
            "NoDisplay" | "Hidden" if value.eq_ignore_ascii_case("true") => {
                hidden_or_nodisplay = true;
            }
            _ => {}
        }
    }

    if hidden_or_nodisplay || entry_type != "Application" || name.is_empty() || exec_raw.is_empty()
    {
        return None;
    }

    let exec = strip_desktop_field_codes(&exec_raw);
    if exec.is_empty() {
        return None;
    }

    Some(DesktopEntry {
        id: fallback_id.to_owned(),
        name,
        comment,
        exec,
        icon,
        categories,
        source_path,
    })
}

fn strip_desktop_field_codes(raw: &str) -> String {
    raw.split_whitespace()
        .filter(|tok| {
            !matches!(
                *tok,
                "%f" | "%F" | "%u" | "%U" | "%d" | "%D" | "%n" | "%N" | "%i" | "%c" | "%k"
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Scans injectable XDG application directories (`~/.local/share/applications`, `/usr/share/applications`)
/// for `.desktop` files, deduplicating by file stem while giving earlier directories priority.
pub fn scan_desktop_entries_in_dirs(dirs: &[PathBuf]) -> Vec<DesktopEntry> {
    let mut seen_ids = HashSet::new();
    let mut entries = Vec::new();

    for dir in dirs {
        let Ok(read_dir) = fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = read_dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("desktop"))
            })
            .collect();
        files.sort();

        for path in files {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let id = stem.to_owned();
            if seen_ids.contains(&id) {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&path)
                && let Some(parsed) = parse_desktop_entry(&raw, &id, Some(path))
            {
                seen_ids.insert(id);
                entries.push(parsed);
            }
        }
    }

    entries.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    entries
}

/// Scans the host's standard Linux XDG `.desktop` directories cleanly (returns empty on Windows Dev).
pub fn scan_host_desktop_entries() -> Vec<DesktopEntry> {
    #[cfg(target_os = "linux")]
    {
        let mut dirs = Vec::new();
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            dirs.push(home.join(".local/share/applications"));
        }
        dirs.push(PathBuf::from("/usr/share/applications"));
        dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
        scan_desktop_entries_in_dirs(&dirs)
    }

    #[cfg(target_os = "windows")]
    {
        Vec::new()
    }
}

/// In-memory Spotlight search index combining native **`LottusOS`** apps, quick system commands,
/// and discovered XDG `.desktop` entries.
#[derive(Debug, Clone)]
pub struct SpotlightEngine {
    native_apps: Vec<DockAppEntry>,
    desktop_entries: Vec<DesktopEntry>,
}

impl SpotlightEngine {
    /// Builds a [`SpotlightEngine`] from Dock apps and optional XDG `.desktop` entries.
    pub const fn new(native_apps: Vec<DockAppEntry>, desktop_entries: Vec<DesktopEntry>) -> Self {
        Self {
            native_apps,
            desktop_entries,
        }
    }

    /// Replaces discovered XDG `.desktop` entries after an async background scan.
    pub fn set_desktop_entries(&mut self, entries: Vec<DesktopEntry>) {
        self.desktop_entries = entries;
    }

    /// Number of indexed external XDG `.desktop` entries.
    pub const fn desktop_entry_count(&self) -> usize {
        self.desktop_entries.len()
    }

    /// Searches and ranks native apps, system actions, and `.desktop` apps for `query`.
    pub fn search(&self, query: &str) -> Vec<SpotlightResult> {
        let needle = query.trim().to_ascii_lowercase();
        let mut results = Vec::new();

        for app in &self.native_apps {
            let score = if needle.is_empty() {
                120
            } else {
                relevance_score(&needle, &app.name, &app.summary, &app.id)
                    .map_or(0, |base| base + 15)
            };
            if score > 0 {
                results.push(SpotlightResult {
                    id: format!("native:{}", app.id),
                    title: app.name.clone(),
                    subtitle: app.summary.clone(),
                    category: "LottusOS".to_owned(),
                    score,
                    kind: SpotlightResultKind::NativeApp {
                        app_id: app.id.clone(),
                        binary_name: app.binary_name.clone(),
                    },
                });
            }
        }

        for action in SystemQuickAction::ALL {
            let score = if needle.is_empty() {
                80
            } else {
                relevance_score(&needle, action.title(), action.keywords(), "sistema").unwrap_or(0)
            };
            if score > 0 {
                results.push(SpotlightResult {
                    id: format!("action:{action:?}"),
                    title: action.title().to_owned(),
                    subtitle: "Ação rápida do sistema LottusOS".to_owned(),
                    category: "Sistema".to_owned(),
                    score,
                    kind: SpotlightResultKind::SystemAction(action),
                });
            }
        }

        for entry in &self.desktop_entries {
            let extra = entry.categories.join(" ");
            let score = if needle.is_empty() {
                60
            } else {
                relevance_score(&needle, &entry.name, &entry.comment, &extra).unwrap_or(0)
            };
            if score > 0 {
                let subtitle = if entry.comment.is_empty() {
                    entry.exec.clone()
                } else {
                    entry.comment.clone()
                };
                results.push(SpotlightResult {
                    id: format!("xdg:{}", entry.id),
                    title: entry.name.clone(),
                    subtitle,
                    category: "Aplicativo XDG".to_owned(),
                    score,
                    kind: SpotlightResultKind::DesktopApp(entry.clone()),
                });
            }
        }

        results.sort_by(|a, b| {
            b.score.cmp(&a.score).then_with(|| {
                a.title
                    .to_ascii_lowercase()
                    .cmp(&b.title.to_ascii_lowercase())
            })
        });
        results.truncate(12);
        results
    }
}

fn relevance_score(needle: &str, title: &str, subtitle: &str, extra: &str) -> Option<u32> {
    let title_l = title.to_ascii_lowercase();
    let sub_l = subtitle.to_ascii_lowercase();
    let extra_l = extra.to_ascii_lowercase();

    if title_l == needle {
        return Some(200);
    }
    if title_l.starts_with(needle) {
        return Some(150);
    }
    if title_l
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word.starts_with(needle))
    {
        return Some(110);
    }
    if title_l.contains(needle) {
        return Some(85);
    }
    if sub_l.contains(needle) || extra_l.contains(needle) {
        return Some(45);
    }

    // Multi-word AND match across title + subtitle + extra.
    let combined = format!("{title_l} {sub_l} {extra_l}");
    let tokens: Vec<&str> = needle.split_whitespace().collect();
    if tokens.len() > 1 && tokens.iter().all(|t| combined.contains(*t)) {
        return Some(60);
    }
    None
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::dock::MagneticDockState;

    #[test]
    fn xdg_desktop_parser_extracts_valid_apps_strips_field_codes_and_skips_hidden() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let root =
            std::env::temp_dir().join(format!("lottus-xdg-desktop-{}-{nanos}", std::process::id()));
        let user_apps = root.join("user");
        let sys_apps = root.join("system");
        fs::create_dir_all(&user_apps).expect("user apps dir");
        fs::create_dir_all(&sys_apps).expect("sys apps dir");

        fs::write(
            sys_apps.join("firefox.desktop"),
            "[Desktop Entry]\nType=Application\nName=Firefox\nComment=Fast Web Browser\nExec=/usr/bin/firefox %u\nIcon=firefox\nCategories=Network;WebBrowser;\n\n[Desktop Action new-window]\nName=New Window\nExec=/usr/bin/firefox --new-window\n",
        )
        .expect("write sys firefox");
        // User override with same stem takes priority over system dir.
        fs::write(
            user_apps.join("firefox.desktop"),
            "[Desktop Entry]\nType=Application\nName=Firefox Wayland\nComment=Wayland Optimized\nExec=/usr/bin/firefox %U\n",
        )
        .expect("write user firefox");
        // Hidden / NoDisplay entry must be skipped cleanly.
        fs::write(
            sys_apps.join("helper.desktop"),
            "[Desktop Entry]\nType=Application\nName=Hidden Helper\nExec=/usr/bin/helper\nNoDisplay=true\n",
        )
        .expect("write hidden helper");

        let scanned = scan_desktop_entries_in_dirs(&[user_apps, sys_apps]);
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].name, "Firefox Wayland");
        assert_eq!(scanned[0].exec, "/usr/bin/firefox");

        let dock = MagneticDockState::default_lottus_dock();
        let engine = SpotlightEngine::new(dock.apps().to_vec(), scanned);

        let hdr_hits = engine.search("4K HDR");
        assert!(matches!(
            hdr_hits.first().map(|r| &r.kind),
            Some(SpotlightResultKind::SystemAction(
                SystemQuickAction::DisplayPresetFourKHdr
            ))
        ));

        let scx_hits = engine.search("scx_lavd");
        assert!(matches!(
            scx_hits.first().map(|r| &r.kind),
            Some(SpotlightResultKind::SystemAction(
                SystemQuickAction::SchedulerScxLavd
            ))
        ));

        let xdg_hits = engine.search("firefox");
        assert_eq!(xdg_hits[0].title, "Firefox Wayland");

        let _ = fs::remove_dir_all(&root);
    }
}
