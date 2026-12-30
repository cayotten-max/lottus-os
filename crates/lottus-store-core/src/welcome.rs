//! Lottus Welcome — First-Boot Lean Setup, Presets, MIME Defaults & Reconciliation Engine
//! (`#![forbid(unsafe_code)]`).
//!
//! Pure, deterministic planning and validation layer consumed by `lottus-store-backend` and
//! `/usr/bin/lottus-welcome` (Qt 6 / QML):
//! - Curated, repo-verified catalog for **Mídia do dia a dia** (Haruna/VLC, Elisa/Strawberry),
//!   **Gaming Extras** (Heroic, Lutris, Bottles, Prism Launcher, Vesktop, Discord, OBS Studio)
//!   and **Dev & IA** (Antigravity, Claude Code, Codex, VS Code, Rust, Flutter/Dart, Python,
//!   Godot, Git/GitHub CLI, Podman, Docker, Ollama CUDA, `ComfyUI`).
//! - 3 transparent 1-click presets (**Só Jogar**, **Dev + IA**, **Completo**) that only toggle
//!   checkboxes before explicit user confirmation.
//! - Real reconciliation planner: installs newly selected items, removes unselected optional
//!   Live-inherited apps (respecting critical package guardrails), resolves `0` / `1` / `2`
//!   media player default rules, and enforces an **offline/download-failure safety lock** so the
//!   current player is NEVER removed before a chosen replacement has actually installed.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::curated::{is_protected_critical_package, validate_flatpak_id, validate_pacman_package};

/// Current schema version for `~/.config/lottus/setup-profile.json`.
pub const WELCOME_PROFILE_SCHEMA_VERSION: u32 = 1;

/// Category grouping inside the 5-step Lottus Welcome wizard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WelcomeCategory {
    /// Video players (Haruna, VLC).
    MediaVideo,
    /// Music players (Elisa, Strawberry — never legacy `lottus-music`).
    MediaMusic,
    /// Optional gaming extras beyond the preinstalled core gaming stack.
    GamingExtra,
    /// Optional developer & local AI tools.
    DevAi,
}

/// Verified installation delivery mechanism for a Welcome item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WelcomeInstallKind {
    /// Native Arch / `[cachyos]` `pacman` package (verified via `pacman -Si`).
    Pacman,
    /// Official Flathub Flatpak application (verified HTTP 200 on Flathub API v2).
    Flatpak,
    /// Native `pacman` package PLUS official transparent guided steps for an external SDK
    /// (e.g., `dart` via Arch `[extra]` + official Flutter SDK guide — zero `curl | sh`).
    PacmanPlusGuide,
    /// No official signed Arch/CachyOS/Flathub package — transparent guided official docs/steps only.
    GuidedOfficial,
}

/// Curated optional application/tool presented in Lottus Welcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WelcomeCatalogItem {
    /// Stable unique identifier (used in `setup-profile.json`).
    pub id: String,
    /// Localized display name.
    pub name: String,
    /// Short Portuguese-BR summary.
    pub summary: String,
    /// Wizard category.
    pub category: WelcomeCategory,
    /// Installation mechanism.
    pub install_kind: WelcomeInstallKind,
    /// Verified Arch / `[cachyos]` package name (if applicable).
    pub pacman_pkg: Option<String>,
    /// Verified Flathub application ID (if applicable).
    pub flatpak_id: Option<String>,
    /// Freedesktop `.desktop` file ID used for `xdg-mime default` (media players only).
    pub desktop_id: Option<String>,
    /// Flatpak `.desktop` ID fallback if installed via Flatpak instead of `pacman`.
    pub flatpak_desktop_id: Option<String>,
    /// `true` if pre-installed in the Live ISO for testing (`haruna`, `elisa`), eligible for clean
    /// reconciliation removal when unchecked during installed first-boot setup.
    pub preinstalled_in_live: bool,
    /// Official documentation / manual setup URL for transparent guided items.
    pub guide_url: Option<String>,
    /// Short revisable manual instructions in Portuguese-BR (never `curl | sh`).
    pub guide_steps: Option<String>,
}

/// Built-in 1-click profile presets (only pre-check/uncheck checkboxes for review).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WelcomePreset {
    /// Only Gaming: Haruna + Elisa + Heroic + Lutris + Vesktop + OBS Studio.
    GamingOnly,
    /// Dev + IA: Haruna + Elisa + VS Code + Antigravity + Claude Code + Codex + Rust + Python + GitHub CLI + Podman + Ollama CUDA.
    DevAi,
    /// Full workstation: Media + Gaming extras + Dev & IA packages.
    Full,
}

/// User choices persisted to `~/.config/lottus/setup-profile.json` (Export/Import).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WelcomeProfile {
    /// Profile schema version (`1`).
    pub schema_version: u32,
    /// Selected IANA timezone (e.g., `"America/Cuiaba"` or `"America/Sao_Paulo"`).
    pub timezone: String,
    /// Selected item IDs from [`welcome_catalog`].
    pub selected_items: Vec<String>,
    /// Explicit default video player ID (`"haruna"` or `"vlc"`), or `None` when 0 video players selected.
    pub default_video_player: Option<String>,
    /// Explicit default music player ID (`"elisa"` or `"strawberry"`), or `None` when 0 music players selected.
    pub default_music_player: Option<String>,
}

impl Default for WelcomeProfile {
    fn default() -> Self {
        Self {
            schema_version: WELCOME_PROFILE_SCHEMA_VERSION,
            timezone: "America/Cuiaba".to_owned(),
            selected_items: vec!["haruna".to_owned(), "elisa".to_owned()],
            default_video_player: Some("haruna".to_owned()),
            default_music_player: Some("elisa".to_owned()),
        }
    }
}

/// Planned action entry shown in the 3-list confirmation summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconciliationAction {
    /// Item ID from [`welcome_catalog`].
    pub id: String,
    /// Human-readable display name.
    pub name: String,
    /// Delivery badge (`"Arch"`, `"CachyOS"`, `"Flatpak"`, `"Guia Oficial"`).
    pub source_badge: String,
    /// Package or Flatpak identifier (`None` for purely guided items).
    pub target_ref: Option<String>,
    /// Action explanation in Portuguese-BR.
    pub reason: String,
}

/// Resolved default media player assignment to apply via `xdg-mime default`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefaultAppAssignment {
    /// `"video"` or `"music"`.
    pub role: String,
    /// Human-readable role label (`"Player de vídeo padrão"` / `"Player de música padrão"`).
    pub role_label: String,
    /// Selected item ID (`"haruna"`, `"vlc"`, `"elisa"`, `"strawberry"`).
    pub item_id: String,
    /// Display name.
    pub name: String,
    /// Freedesktop `.desktop` file to bind via `xdg-mime default`.
    pub desktop_id: String,
    /// MIME types bound to this default application.
    pub mime_types: Vec<String>,
}

/// Complete reconciliation plan computed before execution (3 explicit lists + safety notices).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconciliationPlan {
    /// List 1: Items that will be installed (selected and not yet present).
    pub to_install: Vec<ReconciliationAction>,
    /// List 2: Unselected optional Live-inherited items that will be removed cleanly.
    pub to_remove: Vec<ReconciliationAction>,
    /// List 3: Default media applications that will be written to `mimeapps.list` via `xdg-mime default`.
    pub default_apps: Vec<DefaultAppAssignment>,
    /// Selected items that require transparent official manual steps (Flutter SDK, `ComfyUI`).
    pub guided_items: Vec<ReconciliationAction>,
    /// Items that could not be downloaded/installed yet (offline or failed download).
    pub pending_online_installs: Vec<ReconciliationAction>,
    /// Removals intentionally BLOCKED by the offline/download-failure safety lock so the user
    /// keeps their current working player until the chosen replacement finishes installing.
    pub blocked_removals: Vec<ReconciliationAction>,
    /// Resolved default video player ID after applying `0` / `1` / `2` rules.
    pub effective_default_video: Option<String>,
    /// Resolved default music player ID after applying `0` / `1` / `2` rules.
    pub effective_default_music: Option<String>,
}

/// Curated timezone highlights shown first in Step 1 (*Região & Tela*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TimezonePreset {
    /// IANA timezone identifier.
    pub id: &'static str,
    /// Localized Portuguese-BR label.
    pub label: &'static str,
}

/// Highlighted Brazilian & common timezones (Cuiabá UTC-4 and Brasília UTC-3 first).
pub const FEATURED_TIMEZONES: &[TimezonePreset] = &[
    TimezonePreset {
        id: "America/Cuiaba",
        label: "Cuiabá / Mato Grosso (UTC-4)",
    },
    TimezonePreset {
        id: "America/Sao_Paulo",
        label: "Brasília / São Paulo (UTC-3)",
    },
    TimezonePreset {
        id: "America/Manaus",
        label: "Manaus / Amazonas (UTC-4)",
    },
    TimezonePreset {
        id: "America/Fortaleza",
        label: "Fortaleza / Nordeste (UTC-3)",
    },
    TimezonePreset {
        id: "America/Rio_Branco",
        label: "Rio Branco / Acre (UTC-5)",
    },
    TimezonePreset {
        id: "UTC",
        label: "UTC (Universal)",
    },
];

/// Primary video MIME types managed by `xdg-mime default`.
pub const VIDEO_MIME_TYPES: &[&str] = &[
    "video/mp4",
    "video/x-matroska",
    "video/webm",
    "video/mpeg",
    "video/x-msvideo",
    "video/quicktime",
];

/// Primary audio MIME types managed by `xdg-mime default`.
pub const AUDIO_MIME_TYPES: &[&str] = &[
    "audio/mpeg",
    "audio/flac",
    "audio/ogg",
    "audio/opus",
    "audio/x-wav",
    "audio/mp4",
    "audio/aac",
];

/// Validates a timezone string strictly (`Area/Location` or `UTC`) to prevent path traversal or injection.
pub fn validate_timezone_id(tz: &str) -> bool {
    let s = tz.trim();
    if s.is_empty() || s.len() > 64 || s.starts_with('/') || s.contains("..") {
        return false;
    }
    let parts: Vec<&str> = s.split('/').collect();
    if parts.is_empty() || parts.len() > 3 {
        return false;
    }
    parts.iter().all(|seg| {
        !seg.is_empty()
            && seg
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'+'))
    })
}

/// Returns the complete repo-verified Lottus Welcome catalog (Mídia, Gaming Extras, Dev & IA).
#[allow(clippy::too_many_lines)]
pub fn welcome_catalog() -> Vec<WelcomeCatalogItem> {
    vec![
        // --- 1. Mídia do dia a dia: Vídeo ---
        WelcomeCatalogItem {
            id: "haruna".to_owned(),
            name: "Haruna".to_owned(),
            summary: "Player de vídeo nativo KDE/Qt6 baseado em libmpv com decodificação NVDEC."
                .to_owned(),
            category: WelcomeCategory::MediaVideo,
            install_kind: WelcomeInstallKind::Pacman,
            pacman_pkg: Some("haruna".to_owned()),
            flatpak_id: Some("org.kde.haruna".to_owned()),
            desktop_id: Some("org.kde.haruna.desktop".to_owned()),
            flatpak_desktop_id: Some("org.kde.haruna.desktop".to_owned()),
            preinstalled_in_live: true,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "vlc".to_owned(),
            name: "VLC Media Player".to_owned(),
            summary: "Reprodutor universal de vídeo e mídia com suporte amplo a formatos e streams."
                .to_owned(),
            category: WelcomeCategory::MediaVideo,
            install_kind: WelcomeInstallKind::Pacman,
            pacman_pkg: Some("vlc".to_owned()),
            flatpak_id: Some("org.videolan.VLC".to_owned()),
            desktop_id: Some("vlc.desktop".to_owned()),
            flatpak_desktop_id: Some("org.videolan.VLC.desktop".to_owned()),
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        // --- 2. Mídia do dia a dia: Música ---
        WelcomeCatalogItem {
            id: "elisa".to_owned(),
            name: "Elisa".to_owned(),
            summary: "Player de música nativo KDE Plasma 6 com visual limpo e integração PipeWire."
                .to_owned(),
            category: WelcomeCategory::MediaMusic,
            install_kind: WelcomeInstallKind::Pacman,
            pacman_pkg: Some("elisa".to_owned()),
            flatpak_id: Some("org.kde.elisa".to_owned()),
            desktop_id: Some("org.kde.elisa.desktop".to_owned()),
            flatpak_desktop_id: Some("org.kde.elisa.desktop".to_owned()),
            preinstalled_in_live: true,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "strawberry".to_owned(),
            name: "Strawberry".to_owned(),
            summary: "Player audiófilo para coleções FLAC/ALAC com suporte avançado a saída PipeWire."
                .to_owned(),
            category: WelcomeCategory::MediaMusic,
            install_kind: WelcomeInstallKind::Pacman,
            pacman_pkg: Some("strawberry".to_owned()),
            flatpak_id: Some("org.strawberrymusicplayer.strawberry".to_owned()),
            desktop_id: Some("org.strawberrymusicplayer.strawberry.desktop".to_owned()),
            flatpak_desktop_id: Some("org.strawberrymusicplayer.strawberry.desktop".to_owned()),
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        // --- 3. Gaming Extras (além do núcleo pré-instalado Steam/Proton-CachyOS/GameMode/MangoHud/Gamescope) ---
        WelcomeCatalogItem {
            id: "heroic".to_owned(),
            name: "Heroic Games Launcher".to_owned(),
            summary: "Launcher unificado para Epic Games, GOG e Amazon Prime Gaming com Proton."
                .to_owned(),
            category: WelcomeCategory::GamingExtra,
            install_kind: WelcomeInstallKind::Flatpak,
            pacman_pkg: Some("heroic-games-launcher".to_owned()),
            flatpak_id: Some("com.heroicgameslauncher.hgl".to_owned()),
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "lutris".to_owned(),
            name: "Lutris".to_owned(),
            summary: "Gerenciador completo de jogos Windows/Wine, Battle.net, EA App e emuladores."
                .to_owned(),
            category: WelcomeCategory::GamingExtra,
            install_kind: WelcomeInstallKind::Flatpak,
            pacman_pkg: Some("lutris".to_owned()),
            flatpak_id: Some("net.lutris.Lutris".to_owned()),
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "bottles".to_owned(),
            name: "Bottles".to_owned(),
            summary: "Prefixos Wine/Proton isolados para aplicativos e jogos Windows avulsos."
                .to_owned(),
            category: WelcomeCategory::GamingExtra,
            install_kind: WelcomeInstallKind::Flatpak,
            pacman_pkg: None,
            flatpak_id: Some("com.usebottles.bottles".to_owned()),
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "prism-launcher".to_owned(),
            name: "Prism Launcher".to_owned(),
            summary: "Launcher moderno e rápido para Minecraft com suporte a modpacks e múltiplas instâncias."
                .to_owned(),
            category: WelcomeCategory::GamingExtra,
            install_kind: WelcomeInstallKind::Flatpak,
            pacman_pkg: Some("prismlauncher".to_owned()),
            flatpak_id: Some("org.prismlauncher.PrismLauncher".to_owned()),
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "vesktop".to_owned(),
            name: "Vesktop".to_owned(),
            summary: "Cliente Discord leve para Wayland com compartilhamento de tela e áudio PipeWire."
                .to_owned(),
            category: WelcomeCategory::GamingExtra,
            install_kind: WelcomeInstallKind::Flatpak,
            pacman_pkg: None,
            flatpak_id: Some("dev.vencord.Vesktop".to_owned()),
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "discord".to_owned(),
            name: "Discord Oficial".to_owned(),
            summary: "Cliente oficial do Discord para chat de voz, texto e transmissões."
                .to_owned(),
            category: WelcomeCategory::GamingExtra,
            install_kind: WelcomeInstallKind::Flatpak,
            pacman_pkg: Some("discord".to_owned()),
            flatpak_id: Some("com.discordapp.Discord".to_owned()),
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "obs-studio".to_owned(),
            name: "OBS Studio".to_owned(),
            summary: "Gravação e streaming com NVENC na RTX 3060, PipeWire e captura Wayland."
                .to_owned(),
            category: WelcomeCategory::GamingExtra,
            install_kind: WelcomeInstallKind::Flatpak,
            pacman_pkg: Some("obs-studio".to_owned()),
            flatpak_id: Some("com.obsproject.Studio".to_owned()),
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        // --- 4. Dev & IA (100% auditados no Arch [core]/[extra], [cachyos], Flathub ou guia oficial transparente) ---
        WelcomeCatalogItem {
            id: "antigravity".to_owned(),
            name: "Antigravity".to_owned(),
            summary: "IDE e ambiente agêntico de desenvolvimento (pacote assinado no repositório [cachyos])."
                .to_owned(),
            category: WelcomeCategory::DevAi,
            install_kind: WelcomeInstallKind::Pacman,
            pacman_pkg: Some("antigravity".to_owned()),
            flatpak_id: None,
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "claude-code".to_owned(),
            name: "Claude Code".to_owned(),
            summary: "Agente CLI de engenharia de software da Anthropic (pacote assinado em [cachyos])."
                .to_owned(),
            category: WelcomeCategory::DevAi,
            install_kind: WelcomeInstallKind::Pacman,
            pacman_pkg: Some("claude-code".to_owned()),
            flatpak_id: None,
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "openai-codex".to_owned(),
            name: "Codex CLI (OpenAI)".to_owned(),
            summary: "Agente de código OpenAI Codex CLI (pacote oficial `openai-codex` no Arch [extra])."
                .to_owned(),
            category: WelcomeCategory::DevAi,
            install_kind: WelcomeInstallKind::Pacman,
            pacman_pkg: Some("openai-codex".to_owned()),
            flatpak_id: None,
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "vscode".to_owned(),
            name: "Visual Studio Code".to_owned(),
            summary: "Editor de código oficial via Flathub (`com.visualstudio.code`).".to_owned(),
            category: WelcomeCategory::DevAi,
            install_kind: WelcomeInstallKind::Flatpak,
            pacman_pkg: Some("code".to_owned()),
            flatpak_id: Some("com.visualstudio.code".to_owned()),
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "rust".to_owned(),
            name: "Rust (rustup / cargo)".to_owned(),
            summary: "Gerenciador oficial de toolchains Rust, Cargo, Clippy e Rustfmt (Arch [extra])."
                .to_owned(),
            category: WelcomeCategory::DevAi,
            install_kind: WelcomeInstallKind::Pacman,
            pacman_pkg: Some("rustup".to_owned()),
            flatpak_id: None,
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "flutter-dart".to_owned(),
            name: "Flutter & Dart".to_owned(),
            summary: "Instala o Dart SDK oficial do Arch (`dart`) + guia oficial revisável do Flutter SDK."
                .to_owned(),
            category: WelcomeCategory::DevAi,
            install_kind: WelcomeInstallKind::PacmanPlusGuide,
            pacman_pkg: Some("dart".to_owned()),
            flatpak_id: None,
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: Some("https://docs.flutter.dev/get-started/install/linux".to_owned()),
            guide_steps: Some(
                "Dart SDK é instalado via pacman. Para o Flutter SDK oficial sem scripts opacos: baixe o tarball estável em docs.flutter.dev, extraia em ~/development/flutter, adicione ao PATH e rode `flutter doctor`."
                    .to_owned(),
            ),
        },
        WelcomeCatalogItem {
            id: "python".to_owned(),
            name: "Python + pip".to_owned(),
            summary: "Ambiente Python completo com `python-pip` e suporte a `venv` (Arch [extra])."
                .to_owned(),
            category: WelcomeCategory::DevAi,
            install_kind: WelcomeInstallKind::Pacman,
            pacman_pkg: Some("python-pip".to_owned()),
            flatpak_id: None,
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "godot".to_owned(),
            name: "Godot Engine".to_owned(),
            summary: "Engine open source 2D/3D com suporte nativo a Vulkan e Wayland.".to_owned(),
            category: WelcomeCategory::DevAi,
            install_kind: WelcomeInstallKind::Flatpak,
            pacman_pkg: Some("godot".to_owned()),
            flatpak_id: Some("org.godotengine.Godot".to_owned()),
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "github-cli".to_owned(),
            name: "Git & GitHub CLI (gh)".to_owned(),
            summary: "Ferramenta oficial `gh` para Pull Requests, Actions e repositórios (`git` já incluso)."
                .to_owned(),
            category: WelcomeCategory::DevAi,
            install_kind: WelcomeInstallKind::Pacman,
            pacman_pkg: Some("github-cli".to_owned()),
            flatpak_id: None,
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "podman".to_owned(),
            name: "Podman".to_owned(),
            summary: "Motor de contêineres OCI rootless compatível com imagens Docker (Arch [extra])."
                .to_owned(),
            category: WelcomeCategory::DevAi,
            install_kind: WelcomeInstallKind::Pacman,
            pacman_pkg: Some("podman".to_owned()),
            flatpak_id: None,
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "docker".to_owned(),
            name: "Docker Engine".to_owned(),
            summary: "Daemon e CLI Docker oficiais para contêineres locais (Arch [extra])."
                .to_owned(),
            category: WelcomeCategory::DevAi,
            install_kind: WelcomeInstallKind::Pacman,
            pacman_pkg: Some("docker".to_owned()),
            flatpak_id: None,
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "ollama-cuda".to_owned(),
            name: "Ollama (CUDA — RTX 3060)".to_owned(),
            summary: "Execute LLMs locais acelerados por CUDA na RTX 3060 12 GB (Arch [extra])."
                .to_owned(),
            category: WelcomeCategory::DevAi,
            install_kind: WelcomeInstallKind::Pacman,
            pacman_pkg: Some("ollama-cuda".to_owned()),
            flatpak_id: None,
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: None,
            guide_steps: None,
        },
        WelcomeCatalogItem {
            id: "comfyui".to_owned(),
            name: "ComfyUI (Guia Oficial)".to_owned(),
            summary: "Fluxos de difusão local com PyTorch CUDA (instalação guiada oficial, sem curl | sh)."
                .to_owned(),
            category: WelcomeCategory::DevAi,
            install_kind: WelcomeInstallKind::GuidedOfficial,
            pacman_pkg: None,
            flatpak_id: None,
            desktop_id: None,
            flatpak_desktop_id: None,
            preinstalled_in_live: false,
            guide_url: Some("https://github.com/comfyanonymous/ComfyUI".to_owned()),
            guide_steps: Some(
                "Sem pacote oficial no Arch/Flathub. Passo revisável: `git clone https://github.com/comfyanonymous/ComfyUI.git ~/AI/ComfyUI`, crie um `python -m venv .venv`, instale PyTorch CUDA oficial e execute `python main.py`."
                    .to_owned(),
            ),
        },
    ]
}

/// Validates every item in [`welcome_catalog`] (unique non-empty IDs, valid package/Flatpak IDs,
/// non-critical removable Live items, valid guide URLs).
pub fn validate_welcome_catalog(items: &[WelcomeCatalogItem]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for item in items {
        if item.id.trim().is_empty() || item.name.trim().is_empty() {
            return Err("Welcome item has empty id or name".to_owned());
        }
        if !seen.insert(item.id.clone()) {
            return Err(format!("Duplicate welcome item id: {}", item.id));
        }
        if let Some(pkg) = &item.pacman_pkg {
            validate_pacman_package(pkg)
                .map_err(|e| format!("Invalid pacman_pkg for {}: {e}", item.id))?;
            if item.preinstalled_in_live && is_protected_critical_package(pkg) {
                return Err(format!(
                    "Preinstalled optional item {} points to protected critical package {pkg}",
                    item.id
                ));
            }
        }
        if let Some(fid) = &item.flatpak_id {
            validate_flatpak_id(fid)
                .map_err(|e| format!("Invalid flatpak_id for {}: {e}", item.id))?;
        }
        match item.install_kind {
            WelcomeInstallKind::Pacman => {
                if item.pacman_pkg.is_none() {
                    return Err(format!("Pacman item {} missing pacman_pkg", item.id));
                }
            }
            WelcomeInstallKind::Flatpak => {
                if item.flatpak_id.is_none() {
                    return Err(format!("Flatpak item {} missing flatpak_id", item.id));
                }
            }
            WelcomeInstallKind::PacmanPlusGuide => {
                if item.pacman_pkg.is_none() || item.guide_url.is_none() {
                    return Err(format!(
                        "PacmanPlusGuide item {} requires pacman_pkg and guide_url",
                        item.id
                    ));
                }
            }
            WelcomeInstallKind::GuidedOfficial => {
                if item.guide_url.is_none() || item.guide_steps.is_none() {
                    return Err(format!(
                        "GuidedOfficial item {} requires guide_url and guide_steps",
                        item.id
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Builds a transparent [`WelcomeProfile`] for one of the 3 one-click presets (*Só Jogar*,
/// *Dev + IA*, *Completo*).
pub fn build_welcome_preset(preset: WelcomePreset, timezone: &str) -> WelcomeProfile {
    let tz = if validate_timezone_id(timezone) {
        timezone.trim().to_owned()
    } else {
        "America/Cuiaba".to_owned()
    };

    let selected: Vec<&str> = match preset {
        WelcomePreset::GamingOnly => vec![
            "haruna",
            "elisa",
            "heroic",
            "lutris",
            "vesktop",
            "obs-studio",
        ],
        WelcomePreset::DevAi => vec![
            "haruna",
            "elisa",
            "antigravity",
            "claude-code",
            "openai-codex",
            "vscode",
            "rust",
            "python",
            "github-cli",
            "podman",
            "ollama-cuda",
        ],
        WelcomePreset::Full => vec![
            "haruna",
            "vlc",
            "elisa",
            "strawberry",
            "heroic",
            "lutris",
            "bottles",
            "prism-launcher",
            "vesktop",
            "obs-studio",
            "antigravity",
            "claude-code",
            "openai-codex",
            "vscode",
            "rust",
            "flutter-dart",
            "python",
            "godot",
            "github-cli",
            "podman",
            "ollama-cuda",
            "comfyui",
        ],
    };

    WelcomeProfile {
        schema_version: WELCOME_PROFILE_SCHEMA_VERSION,
        timezone: tz,
        selected_items: selected.into_iter().map(str::to_owned).collect(),
        default_video_player: Some("haruna".to_owned()),
        default_music_player: Some("elisa".to_owned()),
    }
}

/// Returns whether a catalog item is currently installed via `pacman` or `flatpak`.
#[allow(clippy::implicit_hasher)]
pub fn is_welcome_item_installed(
    item: &WelcomeCatalogItem,
    installed_pacman: &HashSet<String>,
    installed_flatpak: &HashSet<String>,
) -> bool {
    let pac_ok = item
        .pacman_pkg
        .as_ref()
        .is_some_and(|p| installed_pacman.contains(p));
    let fp_ok = item
        .flatpak_id
        .as_ref()
        .is_some_and(|f| installed_flatpak.contains(f));
    pac_ok || fp_ok
}

fn source_badge_for_item(item: &WelcomeCatalogItem) -> String {
    match item.install_kind {
        WelcomeInstallKind::Pacman | WelcomeInstallKind::PacmanPlusGuide => {
            if matches!(
                item.pacman_pkg.as_deref(),
                Some("antigravity" | "claude-code")
            ) {
                "CachyOS".to_owned()
            } else {
                "Arch".to_owned()
            }
        }
        WelcomeInstallKind::Flatpak => "Flatpak".to_owned(),
        WelcomeInstallKind::GuidedOfficial => "Guia Oficial".to_owned(),
    }
}

fn target_ref_for_item(item: &WelcomeCatalogItem) -> Option<String> {
    match item.install_kind {
        WelcomeInstallKind::Pacman | WelcomeInstallKind::PacmanPlusGuide => item.pacman_pkg.clone(),
        WelcomeInstallKind::Flatpak => item.flatpak_id.clone(),
        WelcomeInstallKind::GuidedOfficial => item.guide_url.clone(),
    }
}

/// Resolves the effective default player ID for a media role (`0` -> `None`, `1` -> that item,
/// `2` -> chosen default if valid else first selected).
fn resolve_media_default(selected_role_ids: &[String], requested: Option<&str>) -> Option<String> {
    match selected_role_ids.len() {
        0 => None,
        1 => Some(selected_role_ids[0].clone()),
        _ => {
            if let Some(req) = requested
                && selected_role_ids.iter().any(|id| id == req)
            {
                return Some(req.to_owned());
            }
            Some(selected_role_ids[0].clone())
        }
    }
}

/// Computes the deterministic 3-list reconciliation plan (**Será instalado**, **Será removido**,
/// **Aplicativos padrão**) plus the **offline/download-failure safety lock**.
///
/// Safety Lock Contract:
/// - If `online == false` OR an item is listed in `failed_install_ids`, any required install for
///   that item moves into `pending_online_installs`.
/// - If the user selected a replacement media player (e.g., chose `vlc` while unchecking
///   pre-installed `haruna`, or chose `strawberry` while unchecking `elisa`) AND the chosen
///   replacement is NOT installed yet AND cannot be downloaded (`!online` or in `failed_install_ids`),
///   then removing the currently installed fallback player (`haruna`/`elisa`) is **BLOCKED**
///   (`blocked_removals`), preventing the user from losing their working player!
#[allow(clippy::too_many_lines, clippy::implicit_hasher)]
pub fn compute_reconciliation_plan(
    profile: &WelcomeProfile,
    catalog: &[WelcomeCatalogItem],
    installed_pacman: &HashSet<String>,
    installed_flatpak: &HashSet<String>,
    online: bool,
    failed_install_ids: &HashSet<String>,
) -> ReconciliationPlan {
    let selected_set: HashSet<&str> = profile.selected_items.iter().map(String::as_str).collect();

    let mut to_install = Vec::new();
    let mut to_remove = Vec::new();
    let mut guided_items = Vec::new();
    let mut pending_online_installs = Vec::new();
    let mut blocked_removals = Vec::new();

    // Track which media roles have an unsatisfied replacement download (offline / failed).
    let mut video_replacement_pending = false;
    let mut music_replacement_pending = false;

    let mut selected_video_ids = Vec::new();
    let mut selected_music_ids = Vec::new();

    for item in catalog {
        let is_selected = selected_set.contains(item.id.as_str());
        let is_installed = is_welcome_item_installed(item, installed_pacman, installed_flatpak);

        if is_selected {
            match item.category {
                WelcomeCategory::MediaVideo => selected_video_ids.push(item.id.clone()),
                WelcomeCategory::MediaMusic => selected_music_ids.push(item.id.clone()),
                WelcomeCategory::GamingExtra | WelcomeCategory::DevAi => {}
            }

            if matches!(
                item.install_kind,
                WelcomeInstallKind::GuidedOfficial | WelcomeInstallKind::PacmanPlusGuide
            ) {
                guided_items.push(ReconciliationAction {
                    id: item.id.clone(),
                    name: item.name.clone(),
                    source_badge: "Guia Oficial".to_owned(),
                    target_ref: item.guide_url.clone(),
                    reason: item.guide_steps.clone().unwrap_or_default(),
                });
            }

            let needs_pkg_install =
                item.install_kind != WelcomeInstallKind::GuidedOfficial && !is_installed;
            if needs_pkg_install {
                let download_unavailable = !online || failed_install_ids.contains(&item.id);
                if download_unavailable {
                    if item.category == WelcomeCategory::MediaVideo {
                        video_replacement_pending = true;
                    } else if item.category == WelcomeCategory::MediaMusic {
                        music_replacement_pending = true;
                    }
                    pending_online_installs.push(ReconciliationAction {
                        id: item.id.clone(),
                        name: item.name.clone(),
                        source_badge: source_badge_for_item(item),
                        target_ref: target_ref_for_item(item),
                        reason: if online {
                            "Falha no download — pendente para nova tentativa quando disponível."
                                .to_owned()
                        } else {
                            "Sem internet no momento — instalação marcada como pendente.".to_owned()
                        },
                    });
                } else {
                    to_install.push(ReconciliationAction {
                        id: item.id.clone(),
                        name: item.name.clone(),
                        source_badge: source_badge_for_item(item),
                        target_ref: target_ref_for_item(item),
                        reason: "Selecionado no Lottus Welcome".to_owned(),
                    });
                }
            }
        }
    }

    // Second pass: evaluate removals of unselected optional Live-inherited items with safety lock.
    for item in catalog {
        let is_selected = selected_set.contains(item.id.as_str());
        if is_selected || !item.preinstalled_in_live {
            continue;
        }
        let is_installed = is_welcome_item_installed(item, installed_pacman, installed_flatpak);
        if !is_installed {
            continue;
        }
        // Guardrail: never propose removal of a protected critical system package.
        if item
            .pacman_pkg
            .as_deref()
            .is_some_and(is_protected_critical_package)
        {
            continue;
        }

        let blocked_by_replacement = (item.category == WelcomeCategory::MediaVideo
            && video_replacement_pending)
            || (item.category == WelcomeCategory::MediaMusic && music_replacement_pending);

        if blocked_by_replacement {
            blocked_removals.push(ReconciliationAction {
                id: item.id.clone(),
                name: item.name.clone(),
                source_badge: source_badge_for_item(item),
                target_ref: target_ref_for_item(item),
                reason: "Remoção bloqueada por segurança: o player substituto ainda não foi baixado/instalado."
                    .to_owned(),
            });
        } else {
            to_remove.push(ReconciliationAction {
                id: item.id.clone(),
                name: item.name.clone(),
                source_badge: source_badge_for_item(item),
                target_ref: target_ref_for_item(item),
                reason: "Opcional herdado do Live ISO desmarcado pelo usuário".to_owned(),
            });
        }
    }

    let effective_default_video =
        resolve_media_default(&selected_video_ids, profile.default_video_player.as_deref());
    let effective_default_music =
        resolve_media_default(&selected_music_ids, profile.default_music_player.as_deref());

    let mut default_apps = Vec::new();
    for (role, role_label, chosen_id, mimes) in [
        (
            "video",
            "Player de vídeo padrão",
            effective_default_video.as_deref(),
            VIDEO_MIME_TYPES,
        ),
        (
            "music",
            "Player de música padrão",
            effective_default_music.as_deref(),
            AUDIO_MIME_TYPES,
        ),
    ] {
        let Some(chosen) = chosen_id else {
            continue;
        };
        let Some(item) = catalog.iter().find(|c| c.id == chosen) else {
            continue;
        };
        // Only emit MIME default binding if item is installed OR scheduled to install now.
        let available_after_apply =
            is_welcome_item_installed(item, installed_pacman, installed_flatpak)
                || to_install.iter().any(|a| a.id == item.id);
        if !available_after_apply {
            continue;
        }
        let use_flatpak_desktop = item
            .pacman_pkg
            .as_ref()
            .is_none_or(|p| !installed_pacman.contains(p))
            && item
                .flatpak_id
                .as_ref()
                .is_some_and(|f| installed_flatpak.contains(f));
        let desktop_id = if use_flatpak_desktop {
            item.flatpak_desktop_id
                .clone()
                .or_else(|| item.desktop_id.clone())
        } else {
            item.desktop_id
                .clone()
                .or_else(|| item.flatpak_desktop_id.clone())
        };
        if let Some(desktop) = desktop_id {
            default_apps.push(DefaultAppAssignment {
                role: role.to_owned(),
                role_label: role_label.to_owned(),
                item_id: item.id.clone(),
                name: item.name.clone(),
                desktop_id: desktop,
                mime_types: mimes.iter().map(|m| (*m).to_owned()).collect(),
            });
        }
    }

    ReconciliationPlan {
        to_install,
        to_remove,
        default_apps,
        guided_items,
        pending_online_installs,
        blocked_removals,
        effective_default_video,
        effective_default_music,
    }
}

/// Updates or creates `[Default Applications]` entries inside an XDG `mimeapps.list` string cleanly
/// without clobbering unrelated MIME bindings.
pub fn upsert_mimeapps_list(existing: &str, assignments: &[DefaultAppAssignment]) -> String {
    let mut updates: Vec<(String, String)> = Vec::new();
    for a in assignments {
        for mime in &a.mime_types {
            updates.push((mime.clone(), a.desktop_id.clone()));
        }
    }
    if updates.is_empty() {
        return existing.to_owned();
    }

    let mut out_lines: Vec<String> = Vec::new();
    let mut in_default_section = false;
    let mut saw_default_section = false;
    let mut written_keys: HashSet<String> = HashSet::new();

    for raw_line in existing.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_default_section {
                for (mime, desktop) in &updates {
                    if written_keys.insert(mime.clone()) {
                        out_lines.push(format!("{mime}={desktop}"));
                    }
                }
            }
            in_default_section = trimmed == "[Default Applications]";
            if in_default_section {
                saw_default_section = true;
            }
            out_lines.push(raw_line.to_owned());
            continue;
        }

        if in_default_section && let Some((k, _)) = trimmed.split_once('=') {
            let key = k.trim();
            if let Some((_, desktop)) = updates.iter().find(|(m, _)| m == key) {
                if written_keys.insert(key.to_owned()) {
                    out_lines.push(format!("{key}={desktop}"));
                }
                continue;
            }
        }
        out_lines.push(raw_line.to_owned());
    }

    if in_default_section {
        for (mime, desktop) in &updates {
            if written_keys.insert(mime.clone()) {
                out_lines.push(format!("{mime}={desktop}"));
            }
        }
    } else if !saw_default_section {
        if !out_lines.is_empty() && !out_lines.last().is_some_and(String::is_empty) {
            out_lines.push(String::new());
        }
        out_lines.push("[Default Applications]".to_owned());
        for (mime, desktop) in &updates {
            if written_keys.insert(mime.clone()) {
                out_lines.push(format!("{mime}={desktop}"));
            }
        }
    }

    let mut rendered = out_lines.join("\n");
    rendered.push('\n');
    rendered
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live_installed_pacman() -> HashSet<String> {
        ["haruna", "elisa"].into_iter().map(str::to_owned).collect()
    }

    #[test]
    fn catalog_has_unique_valid_ids_and_zero_critical_removables() {
        let cat = welcome_catalog();
        assert!(
            validate_welcome_catalog(&cat).is_ok(),
            "catalog validation failed: {:?}",
            validate_welcome_catalog(&cat)
        );
        assert!(cat.len() >= 20);
        assert!(
            cat.iter()
                .any(|i| i.id == "antigravity" && i.pacman_pkg.as_deref() == Some("antigravity"))
        );
        assert!(
            cat.iter()
                .any(|i| i.id == "claude-code" && i.pacman_pkg.as_deref() == Some("claude-code"))
        );
        assert!(
            cat.iter()
                .any(|i| i.id == "openai-codex" && i.pacman_pkg.as_deref() == Some("openai-codex"))
        );
        assert!(
            cat.iter()
                .any(|i| i.id == "comfyui" && i.install_kind == WelcomeInstallKind::GuidedOfficial)
        );
    }

    #[test]
    fn setup_profile_serializes_and_roundtrips_with_presets() {
        for preset in [
            WelcomePreset::GamingOnly,
            WelcomePreset::DevAi,
            WelcomePreset::Full,
        ] {
            let prof = build_welcome_preset(preset, "America/Sao_Paulo");
            let json = serde_json::to_string_pretty(&prof).expect("serialize profile");
            let parsed: WelcomeProfile = serde_json::from_str(&json).expect("deserialize profile");
            assert_eq!(parsed, prof);
            assert_eq!(parsed.schema_version, WELCOME_PROFILE_SCHEMA_VERSION);
            assert_eq!(parsed.timezone, "America/Sao_Paulo");
            assert_eq!(parsed.default_video_player.as_deref(), Some("haruna"));
            assert_eq!(parsed.default_music_player.as_deref(), Some("elisa"));
        }
    }

    #[test]
    fn reconciliation_handles_zero_one_and_two_media_players() {
        let cat = welcome_catalog();
        let pac = live_installed_pacman();
        let fp = HashSet::new();
        let no_fail = HashSet::new();

        // Case 0: user unchecked BOTH video and music players -> removes haruna & elisa, no defaults
        let prof_zero = WelcomeProfile {
            schema_version: 1,
            timezone: "America/Cuiaba".to_owned(),
            selected_items: vec![],
            default_video_player: None,
            default_music_player: None,
        };
        let plan0 = compute_reconciliation_plan(&prof_zero, &cat, &pac, &fp, true, &no_fail);
        assert_eq!(plan0.to_install.len(), 0);
        assert_eq!(plan0.to_remove.len(), 2);
        assert!(plan0.to_remove.iter().any(|a| a.id == "haruna"));
        assert!(plan0.to_remove.iter().any(|a| a.id == "elisa"));
        assert_eq!(plan0.default_apps.len(), 0);
        assert!(plan0.effective_default_video.is_none());
        assert!(plan0.effective_default_music.is_none());

        // Case 1: user chose ONLY VLC + ONLY Strawberry -> installs vlc & strawberry, removes haruna & elisa, auto-defaults!
        let prof_one = WelcomeProfile {
            schema_version: 1,
            timezone: "America/Cuiaba".to_owned(),
            selected_items: vec!["vlc".to_owned(), "strawberry".to_owned()],
            default_video_player: None,
            default_music_player: None,
        };
        let plan1 = compute_reconciliation_plan(&prof_one, &cat, &pac, &fp, true, &no_fail);
        assert_eq!(plan1.to_install.len(), 2);
        assert!(plan1.to_install.iter().any(|a| a.id == "vlc"));
        assert!(plan1.to_install.iter().any(|a| a.id == "strawberry"));
        assert_eq!(plan1.to_remove.len(), 2);
        assert!(plan1.to_remove.iter().any(|a| a.id == "haruna"));
        assert!(plan1.to_remove.iter().any(|a| a.id == "elisa"));
        assert_eq!(plan1.effective_default_video.as_deref(), Some("vlc"));
        assert_eq!(plan1.effective_default_music.as_deref(), Some("strawberry"));
        assert_eq!(plan1.default_apps.len(), 2);
        assert!(
            plan1
                .default_apps
                .iter()
                .any(|d| d.desktop_id == "vlc.desktop")
        );
        assert!(
            plan1
                .default_apps
                .iter()
                .any(|d| d.desktop_id == "org.strawberrymusicplayer.strawberry.desktop")
        );

        // Case 2: user chose BOTH video (haruna + vlc -> default vlc) & BOTH music (elisa + strawberry -> default strawberry)
        let prof_two = WelcomeProfile {
            schema_version: 1,
            timezone: "America/Sao_Paulo".to_owned(),
            selected_items: vec![
                "haruna".to_owned(),
                "vlc".to_owned(),
                "elisa".to_owned(),
                "strawberry".to_owned(),
            ],
            default_video_player: Some("vlc".to_owned()),
            default_music_player: Some("strawberry".to_owned()),
        };
        let plan2 = compute_reconciliation_plan(&prof_two, &cat, &pac, &fp, true, &no_fail);
        assert_eq!(plan2.to_install.len(), 2);
        assert_eq!(plan2.to_remove.len(), 0);
        assert_eq!(plan2.effective_default_video.as_deref(), Some("vlc"));
        assert_eq!(plan2.effective_default_music.as_deref(), Some("strawberry"));
        assert_eq!(plan2.default_apps.len(), 2);
    }

    #[test]
    fn offline_and_download_failure_safety_lock_blocks_removing_current_player() {
        let cat = welcome_catalog();
        let pac = live_installed_pacman();
        let fp = HashSet::new();
        let no_fail = HashSet::new();

        // User wants ONLY VLC (replacing haruna) and 0 music players (removing elisa), but OFFLINE:
        // -> vlc goes to pending_online_installs; haruna removal MUST be BLOCKED!
        // -> elisa (no replacement requested) CAN still be removed cleanly offline!
        let prof = WelcomeProfile {
            schema_version: 1,
            timezone: "America/Cuiaba".to_owned(),
            selected_items: vec!["vlc".to_owned()],
            default_video_player: Some("vlc".to_owned()),
            default_music_player: None,
        };
        let plan_offline = compute_reconciliation_plan(&prof, &cat, &pac, &fp, false, &no_fail);
        assert_eq!(plan_offline.to_install.len(), 0);
        assert_eq!(plan_offline.pending_online_installs.len(), 1);
        assert_eq!(plan_offline.pending_online_installs[0].id, "vlc");
        assert_eq!(plan_offline.blocked_removals.len(), 1);
        assert_eq!(plan_offline.blocked_removals[0].id, "haruna");
        assert_eq!(plan_offline.to_remove.len(), 1);
        assert_eq!(plan_offline.to_remove[0].id, "elisa");

        // Same check when online=true but downloading `strawberry` failed mid-apply:
        let prof_fail = WelcomeProfile {
            schema_version: 1,
            timezone: "America/Cuiaba".to_owned(),
            selected_items: vec!["haruna".to_owned(), "strawberry".to_owned()],
            default_video_player: Some("haruna".to_owned()),
            default_music_player: Some("strawberry".to_owned()),
        };
        let failed: HashSet<String> = ["strawberry".to_owned()].into_iter().collect();
        let plan_fail = compute_reconciliation_plan(&prof_fail, &cat, &pac, &fp, true, &failed);
        assert_eq!(plan_fail.blocked_removals.len(), 1);
        assert_eq!(plan_fail.blocked_removals[0].id, "elisa");
        assert_eq!(plan_fail.to_remove.len(), 0);
        // Haruna default still applies because haruna is installed locally!
        assert_eq!(plan_fail.default_apps.len(), 1);
        assert_eq!(
            plan_fail.default_apps[0].desktop_id,
            "org.kde.haruna.desktop"
        );
    }

    #[test]
    fn mimeapps_upsert_preserves_other_sections_and_sets_video_audio_defaults() {
        let existing = "[Added Associations]\ntext/plain=org.kde.kate.desktop\n\n[Default Applications]\ntext/html=firefox.desktop\nvideo/mp4=org.kde.haruna.desktop\n";
        let assignments = vec![DefaultAppAssignment {
            role: "video".to_owned(),
            role_label: "Player de vídeo padrão".to_owned(),
            item_id: "vlc".to_owned(),
            name: "VLC Media Player".to_owned(),
            desktop_id: "vlc.desktop".to_owned(),
            mime_types: vec!["video/mp4".to_owned(), "video/x-matroska".to_owned()],
        }];
        let updated = upsert_mimeapps_list(existing, &assignments);
        assert!(updated.contains("text/plain=org.kde.kate.desktop"));
        assert!(updated.contains("text/html=firefox.desktop"));
        assert!(updated.contains("video/mp4=vlc.desktop"));
        assert!(updated.contains("video/x-matroska=vlc.desktop"));
        assert!(!updated.contains("video/mp4=org.kde.haruna.desktop"));
    }

    #[test]
    fn timezone_validator_accepts_brazil_zones_and_rejects_traversal() {
        assert!(validate_timezone_id("America/Cuiaba"));
        assert!(validate_timezone_id("America/Sao_Paulo"));
        assert!(validate_timezone_id("UTC"));
        assert!(!validate_timezone_id("../etc/shadow"));
        assert!(!validate_timezone_id("/America/Cuiaba"));
        assert!(!validate_timezone_id("America/Cuiaba;rm -rf /"));
    }
}
