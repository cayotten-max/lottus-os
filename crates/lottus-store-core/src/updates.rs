//! Topgrade-inspired 4-layer unified update planner & parser (`#![forbid(unsafe_code)]`).
//!
//! Coordinates updates across:
//! 1. **Apps Flatpak** (`flatpak remote-ls --updates`)
//! 2. **Runners Gaming** (GE-Proton, Proton-CachyOS, Wine)
//! 3. **Mídia & Gaming do Sistema** (Wine, codecs, `PipeWire`, `EasyEffects`, `MangoHud`, Gamescope, etc.)
//! 4. **Base do Sistema / Kernels / NVIDIA** (Arch/CachyOS base with Live ISO safeguard & Stage 3 Btrfs Snapper hook)

use serde::{Deserialize, Serialize};

use crate::runners::{InstalledRunner, RemoteRunnerRelease, RunnerFamily};

/// The 4 unified update layers exposed in the Lottus Store **Atualizações** tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateLayer {
    /// User/system Flatpak applications from Flathub.
    FlatpakApps,
    /// Gaming compatibility runners (GE-Proton, Proton-CachyOS).
    GamingRunners,
    /// System gaming & media stack packages (`wine*`, codecs, `pipewire`, `mangohud`, etc.).
    SystemMediaGaming,
    /// Core OS base, kernels (`linux-cachyos`, `linux-lts`), NVIDIA DKMS & Plasma 6.
    SystemBaseKernel,
}

impl UpdateLayer {
    /// Localized Portuguese-BR title for the layer card.
    pub const fn title(self) -> &'static str {
        match self {
            Self::FlatpakApps => "Apps Flatpak (Flathub)",
            Self::GamingRunners => "Runners Gaming (Proton-GE & Proton-CachyOS)",
            Self::SystemMediaGaming => "Mídia & Gaming do Sistema",
            Self::SystemBaseKernel => "Base do Sistema, Kernels & NVIDIA",
        }
    }

    /// Short CLI slug (`flatpak`, `runners`, `media-gaming`, `system`).
    pub const fn slug(self) -> &'static str {
        match self {
            Self::FlatpakApps => "flatpak",
            Self::GamingRunners => "runners",
            Self::SystemMediaGaming => "media-gaming",
            Self::SystemBaseKernel => "system",
        }
    }
}

/// Single pending update item inside one of the 4 layers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingUpdateItem {
    /// Package ID, Flatpak ID, or runner tag.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Assigned update layer.
    pub layer: UpdateLayer,
    /// Source badge (`Flatpak`, `Arch`, `CachyOS`, `GitHub`).
    pub source_badge: String,
    /// Currently installed version.
    pub current_version: String,
    /// Available new version.
    pub target_version: String,
    /// Extra detail or warning (e.g., DKMS rebuild / snapshot recommendation).
    pub detail: String,
    /// `true` for kernels, NVIDIA DKMS, or core init packages.
    pub critical: bool,
}

/// Per-layer summary card for the **Atualizações** UI tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateLayerSummary {
    /// Layer kind.
    pub layer: UpdateLayer,
    /// CLI slug.
    pub slug: String,
    /// Localized title.
    pub title: String,
    /// Human-readable status summary.
    pub subtitle: String,
    /// Whether this layer can be safely applied right now (e.g. `false` for base OS on Live ISO).
    pub can_apply_now: bool,
    /// Pending update items in this layer.
    pub items: Vec<PendingUpdateItem>,
}

/// Complete 4-layer update check response returned by `lottus-store-backend updates-check`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnifiedUpdateReport {
    /// `true` when running inside the `ArchISO` live environment (`/run/archiso`).
    pub is_live_iso: bool,
    /// `true` when Btrfs Snapper root config (`/etc/snapper/configs/root`) is active (Stage 3).
    pub has_btrfs_snapper: bool,
    /// `true` when online endpoints could not be reached.
    pub offline: bool,
    /// Total pending updates across all 4 layers.
    pub total_updates: usize,
    /// Total updates safely applicable in the current runtime mode.
    pub actionable_updates: usize,
    /// Clear Portuguese-BR banner explaining Live ISO vs Stage 3 Btrfs Snapper behavior.
    pub environment_notice: String,
    /// Ordered 4 layers.
    pub layers: Vec<UpdateLayerSummary>,
}

/// Saved execution log entry for the update history list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateHistoryEntry {
    /// Timestamp string (UTC or local).
    pub timestamp: String,
    /// Action label (e.g. `"Atualizar Tudo (Flatpak + Runners)"`).
    pub action: String,
    /// Result status (`"ok"`, `"cancelled"`, `"error"`).
    pub status: String,
    /// Short human-readable summary.
    pub summary: String,
}

/// Returns `true` if a `pacman` package belongs to Layer C (*Mídia & Gaming do Sistema*).
pub fn is_media_gaming_system_package(pkg: &str) -> bool {
    let lower = pkg.trim().to_ascii_lowercase();
    lower.starts_with("wine")
        || lower.starts_with("proton")
        || lower.starts_with("cachyos-gaming")
        || lower.starts_with("mangohud")
        || lower.starts_with("lib32-mangohud")
        || lower.starts_with("gamemode")
        || lower.starts_with("lib32-gamemode")
        || lower.starts_with("pipewire")
        || lower.starts_with("gst-")
        || lower.starts_with("vulkan-")
        || lower.starts_with("lib32-vulkan-")
        || matches!(
            lower.as_str(),
            "steam"
                | "umu-launcher"
                | "winetricks"
                | "protontricks"
                | "goverlay"
                | "gamescope"
                | "lutris"
                | "heroic-games-launcher"
                | "wireplumber"
                | "easyeffects"
                | "ffmpeg"
                | "haruna"
                | "elisa"
                | "gwenview"
                | "vlc"
                | "strawberry"
                | "obs-studio"
                | "kdenlive"
                | "audacity"
                | "mesa"
                | "lib32-mesa"
        )
}

/// Parses `pacman -Qu` or `checkupdates` output (`pkg old_ver -> new_ver`) into Layer C and Layer D items.
pub fn parse_pacman_updates(stdout: &str) -> (Vec<PendingUpdateItem>, Vec<PendingUpdateItem>) {
    let mut media_gaming = Vec::new();
    let mut base_kernel = Vec::new();

    for line in stdout.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 || parts[2] != "->" {
            continue;
        }
        let pkg = parts[0];
        let old_ver = parts[1];
        let new_ver = parts[3];

        if is_media_gaming_system_package(pkg) {
            media_gaming.push(PendingUpdateItem {
                id: pkg.to_owned(),
                name: pkg.to_owned(),
                layer: UpdateLayer::SystemMediaGaming,
                source_badge: if pkg.contains("cachyos") {
                    "CachyOS".to_owned()
                } else {
                    "Arch".to_owned()
                },
                current_version: old_ver.to_owned(),
                target_version: new_ver.to_owned(),
                detail: "Componente de mídia/gaming do sistema".to_owned(),
                critical: false,
            });
        } else {
            let critical = pkg.starts_with("linux-")
                || pkg.starts_with("nvidia")
                || pkg.starts_with("plasma-")
                || matches!(pkg, "glibc" | "systemd" | "mesa" | "kwin");
            let detail = if pkg.starts_with("linux-") || pkg.starts_with("nvidia") {
                "Atualização crítica de kernel/driver (DKMS + snapshot Btrfs recomendado)"
                    .to_owned()
            } else {
                "Pacote base do sistema".to_owned()
            };
            base_kernel.push(PendingUpdateItem {
                id: pkg.to_owned(),
                name: pkg.to_owned(),
                layer: UpdateLayer::SystemBaseKernel,
                source_badge: if pkg.contains("cachyos") {
                    "CachyOS".to_owned()
                } else {
                    "Arch".to_owned()
                },
                current_version: old_ver.to_owned(),
                target_version: new_ver.to_owned(),
                detail,
                critical,
            });
        }
    }

    (media_gaming, base_kernel)
}

/// Parses `flatpak remote-ls --updates --app --columns=application,name,version,branch` TSV output.
pub fn parse_flatpak_updates_tsv(stdout: &str) -> Vec<PendingUpdateItem> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let mut cols = line.split('\t');
        let Some(app_id) = cols.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let name = cols
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(app_id);
        let version = cols
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("nova versão");
        let branch = cols.next().map_or("stable", str::trim);
        out.push(PendingUpdateItem {
            id: app_id.to_owned(),
            name: name.to_owned(),
            layer: UpdateLayer::FlatpakApps,
            source_badge: "Flatpak".to_owned(),
            current_version: format!("instalado ({branch})"),
            target_version: version.to_owned(),
            detail: format!("Atualização Flathub ({app_id})"),
            critical: false,
        });
    }
    out
}

/// Computes pending Proton-GE and Proton-CachyOS runner updates comparing installed folders against
/// the latest upstream GitHub releases.
pub fn compute_runner_updates(
    installed: &[InstalledRunner],
    ge_releases: &[RemoteRunnerRelease],
    cachy_releases: &[RemoteRunnerRelease],
) -> Vec<PendingUpdateItem> {
    let mut out = Vec::new();

    if let Some(latest_ge) = ge_releases.first() {
        let installed_ge: Vec<&InstalledRunner> = installed
            .iter()
            .filter(|r| r.family == RunnerFamily::GeProton)
            .collect();
        let has_latest = installed_ge.iter().any(|r| r.name == latest_ge.tag);
        if !has_latest {
            let current = installed_ge
                .first()
                .map_or_else(|| "não instalado".to_owned(), |r| r.name.clone());
            out.push(PendingUpdateItem {
                id: latest_ge.tag.clone(),
                name: format!("GE-Proton ({})", latest_ge.tag),
                layer: UpdateLayer::GamingRunners,
                source_badge: "GitHub".to_owned(),
                current_version: current,
                target_version: latest_ge.tag.clone(),
                detail: "Nova versão oficial GloriousEggroll (verificada por SHA-512)".to_owned(),
                critical: false,
            });
        }
    }

    if let Some(latest_cachy) = cachy_releases.first() {
        let installed_cachy: Vec<&InstalledRunner> = installed
            .iter()
            .filter(|r| {
                matches!(
                    r.family,
                    RunnerFamily::ProtonCachyos | RunnerFamily::SystemProton
                )
            })
            .collect();
        let has_latest = installed_cachy
            .iter()
            .any(|r| r.name.contains(&latest_cachy.tag));
        if !has_latest {
            let current = installed_cachy
                .first()
                .map_or_else(|| "não instalado".to_owned(), |r| r.name.clone());
            out.push(PendingUpdateItem {
                id: latest_cachy.tag.clone(),
                name: format!("Proton-CachyOS ({})", latest_cachy.tag),
                layer: UpdateLayer::GamingRunners,
                source_badge: "CachyOS".to_owned(),
                current_version: current,
                target_version: latest_cachy.tag.clone(),
                detail: "Nova release oficial Proton-CachyOS SLR (verificada por SHA-512)"
                    .to_owned(),
                critical: false,
            });
        }
    }

    out
}

/// Builds the complete 4-layer [`UnifiedUpdateReport`] respecting Live ISO safety vs installed
/// Btrfs Snapper readiness.
pub fn build_unified_update_report(
    is_live_iso: bool,
    has_btrfs_snapper: bool,
    offline: bool,
    flatpak_items: Vec<PendingUpdateItem>,
    runner_items: Vec<PendingUpdateItem>,
    media_gaming_items: Vec<PendingUpdateItem>,
    base_kernel_items: Vec<PendingUpdateItem>,
) -> UnifiedUpdateReport {
    let environment_notice = if is_live_iso {
        "Modo Live ISO (Ventoy/USB): atualizações persistentes de base/kernel/NVIDIA pertencem ao sistema instalado (Etapa 3). Aqui você pode atualizar apps Flatpak e runners Proton/Wine em espaço do usuário com total segurança.".to_owned()
    } else if has_btrfs_snapper {
        "Sistema instalado com Btrfs + Snapper detectado: atualizações de base/kernel/NVIDIA estão prontas para snapshot pré-transação e rollback automático no GRUB.".to_owned()
    } else {
        "Sistema instalado: todas as 4 camadas podem ser atualizadas. O gancho Btrfs + Snapper ficará ativo automaticamente após a instalação padrão da Etapa 3.".to_owned()
    };

    let layers = vec![
        UpdateLayerSummary {
            layer: UpdateLayer::FlatpakApps,
            slug: UpdateLayer::FlatpakApps.slug().to_owned(),
            title: UpdateLayer::FlatpakApps.title().to_owned(),
            subtitle: if flatpak_items.is_empty() {
                "Todos os aplicativos Flatpak estão atualizados.".to_owned()
            } else {
                format!(
                    "{} aplicativo(s) Flatpak com atualização disponível.",
                    flatpak_items.len()
                )
            },
            can_apply_now: !offline,
            items: flatpak_items,
        },
        UpdateLayerSummary {
            layer: UpdateLayer::GamingRunners,
            slug: UpdateLayer::GamingRunners.slug().to_owned(),
            title: UpdateLayer::GamingRunners.title().to_owned(),
            subtitle: if runner_items.is_empty() {
                "Runners GE-Proton e Proton-CachyOS em dia.".to_owned()
            } else {
                format!(
                    "{} runner(s) Proton com nova release verificada.",
                    runner_items.len()
                )
            },
            can_apply_now: !offline,
            items: runner_items,
        },
        UpdateLayerSummary {
            layer: UpdateLayer::SystemMediaGaming,
            slug: UpdateLayer::SystemMediaGaming.slug().to_owned(),
            title: UpdateLayer::SystemMediaGaming.title().to_owned(),
            subtitle: if is_live_iso {
                "Disponível no sistema instalado (proteção do overlay Live ISO).".to_owned()
            } else if media_gaming_items.is_empty() {
                "Wine, codecs, PipeWire, EasyEffects, MangoHud e Gamescope atualizados.".to_owned()
            } else {
                format!(
                    "{} componente(s) de mídia/gaming prontos para atualizar.",
                    media_gaming_items.len()
                )
            },
            can_apply_now: !is_live_iso && !offline,
            items: media_gaming_items,
        },
        UpdateLayerSummary {
            layer: UpdateLayer::SystemBaseKernel,
            slug: UpdateLayer::SystemBaseKernel.slug().to_owned(),
            title: UpdateLayer::SystemBaseKernel.title().to_owned(),
            subtitle: if is_live_iso {
                "Reservado para o sistema instalado (Etapa 3: Calamares Btrfs + Snapper)."
                    .to_owned()
            } else if base_kernel_items.is_empty() {
                "Base Arch/CachyOS, kernels e driver NVIDIA atualizados.".to_owned()
            } else {
                format!(
                    "{} pacote(s) de base/kernel/NVIDIA pendentes.",
                    base_kernel_items.len()
                )
            },
            can_apply_now: !is_live_iso && !offline,
            items: base_kernel_items,
        },
    ];

    let total_updates: usize = layers.iter().map(|l| l.items.len()).sum();
    let actionable_updates: usize = layers
        .iter()
        .filter(|l| l.can_apply_now)
        .map(|l| l.items.len())
        .sum();

    UnifiedUpdateReport {
        is_live_iso,
        has_btrfs_snapper,
        offline,
        total_updates,
        actionable_updates,
        environment_notice,
        layers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_pacman_updates_into_media_gaming_and_base_kernel_layers() {
        let sample = "\
wine-cachyos-opt 10.1-1 -> 10.2-1
mangohud 0.8.1-1 -> 0.8.2-1
pipewire 1.4.0-1 -> 1.4.1-1
linux-cachyos 7.3.9-1 -> 7.3.10-1
nvidia-open-dkms 620.85.02-1 -> 620.90.01-1
";
        let (media_gaming, base) = parse_pacman_updates(sample);
        assert_eq!(media_gaming.len(), 3);
        assert_eq!(base.len(), 2);
        assert!(base.iter().all(|u| u.critical));

        let live = build_unified_update_report(
            true,
            false,
            false,
            vec![],
            vec![],
            media_gaming.clone(),
            base.clone(),
        );
        assert_eq!(live.total_updates, 5);
        assert_eq!(live.actionable_updates, 0);
        assert!(live.environment_notice.contains("Live ISO"));

        let installed =
            build_unified_update_report(false, true, false, vec![], vec![], media_gaming, base);
        assert_eq!(installed.actionable_updates, 5);
        assert!(installed.environment_notice.contains("Snapper"));
    }

    #[test]
    fn parses_flatpak_updates_tsv_cleanly() {
        let tsv = "com.heroicgameslauncher.hgl\tHeroic\t2.17.0\tstable\n";
        let items = parse_flatpak_updates_tsv(tsv);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "com.heroicgameslauncher.hgl");
        assert_eq!(items[0].target_version, "2.17.0");
    }
}
