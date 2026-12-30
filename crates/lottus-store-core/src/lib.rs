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

pub mod appstream;
pub mod catalog;
pub mod clients;
pub mod curated;
pub mod db;
pub mod dedup;
pub mod error;
pub mod linux_pkg;
pub mod model;
pub mod odrs;
pub mod ops;
pub mod polkit;
pub mod runners;
pub mod update_center;
pub mod updates;
pub mod welcome;

pub use appstream::{
    ARCH_SWCATALOG_ROOT, AppStreamComponent, LocalAppStreamIndex, MAX_ICON_CACHE_BYTES,
    MAX_SCREENSHOT_CACHE_BYTES, cache_file_path_for_url, load_appstream_file,
    load_local_appstream_index, map_freedesktop_categories_to_slug, parse_appstream_xml,
    path_to_file_url, resolve_prioritized_local_icon, resolve_theme_icon_path,
    sanitize_appstream_html, validate_cached_image_response,
};
pub use catalog::curated_seed_packages;
pub use clients::{
    AUR_RPC_V5_INFO_URL, AUR_RPC_V5_SEARCH_PREFIX, AurPackageInfo, FLATHUB_API_V2_BASE,
    FLATHUB_SEARCH_URL, FlathubAppDetail, FlathubCatalogHit, FlathubCatalogPage,
    OnlineCatalogClient, lottus_category_to_flathub_slug, parse_aur_rpc_v5_json,
    parse_aur_rpc_v5_rich_json, parse_flathub_catalog_page_json, parse_flathub_detail_json,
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
pub use odrs::{
    ODRS_FETCH_URL, ODRS_RATINGS_URL, OdrsCacheDb, OdrsRatingSummary, OdrsReview,
    compute_odrs_summary, fetch_odrs_ratings_online, fetch_odrs_reviews_online, format_odrs_badge,
    parse_odrs_ratings_json, parse_odrs_reviews_json,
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
pub use update_center::{
    MIN_DISCHARGING_BATTERY_PERCENT, MIN_SYSTEM_UPGRADE_FREE_MIB, PostUpgradeVerification,
    SnapperSnapshot, UPDATE_HELPER_PATH, UPDATE_POLICY_PATH, UpdateHelperAction,
    UpdatePreflightResult, build_update_helper_command, evaluate_update_preflight,
    parse_snapper_csv, validate_snapshot_description, verify_post_upgrade_dual_kernel,
};
pub use updates::{
    PendingUpdateItem, UnifiedUpdateReport, UpdateHistoryEntry, UpdateLayer, UpdateLayerSummary,
    build_unified_update_report, compute_runner_updates, is_media_gaming_system_package,
    parse_flatpak_updates_tsv, parse_pacman_updates,
};
pub use welcome::{
    AUDIO_MIME_TYPES, DefaultAppAssignment, FEATURED_TIMEZONES, ReconciliationAction,
    ReconciliationPlan, TimezonePreset, VIDEO_MIME_TYPES, WELCOME_PROFILE_SCHEMA_VERSION,
    WelcomeCatalogItem, WelcomeCategory, WelcomeInstallKind, WelcomePreset, WelcomeProfile,
    build_welcome_preset, compute_reconciliation_plan, is_welcome_item_installed,
    upsert_mimeapps_list, validate_timezone_id, validate_welcome_catalog, welcome_catalog,
};
