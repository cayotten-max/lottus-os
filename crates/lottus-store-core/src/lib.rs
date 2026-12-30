//! # `lottus-store-core`
//!
//! Bundled SQLite catalog index, live Flathub API v2 & AUR RPC v5 clients, multi-source
//! deduplication engine, and OS-isolated package transactions for **`LottusStore`**
//! (`#![forbid(unsafe_code)]`).
//!
//! - Uses `rusqlite` with feature `bundled` so no external `sqlite3.dll` is needed on Windows.
//! - Uses `reqwest` with `rustls-tls` + `serde_json` for real online Flathub & AUR searches
//!   with safe timeouts and graceful offline fallback to the local SQLite index.
//! - Unifies multi-repository offers (`LottusRepo` → `Arch Official` → `Chaotic-AUR` →
//!   `Flathub` → `AUR`) into a single card with interactive source switching.

#![forbid(unsafe_code)]

pub mod catalog;
pub mod clients;
pub mod curated;
pub mod db;
pub mod dedup;
pub mod error;
pub mod linux_pkg;
pub mod model;
pub mod ops;
pub mod polkit;
pub mod runners;
pub mod updates;

pub use catalog::curated_seed_packages;
pub use clients::{
    AUR_RPC_V5_SEARCH_PREFIX, FLATHUB_SEARCH_URL, OnlineCatalogClient, parse_aur_rpc_v5_json,
    parse_flathub_search_json, percent_encode_path_segment,
};
pub use curated::{
    CuratedApp, CuratedCatalog, DEFAULT_CATALOG_PATH, EMBEDDED_CATALOG_JSON,
    PROTECTED_CRITICAL_PACKAGES, STORE_CATEGORIES, StoreCategoryInfo,
    is_protected_critical_package, load_curated_catalog, validate_curated_catalog,
    validate_flatpak_id, validate_pacman_package, validate_release_tag,
};
pub use db::StoreDatabase;
pub use dedup::{canonical_app_key, deduplicate_packages};
pub use error::{StoreError, StoreResult};
pub use linux_pkg::{
    LinuxPackageCommand, build_linux_package_command, pacman_local_to_source_package,
    parse_flatpak_list_tsv,
};
pub use model::{
    AppCategory, InstallState, PackageAction, SourceFilter, SourcePackage, UnifiedApp,
    UnifiedSearchResult,
};
pub use ops::{
    SimulatedTestTransactions, StoreService, StoreTransactionBackend, TransactionOutcome,
};
pub use polkit::{
    PKEXEC_BIN, POLKIT_HELPER_PATH, POLKIT_POLICY_PATH, PolkitAction, ScopedCommand,
    build_polkit_command,
};
pub use runners::{
    ChecksumAlgo, GE_PROTON_RELEASES_API, GamingHubSnapshot, GamingStackStatus, InstalledRunner,
    LauncherKind, LauncherTarget, PROTON_CACHYOS_RELEASES_API, RemoteRunnerRelease, RunnerFamily,
    detect_launchers_from_paths, parse_checksum_file, parse_github_releases_json,
    remove_runner_safely, validate_archive_entry_path, validate_tar_tvf_listing,
    verify_bytes_checksum,
};
pub use updates::{
    PendingUpdateItem, UnifiedUpdateReport, UpdateHistoryEntry, UpdateLayer, UpdateLayerSummary,
    build_unified_update_report, compute_runner_updates, is_media_gaming_system_package,
    parse_flatpak_updates_tsv, parse_pacman_updates,
};
