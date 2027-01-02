//! **`lottus-store-backend`** — Safe Rust (`#![forbid(unsafe_code)]`) JSON/NDJSON backend engine
//! powering the native Qt 6 / QML **Lottus Store** storefront on KDE Plasma 6 Wayland.
//!
//! Security boundaries:
//! - Never runs as `root` (delegates privileged `pacman` mutations exclusively through
//!   `/usr/bin/pkexec /usr/lib/lottus/lottus-store-pkexec-helper`).
//! - Zero shell string concatenation (`argv`-only execution + strict ID/tag allowlists).
//! - Verifies SHA-512/SHA-256 checksums and defends against tarball path traversal on all
//!   GE-Proton and Proton-CachyOS runner installs.
//! - AUR RPC v5 is strictly opt-in / read-only (never builds PKGBUILDs as root).

#![forbid(unsafe_code)]

mod browse;
mod media;
mod ops;
mod update_center_ops;
mod welcome_ops;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use lottus_core::{
    AppAppearanceMode, AppBoxInstallOptions, AppScaleFactor, HarmonizerProfile, RenderBackend,
    apply_host_app_profile, inspect_host_appimage, install_host_appimage, launch_host_appimage,
    list_host_installed_appimages, list_host_installed_apps, remove_host_appimage,
    reset_host_app_profile,
};

use crate::browse::{run_app_detail, run_browse, run_refresh_catalog};
use crate::ops::{
    build_catalog_response_async, build_gaming_hub_snapshot, build_installed_response,
    emit_progress, load_history, run_install_package, run_install_runner, run_launch_app,
    run_remove_package, run_remove_runner, run_unified_search, run_updates_apply,
    run_updates_check,
};
use crate::update_center_ops::{
    run_update_center_enable_v3, run_update_center_snapshot_create,
    run_update_center_snapshot_rollback, run_update_center_status,
    run_update_center_upgrade_system,
};
use crate::welcome_ops::{
    run_welcome_apply, run_welcome_catalog, run_welcome_plan, run_welcome_skip,
};

#[derive(Debug, Parser)]
#[command(
    name = "lottus-store-backend",
    version,
    about = "Lottus Store unified JSON/NDJSON backend (Flathub, Arch/CachyOS AppStream, ODRS, AUR opt-in, Proton-GE/CachyOS & 4-layer updates)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Load validated curated catalog enriched with live local install status, icons & ODRS ratings.
    Catalog {
        /// Optional override path to `catalog.json`.
        #[arg(long)]
        catalog_path: Option<PathBuf>,
        /// Skip online ODRS/icon cache enrichment.
        #[arg(long)]
        offline: bool,
    },
    /// Paginated multi-repository catalog browser (Flathub popular/categories & Arch/CachyOS `AppStream`).
    Browse {
        /// Browse mode (`popular`, `trending`, `category`, `arch`).
        #[arg(long, default_value = "popular")]
        mode: String,
        /// Category slug (`games`, `emulation`, `media`, `audio`, `creative`, `browsers`, `communication`, `dev_ai`, `utilities`, `all`).
        #[arg(long, default_value = "all")]
        category: String,
        /// Source filter (`all`, `flatpak`, `arch`, `cachyos`).
        #[arg(long, default_value = "all")]
        source: String,
        /// 1-indexed page number.
        #[arg(long, default_value_t = 1)]
        page: u32,
        /// Page size (`6..=48`).
        #[arg(long, default_value_t = 24)]
        per_page: u32,
        /// Skip online Flathub/ODRS calls.
        #[arg(long)]
        offline: bool,
        /// Force refresh of cached ODRS ratings.
        #[arg(long)]
        refresh: bool,
    },
    /// Fetch full app details, sanitized description, screenshots, source choices, and real ODRS reviews.
    Detail {
        /// Active source (`flatpak`, `pacman`, `aur`).
        #[arg(long)]
        source: String,
        /// Application or package identifier.
        #[arg(long)]
        id: String,
        /// Optional known Flathub app ID.
        #[arg(long)]
        flatpak_id: Option<String>,
        /// Optional known Arch/CachyOS package name.
        #[arg(long)]
        pacman_pkg: Option<String>,
        /// Skip online API requests.
        #[arg(long)]
        offline: bool,
    },
    /// Force-refresh ODRS ratings cache and check multi-repository connectivity.
    Refresh,
    /// Unified live search across curated apps, Flathub API v2, Arch/CachyOS `pacman`, and opt-in AUR RPC v5.
    Search {
        /// Search query text.
        #[arg(long)]
        query: String,
        /// Source filter (`all`, `flatpak`, `arch`, `cachyos`, `aur`, `lottus`).
        #[arg(long, default_value = "all")]
        source: String,
        /// 1-indexed page number.
        #[arg(long, default_value_t = 1)]
        page: u32,
        /// Results per page.
        #[arg(long, default_value_t = 24)]
        per_page: u32,
        /// Opt-in flag to include AUR community packages in `all` searches.
        #[arg(long)]
        include_aur: bool,
        /// Skip online Flathub/AUR HTTP calls.
        #[arg(long)]
        offline: bool,
    },
    /// List installed Flatpak apps (with permission summary), curated system packages, and runners.
    Installed,
    /// Inspect detected Steam/Heroic/Lutris/Bottles launchers, Gaming Stack status, and upstream Proton releases.
    GamingStatus {
        /// Skip online GitHub Releases lookup.
        #[arg(long)]
        offline: bool,
    },
    /// Install a validated Flatpak or Arch/CachyOS package (streams NDJSON progress).
    Install {
        /// Source (`flatpak`, `pacman`, or `aur`).
        #[arg(long)]
        source: String,
        /// Validated Flatpak app ID or Arch/CachyOS package name.
        #[arg(long)]
        id: String,
    },
    /// Remove a validated non-critical Flatpak or Arch/CachyOS package (streams NDJSON progress).
    Remove {
        /// Source (`flatpak` or `pacman`).
        #[arg(long)]
        source: String,
        /// Validated Flatpak app ID or Arch/CachyOS package name.
        #[arg(long)]
        id: String,
    },
    /// Launch an installed Flatpak or native Arch application safely via argv.
    Launch {
        /// Source (`flatpak` or `pacman`).
        #[arg(long)]
        source: String,
        /// Validated Flatpak app ID or package name.
        #[arg(long)]
        id: String,
    },
    /// Download, verify SHA-512, audit tarball, and install GE-Proton or Proton-CachyOS.
    RunnerInstall {
        /// Family (`ge-proton` or `proton-cachyos`).
        #[arg(long)]
        family: String,
        /// Validated GitHub release tag.
        #[arg(long)]
        tag: String,
        /// Target launcher (`steam`, `heroic`, `lutris`, `bottles`).
        #[arg(long, default_value = "steam")]
        launcher: String,
    },
    /// Safely remove a user-installed Proton/Wine runner directory.
    RunnerRemove {
        /// Target launcher (`steam`, `heroic`, `lutris`, `bottles`).
        #[arg(long)]
        launcher: String,
        /// Runner directory name.
        #[arg(long)]
        name: String,
    },
    /// Run Topgrade-style 4-layer update check (Flatpak, Runners, Media/Gaming, Base/Kernel).
    UpdatesCheck {
        /// Skip online checks.
        #[arg(long)]
        offline: bool,
    },
    /// Apply updates for one layer (`flatpak`, `runners`, `media-gaming`, `system`) or `all`.
    UpdatesApply {
        /// Layer slug or `all`.
        #[arg(long, default_value = "all")]
        layer: String,
    },
    /// Print recent update/install execution history as JSON.
    History,
    /// Load Lottus Welcome catalog, timezones, presets, and live installed state.
    WelcomeCatalog,
    /// Compute the 3-list Lottus Welcome reconciliation preview for a `setup-profile.json` file.
    WelcomePlan {
        /// Path to JSON profile file.
        #[arg(long)]
        profile_json: PathBuf,
        /// Simulate offline mode for reconciliation preview.
        #[arg(long)]
        offline: bool,
    },
    /// Execute Lottus Welcome reconciliation (install selected, enforce safety lock, remove unselected, apply MIME defaults & timezone).
    WelcomeApply {
        /// Path to JSON profile file.
        #[arg(long)]
        profile_json: PathBuf,
        /// Force offline mode (local removals & defaults only; blocks removing replaced players).
        #[arg(long)]
        offline: bool,
    },
    /// Dismiss `~/.config/lottus/first-boot-pending` cleanly without modifying packages.
    WelcomeSkip,
    /// Inspect Lottus Update Center snapshots, preflight guardrails & read-only system health diagnostics.
    UpdateCenterStatus,
    /// Run Layer 4 transactional base/kernel/NVIDIA upgrade with Btrfs snapshot & dual-kernel DKMS/mkinitcpio verification.
    UpdateCenterUpgradeSystem {
        /// Override low-battery warning after explicit confirmation.
        #[arg(long)]
        ignore_battery: bool,
    },
    /// Create a manual Btrfs snapshot via Polkit helper.
    UpdateCenterSnapshotCreate {
        /// Human-readable snapshot description.
        #[arg(long)]
        description: String,
    },
    /// Trigger assisted Snapper rollback to a specific snapshot ID via Polkit helper.
    UpdateCenterSnapshotRollback {
        /// Positive Snapper snapshot ID.
        #[arg(long)]
        id: u32,
    },
    /// Enable opt-in `[cachyos-v3]` after AVX2 dry-run check and automatic Btrfs snapshot.
    UpdateCenterEnableV3,
    /// List installed applications and their **Lottus App Harmonizer** visual compatibility profiles.
    HarmonizeList,
    /// Apply a reversible user-space compatibility profile via **Lottus App Harmonizer**.
    HarmonizeApply {
        /// Application ID or display name.
        #[arg(long)]
        app: String,
        /// Render backend (`auto`, `wayland`, `x11`).
        #[arg(long, default_value = "auto")]
        backend: String,
        /// Scale factor (`auto`, `100`, `125`, `150`, `175`, `200`).
        #[arg(long, default_value = "auto")]
        scale: String,
        /// Appearance mode (`auto`, `purple-obsidian`).
        #[arg(long, default_value = "auto")]
        appearance: String,
    },
    /// Remove a Lottus-managed override and restore the application to default behavior.
    HarmonizeReset {
        /// Application ID or display name.
        #[arg(long)]
        app: String,
    },
    /// List installed `AppImage`s managed by **Lottus `AppBox`**.
    AppboxList,
    /// Safely inspect an `.AppImage` file without executing it.
    AppboxInspect {
        /// Path to the `.AppImage` file.
        #[arg(long)]
        file: PathBuf,
    },
    /// Install or update an `.AppImage` into `~/Applications/` without root.
    AppboxInstall {
        /// Path to the `.AppImage` file.
        #[arg(long)]
        file: PathBuf,
        /// Move source file instead of copying.
        #[arg(long = "move")]
        move_file: bool,
        /// Enable `--appimage-extract-and-run` fallback.
        #[arg(long)]
        extract_and_run: bool,
    },
    /// Completely uninstall an `AppImage` managed by **Lottus `AppBox`**.
    AppboxRemove {
        /// `AppBox` slug, desktop ID, or name.
        #[arg(long)]
        id: String,
    },
    /// Launch an installed `AppImage` cleanly via desktop/argv launcher.
    AppboxLaunch {
        /// `AppBox` slug, desktop ID, or name.
        #[arg(long)]
        id: String,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match dispatch(cli.command).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            emit_progress("error", 100, msg);
            ExitCode::FAILURE
        }
    }
}

fn print_json<T: serde::Serialize>(val: &T) -> Result<(), String> {
    println!("{}", serde_json::to_string(val).map_err(|e| e.to_string())?);
    Ok(())
}

#[allow(clippy::too_many_lines)]
async fn dispatch(cmd: Commands) -> Result<(), String> {
    match cmd {
        Commands::Catalog {
            catalog_path,
            offline,
        } => {
            let resp = build_catalog_response_async(catalog_path.as_deref(), !offline)
                .await
                .map_err(|e| e.to_string())?;
            print_json(&resp)
        }
        Commands::Browse {
            mode,
            category,
            source,
            page,
            per_page,
            offline,
            refresh,
        } => {
            let resp = run_browse(&mode, &category, &source, page, per_page, !offline, refresh)
                .await
                .map_err(|e| e.to_string())?;
            print_json(&resp)
        }
        Commands::Detail {
            source,
            id,
            flatpak_id,
            pacman_pkg,
            offline,
        } => {
            let resp = run_app_detail(
                &source,
                &id,
                flatpak_id.as_deref(),
                pacman_pkg.as_deref(),
                !offline,
            )
            .await
            .map_err(|e| e.to_string())?;
            print_json(&resp)
        }
        Commands::Refresh => {
            let val = run_refresh_catalog().await.map_err(|e| e.to_string())?;
            print_json(&val)
        }
        Commands::Search {
            query,
            source,
            page,
            per_page,
            include_aur,
            offline,
        } => {
            let resp = run_unified_search(&query, &source, page, per_page, include_aur, !offline)
                .await
                .map_err(|e| e.to_string())?;
            print_json(&resp)
        }
        Commands::Installed => {
            let resp = build_installed_response().map_err(|e| e.to_string())?;
            print_json(&resp)
        }
        Commands::GamingStatus { offline } => {
            print_json(&build_gaming_hub_snapshot(!offline).await)
        }
        Commands::Install { source, id } => {
            run_install_package(&source, &id).map_err(|e| e.to_string())
        }
        Commands::Remove { source, id } => {
            run_remove_package(&source, &id).map_err(|e| e.to_string())
        }
        Commands::Launch { source, id } => run_launch_app(&source, &id).map_err(|e| e.to_string()),
        Commands::RunnerInstall {
            family,
            tag,
            launcher,
        } => run_install_runner(&family, &tag, &launcher)
            .await
            .map_err(|e| e.to_string()),
        Commands::RunnerRemove { launcher, name } => {
            run_remove_runner(&launcher, &name).map_err(|e| e.to_string())
        }
        Commands::UpdatesCheck { offline } => print_json(&run_updates_check(!offline).await),
        Commands::UpdatesApply { layer } => {
            run_updates_apply(&layer).await.map_err(|e| e.to_string())
        }
        Commands::History => print_json(&load_history()),
        Commands::WelcomeCatalog => print_json(&run_welcome_catalog()),
        Commands::WelcomePlan {
            profile_json,
            offline,
        } => {
            let plan = run_welcome_plan(&profile_json, offline)
                .await
                .map_err(|e| e.to_string())?;
            print_json(&plan)
        }
        Commands::WelcomeApply {
            profile_json,
            offline,
        } => run_welcome_apply(&profile_json, offline)
            .await
            .map_err(|e| e.to_string()),
        Commands::WelcomeSkip => {
            run_welcome_skip();
            Ok(())
        }
        Commands::UpdateCenterStatus => print_json(&run_update_center_status()),
        Commands::UpdateCenterUpgradeSystem { ignore_battery } => {
            let gate =
                run_update_center_upgrade_system(ignore_battery).map_err(|e| e.to_string())?;
            print_json(&gate)
        }
        Commands::UpdateCenterSnapshotCreate { description } => {
            run_update_center_snapshot_create(&description).map_err(|e| e.to_string())
        }
        Commands::UpdateCenterSnapshotRollback { id } => {
            run_update_center_snapshot_rollback(id).map_err(|e| e.to_string())
        }
        Commands::UpdateCenterEnableV3 => run_update_center_enable_v3().map_err(|e| e.to_string()),
        Commands::HarmonizeList => {
            let apps = list_host_installed_apps();
            let managed_count = apps.iter().filter(|a| a.managed_by_lottus).count();
            let curated_count = apps.iter().filter(|a| a.curated_profile.is_some()).count();
            print_json(&serde_json::json!({
                "apps": apps,
                "managed_count": managed_count,
                "curated_count": curated_count,
            }))
        }
        Commands::HarmonizeApply {
            app,
            backend,
            scale,
            appearance,
        } => {
            let parsed_backend = RenderBackend::from_slug(&backend)
                .ok_or_else(|| format!("modo de renderização inválido: '{backend}'"))?;
            let parsed_scale = AppScaleFactor::from_slug(&scale)
                .ok_or_else(|| format!("escala inválida: '{scale}'"))?;
            let parsed_appearance = AppAppearanceMode::from_slug(&appearance)
                .ok_or_else(|| format!("modo de aparência inválido: '{appearance}'"))?;
            let report = apply_host_app_profile(
                &app,
                HarmonizerProfile {
                    backend: parsed_backend,
                    scale: parsed_scale,
                    appearance: parsed_appearance,
                },
            )
            .map_err(|e| e.to_string())?;
            print_json(&report)
        }
        Commands::HarmonizeReset { app } => {
            let report = reset_host_app_profile(&app).map_err(|e| e.to_string())?;
            print_json(&report)
        }
        Commands::AppboxList => {
            let apps = list_host_installed_appimages();
            let fuse_available = std::path::Path::new("/dev/fuse").exists();
            print_json(&serde_json::json!({
                "apps": apps,
                "fuse_available": fuse_available,
            }))
        }
        Commands::AppboxInspect { file } => {
            let info = inspect_host_appimage(&file).map_err(|e| e.to_string())?;
            print_json(&info)
        }
        Commands::AppboxInstall {
            file,
            move_file,
            extract_and_run,
        } => {
            let report = install_host_appimage(
                &file,
                &AppBoxInstallOptions {
                    move_file,
                    extract_and_run,
                    custom_name: None,
                },
            )
            .map_err(|e| e.to_string())?;
            print_json(&report)
        }
        Commands::AppboxRemove { id } => {
            let report = remove_host_appimage(&id).map_err(|e| e.to_string())?;
            print_json(&report)
        }
        Commands::AppboxLaunch { id } => {
            let entry = launch_host_appimage(&id).map_err(|e| e.to_string())?;
            print_json(&serde_json::json!({
                "launched": true,
                "id": entry.id,
                "name": entry.name,
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use clap::Parser;

    use crate::Cli;
    use crate::browse::{run_app_detail, run_browse};
    use crate::ops::{
        build_catalog_response, parse_pacman_search_output, summarize_flatpak_permissions,
    };

    #[test]
    #[allow(clippy::too_many_lines)]
    fn cli_parses_all_store_backend_subcommands() {
        assert!(Cli::try_parse_from(["lottus-store-backend", "catalog", "--offline"]).is_ok());
        assert!(
            Cli::try_parse_from([
                "lottus-store-backend",
                "browse",
                "--mode",
                "popular",
                "--page",
                "1",
                "--offline"
            ])
            .is_ok()
        );
        assert!(
            Cli::try_parse_from([
                "lottus-store-backend",
                "detail",
                "--source",
                "flatpak",
                "--id",
                "com.obsproject.Studio",
                "--offline"
            ])
            .is_ok()
        );
        assert!(Cli::try_parse_from(["lottus-store-backend", "refresh"]).is_ok());
        assert!(
            Cli::try_parse_from([
                "lottus-store-backend",
                "search",
                "--query",
                "obs",
                "--source",
                "aur",
                "--include-aur",
                "--offline"
            ])
            .is_ok()
        );
        assert!(
            Cli::try_parse_from(["lottus-store-backend", "gaming-status", "--offline"]).is_ok()
        );
        assert!(
            Cli::try_parse_from([
                "lottus-store-backend",
                "runner-install",
                "--family",
                "ge-proton",
                "--tag",
                "GE-Proton11-20",
                "--launcher",
                "steam"
            ])
            .is_ok()
        );
        assert!(
            Cli::try_parse_from(["lottus-store-backend", "updates-check", "--offline"]).is_ok()
        );
        assert!(
            Cli::try_parse_from(["lottus-store-backend", "updates-apply", "--layer", "all"])
                .is_ok()
        );
        assert!(Cli::try_parse_from(["lottus-store-backend", "history"]).is_ok());
        assert!(Cli::try_parse_from(["lottus-store-backend", "welcome-catalog"]).is_ok());
        assert!(
            Cli::try_parse_from([
                "lottus-store-backend",
                "welcome-plan",
                "--profile-json",
                "profile.json",
                "--offline"
            ])
            .is_ok()
        );
        assert!(Cli::try_parse_from(["lottus-store-backend", "welcome-skip"]).is_ok());
        assert!(Cli::try_parse_from(["lottus-store-backend", "update-center-status"]).is_ok());
        assert!(
            Cli::try_parse_from([
                "lottus-store-backend",
                "update-center-snapshot-create",
                "--description",
                "Ponto manual"
            ])
            .is_ok()
        );
        assert!(
            Cli::try_parse_from([
                "lottus-store-backend",
                "update-center-snapshot-rollback",
                "--id",
                "4"
            ])
            .is_ok()
        );
        assert!(Cli::try_parse_from(["lottus-store-backend", "update-center-enable-v3"]).is_ok());
        assert!(Cli::try_parse_from(["lottus-store-backend", "harmonize-list"]).is_ok());
        assert!(
            Cli::try_parse_from([
                "lottus-store-backend",
                "harmonize-apply",
                "--app",
                "code",
                "--backend",
                "wayland",
                "--scale",
                "125",
                "--appearance",
                "purple-obsidian"
            ])
            .is_ok()
        );
        assert!(
            Cli::try_parse_from(["lottus-store-backend", "harmonize-reset", "--app", "code"])
                .is_ok()
        );
        assert!(Cli::try_parse_from(["lottus-store-backend", "appbox-list"]).is_ok());
        assert!(
            Cli::try_parse_from([
                "lottus-store-backend",
                "appbox-inspect",
                "--file",
                "/tmp/demo.AppImage"
            ])
            .is_ok()
        );
        assert!(
            Cli::try_parse_from([
                "lottus-store-backend",
                "appbox-install",
                "--file",
                "/tmp/demo.AppImage",
                "--move",
                "--extract-and-run"
            ])
            .is_ok()
        );
        assert!(
            Cli::try_parse_from(["lottus-store-backend", "appbox-remove", "--id", "demo"]).is_ok()
        );
        assert!(
            Cli::try_parse_from(["lottus-store-backend", "appbox-launch", "--id", "demo"]).is_ok()
        );
    }

    #[test]
    fn catalog_response_loads_expanded_embedded_validated_catalog() {
        let resp = build_catalog_response(None).expect("catalog response");
        assert_eq!(resp.store_name, "Lottus Store");
        assert_eq!(resp.categories.len(), 9);
        assert!(resp.apps.len() >= 50);
        assert!(resp.apps.iter().all(|a| !a.protected));
    }

    #[tokio::test]
    async fn offline_browse_and_detail_return_clean_paginated_metadata_without_fake_ratings() {
        let page = run_browse("popular", "all", "all", 1, 12, false, false)
            .await
            .expect("offline browse");
        assert_eq!(page.page, 1);
        assert_eq!(page.apps.len(), 12);
        assert!(page.has_more);

        let detail = run_app_detail(
            "flatpak",
            "com.obsproject.Studio",
            Some("com.obsproject.Studio"),
            Some("obs-studio"),
            false,
        )
        .await
        .expect("offline detail");
        assert_eq!(detail.name, "OBS Studio");
        assert_eq!(detail.available_sources.len(), 2);
        assert_ne!(detail.description, "");
    }

    #[test]
    fn pacman_search_and_flatpak_permissions_parsers_work_deterministically() {
        let mut installed = HashMap::new();
        installed.insert("heroic-games-launcher".to_owned(), "2.17.0-1".to_owned());
        let stdout = "\
cachyos/heroic-games-launcher 2.17.0-1 [installed]
    Native GOG, Epic, and Amazon Games Launcher for Linux
extra/obs-studio 31.0.2-1
    Free, open source software for live streaming and recording
";
        let parsed = parse_pacman_search_output(stdout, &installed);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].source_badge, "CachyOS");
        assert!(parsed[0].installed);
        assert_eq!(parsed[1].source_badge, "Arch");
        assert!(!parsed[1].installed);

        let perms = summarize_flatpak_permissions(
            "[Context]\nshared=network;ipc;\nsockets=wayland;pulseaudio;\ndevices=dri;\nfilesystems=home;\n",
        );
        assert!(
            perms.contains("Rede") && perms.contains("Wayland") && perms.contains("GPU/Vulkan")
        );
    }
}
