//! **`lottus-store-backend`** — Safe Rust (`#![forbid(unsafe_code)]`) JSON/NDJSON backend engine
//! powering the native Qt 6 / QML **Lottus Store** storefront on KDE Plasma 6 Wayland.
//!
//! Security boundaries:
//! - Never runs as `root` (delegates privileged `pacman` mutations exclusively through
//!   `/usr/bin/pkexec /usr/lib/lottus/lottus-store-pkexec-helper`).
//! - Zero shell string concatenation (`argv`-only execution + strict ID/tag allowlists).
//! - Verifies SHA-512/SHA-256 checksums and defends against tarball path traversal on all
//!   GE-Proton and Proton-CachyOS runner installs.

#![forbid(unsafe_code)]

mod ops;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::ops::{
    build_catalog_response, build_gaming_hub_snapshot, build_installed_response, emit_progress,
    load_history, run_install_package, run_install_runner, run_launch_app, run_remove_package,
    run_remove_runner, run_unified_search, run_updates_apply, run_updates_check,
};

#[derive(Debug, Parser)]
#[command(
    name = "lottus-store-backend",
    version,
    about = "Lottus Store unified JSON/NDJSON backend (Flatpak, Arch/CachyOS, Proton-GE/CachyOS & 4-layer updates)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Load validated curated catalog enriched with live local install status.
    Catalog {
        /// Optional override path to `catalog.json`.
        #[arg(long)]
        catalog_path: Option<PathBuf>,
    },
    /// Unified live search across curated apps, Flathub API v2, and Arch/CachyOS pacman.
    Search {
        /// Search query text.
        #[arg(long)]
        query: String,
        /// Source filter (`all`, `flatpak`, `arch`, `cachyos`, `lottus`).
        #[arg(long, default_value = "all")]
        source: String,
        /// Skip online Flathub HTTP calls.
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
        /// Source (`flatpak` or `pacman`).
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

async fn dispatch(cmd: Commands) -> Result<(), String> {
    match cmd {
        Commands::Catalog { catalog_path } => {
            let resp =
                build_catalog_response(catalog_path.as_deref()).map_err(|e| e.to_string())?;
            println!(
                "{}",
                serde_json::to_string(&resp).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        Commands::Search {
            query,
            source,
            offline,
        } => {
            let resp = run_unified_search(&query, &source, !offline)
                .await
                .map_err(|e| e.to_string())?;
            println!(
                "{}",
                serde_json::to_string(&resp).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        Commands::Installed => {
            let resp = build_installed_response().map_err(|e| e.to_string())?;
            println!(
                "{}",
                serde_json::to_string(&resp).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        Commands::GamingStatus { offline } => {
            let snap = build_gaming_hub_snapshot(!offline).await;
            println!(
                "{}",
                serde_json::to_string(&snap).map_err(|e| e.to_string())?
            );
            Ok(())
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
        Commands::UpdatesCheck { offline } => {
            let rep = run_updates_check(!offline).await;
            println!(
                "{}",
                serde_json::to_string(&rep).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        Commands::UpdatesApply { layer } => {
            run_updates_apply(&layer).await.map_err(|e| e.to_string())
        }
        Commands::History => {
            let hist = load_history();
            println!(
                "{}",
                serde_json::to_string(&hist).map_err(|e| e.to_string())?
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use clap::Parser;

    use crate::Cli;
    use crate::ops::{
        build_catalog_response, parse_pacman_search_output, summarize_flatpak_permissions,
    };

    #[test]
    fn cli_parses_all_store_backend_subcommands() {
        assert!(Cli::try_parse_from(["lottus-store-backend", "catalog"]).is_ok());
        assert!(
            Cli::try_parse_from([
                "lottus-store-backend",
                "search",
                "--query",
                "obs",
                "--source",
                "flatpak",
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
    }

    #[test]
    fn catalog_response_loads_embedded_validated_catalog() {
        let resp = build_catalog_response(None).expect("catalog response");
        assert_eq!(resp.store_name, "Lottus Store");
        assert_eq!(resp.categories.len(), 9);
        assert!(resp.apps.len() >= 25);
        assert!(resp.apps.iter().all(|a| !a.protected));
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
