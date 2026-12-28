//! OS-isolated package transactions (`Windows` realistic simulation vs `Linux` `libalpm`/`db.lck` stub)
//! and high-level [`StoreService`] coordinating SQLite, online APIs, and deduplication.

#[cfg(target_os = "windows")]
use std::time::Duration;

use lottus_core::{PackageSource, PlatformContext, active_platform_boxed};

use crate::clients::OnlineCatalogClient;
use crate::db::StoreDatabase;
use crate::dedup::deduplicate_packages;
use crate::error::{StoreError, StoreResult};
use crate::model::{PackageAction, SourcePackage, UnifiedApp, UnifiedSearchResult};

/// Outcome of a completed install, update, or remove package transaction.
#[derive(Debug, Clone)]
pub struct TransactionOutcome {
    /// Package identifier acted upon.
    pub package_id: String,
    /// Repository source acted upon.
    pub source: PackageSource,
    /// Action executed.
    pub action: PackageAction,
    /// Equivalent terminal command displayed for transparency.
    pub terminal_command: String,
    /// Human-readable status summary.
    pub summary: String,
}

/// OS-isolated execution contract for package install, update, and removal.
pub trait StoreTransactionBackend: Send + Sync {
    /// Human-readable backend description (`"Windows Simulado (SQLite)"` vs `"Arch Linux libalpm/Flatpak"`).
    fn backend_label(&self) -> &'static str;

    /// Returns `true` if native package database lock (`db.lck`) is currently held.
    fn is_database_locked(&self) -> StoreResult<bool>;

    /// Executes the OS-level install, update, or removal action synchronously (called off UI thread).
    fn execute_sync(
        &self,
        action: PackageAction,
        package_id: &str,
        source: PackageSource,
    ) -> StoreResult<()>;
}

/// Windows development transaction backend simulating realistic progress & syncing `lottus-core`.
#[cfg(target_os = "windows")]
pub struct WindowsStoreTransactions {
    platform: Option<Box<dyn PlatformContext>>,
    step_delay: Duration,
}

#[cfg(target_os = "windows")]
impl WindowsStoreTransactions {
    /// Creates a realistic simulated transaction backend (`step_delay` controls simulated speed).
    pub fn new(step_delay: Duration) -> Self {
        Self {
            platform: active_platform_boxed().ok(),
            step_delay,
        }
    }
}

#[cfg(target_os = "windows")]
impl StoreTransactionBackend for WindowsStoreTransactions {
    fn backend_label(&self) -> &'static str {
        "Windows Dev (Simulação SQLite)"
    }

    fn is_database_locked(&self) -> StoreResult<bool> {
        if let Some(ctx) = self.platform.as_deref() {
            return Ok(ctx.packages().is_database_locked()?);
        }
        Ok(false)
    }

    fn execute_sync(
        &self,
        action: PackageAction,
        package_id: &str,
        source: PackageSource,
    ) -> StoreResult<()> {
        if !self.step_delay.is_zero() {
            // Simulate lock check, fetch, verification, and transaction commit off the UI thread.
            for _ in 0..3 {
                std::thread::sleep(self.step_delay);
            }
        }
        if let Some(ctx) = self.platform.as_deref() {
            let _ = match action {
                PackageAction::Install => ctx.packages().install(package_id, source),
                PackageAction::Update => ctx.packages().update(package_id, source),
                PackageAction::Remove => ctx.packages().remove(package_id, source),
            };
        }
        Ok(())
    }
}

/// Linux production stub protecting `/var/lib/pacman/db.lck` and ready for Stage 4.2 (`libalpm` + `libflatpak`).
#[cfg(target_os = "linux")]
pub struct LinuxStoreTransactions {
    platform: Option<Box<dyn PlatformContext>>,
}

#[cfg(target_os = "linux")]
impl LinuxStoreTransactions {
    /// Creates the Linux transaction controller with active `db.lck` guardrails.
    pub fn new() -> Self {
        Self {
            platform: active_platform_boxed().ok(),
        }
    }
}

#[cfg(target_os = "linux")]
impl Default for LinuxStoreTransactions {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "linux")]
impl StoreTransactionBackend for LinuxStoreTransactions {
    fn backend_label(&self) -> &'static str {
        "Linux libalpm + libflatpak (Stub Etapa 4.2)"
    }

    fn is_database_locked(&self) -> StoreResult<bool> {
        if let Some(ctx) = self.platform.as_deref() {
            return Ok(ctx.packages().is_database_locked()?);
        }
        Ok(std::path::Path::new("/var/lib/pacman/db.lck").exists())
    }

    fn execute_sync(
        &self,
        action: PackageAction,
        _package_id: &str,
        _source: PackageSource,
    ) -> StoreResult<()> {
        if self.is_database_locked()? {
            return Err(StoreError::DatabaseLocked {
                path: "/var/lib/pacman/db.lck".to_owned(),
            });
        }
        let feature = match action {
            PackageAction::Install => "libalpm-and-flatpak-install",
            PackageAction::Update => "libalpm-and-flatpak-update",
            PackageAction::Remove => "libalpm-and-flatpak-remove",
        };
        Err(StoreError::NotImplemented {
            feature,
            planned_phase: "Stage 4.2",
        })
    }
}

/// Pure in-memory simulated transaction backend usable on all platforms in unit tests.
#[derive(Debug, Default)]
pub struct SimulatedTestTransactions;

impl StoreTransactionBackend for SimulatedTestTransactions {
    fn backend_label(&self) -> &'static str {
        "Simulado (Testes)"
    }

    fn is_database_locked(&self) -> StoreResult<bool> {
        Ok(false)
    }

    fn execute_sync(
        &self,
        _action: PackageAction,
        _package_id: &str,
        _source: PackageSource,
    ) -> StoreResult<()> {
        Ok(())
    }
}

/// High-level async **`LottusStore`** facade coordinating SQLite, online APIs, deduplication, and transactions.
#[derive(Clone)]
pub struct StoreService {
    db: StoreDatabase,
    online: OnlineCatalogClient,
    tx_backend: std::sync::Arc<dyn StoreTransactionBackend>,
}

impl StoreService {
    /// Initializes the default runtime service (persistent SQLite + live Flathub/AUR + OS backend).
    pub fn open_default() -> StoreResult<Self> {
        let db = StoreDatabase::open_default()?;
        #[cfg(target_os = "windows")]
        let tx_backend: std::sync::Arc<dyn StoreTransactionBackend> =
            std::sync::Arc::new(WindowsStoreTransactions::new(Duration::from_millis(220)));

        #[cfg(target_os = "linux")]
        let tx_backend: std::sync::Arc<dyn StoreTransactionBackend> =
            std::sync::Arc::new(LinuxStoreTransactions::new());

        Ok(Self {
            db,
            online: OnlineCatalogClient::new(),
            tx_backend,
        })
    }

    /// Initializes a 100% deterministic offline in-memory service for unit and UI state tests.
    pub fn open_in_memory_offline() -> StoreResult<Self> {
        Ok(Self {
            db: StoreDatabase::open_in_memory()?,
            online: OnlineCatalogClient::offline(),
            tx_backend: std::sync::Arc::new(SimulatedTestTransactions),
        })
    }

    /// Returns a reference to the underlying [`StoreDatabase`].
    pub const fn database(&self) -> &StoreDatabase {
        &self.db
    }

    /// Returns the active transaction backend description for the UI badge.
    pub fn backend_label(&self) -> &'static str {
        self.tx_backend.backend_label()
    }

    /// Checks whether the native package lockfile (`db.lck`) is currently active.
    pub fn is_database_locked(&self) -> StoreResult<bool> {
        self.tx_backend.is_database_locked()
    }

    /// Loads and deduplicates the full local SQLite catalog asynchronously.
    pub async fn list_catalog_async(&self) -> StoreResult<Vec<UnifiedApp>> {
        let rows = self.db.load_all_packages_async().await?;
        Ok(deduplicate_packages(rows))
    }

    /// Searches only the local SQLite index asynchronously for instant zero-latency feedback.
    pub async fn search_local_async(&self, query: String) -> StoreResult<Vec<UnifiedApp>> {
        let rows = self.db.search_local_async(query).await?;
        Ok(deduplicate_packages(rows))
    }

    /// Runs a unified search combining local SQLite cache with parallel live Flathub API v2
    /// and AUR RPC v5 queries, caching remote results and degrading gracefully when offline.
    pub async fn search_unified_async(&self, query: String) -> StoreResult<UnifiedSearchResult> {
        let trimmed = query.trim().to_owned();
        if trimmed.is_empty() {
            let apps = self.list_catalog_async().await?;
            return Ok(UnifiedSearchResult {
                query: trimmed,
                apps,
                flathub_online: true,
                aur_online: true,
                notices: Vec::new(),
            });
        }

        let _ = self.db.record_search_async(trimmed.clone()).await;

        let (local_res, flathub_res, aur_res) = tokio::join!(
            self.db.search_local_async(trimmed.clone()),
            self.online.search_flathub(&trimmed),
            self.online.search_aur(&trimmed),
        );

        let mut combined = local_res?;
        let mut remote_to_cache = Vec::new();
        let mut notices = Vec::new();

        let flathub_online = match flathub_res {
            Ok(hits) => {
                remote_to_cache.extend(hits.clone());
                combined.extend(hits);
                true
            }
            Err(err) => {
                notices.push(format!("Flathub offline ({err})"));
                false
            }
        };

        let aur_online = match aur_res {
            Ok(hits) => {
                remote_to_cache.extend(hits.clone());
                combined.extend(hits);
                true
            }
            Err(err) => {
                notices.push(format!("AUR offline ({err})"));
                false
            }
        };

        if !remote_to_cache.is_empty() {
            let _ = self.db.upsert_remote_packages_async(remote_to_cache).await;
        }

        Ok(UnifiedSearchResult {
            query: trimmed,
            apps: deduplicate_packages(combined),
            flathub_online,
            aur_online,
            notices,
        })
    }

    /// Executes an install, update, or remove transaction off the UI thread and updates SQLite.
    pub async fn execute_action_async(
        &self,
        action: PackageAction,
        offer: SourcePackage,
    ) -> StoreResult<TransactionOutcome> {
        let backend = std::sync::Arc::clone(&self.tx_backend);
        let db = self.db.clone();

        tokio::task::spawn_blocking(move || {
            backend.execute_sync(action, &offer.package_id, offer.source)?;

            let now_installed = !matches!(action, PackageAction::Remove);
            db.upsert_remote_packages_sync(std::slice::from_ref(&offer))?;
            db.set_installed_state_sync(
                &offer.package_id,
                offer.source,
                now_installed,
                Some(&offer.version),
            )?;

            let terminal_command = match action {
                PackageAction::Remove => offer.remove_command(),
                PackageAction::Install | PackageAction::Update => offer.install_command(),
            };

            let verb = match action {
                PackageAction::Install => "instalado",
                PackageAction::Update => "atualizado",
                PackageAction::Remove => "removido",
            };

            Ok(TransactionOutcome {
                package_id: offer.package_id,
                source: offer.source,
                action,
                terminal_command,
                summary: format!(
                    "{} ({}) {verb} com sucesso.",
                    offer.name,
                    offer.source.label()
                ),
            })
        })
        .await
        .map_err(|err| StoreError::Worker(err.to_string()))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn offline_store_service_searches_deduplicates_and_installs_removes_packages() {
        let service = StoreService::open_in_memory_offline().expect("offline service");
        assert!(!service.is_database_locked().expect("lock check"));

        // Unified search gracefully degrades offline using SQLite index without erroring.
        let search = service
            .search_unified_async("obs-studio".to_owned())
            .await
            .expect("offline search must degrade cleanly");
        assert!(!search.flathub_online);
        assert!(!search.aur_online);
        assert_eq!(search.apps.len(), 1);
        assert_eq!(search.apps[0].canonical_key, "obs-studio");
        assert!(search.apps[0].offers.len() >= 2);

        // Install Blender from Arch Official and verify SQLite reflects installed = true.
        let catalog = service.list_catalog_async().await.expect("catalog");
        let blender = catalog
            .iter()
            .find(|a| a.canonical_key == "blender")
            .expect("blender present");
        let offer = blender.offers[0].clone();
        assert!(!offer.is_installed());

        let installed = service
            .execute_action_async(PackageAction::Install, offer.clone())
            .await
            .expect("install blender");
        assert!(installed.terminal_command.contains("pacman -S blender"));

        let after_install = service.list_catalog_async().await.expect("catalog");
        let blender_after = after_install
            .iter()
            .find(|a| a.canonical_key == "blender")
            .expect("blender present");
        assert!(blender_after.is_installed());

        // Remove Blender and verify installed returns to false.
        let removed = service
            .execute_action_async(PackageAction::Remove, offer)
            .await
            .expect("remove blender");
        assert!(removed.terminal_command.contains("pacman -Rns blender"));

        let after_remove = service.list_catalog_async().await.expect("catalog");
        let blender_removed = after_remove
            .iter()
            .find(|a| a.canonical_key == "blender")
            .expect("blender present");
        assert!(!blender_removed.is_installed());
    }
}
