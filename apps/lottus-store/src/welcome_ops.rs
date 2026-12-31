//! Runtime backend operations for **Lottus Welcome** (`welcome-catalog`, `welcome-plan`,
//! `welcome-apply`, `welcome-skip`) — `#![forbid(unsafe_code)]`.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use lottus_core::{GamingProStatus, probe_host_gaming_pro};
use lottus_store_core::{
    DefaultAppAssignment, FEATURED_TIMEZONES, ReconciliationPlan, StoreError, StoreResult,
    TimezonePreset, UpdateHelperAction, WelcomeCatalogItem, WelcomeInstallKind, WelcomePreset,
    WelcomeProfile, build_update_helper_command, build_welcome_preset, compute_reconciliation_plan,
    is_welcome_item_installed, upsert_mimeapps_list, validate_timezone_id, welcome_catalog,
};
use serde::Serialize;

use crate::media::user_home_dir;
use crate::ops::{
    append_history, emit_progress, is_live_iso_host, read_installed_flatpak_map,
    read_installed_pacman_map, run_install_package, run_remove_package,
};

/// Enriched catalog item returned by `lottus-store-backend welcome-catalog`.
#[derive(Debug, Clone, Serialize)]
pub struct WelcomeItemView {
    /// Underlying curated metadata.
    #[serde(flatten)]
    pub item: WelcomeCatalogItem,
    /// `true` if currently installed via `pacman` or `flatpak`.
    pub installed: bool,
}

/// Preset descriptor returned to QML.
#[derive(Debug, Clone, Serialize)]
pub struct WelcomePresetView {
    /// Preset slug (`gaming_only`, `dev_ai`, `full`).
    pub slug: &'static str,
    /// Portuguese-BR label.
    pub label: &'static str,
    /// Short explanation.
    pub subtitle: &'static str,
    /// Pre-filled profile.
    pub profile: WelcomeProfile,
}

/// Response returned by `lottus-store-backend welcome-catalog`.
#[derive(Debug, Clone, Serialize)]
pub struct WelcomeCatalogResponse {
    /// `true` when running on the Live ISO (`/run/archiso`).
    pub is_live_iso: bool,
    /// `true` when `~/.config/lottus/first-boot-pending` exists.
    pub first_boot_pending: bool,
    /// Detected current system timezone (e.g. `"America/Cuiaba"` or `"UTC"`).
    pub current_timezone: String,
    /// Path where `setup-profile.json` is stored.
    pub profile_path: String,
    /// Highlighted Brazilian & universal timezones.
    pub timezones: &'static [TimezonePreset],
    /// Saved profile if present, else sensible default.
    pub saved_profile: WelcomeProfile,
    /// Built-in 1-click presets (*Só Jogar*, *Dev + IA*, *Completo*).
    pub presets: Vec<WelcomePresetView>,
    /// Enriched Welcome items with live installed flags.
    pub items: Vec<WelcomeItemView>,
    /// Live **Lottus Gaming Pro** (Stage 3.5) status for Step 3 UI card.
    pub gaming_pro: GamingProStatus,
}

/// Path to `~/.config/lottus/first-boot-pending`.
pub fn first_boot_flag_path() -> PathBuf {
    let cfg = std::env::var_os("XDG_CONFIG_HOME")
        .map_or_else(|| user_home_dir().join(".config"), PathBuf::from);
    cfg.join("lottus/first-boot-pending")
}

/// Path to `~/.config/lottus/setup-profile.json`.
pub fn setup_profile_path() -> PathBuf {
    let cfg = std::env::var_os("XDG_CONFIG_HOME")
        .map_or_else(|| user_home_dir().join(".config"), PathBuf::from);
    cfg.join("lottus/setup-profile.json")
}

/// Path to `~/.config/mimeapps.list`.
pub fn mimeapps_list_path() -> PathBuf {
    let cfg = std::env::var_os("XDG_CONFIG_HOME")
        .map_or_else(|| user_home_dir().join(".config"), PathBuf::from);
    cfg.join("mimeapps.list")
}

/// Detects the current system timezone cleanly without failing on Windows/containers.
pub fn detect_system_timezone() -> String {
    if let Ok(out) = Command::new("timedatectl")
        .args(["show", "-p", "Timezone", "--value"])
        .output()
        && out.status.success()
    {
        let tz = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if validate_timezone_id(&tz) {
            return tz;
        }
    }
    if let Ok(target) = fs::read_link("/etc/localtime") {
        let s = target.to_string_lossy();
        if let Some(idx) = s.find("zoneinfo/") {
            let tz = &s[idx + "zoneinfo/".len()..];
            if validate_timezone_id(tz) {
                return tz.to_owned();
            }
        }
    }
    "America/Cuiaba".to_owned()
}

/// Checks lightweight online reachability using `OnlineCatalogClient` timeout semantics or env override.
async fn check_online_reachable(force_offline: bool) -> bool {
    if force_offline {
        return false;
    }
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .user_agent("LottusOS-Welcome/1.0")
        .build()
    else {
        return false;
    };
    client
        .head("https://flathub.org/api/v2/status")
        .send()
        .await
        .is_ok_and(|r| r.status().is_success() || r.status().is_redirection())
}

fn installed_sets() -> (HashSet<String>, HashSet<String>) {
    let pac: HashSet<String> = read_installed_pacman_map().into_keys().collect();
    let fp: HashSet<String> = read_installed_flatpak_map().into_keys().collect();
    (pac, fp)
}

/// Builds the full `welcome-catalog` payload.
pub fn run_welcome_catalog() -> WelcomeCatalogResponse {
    let (pac, fp) = installed_sets();
    let catalog = welcome_catalog();
    let current_tz = detect_system_timezone();
    let profile_path = setup_profile_path();
    let saved_profile = fs::read_to_string(&profile_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<WelcomeProfile>(&raw).ok())
        .unwrap_or_else(|| {
            let mut def = WelcomeProfile::default();
            if validate_timezone_id(&current_tz) && current_tz != "UTC" {
                def.timezone.clone_from(&current_tz);
            }
            def
        });

    let presets = vec![
        WelcomePresetView {
            slug: "gaming_only",
            label: "Só Jogar",
            subtitle: "Haruna + Elisa + Heroic + Lutris + Vesktop + OBS Studio (enxuto para jogos)",
            profile: build_welcome_preset(WelcomePreset::GamingOnly, &saved_profile.timezone),
        },
        WelcomePresetView {
            slug: "dev_ai",
            label: "Dev + IA",
            subtitle: "Antigravity, Claude Code, Codex, VS Code, Rust, Python, GitHub CLI, Podman e Ollama CUDA",
            profile: build_welcome_preset(WelcomePreset::DevAi, &saved_profile.timezone),
        },
        WelcomePresetView {
            slug: "full",
            label: "Completo",
            subtitle: "Mídia completa, extras Gaming e stack Dev & IA revisável",
            profile: build_welcome_preset(WelcomePreset::Full, &saved_profile.timezone),
        },
    ];

    let items = catalog
        .into_iter()
        .map(|item| {
            let installed = is_welcome_item_installed(&item, &pac, &fp);
            WelcomeItemView { item, installed }
        })
        .collect();

    WelcomeCatalogResponse {
        is_live_iso: is_live_iso_host(),
        first_boot_pending: first_boot_flag_path().exists(),
        current_timezone: current_tz,
        profile_path: profile_path.to_string_lossy().to_string(),
        timezones: FEATURED_TIMEZONES,
        saved_profile,
        presets,
        items,
        gaming_pro: probe_host_gaming_pro(),
    }
}

/// Reads and validates a `WelcomeProfile` JSON file.
pub fn load_welcome_profile_file(path: &Path) -> StoreResult<WelcomeProfile> {
    let raw = fs::read_to_string(path).map_err(|e| {
        StoreError::Backend(format!("Falha ao ler perfil '{}': {e}", path.display()))
    })?;
    serde_json::from_str::<WelcomeProfile>(&raw)
        .map_err(|e| StoreError::Backend(format!("JSON de perfil inválido: {e}")))
}

/// Computes the 3-list reconciliation preview for a given `WelcomeProfile` JSON file.
pub async fn run_welcome_plan(
    profile_path: &Path,
    force_offline: bool,
) -> StoreResult<ReconciliationPlan> {
    let profile = load_welcome_profile_file(profile_path)?;
    let (pac, fp) = installed_sets();
    let catalog = welcome_catalog();
    let online = check_online_reachable(force_offline).await;
    Ok(compute_reconciliation_plan(
        &profile,
        &catalog,
        &pac,
        &fp,
        online,
        &HashSet::new(),
    ))
}

/// Applies MIME default assignments via `xdg-mime default` AND updates `~/.config/mimeapps.list`.
pub fn apply_default_media_players(assignments: &[DefaultAppAssignment]) -> StoreResult<()> {
    if assignments.is_empty() {
        return Ok(());
    }
    let mimeapps = mimeapps_list_path();
    if let Some(parent) = mimeapps.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let existing = fs::read_to_string(&mimeapps).unwrap_or_default();
    let updated = upsert_mimeapps_list(&existing, assignments);
    fs::write(&mimeapps, updated)
        .map_err(|e| StoreError::Backend(format!("Falha ao gravar {}: {e}", mimeapps.display())))?;

    for a in assignments {
        let mut args = vec!["default".to_owned(), a.desktop_id.clone()];
        args.extend(a.mime_types.iter().cloned());
        let _ = Command::new("xdg-mime").args(&args).status();
    }
    Ok(())
}

/// Removes `~/.config/lottus/first-boot-pending` cleanly without modifying installed apps.
pub fn run_welcome_skip() {
    let flag = first_boot_flag_path();
    if flag.exists() {
        let _ = fs::remove_file(&flag);
    }
    emit_progress(
        "done",
        100,
        "Lottus Welcome concluído/adiado. Você pode reabrir no menu de aplicativos a qualquer momento.",
    );
}

/// Executes full Lottus Welcome reconciliation (install selected -> enforce offline/failure safety
/// lock -> remove unselected optional Live apps -> set MIME defaults & timezone -> persist profile).
#[allow(clippy::too_many_lines)]
pub async fn run_welcome_apply(profile_path: &Path, force_offline: bool) -> StoreResult<()> {
    let profile = load_welcome_profile_file(profile_path)?;
    let catalog = welcome_catalog();
    let (pac0, fp0) = installed_sets();
    let online = check_online_reachable(force_offline).await;

    emit_progress(
        "progress",
        5,
        "Calculando plano de reconciliação do Lottus Welcome...",
    );

    // 1. Apply timezone via scoped Polkit helper if changed
    let current_tz = detect_system_timezone();
    if validate_timezone_id(&profile.timezone) && profile.timezone != current_tz {
        emit_progress(
            "progress",
            10,
            format!("Aplicando fuso horário {}...", profile.timezone),
        );
        if let Ok(cmd) =
            build_update_helper_command(&UpdateHelperAction::SetTimezone(profile.timezone.clone()))
        {
            let status = Command::new(&cmd.program).args(&cmd.args).status();
            if status.is_err_and(|_| true) {
                emit_progress(
                    "progress",
                    12,
                    "Aviso: não foi possível alterar o fuso horário agora (verifique autenticação Polkit).",
                );
            }
        }
    }

    // 2. Plan & install selected items first (tracking download/install failures!)
    let initial_plan =
        compute_reconciliation_plan(&profile, &catalog, &pac0, &fp0, online, &HashSet::new());
    let mut failed_ids: HashSet<String> = HashSet::new();

    let total_installs = initial_plan.to_install.len();
    for (idx, action) in initial_plan.to_install.iter().enumerate() {
        let pct = 15u8
            .saturating_add(u8::try_from(((idx + 1) * 45) / total_installs.max(1)).unwrap_or(45));
        emit_progress(
            "progress",
            pct,
            format!("Instalando {} ({})...", action.name, action.source_badge),
        );
        let Some(item) = catalog.iter().find(|c| c.id == action.id) else {
            continue;
        };
        let res = match item.install_kind {
            WelcomeInstallKind::Flatpak => {
                if let Some(fid) = &item.flatpak_id {
                    run_install_package("flatpak", fid)
                } else {
                    Err(StoreError::Backend("Flatpak ID ausente".to_owned()))
                }
            }
            WelcomeInstallKind::Pacman | WelcomeInstallKind::PacmanPlusGuide => {
                if let Some(pkg) = &item.pacman_pkg {
                    run_install_package("pacman", pkg)
                } else {
                    Err(StoreError::Backend("Pacman pkg ausente".to_owned()))
                }
            }
            WelcomeInstallKind::GuidedOfficial => Ok(()),
        };
        if let Err(err) = res {
            failed_ids.insert(action.id.clone());
            emit_progress(
                "progress",
                pct,
                format!(
                    "Aviso: falha ao instalar {} ({err}). Trava de segurança manterá player atual intacto.",
                    action.name
                ),
            );
        }
    }

    // 3. Recompute reconciliation plan AFTER installs with actual failure set -> enforces safety lock!
    let (pac1, fp1) = installed_sets();
    let final_plan =
        compute_reconciliation_plan(&profile, &catalog, &pac1, &fp1, online, &failed_ids);

    for blocked in &final_plan.blocked_removals {
        emit_progress(
            "progress",
            65,
            format!(
                "Trava de segurança ativa: {} — {}",
                blocked.name, blocked.reason
            ),
        );
    }

    // 4. Remove only unblocked unselected optional Live-inherited items
    let total_removes = final_plan.to_remove.len();
    for (idx, action) in final_plan.to_remove.iter().enumerate() {
        let pct = 66u8
            .saturating_add(u8::try_from(((idx + 1) * 18) / total_removes.max(1)).unwrap_or(18));
        emit_progress(
            "progress",
            pct,
            format!("Removendo opcional não selecionado: {}...", action.name),
        );
        if let Some(item) = catalog.iter().find(|c| c.id == action.id) {
            if let Some(pkg) = &item.pacman_pkg
                && pac1.contains(pkg)
            {
                let _ = run_remove_package("pacman", pkg);
            }
            if let Some(fid) = &item.flatpak_id
                && fp1.contains(fid)
            {
                let _ = run_remove_package("flatpak", fid);
            }
        }
    }

    // 5. Apply default video & music players to ~/.config/mimeapps.list via xdg-mime default
    emit_progress(
        "progress",
        88,
        "Gravando aplicativos padrão em mimeapps.list...",
    );
    apply_default_media_players(&final_plan.default_apps)?;

    // 6. Save ~/.config/lottus/setup-profile.json and clear first-boot-pending flag
    let save_path = setup_profile_path();
    if let Some(parent) = save_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(pretty) = serde_json::to_string_pretty(&profile) {
        let _ = fs::write(&save_path, pretty);
    }
    let flag = first_boot_flag_path();
    if flag.exists() {
        let _ = fs::remove_file(&flag);
    }

    let summary = if final_plan.pending_online_installs.is_empty() {
        format!(
            "Lottus Welcome aplicado: {} instalado(s), {} removido(s), {} padrão(ões) definido(s).",
            total_installs.saturating_sub(failed_ids.len()),
            total_removes,
            final_plan.default_apps.len()
        )
    } else {
        format!(
            "Reconciliação local aplicada ({} pendente(s) para quando houver internet; {} remoção(ões) protegida(s) pela trava de segurança).",
            final_plan.pending_online_installs.len(),
            final_plan.blocked_removals.len()
        )
    };
    append_history("Lottus Welcome", "ok", &summary);
    emit_progress("done", 100, summary);
    Ok(())
}
