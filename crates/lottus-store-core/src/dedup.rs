//! Multi-source deduplication engine merging Native/Chaotic-AUR, Flathub, and AUR into one card.

use std::collections::HashMap;

use crate::model::{InstallState, SourcePackage, UnifiedApp};

/// Known cross-repository canonical aliases ensuring zero duplicate cards for popular apps.
const CANONICAL_ALIASES: &[(&str, &str)] = &[
    ("org.mozilla.firefox", "firefox"),
    ("firefox", "firefox"),
    ("firefox-bin", "firefox"),
    ("com.obsproject.studio", "obs-studio"),
    ("obs-studio", "obs-studio"),
    ("obs-studio-git", "obs-studio"),
    ("obs-studio-tytan652", "obs-studio"),
    ("com.discordapp.discord", "discord"),
    ("discord", "discord"),
    ("discord-canary", "discord-canary"),
    ("com.valvesoftware.steam", "steam"),
    ("steam", "steam"),
    ("steam-native-runtime", "steam"),
    ("com.heroicgameslauncher.hgl", "heroic-games-launcher"),
    ("heroic-games-launcher", "heroic-games-launcher"),
    ("heroic-games-launcher-bin", "heroic-games-launcher"),
    ("heroic-games-launcher-git", "heroic-games-launcher"),
    ("org.blender.blender", "blender"),
    ("blender", "blender"),
    ("net.lutris.lutris", "lutris"),
    ("lutris", "lutris"),
    ("lutris-git", "lutris"),
    ("org.videolan.vlc", "vlc"),
    ("vlc", "vlc"),
    ("com.visualstudio.code", "visual-studio-code"),
    ("visual-studio-code-bin", "visual-studio-code"),
    ("code", "visual-studio-code"),
    ("dev.zed.zed", "zed"),
    ("zed", "zed"),
    ("org.gimp.gimp", "gimp"),
    ("gimp", "gimp"),
    ("org.kde.krita", "krita"),
    ("krita", "krita"),
    ("org.kde.kdenlive", "kdenlive"),
    ("kdenlive", "kdenlive"),
    ("org.godotengine.godot", "godot"),
    ("godot", "godot"),
    ("com.spotify.client", "spotify"),
    ("spotify", "spotify"),
    ("spotify-launcher", "spotify"),
    ("io.mpv.mpv", "mpv"),
    ("mpv", "mpv"),
    ("md.obsidian.obsidian", "obsidian"),
    ("obsidian", "obsidian"),
    ("com.brave.browser", "brave"),
    ("brave-bin", "brave"),
    ("org.qbittorrent.qbittorrent", "qbittorrent"),
    ("qbittorrent", "qbittorrent"),
    ("ollama", "ollama"),
    ("ollama-cuda", "ollama"),
    ("mangohud", "mangohud"),
    ("org.freedesktop.platform.vulkanlayer.mangohud", "mangohud"),
];

/// Computes a stable canonical deduplication key from a package identifier and display name.
pub fn canonical_app_key(package_id: &str, display_name: &str) -> String {
    let id_low = package_id.trim().to_ascii_lowercase();
    for &(alias, canonical) in CANONICAL_ALIASES {
        if id_low == alias {
            return canonical.to_owned();
        }
    }

    // Also inspect display name normalized as slug (e.g., "Heroic Games Launcher" -> "heroic-games-launcher").
    let name_slug = normalize_slug(display_name);
    for &(alias, canonical) in CANONICAL_ALIASES {
        if name_slug == alias || name_slug == canonical {
            return canonical.to_owned();
        }
    }

    // Strip common AUR packaging suffixes from package IDs when merging same-name software.
    let stripped_id = strip_aur_suffix(&id_low);
    for &(alias, canonical) in CANONICAL_ALIASES {
        if stripped_id == alias || stripped_id == canonical {
            return canonical.to_owned();
        }
    }

    if !name_slug.is_empty() && id_low.contains('.') {
        // Reverse-DNS Flatpak ID without explicit alias -> group cleanly by normalized app name.
        name_slug
    } else if !stripped_id.is_empty() {
        normalize_slug(stripped_id)
    } else {
        name_slug
    }
}

fn strip_aur_suffix(id: &str) -> &str {
    for suffix in [
        "-bin",
        "-git",
        "-appimage",
        "-flatpak",
        "-official",
        "-cuda",
    ] {
        if let Some(stem) = id.strip_suffix(suffix)
            && !stem.is_empty()
        {
            return stem;
        }
    }
    id
}

fn normalize_slug(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_dash = true;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Unifies a flat list of multi-repository [`SourcePackage`] offers into deduplicated [`UnifiedApp`] cards.
///
/// Within each app, `offers` are strictly sorted by priority:
/// `LottusRepo` -> `PacmanOfficial` -> `ChaoticAur` -> `Flatpak` -> `Aur`.
pub fn deduplicate_packages(packages: Vec<SourcePackage>) -> Vec<UnifiedApp> {
    let mut grouped: HashMap<String, Vec<SourcePackage>> = HashMap::new();

    for mut pkg in packages {
        if pkg.canonical_key.is_empty() {
            pkg.canonical_key = canonical_app_key(&pkg.package_id, &pkg.name);
        }
        grouped
            .entry(pkg.canonical_key.clone())
            .or_default()
            .push(pkg);
    }

    let mut unified: Vec<UnifiedApp> = grouped
        .into_iter()
        .filter_map(|(key, mut raw_offers)| {
            if raw_offers.is_empty() {
                return None;
            }

            // Sort offers strictly by source priority, then verified, then package_id.
            raw_offers.sort_by(|a, b| {
                a.source
                    .priority_rank()
                    .cmp(&b.source.priority_rank())
                    .then_with(|| b.is_installed().cmp(&a.is_installed()))
                    .then_with(|| b.verified.cmp(&a.verified))
                    .then_with(|| a.package_id.cmp(&b.package_id))
            });

            // Deduplicate identical (source, package_id) pairs keeping installed/richest entry.
            let mut offers: Vec<SourcePackage> = Vec::with_capacity(raw_offers.len());
            for offer in raw_offers {
                if let Some(existing) = offers
                    .iter_mut()
                    .find(|e| e.source == offer.source && e.package_id == offer.package_id)
                {
                    let installed = existing.is_installed() || offer.is_installed();
                    let update = existing.has_update() || offer.has_update();
                    existing.install_state = InstallState::from_flags(installed, update);
                    if offer.is_installed() {
                        existing.installed_version = offer
                            .installed_version
                            .or_else(|| existing.installed_version.clone());
                    }
                    if existing.summary.len() < offer.summary.len() {
                        existing.summary = offer.summary;
                    }
                    if existing.version == "latest" && offer.version != "latest" {
                        existing.version = offer.version;
                    }
                } else {
                    offers.push(offer);
                }
            }

            // Pick richest human-friendly display title (preferring mixed-case over raw lowercase pkg id).
            let best_name = offers
                .iter()
                .find(|o| o.name.chars().any(char::is_uppercase))
                .or_else(|| offers.first())
                .map_or_else(|| key.clone(), |o| o.name.clone());

            let best_summary = offers
                .iter()
                .max_by_key(|o| o.summary.len())
                .map_or_else(String::new, |o| o.summary.clone());

            let best_developer = offers
                .iter()
                .find(|o| !o.developer.is_empty() && o.developer != "Comunidade AUR")
                .or_else(|| offers.first())
                .map_or_else(|| "Comunidade Linux".to_owned(), |o| o.developer.clone());

            let category = offers[0].category;
            let verified = offers.iter().any(|o| o.verified);
            let featured = offers.iter().any(|o| o.featured);

            Some(UnifiedApp {
                canonical_key: key,
                name: best_name,
                summary: best_summary,
                category,
                developer: best_developer,
                verified,
                featured,
                offers,
            })
        })
        .collect();

    unified.sort_by(|a, b| {
        b.featured
            .cmp(&a.featured)
            .then_with(|| b.is_installed().cmp(&a.is_installed()))
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
    });

    unified
}

#[cfg(test)]
mod tests {
    use lottus_core::PackageSource;

    use super::*;
    use crate::model::AppCategory;

    fn sample_offer(id: &str, name: &str, source: PackageSource) -> SourcePackage {
        SourcePackage {
            package_id: id.to_owned(),
            source,
            canonical_key: canonical_app_key(id, name),
            name: name.to_owned(),
            summary: format!("Summary for {name}"),
            category: AppCategory::Multimedia,
            version: "1.0.0".to_owned(),
            installed_version: None,
            developer: "Upstream".to_owned(),
            verified: source != PackageSource::Aur,
            featured: false,
            install_state: InstallState::Available,
        }
    }

    #[test]
    fn deduplication_merges_arch_flathub_and_aur_into_single_ordered_card() {
        let packages = vec![
            sample_offer("obs-studio-git", "obs-studio-git", PackageSource::Aur),
            sample_offer(
                "com.obsproject.Studio",
                "OBS Studio",
                PackageSource::Flatpak,
            ),
            sample_offer("obs-studio", "OBS Studio", PackageSource::PacmanOfficial),
            sample_offer(
                "heroic-games-launcher-bin",
                "Heroic Games Launcher",
                PackageSource::Aur,
            ),
            sample_offer(
                "com.heroicgameslauncher.hgl",
                "Heroic Games Launcher",
                PackageSource::Flatpak,
            ),
            sample_offer(
                "heroic-games-launcher-bin",
                "Heroic Games Launcher",
                PackageSource::ChaoticAur,
            ),
        ];

        let apps = deduplicate_packages(packages);
        assert_eq!(apps.len(), 2);

        let obs = apps
            .iter()
            .find(|a| a.canonical_key == "obs-studio")
            .expect("OBS unified app");
        assert_eq!(obs.name, "OBS Studio");
        assert_eq!(obs.offers.len(), 3);
        assert_eq!(obs.offers[0].source, PackageSource::PacmanOfficial);
        assert_eq!(obs.offers[1].source, PackageSource::Flatpak);
        assert_eq!(obs.offers[2].source, PackageSource::Aur);

        let heroic = apps
            .iter()
            .find(|a| a.canonical_key == "heroic-games-launcher")
            .expect("Heroic unified app");
        assert_eq!(heroic.offers.len(), 3);
        assert_eq!(heroic.offers[0].source, PackageSource::ChaoticAur);
        assert_eq!(heroic.offers[1].source, PackageSource::Flatpak);
        assert_eq!(heroic.offers[2].source, PackageSource::Aur);
    }
}
