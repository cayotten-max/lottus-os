//! Multi-repository browsing (Flathub API v2 popular/categories, Arch/CachyOS `AppStream` &
//! `pacman`, opt-in AUR RPC v5) and rich application detail retrieval (`#![forbid(unsafe_code)]`).

use std::collections::{HashMap, HashSet};
use std::process::Command;

use lottus_store_core::{
    AppStreamComponent, FlathubCatalogHit, LocalAppStreamIndex, OdrsCacheDb, OdrsReview,
    OnlineCatalogClient, STORE_CATEGORIES, StoreError, StoreResult, format_odrs_badge,
    is_protected_critical_package, load_curated_catalog, lottus_category_to_flathub_slug,
    map_freedesktop_categories_to_slug,
};
use serde::{Deserialize, Serialize};

use crate::media::{
    cache_missing_icons_batch, cache_screenshots_batch, format_bytes_pt_br,
    load_host_appstream_index, load_or_fetch_odrs_reviews, lookup_item_odrs_rating,
    open_and_maybe_refresh_odrs, resolve_local_icon_url,
};
use crate::ops::{
    StoreAppView, curated_to_view_enriched, query_flatpak_permissions, read_installed_flatpak_map,
    read_installed_pacman_map,
};

/// Paginated response returned by `lottus-store-backend browse`.
#[derive(Debug, Clone, Serialize)]
pub struct BrowseResponse {
    /// Active browse mode (`popular`, `trending`, `category`, `arch`).
    pub mode: String,
    /// Category filter slug, if any.
    pub category: String,
    /// Source filter (`all`, `flatpak`, `arch`, `cachyos`).
    pub source_filter: String,
    /// 1-indexed current page.
    pub page: u32,
    /// Total pages available.
    pub total_pages: u32,
    /// Total matching apps in this view.
    pub total_hits: u64,
    /// Total catalog count reported by Flathub (when online).
    pub flathub_total_apps: u64,
    /// Total desktop apps indexed locally from `archlinux-appstream-data` / Flatpak `AppStream`.
    pub local_appstream_apps: usize,
    /// Whether additional pages exist.
    pub has_more: bool,
    /// Whether Flathub online data was fetched.
    pub online: bool,
    /// Portuguese-BR status banner for the current view.
    pub notice: String,
    /// Paginated enriched app cards.
    pub apps: Vec<StoreAppView>,
}

/// Selectable installation source on the App Detail page (e.g. Flatpak vs Arch/CachyOS).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSourceChoice {
    /// Backend source slug (`"flatpak"`, `"pacman"`, `"aur"`).
    pub source: String,
    /// Human-readable label (`"Flatpak (Flathub)"`, `"Arch / CachyOS"`, `"AUR (Comunidade)"`).
    pub label: String,
    /// Package or Flatpak ID for this source.
    pub id: String,
    /// Visible badge text.
    pub badge: String,
    /// Whether this source is already installed locally.
    pub installed: bool,
    /// Installed version string if installed.
    pub version: Option<String>,
}

/// Full detail payload returned by `lottus-store-backend detail`.
#[derive(Debug, Clone, Serialize)]
pub struct AppDetailResponse {
    /// Item slug / identifier.
    pub id: String,
    /// Application display name.
    pub name: String,
    /// Concise summary.
    pub summary: String,
    /// Clean HTML-sanitized full description.
    pub description: String,
    /// Developer / vendor name.
    pub developer: String,
    /// Version string.
    pub version: String,
    /// SPDX license label.
    pub license: String,
    /// Estimated download size (formatted Portuguese-BR or `"—"`).
    pub download_size: String,
    /// Estimated installed size (formatted Portuguese-BR or `"—"`).
    pub installed_size: String,
    /// Summarized Flatpak permissions (or `None` for native packages).
    pub permissions_summary: Option<String>,
    /// Resolved local `file://` icon path (empty string if fallback monogram should be shown).
    pub icon_path: String,
    /// Cached local `file://` (or HTTPS) screenshot URLs.
    pub screenshots: Vec<String>,
    /// Real ODRS weighted star average (`None` if no real ratings exist).
    pub rating_stars: Option<f64>,
    /// Real ODRS rating count (`0` if none).
    pub rating_count: u32,
    /// Formatted badge (`"★ 4,6 · 497"` or `"Sem avaliações"`).
    pub rating_label: String,
    /// Recent read-only ODRS user reviews (up to 5).
    pub reviews: Vec<OdrsReview>,
    /// Monthly Flathub installs count (`0` if unknown).
    pub installs_last_month: u64,
    /// All available install sources for this app (enables interactive source switching).
    pub available_sources: Vec<AppSourceChoice>,
    /// Active selected source (`"flatpak"`, `"pacman"`, or `"aur"`).
    pub active_source: String,
    /// Active action ID for Install / Open / Remove.
    pub active_id: String,
    /// Whether installed locally.
    pub installed: bool,
    /// Installed source (`"flatpak"` / `"pacman"`), if installed.
    pub installed_source: Option<String>,
    /// `true` if removal is blocked by critical package protection.
    pub protected: bool,
    /// Optional amber notice for AUR community packages.
    pub aur_notice: Option<String>,
}

/// Converts a Flathub API v2 catalog hit into an enriched [`StoreAppView`].
pub fn flathub_hit_to_view(
    hit: &FlathubCatalogHit,
    appstream_index: &LocalAppStreamIndex,
    odrs_db: Option<&OdrsCacheDb>,
    flatpak_map: &HashMap<String, (String, String, String)>,
    pacman_map: &HashMap<String, String>,
    curated_pacman: Option<(&str, Option<&str>)>,
) -> StoreAppView {
    let as_comp = appstream_index.find_by_app_id(&hit.app_id);
    let installed_fp = flatpak_map.get(&hit.app_id).map(|(_, v, _)| v.clone());
    let installed_pac = curated_pacman.and_then(|(pk, _)| pacman_map.get(pk).cloned());

    let (installed, installed_source, installed_version) = if let Some(ver) = installed_fp {
        (true, Some("flatpak".to_owned()), Some(ver))
    } else if let Some(ver) = installed_pac {
        (true, Some("pacman".to_owned()), Some(ver))
    } else {
        (false, None, None)
    };

    let rating = lookup_item_odrs_rating(odrs_db, Some(&hit.app_id), as_comp, None);
    let icon_url = hit
        .icon_url
        .clone()
        .or_else(|| as_comp.and_then(|c| c.remote_icon_url.clone()));
    let icon_path =
        resolve_local_icon_url(as_comp, &hit.app_id, icon_url.as_deref(), &[&hit.app_id]);

    let mut all_cats = hit.main_categories.clone();
    all_cats.extend(hit.sub_categories.iter().cloned());
    let category = map_freedesktop_categories_to_slug(&all_cats).to_owned();

    let summary = if !hit.summary.is_empty() {
        hit.summary.clone()
    } else if let Some(c) = as_comp {
        c.summary.clone()
    } else {
        "Aplicativo disponível via Flathub".to_owned()
    };

    StoreAppView {
        id: format!("flatpak:{}", hit.app_id),
        name: hit.name.clone(),
        summary,
        category,
        shelves: Vec::new(),
        primary_source: "flatpak".to_owned(),
        source_badge: "Flatpak".to_owned(),
        flatpak_id: Some(hit.app_id.clone()),
        pacman_pkg: curated_pacman.map(|(pk, _)| pk.to_owned()),
        aur_pkg: None,
        icon: hit.app_id.clone(),
        icon_path,
        icon_url,
        developer: hit.developer_name.clone(),
        featured: false,
        installed,
        installed_source,
        installed_version,
        version: None,
        permissions_summary: None,
        protected: curated_pacman.is_some_and(|(pk, _)| is_protected_critical_package(pk)),
        rating_stars: rating.map(|r| r.stars),
        rating_count: rating.map_or(0, |r| r.total),
        rating_label: format_odrs_badge(rating),
        installs_last_month: hit.installs_last_month,
        aur_warning: false,
    }
}

/// Converts a local `archlinux-appstream-data` component into an enriched [`StoreAppView`].
pub fn appstream_arch_to_view(
    comp: &AppStreamComponent,
    odrs_db: Option<&OdrsCacheDb>,
    pacman_map: &HashMap<String, String>,
) -> Option<StoreAppView> {
    let pkg = comp.pkgname.as_deref()?;
    let installed_ver = pacman_map.get(pkg).cloned();
    let rating = lookup_item_odrs_rating(odrs_db, None, Some(comp), Some(pkg));
    let theme_candidates: Vec<&str> = comp
        .stock_icon
        .as_deref()
        .map_or_else(|| vec![pkg], |s| vec![s, pkg]);
    let icon_path = resolve_local_icon_url(
        Some(comp),
        &comp.app_id,
        comp.remote_icon_url.as_deref(),
        &theme_candidates,
    );
    let source_badge = if comp.origin.contains("cachyos") {
        "CachyOS"
    } else {
        "Arch"
    };

    Some(StoreAppView {
        id: format!("pacman:{pkg}"),
        name: comp.name.clone(),
        summary: if comp.summary.is_empty() {
            format!("Aplicativo nativo {source_badge} ({pkg})")
        } else {
            comp.summary.clone()
        },
        category: map_freedesktop_categories_to_slug(&comp.categories).to_owned(),
        shelves: Vec::new(),
        primary_source: "pacman".to_owned(),
        source_badge: source_badge.to_owned(),
        flatpak_id: None,
        pacman_pkg: Some(pkg.to_owned()),
        aur_pkg: None,
        icon: comp
            .stock_icon
            .clone()
            .unwrap_or_else(|| "package-x-generic".to_owned()),
        icon_path,
        icon_url: comp.remote_icon_url.clone(),
        developer: comp.developer.clone(),
        featured: false,
        installed: installed_ver.is_some(),
        installed_source: installed_ver.as_ref().map(|_| "pacman".to_owned()),
        installed_version: installed_ver,
        version: None,
        permissions_summary: None,
        protected: is_protected_critical_package(pkg),
        rating_stars: rating.map(|r| r.stars),
        rating_count: rating.map_or(0, |r| r.total),
        rating_label: format_odrs_badge(rating),
        installs_last_month: 0,
        aur_warning: false,
    })
}

/// Fills missing icons for a slice of [`StoreAppView`] items by downloading their `icon_url`s
/// concurrently into `~/.cache/lottus-store/icons/`.
pub async fn populate_missing_icons(client: &OnlineCatalogClient, apps: &mut [StoreAppView]) {
    let jobs: Vec<(usize, String, String)> = apps
        .iter()
        .enumerate()
        .filter(|(_, a)| a.icon_path.is_empty())
        .filter_map(|(idx, a)| {
            let url = a.icon_url.as_ref()?;
            let key = a
                .flatpak_id
                .as_deref()
                .or(a.pacman_pkg.as_deref())
                .unwrap_or(&a.id);
            Some((idx, key.to_owned(), url.clone()))
        })
        .take(32)
        .collect();

    if jobs.is_empty() {
        return;
    }
    let resolved = cache_missing_icons_batch(client.http_client(), jobs).await;
    for (idx, file_url) in resolved {
        if let Some(app) = apps.get_mut(idx) {
            app.icon_path = file_url;
        }
    }
}

/// Paginated multi-repository browser (`popular`, `trending`, `category`, `arch`).
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub async fn run_browse(
    mode: &str,
    category: &str,
    source_filter: &str,
    page: u32,
    per_page: u32,
    online: bool,
    force_refresh: bool,
) -> StoreResult<BrowseResponse> {
    let safe_page = page.max(1);
    let safe_per_page = per_page.clamp(6, 48);
    let norm_mode = mode.trim().to_ascii_lowercase();
    let norm_cat = category.trim().to_ascii_lowercase();
    let norm_src = source_filter.trim().to_ascii_lowercase();

    let catalog = load_curated_catalog(None)?;
    let appstream_index = load_host_appstream_index();
    let pacman_map = read_installed_pacman_map();
    let flatpak_map = read_installed_flatpak_map();
    let client = if online {
        OnlineCatalogClient::new()
    } else {
        OnlineCatalogClient::offline()
    };
    let odrs_db = open_and_maybe_refresh_odrs(client.http_client(), online, force_refresh).await;

    let curated_by_fp: HashMap<&str, (&str, Option<&str>)> = catalog
        .apps
        .iter()
        .filter_map(|a| {
            let fp = a.flatpak_id.as_deref()?;
            let pk = a.pacman_pkg.as_deref()?;
            Some((fp, (pk, a.pacman_repo.as_deref())))
        })
        .collect();

    let local_appstream_apps = appstream_index.len();
    let mut apps: Vec<StoreAppView> = Vec::new();
    let mut flathub_total_apps: u64 = 0;
    let total_hits: u64;
    let total_pages: u32;
    let mut is_online_hit = false;

    if norm_mode == "arch" || norm_src == "arch" || norm_src == "cachyos" {
        let mut native_all: Vec<StoreAppView> = Vec::new();
        let mut seen_pkg = HashSet::new();

        for c_app in &catalog.apps {
            if let Some(pk) = c_app.pacman_pkg.as_deref()
                && (norm_cat.is_empty() || norm_cat == "all" || c_app.category == norm_cat)
                && seen_pkg.insert(pk.to_owned())
            {
                let view = curated_to_view_enriched(
                    c_app,
                    &pacman_map,
                    &flatpak_map,
                    &appstream_index,
                    odrs_db.as_ref(),
                    false,
                );
                if norm_src != "cachyos" || view.source_badge == "CachyOS" {
                    native_all.push(view);
                }
            }
        }

        if norm_src != "cachyos" {
            for comp in &appstream_index.components {
                let Some(pk) = comp.pkgname.as_deref() else {
                    continue;
                };
                if seen_pkg.contains(pk) {
                    continue;
                }
                let cat_slug = map_freedesktop_categories_to_slug(&comp.categories);
                if !norm_cat.is_empty() && norm_cat != "all" && cat_slug != norm_cat {
                    continue;
                }
                if let Some(view) = appstream_arch_to_view(comp, odrs_db.as_ref(), &pacman_map) {
                    seen_pkg.insert(pk.to_owned());
                    native_all.push(view);
                }
            }
        }

        total_hits = native_all.len() as u64;
        let per = usize::try_from(safe_per_page).unwrap_or(24);
        total_pages = u32::try_from(native_all.len().div_ceil(per).max(1)).unwrap_or(1);
        let start = usize::try_from(safe_page.saturating_sub(1)).unwrap_or(0) * per;
        apps = native_all.into_iter().skip(start).take(per).collect();
    } else if norm_mode == "category" {
        let fh_cat = lottus_category_to_flathub_slug(&norm_cat);
        if online
            && let Ok(fh_page) = client
                .fetch_flathub_category(fh_cat, safe_page, safe_per_page)
                .await
        {
            is_online_hit = true;
            flathub_total_apps = fh_page.total_hits;
            total_hits = fh_page.total_hits;
            total_pages = fh_page.total_pages;

            let mut seen_fp = HashSet::new();
            // On page 1, lead with validated curated apps in this exact category (Portuguese-BR summaries)
            if safe_page == 1 {
                for c_app in catalog.apps.iter().filter(|a| a.category == norm_cat) {
                    if let Some(fp) = &c_app.flatpak_id {
                        seen_fp.insert(fp.clone());
                    }
                    let mut view = curated_to_view_enriched(
                        c_app,
                        &pacman_map,
                        &flatpak_map,
                        &appstream_index,
                        odrs_db.as_ref(),
                        false,
                    );
                    if let Some(fp) = &c_app.flatpak_id
                        && let Some(fh) = fh_page.hits.iter().find(|h| &h.app_id == fp)
                    {
                        if view.icon_url.is_none() {
                            view.icon_url.clone_from(&fh.icon_url);
                        }
                        view.installs_last_month = fh.installs_last_month;
                    }
                    apps.push(view);
                }
            }
            for hit in &fh_page.hits {
                if !seen_fp.insert(hit.app_id.clone()) {
                    continue;
                }
                let curated_pk = curated_by_fp.get(hit.app_id.as_str()).copied();
                apps.push(flathub_hit_to_view(
                    hit,
                    &appstream_index,
                    odrs_db.as_ref(),
                    &flatpak_map,
                    &pacman_map,
                    curated_pk,
                ));
            }
        } else {
            // Offline fallback: curated + local Arch AppStream for this category
            let mut offline_all: Vec<StoreAppView> = catalog
                .apps
                .iter()
                .filter(|a| a.category == norm_cat)
                .map(|a| {
                    curated_to_view_enriched(
                        a,
                        &pacman_map,
                        &flatpak_map,
                        &appstream_index,
                        odrs_db.as_ref(),
                        false,
                    )
                })
                .collect();
            let seen_pk: HashSet<String> = offline_all
                .iter()
                .filter_map(|a| a.pacman_pkg.clone())
                .collect();
            for comp in &appstream_index.components {
                let Some(pk) = comp.pkgname.as_deref() else {
                    continue;
                };
                if !seen_pk.contains(pk)
                    && map_freedesktop_categories_to_slug(&comp.categories) == norm_cat
                    && let Some(v) = appstream_arch_to_view(comp, odrs_db.as_ref(), &pacman_map)
                {
                    offline_all.push(v);
                }
            }
            total_hits = offline_all.len() as u64;
            let per = usize::try_from(safe_per_page).unwrap_or(24);
            total_pages = u32::try_from(offline_all.len().div_ceil(per).max(1)).unwrap_or(1);
            let start = usize::try_from(safe_page.saturating_sub(1)).unwrap_or(0) * per;
            apps = offline_all.into_iter().skip(start).take(per).collect();
        }
    } else {
        // Default: Discover / Popular / Trending from full Flathub API v2 (3,400+ apps!)
        let collection = if norm_mode == "trending" {
            "trending"
        } else {
            "popular"
        };
        if online
            && let Ok(fh_page) = client
                .fetch_flathub_collection(collection, safe_page, safe_per_page)
                .await
        {
            is_online_hit = true;
            flathub_total_apps = fh_page.total_hits;
            total_hits = fh_page.total_hits;
            total_pages = fh_page.total_pages;
            for hit in &fh_page.hits {
                let curated_pk = curated_by_fp.get(hit.app_id.as_str()).copied();
                apps.push(flathub_hit_to_view(
                    hit,
                    &appstream_index,
                    odrs_db.as_ref(),
                    &flatpak_map,
                    &pacman_map,
                    curated_pk,
                ));
            }
        } else {
            // Offline fallback: curated catalog
            let all_curated: Vec<StoreAppView> = catalog
                .apps
                .iter()
                .map(|a| {
                    curated_to_view_enriched(
                        a,
                        &pacman_map,
                        &flatpak_map,
                        &appstream_index,
                        odrs_db.as_ref(),
                        false,
                    )
                })
                .collect();
            total_hits = all_curated.len() as u64;
            let per = usize::try_from(safe_per_page).unwrap_or(24);
            total_pages = u32::try_from(all_curated.len().div_ceil(per).max(1)).unwrap_or(1);
            let start = usize::try_from(safe_page.saturating_sub(1)).unwrap_or(0) * per;
            apps = all_curated.into_iter().skip(start).take(per).collect();
        }
    }

    if online {
        populate_missing_icons(&client, &mut apps).await;
    }

    let has_more = safe_page < total_pages;
    let cat_label = STORE_CATEGORIES
        .iter()
        .find(|c| c.key == norm_cat)
        .map_or("Catálogo Completo", |c| c.label);

    let notice = if norm_mode == "arch" || norm_src == "arch" || norm_src == "cachyos" {
        format!(
            "Repositórios Arch/CachyOS ({total_hits} apps com metadados locais • AppStream: {local_appstream_apps})."
        )
    } else if is_online_hit {
        format!(
            "{cat_label}: {total_hits} aplicativo(s) no Flathub • página {safe_page} de {total_pages} (avaliações ODRS ativas)."
        )
    } else {
        format!("Modo offline: exibindo {total_hits} aplicativo(s) locais (curadoria + AppStream).")
    };

    Ok(BrowseResponse {
        mode: norm_mode,
        category: norm_cat,
        source_filter: norm_src,
        page: safe_page,
        total_pages,
        total_hits,
        flathub_total_apps,
        local_appstream_apps,
        has_more,
        online: is_online_hit,
        notice,
        apps,
    })
}

fn query_pacman_si_fields(pkg: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(out) = Command::new("pacman").args(["-Si", "--", pkg]).output() else {
        return map;
    };
    if !out.status.success() {
        return map;
    }
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            if !key.is_empty() && !map.contains_key(key) {
                map.insert(key.to_owned(), v.trim().to_owned());
            }
        }
    }
    map
}

/// Loads full detail metadata, sanitized description, cached screenshots, source choices,
/// and up to 5 real ODRS reviews for an application.
#[allow(clippy::too_many_lines)]
pub async fn run_app_detail(
    source: &str,
    id: &str,
    flatpak_id_arg: Option<&str>,
    pacman_pkg_arg: Option<&str>,
    online: bool,
) -> StoreResult<AppDetailResponse> {
    let norm_src = source.trim().to_ascii_lowercase();
    let clean_id = id.trim();
    if clean_id.is_empty() {
        return Err(StoreError::Backend("ID de aplicativo vazio".to_owned()));
    }

    let catalog = load_curated_catalog(None)?;
    let appstream_index = load_host_appstream_index();
    let pacman_map = read_installed_pacman_map();
    let flatpak_map = read_installed_flatpak_map();
    let client = if online {
        OnlineCatalogClient::new()
    } else {
        OnlineCatalogClient::offline()
    };
    let odrs_db = open_and_maybe_refresh_odrs(client.http_client(), online, false).await;

    // Match curated record if known
    let curated = catalog.apps.iter().find(|a| {
        a.id == clean_id
            || a.flatpak_id.as_deref() == Some(clean_id)
            || a.pacman_pkg.as_deref() == Some(clean_id)
            || flatpak_id_arg.is_some_and(|fp| a.flatpak_id.as_deref() == Some(fp))
            || pacman_pkg_arg.is_some_and(|pk| a.pacman_pkg.as_deref() == Some(pk))
    });

    let flatpak_id = flatpak_id_arg
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .or_else(|| curated.and_then(|c| c.flatpak_id.clone()))
        .or_else(|| (norm_src == "flatpak").then(|| clean_id.to_owned()));

    let pacman_pkg = pacman_pkg_arg
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .or_else(|| curated.and_then(|c| c.pacman_pkg.clone()))
        .or_else(|| {
            matches!(norm_src.as_str(), "pacman" | "arch" | "cachyos").then(|| clean_id.to_owned())
        });

    let aur_pkg = (norm_src == "aur").then(|| clean_id.to_owned());

    let as_comp = flatpak_id
        .as_deref()
        .and_then(|fp| appstream_index.find_by_app_id(fp))
        .or_else(|| {
            pacman_pkg
                .as_deref()
                .and_then(|pk| appstream_index.find_by_pkgname(pk))
        });

    let flathub_detail = if online && let Some(fp) = flatpak_id.as_deref() {
        client.fetch_flathub_detail(fp).await.ok()
    } else {
        None
    };

    let aur_info = if online && let Some(ap) = aur_pkg.as_deref() {
        client.fetch_aur_info(ap).await.ok().flatten()
    } else {
        None
    };

    let pacman_si = pacman_pkg
        .as_deref()
        .map(query_pacman_si_fields)
        .unwrap_or_default();

    let name = curated
        .map(|c| c.name.clone())
        .or_else(|| flathub_detail.as_ref().map(|d| d.name.clone()))
        .or_else(|| as_comp.map(|c| c.name.clone()))
        .or_else(|| aur_info.as_ref().map(|a| a.name.clone()))
        .unwrap_or_else(|| clean_id.to_owned());

    let summary = curated
        .map(|c| c.summary.clone())
        .or_else(|| flathub_detail.as_ref().map(|d| d.summary.clone()))
        .or_else(|| as_comp.map(|c| c.summary.clone()))
        .or_else(|| aur_info.as_ref().map(|a| a.description.clone()))
        .or_else(|| pacman_si.get("Description").cloned())
        .unwrap_or_default();

    let description = flathub_detail
        .as_ref()
        .map(|d| d.description.clone())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            as_comp
                .map(|c| c.description.clone())
                .filter(|s| !s.is_empty())
        })
        .or_else(|| {
            aur_info
                .as_ref()
                .map(|a| a.description.clone())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| summary.clone());

    let developer = flathub_detail
        .as_ref()
        .map(|d| d.developer.clone())
        .or_else(|| curated.map(|c| c.developer.clone()))
        .or_else(|| as_comp.map(|c| c.developer.clone()))
        .or_else(|| aur_info.as_ref().map(|a| a.maintainer.clone()))
        .unwrap_or_else(|| "Comunidade Open Source".to_owned());

    let version = flathub_detail
        .as_ref()
        .and_then(|d| d.version.clone())
        .or_else(|| pacman_si.get("Version").cloned())
        .or_else(|| aur_info.as_ref().map(|a| a.version.clone()))
        .or_else(|| {
            flatpak_id
                .as_deref()
                .and_then(|fp| flatpak_map.get(fp).map(|(_, v, _)| v.clone()))
        })
        .or_else(|| {
            pacman_pkg
                .as_deref()
                .and_then(|pk| pacman_map.get(pk).cloned())
        })
        .unwrap_or_else(|| "Última estável".to_owned());

    let license = flathub_detail
        .as_ref()
        .and_then(|d| d.license.clone())
        .or_else(|| as_comp.and_then(|c| c.license.clone()))
        .or_else(|| pacman_si.get("Licenses").cloned())
        .or_else(|| aur_info.as_ref().and_then(|a| a.license.clone()))
        .unwrap_or_else(|| "Ver página do projeto".to_owned());

    let download_size = flathub_detail
        .as_ref()
        .and_then(|d| d.download_size_bytes)
        .map(format_bytes_pt_br)
        .or_else(|| pacman_si.get("Download Size").cloned())
        .unwrap_or_else(|| "—".to_owned());

    let installed_size = flathub_detail
        .as_ref()
        .and_then(|d| d.installed_size_bytes)
        .map(format_bytes_pt_br)
        .or_else(|| pacman_si.get("Installed Size").cloned())
        .unwrap_or_else(|| "—".to_owned());

    let permissions_summary = flathub_detail
        .as_ref()
        .and_then(|d| d.permissions_summary.clone())
        .or_else(|| flatpak_id.as_deref().and_then(query_flatpak_permissions));

    let icon_url = flathub_detail
        .as_ref()
        .and_then(|d| d.icon_url.clone())
        .or_else(|| as_comp.and_then(|c| c.remote_icon_url.clone()));

    let cache_key = flatpak_id
        .as_deref()
        .or(pacman_pkg.as_deref())
        .unwrap_or(clean_id);

    let mut theme_cands: Vec<&str> = Vec::new();
    if let Some(c) = curated {
        theme_cands.push(&c.icon);
    }
    if let Some(fp) = flatpak_id.as_deref() {
        theme_cands.push(fp);
    }
    if let Some(pk) = pacman_pkg.as_deref() {
        theme_cands.push(pk);
    }
    let mut icon_path =
        resolve_local_icon_url(as_comp, cache_key, icon_url.as_deref(), &theme_cands);
    if icon_path.is_empty()
        && online
        && let Some(url) = icon_url.as_deref()
        && let Some(cached) = crate::media::fetch_and_cache_image(
            client.http_client(),
            &crate::media::icon_cache_dir(),
            cache_key,
            url,
            lottus_store_core::MAX_ICON_CACHE_BYTES,
        )
        .await
    {
        icon_path = cached;
    }

    let raw_screenshots: Vec<String> = flathub_detail
        .as_ref()
        .map(|d| d.screenshots.clone())
        .filter(|v| !v.is_empty())
        .or_else(|| as_comp.map(|c| c.screenshots.clone()))
        .unwrap_or_default();

    let screenshots = if online && !raw_screenshots.is_empty() {
        cache_screenshots_batch(client.http_client(), cache_key, &raw_screenshots).await
    } else {
        Vec::new()
    };

    // Build source choices
    let mut available_sources = Vec::new();
    if let Some(fp) = &flatpak_id {
        let fp_ver = flatpak_map.get(fp).map(|(_, v, _)| v.clone());
        available_sources.push(AppSourceChoice {
            source: "flatpak".to_owned(),
            label: "Flatpak (Flathub)".to_owned(),
            id: fp.clone(),
            badge: "Flatpak".to_owned(),
            installed: fp_ver.is_some(),
            version: fp_ver,
        });
    }
    if let Some(pk) = &pacman_pkg {
        let pk_ver = pacman_map.get(pk).cloned();
        let repo_badge = if curated.and_then(|c| c.pacman_repo.as_deref()) == Some("cachyos")
            || pacman_si
                .get("Repository")
                .is_some_and(|r| r.contains("cachyos"))
        {
            "CachyOS"
        } else {
            "Arch"
        };
        available_sources.push(AppSourceChoice {
            source: "pacman".to_owned(),
            label: format!("Nativo {repo_badge} (pacman)"),
            id: pk.clone(),
            badge: repo_badge.to_owned(),
            installed: pk_ver.is_some(),
            version: pk_ver,
        });
    }
    if let Some(ap) = &aur_pkg {
        available_sources.push(AppSourceChoice {
            source: "aur".to_owned(),
            label: "AUR (Comunidade — Somente leitura / Opt-in)".to_owned(),
            id: ap.clone(),
            badge: "AUR".to_owned(),
            installed: pacman_map.contains_key(ap),
            version: pacman_map.get(ap).cloned(),
        });
    }

    let installed_source = available_sources
        .iter()
        .find(|s| s.installed)
        .map(|s| s.source.clone());
    let is_installed = installed_source.is_some();
    let (active_source, active_id) = available_sources
        .iter()
        .find(|s| s.installed)
        .or_else(|| available_sources.iter().find(|s| s.source == norm_src))
        .or_else(|| available_sources.first())
        .map_or_else(
            || (norm_src.clone(), clean_id.to_owned()),
            |c| (c.source.clone(), c.id.clone()),
        );

    let odrs_app_id = flatpak_id
        .as_deref()
        .or_else(|| as_comp.map(|c| c.app_id.as_str()));
    let rating = lookup_item_odrs_rating(odrs_db.as_ref(), flatpak_id.as_deref(), as_comp, None);
    let reviews = if let Some(aid) = odrs_app_id {
        load_or_fetch_odrs_reviews(
            client.http_client(),
            odrs_db.as_ref(),
            aid,
            &version,
            5,
            online,
        )
        .await
    } else {
        Vec::new()
    };

    let aur_notice = aur_pkg.as_ref().map(|ap| {
        let votes = aur_info.as_ref().map_or(0, |a| a.num_votes);
        format!(
            "Pacote comunitário AUR ({ap} • {votes} votos). PKGBUILDs do AUR não são mantidos oficialmente pelo Arch/LottusOS e nunca devem ser compilados como root."
        )
    });

    Ok(AppDetailResponse {
        id: clean_id.to_owned(),
        name,
        summary,
        description,
        developer,
        version,
        license,
        download_size,
        installed_size,
        permissions_summary,
        icon_path,
        screenshots,
        rating_stars: rating.map(|r| r.stars),
        rating_count: rating.map_or(0, |r| r.total),
        rating_label: format_odrs_badge(rating),
        reviews,
        installs_last_month: 0,
        available_sources,
        active_source,
        active_id,
        installed: is_installed,
        installed_source,
        protected: pacman_pkg
            .as_deref()
            .is_some_and(is_protected_critical_package),
        aur_notice,
    })
}

/// Refreshes local ODRS ratings cache and validates Flathub connectivity.
pub async fn run_refresh_catalog() -> StoreResult<serde_json::Value> {
    let client = OnlineCatalogClient::new();
    let odrs_ok = open_and_maybe_refresh_odrs(client.http_client(), true, true)
        .await
        .is_some();
    let fh_total = client
        .fetch_flathub_collection("popular", 1, 1)
        .await
        .map_or(0, |p| p.total_hits);
    let local_as = load_host_appstream_index().len();
    Ok(serde_json::json!({
        "status": "ok",
        "odrs_refreshed": odrs_ok,
        "flathub_total_apps": fh_total,
        "local_appstream_apps": local_as,
        "message": if fh_total > 0 {
            format!("Catálogo atualizado: {fh_total} apps no Flathub + {local_as} apps AppStream locais + avaliações ODRS.")
        } else {
            format!("Modo offline: {local_as} apps AppStream locais disponíveis.")
        }
    }))
}
