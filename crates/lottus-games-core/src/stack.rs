//! Linux Gaming Stack detector and preflight health diagnostics for **`LottusGame Center`**.
//!
//! Probes `umu-run`, installed `Proton-CachyOS` / `GE-Proton` runtimes, kernel `NTSYNC`
//! (`/dev/ntsync`), `DXVK-gplasync`, `vkd3d-proton`, `lsfg-vk`, `dlssg-open` / `OptiScaler`,
//! `gamemoderun`, and `mangohud` using injectable search roots so every Linux code path is
//! deterministically tested on both Windows and headless Arch Linux CI.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::GameRuntime;

/// Availability state of an individual Gaming Stack component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StackComponentStatus {
    /// Component is installed and ready for native Linux execution.
    Ready,
    /// Component was not detected in the configured system paths.
    Missing,
    /// Running under Windows development mode (Linux stack probed only on Linux).
    WindowsDevMode,
}

impl StackComponentStatus {
    /// Concise Portuguese label suitable for UI badges and CLI output.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ready => "Pronto",
            Self::Missing => "Ausente",
            Self::WindowsDevMode => "Windows Dev",
        }
    }

    /// Machine-readable status slug.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Missing => "missing",
            Self::WindowsDevMode => "windows_dev",
        }
    }

    /// Returns `true` when the component is available on the host.
    pub const fn is_ready(self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// Classification of a discovered `Steam` `compatibilitytools.d` Proton runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProtonRuntimeKind {
    /// Performance-tuned `Proton-CachyOS` (`NTSYNC`, Wayland, low latency).
    ProtonCachyOs,
    /// Community `GE-Proton` with expanded media codecs and game fixes.
    GeProton,
    /// Any other custom Proton / compatibility tool directory.
    Other,
}

impl ProtonRuntimeKind {
    /// Human-readable label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::ProtonCachyOs => "Proton-CachyOS",
            Self::GeProton => "GE-Proton",
            Self::Other => "Outro Proton",
        }
    }

    /// Classifies a `compatibilitytools.d` directory name.
    pub fn classify(dir_name: &str) -> Self {
        let lower = dir_name.to_ascii_lowercase();
        if lower.contains("cachyos") {
            Self::ProtonCachyOs
        } else if lower.contains("ge-proton") || lower.contains("proton-ge") {
            Self::GeProton
        } else {
            Self::Other
        }
    }
}

/// Discovered Proton compatibility tool installation on Linux.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedProtonRuntime {
    /// Folder / distribution name (e.g. `proton-cachyos-9.0-20260401`, `GE-Proton9-27`).
    pub name: String,
    /// Detected runtime family.
    pub kind: ProtonRuntimeKind,
    /// Full directory path ready to pass as `PROTONPATH`.
    pub path: PathBuf,
}

/// Diagnostic result for a single Gaming Stack component.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackComponentCheck {
    /// Stable component key (`umu-run`, `proton-cachyos`, `ntsync`, `lsfg-vk`, etc.).
    pub id: String,
    /// Display name shown in UI cards and CLI tables.
    pub name: String,
    /// Detection state (`Ready`, `Missing`, or `WindowsDevMode`).
    pub status: StackComponentStatus,
    /// Resolved filesystem path when detected.
    pub detected_path: Option<PathBuf>,
    /// Short Portuguese diagnostic description.
    pub detail: String,
    /// Marks enhancement / fallback components that are optional for basic launching.
    pub optional: bool,
}

/// Structured Gaming Stack preflight report produced by [`probe_gaming_stack`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GamingStackReport {
    /// Target platform that generated this report (`"linux"` or `"windows"`).
    pub platform: String,
    /// `true` when generated in Windows development mode rather than probing Linux paths.
    pub is_windows_dev: bool,
    /// Resolved path to `umu-run` when available.
    pub umu_run_path: Option<PathBuf>,
    /// `true` when `/dev/ntsync` was detected on the host.
    pub ntsync_available: bool,
    /// All discovered Proton runtimes sorted by priority (`Proton-CachyOS`, `GE-Proton`, `Other`).
    pub proton_runtimes: Vec<DetectedProtonRuntime>,
    /// Complete ordered list of component health checks.
    pub components: Vec<StackComponentCheck>,
}

impl GamingStackReport {
    /// Looks up a component diagnostic check by stable `id`.
    pub fn component(&self, id: &str) -> Option<&StackComponentCheck> {
        self.components.iter().find(|c| c.id == id)
    }

    /// Number of components currently in [`StackComponentStatus::Ready`].
    pub fn ready_count(&self) -> usize {
        self.components
            .iter()
            .filter(|c| c.status == StackComponentStatus::Ready)
            .count()
    }

    /// Number of components currently in [`StackComponentStatus::Missing`].
    pub fn missing_count(&self) -> usize {
        self.components
            .iter()
            .filter(|c| c.status == StackComponentStatus::Missing)
            .count()
    }

    /// Resolves the best installed `PROTONPATH` directory for `runtime`, if installed locally.
    pub fn preferred_proton_path(&self, runtime: GameRuntime) -> Option<&Path> {
        let wanted = match runtime {
            GameRuntime::ProtonCachyOs => ProtonRuntimeKind::ProtonCachyOs,
            GameRuntime::GeProton => ProtonRuntimeKind::GeProton,
            GameRuntime::NativeLinux | GameRuntime::WindowsDirect => return None,
        };
        self.proton_runtimes
            .iter()
            .find(|rt| rt.kind == wanted)
            .map(|rt| rt.path.as_path())
    }

    /// Resolves any installed Proton runtime as fallback if the preferred family is missing.
    pub fn fallback_proton_runtime(
        &self,
        preferred: GameRuntime,
    ) -> Option<&DetectedProtonRuntime> {
        if let Some(exact_path) = self.preferred_proton_path(preferred) {
            return self
                .proton_runtimes
                .iter()
                .find(|rt| rt.path.as_path() == exact_path);
        }
        self.proton_runtimes.first()
    }

    /// Formats a concise one-line Portuguese health summary.
    pub fn summary_line(&self) -> String {
        if self.is_windows_dev {
            return "Modo Windows Dev (diagnóstico Linux ativo ao rodar no LottusOS/Arch)"
                .to_owned();
        }
        let total = self.components.len();
        let ready = self.ready_count();
        let ntsync = if self.ntsync_available {
            "NTSYNC OK"
        } else {
            "NTSYNC ausente"
        };
        format!(
            "Linux Gaming Stack: {ready}/{total} componentes prontos • {} Proton(s) • {ntsync}",
            self.proton_runtimes.len()
        )
    }
}

/// Injectable filesystem roots and search directories for deterministic Gaming Stack probing.
#[derive(Debug, Clone, Default)]
pub struct GamingStackProbePaths {
    /// Directories searched like `$PATH` for executables (`umu-run`, `gamemoderun`, `mangohud`).
    pub path_dirs: Vec<PathBuf>,
    /// Explicit fallback executable paths checked for `umu-run`.
    pub umu_candidates: Vec<PathBuf>,
    /// `Steam` `compatibilitytools.d` directories scanned for `Proton-CachyOS` / `GE-Proton`.
    pub compat_tool_dirs: Vec<PathBuf>,
    /// Kernel `NTSYNC` device node path (default: `/dev/ntsync`).
    pub dev_ntsync_path: PathBuf,
    /// Directories scanned for Vulkan layers, `DXVK-gplasync`, `vkd3d-proton`, `lsfg-vk`, and `OptiScaler`.
    pub layer_search_dirs: Vec<PathBuf>,
}

impl GamingStackProbePaths {
    /// Builds standard Arch Linux / `LottusOS` host search paths from environment variables.
    pub fn linux_defaults() -> Self {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let path_dirs = std::env::var_os("PATH")
            .map(|raw| std::env::split_paths(&raw).collect())
            .unwrap_or_default();

        let mut umu_candidates = vec![PathBuf::from("/usr/bin/umu-run")];
        let mut compat_tool_dirs = Vec::new();
        let mut layer_search_dirs = vec![
            PathBuf::from("/usr/share/vulkan/implicit_layer.d"),
            PathBuf::from("/usr/share/vulkan/explicit_layer.d"),
            PathBuf::from("/etc/vulkan/implicit_layer.d"),
            PathBuf::from("/usr/share/dxvk"),
            PathBuf::from("/usr/share/dxvk-gplasync"),
            PathBuf::from("/usr/share/vkd3d-proton"),
            PathBuf::from("/usr/share/optiscaler"),
            PathBuf::from("/usr/lib"),
            PathBuf::from("/usr/lib64"),
        ];

        if let Some(home_dir) = home {
            umu_candidates.push(home_dir.join(".local/bin/umu-run"));
            compat_tool_dirs.push(home_dir.join(".local/share/Steam/compatibilitytools.d"));
            compat_tool_dirs.push(home_dir.join(".steam/root/compatibilitytools.d"));
            layer_search_dirs.push(home_dir.join(".local/share/vulkan/implicit_layer.d"));
            layer_search_dirs.push(home_dir.join(".local/share/vulkan/explicit_layer.d"));
            layer_search_dirs.push(home_dir.join(".local/share/lottus/layers"));
            layer_search_dirs.push(home_dir.join(".local/share/optiscaler"));
        }
        compat_tool_dirs.push(PathBuf::from("/usr/share/steam/compatibilitytools.d"));

        Self {
            path_dirs,
            umu_candidates,
            compat_tool_dirs,
            dev_ntsync_path: PathBuf::from("/dev/ntsync"),
            layer_search_dirs,
        }
    }
}

/// Probes the host Gaming Stack according to the current operating system.
///
/// - On **Linux**, inspects real `PATH`, `Steam` `compatibilitytools.d`, `/dev/ntsync`, and Vulkan/layer paths.
/// - On **Windows**, returns a structured [`StackComponentStatus::WindowsDevMode`] report safely without panicking.
pub fn probe_gaming_stack() -> GamingStackReport {
    #[cfg(target_os = "linux")]
    {
        probe_gaming_stack_with_paths(&GamingStackProbePaths::linux_defaults())
    }

    #[cfg(target_os = "windows")]
    {
        probe_gaming_stack_windows_dev()
    }
}

/// Generates a clean `WindowsDevMode` report representing the Linux Gaming Stack under Windows development.
pub fn probe_gaming_stack_windows_dev() -> GamingStackReport {
    let entries: &[(&str, &str, bool)] = &[
        ("umu-run", "umu-launcher (umu-run)", false),
        ("proton-cachyos", "Proton-CachyOS", false),
        ("ge-proton", "GE-Proton", false),
        ("ntsync", "Kernel NTSYNC (/dev/ntsync)", false),
        ("dxvk-gplasync", "DXVK-gplasync", false),
        ("vkd3d-proton", "vkd3d-proton", false),
        ("lsfg-vk", "lsfg-vk (Frame Gen Vulkan)", true),
        ("optiscaler", "dlssg-open / OptiScaler", true),
        ("gamemoderun", "Feral GameMode (gamemoderun)", true),
        ("mangohud", "MangoHud (Fallback)", true),
    ];

    let components = entries
        .iter()
        .map(|(id, name, optional)| StackComponentCheck {
            id: (*id).to_owned(),
            name: (*name).to_owned(),
            status: StackComponentStatus::WindowsDevMode,
            detected_path: None,
            detail: "Ambiente Windows Dev (detecção ativa no Linux/Arch).".to_owned(),
            optional: *optional,
        })
        .collect();

    GamingStackReport {
        platform: "windows".to_owned(),
        is_windows_dev: true,
        umu_run_path: None,
        ntsync_available: false,
        proton_runtimes: Vec::new(),
        components,
    }
}

/// Runs the real Linux Gaming Stack preflight detector against explicit injectable [`GamingStackProbePaths`].
///
/// Always pure Rust (`#![forbid(unsafe_code)]`), never panics on missing directories, and works
/// identically in cross-platform unit tests on Windows and Linux.
pub fn probe_gaming_stack_with_paths(paths: &GamingStackProbePaths) -> GamingStackReport {
    let umu_run_path = find_umu_run(paths);
    let proton_runtimes = discover_proton_runtimes(&paths.compat_tool_dirs);
    let ntsync_available = paths.dev_ntsync_path.exists();

    let cachy_rt = proton_runtimes
        .iter()
        .find(|rt| rt.kind == ProtonRuntimeKind::ProtonCachyOs);
    let ge_rt = proton_runtimes
        .iter()
        .find(|rt| rt.kind == ProtonRuntimeKind::GeProton);

    let dxvk_path = find_layer_artifact(
        &paths.layer_search_dirs,
        &["dxvk-gplasync", "dxvk_gplasync", "dxvk"],
    )
    .or_else(|| {
        proton_runtimes
            .iter()
            .find_map(|rt| find_nested_dir(&rt.path, &["dxvk"]))
    });

    let vkd3d_path = find_layer_artifact(
        &paths.layer_search_dirs,
        &["vkd3d-proton", "vkd3d_proton", "libvkd3d-proton"],
    )
    .or_else(|| {
        proton_runtimes
            .iter()
            .find_map(|rt| find_nested_dir(&rt.path, &["vkd3d"]))
    });

    let lsfg_path = find_layer_artifact(
        &paths.layer_search_dirs,
        &[
            "lsfg-vk",
            "lsfg_vk",
            "vklayer_ls_frame_generation",
            "vk_layer_ls_frame_generation",
            "lsfg",
        ],
    )
    .or_else(|| find_executable_in_dirs(&paths.path_dirs, "lsfg-vk"));

    let optiscaler_path = find_layer_artifact(
        &paths.layer_search_dirs,
        &[
            "optiscaler",
            "dlssg-open",
            "dlssg_open",
            "dlssg_to_fsr3",
            "libdlssg_open",
        ],
    )
    .or_else(|| find_executable_in_dirs(&paths.path_dirs, "optiscaler"));

    let gamemode_path = find_executable_in_dirs(&paths.path_dirs, "gamemoderun");

    let mangohud_path = find_executable_in_dirs(&paths.path_dirs, "mangohud")
        .or_else(|| find_layer_artifact(&paths.layer_search_dirs, &["mangohud"]));

    let detected = DetectedArtifacts {
        umu_run: umu_run_path.clone(),
        cachy_proton: cachy_rt.map(|rt| rt.path.clone()),
        ge_proton: ge_rt.map(|rt| rt.path.clone()),
        ntsync_path: ntsync_available.then(|| paths.dev_ntsync_path.clone()),
        dxvk: dxvk_path,
        vkd3d: vkd3d_path,
        lsfg_vk: lsfg_path,
        optiscaler: optiscaler_path,
        gamemode: gamemode_path,
        mangohud: mangohud_path,
    };

    GamingStackReport {
        platform: "linux".to_owned(),
        is_windows_dev: false,
        umu_run_path,
        ntsync_available,
        proton_runtimes,
        components: build_stack_components(detected),
    }
}

struct DetectedArtifacts {
    umu_run: Option<PathBuf>,
    cachy_proton: Option<PathBuf>,
    ge_proton: Option<PathBuf>,
    ntsync_path: Option<PathBuf>,
    dxvk: Option<PathBuf>,
    vkd3d: Option<PathBuf>,
    lsfg_vk: Option<PathBuf>,
    optiscaler: Option<PathBuf>,
    gamemode: Option<PathBuf>,
    mangohud: Option<PathBuf>,
}

fn build_stack_components(found: DetectedArtifacts) -> Vec<StackComponentCheck> {
    let ntsync_ok = found.ntsync_path.is_some();
    vec![
        build_component(
            "umu-run",
            "umu-launcher (umu-run)",
            found.umu_run,
            "Launcher unificado Proton fora da Steam pronto.",
            "Instale `umu-launcher` (`pacman -S umu-launcher`).",
            false,
        ),
        build_component(
            "proton-cachyos",
            "Proton-CachyOS",
            found.cachy_proton,
            "Runtime Proton-CachyOS detectado em compatibilitytools.d.",
            "Não encontrado em compatibilitytools.d (instale `proton-cachyos`).",
            false,
        ),
        build_component(
            "ge-proton",
            "GE-Proton",
            found.ge_proton,
            "Runtime GE-Proton detectado em compatibilitytools.d.",
            "Não encontrado em compatibilitytools.d (opcional se Proton-CachyOS ativo).",
            false,
        ),
        StackComponentCheck {
            id: "ntsync".to_owned(),
            name: "Kernel NTSYNC (/dev/ntsync)".to_owned(),
            status: if ntsync_ok {
                StackComponentStatus::Ready
            } else {
                StackComponentStatus::Missing
            },
            detected_path: found.ntsync_path,
            detail: if ntsync_ok {
                "Driver NTSYNC ativo no kernel (menor latência CPU).".to_owned()
            } else {
                "/dev/ntsync ausente (fallback automático para Fsync/Esync).".to_owned()
            },
            optional: false,
        },
        build_component(
            "dxvk-gplasync",
            "DXVK-gplasync",
            found.dxvk,
            "Tradução DX9-11 -> Vulkan detectada.",
            "Artefato DXVK não encontrado nos diretórios padrão.",
            false,
        ),
        build_component(
            "vkd3d-proton",
            "vkd3d-proton",
            found.vkd3d,
            "Tradução DirectX 12 -> Vulkan detectada.",
            "Artefato vkd3d-proton não encontrado nos diretórios padrão.",
            false,
        ),
        build_component(
            "lsfg-vk",
            "lsfg-vk (Frame Gen Vulkan)",
            found.lsfg_vk,
            "Camada Vulkan lsfg-vk disponível para jogos offline.",
            "Opcional — instale `lsfg-vk` para Frame Generation Vulkan.",
            true,
        ),
        build_component(
            "optiscaler",
            "dlssg-open / OptiScaler",
            found.optiscaler,
            "Ponte de upscaling/frame-gen detectada (bloqueada em Modo Seguro Online).",
            "Opcional — instale `OptiScaler` ou `dlssg-open` para upscaling avançado.",
            true,
        ),
        build_component(
            "gamemoderun",
            "Feral GameMode (gamemoderun)",
            found.gamemode,
            "gamemoderun pronto para prioridade de processo.",
            "Opcional — instale `gamemode` se desejar prioridade extra.",
            true,
        ),
        build_component(
            "mangohud",
            "MangoHud (Fallback)",
            found.mangohud,
            "MangoHud disponível como fallback compatível do LottusFPS.",
            "Opcional — fallback HUD (LottusFPS usa layer nativa).",
            true,
        ),
    ]
}

fn build_component(
    id: &str,
    name: &str,
    detected_path: Option<PathBuf>,
    ready_detail: &str,
    missing_detail: &str,
    optional: bool,
) -> StackComponentCheck {
    let status = if detected_path.is_some() {
        StackComponentStatus::Ready
    } else {
        StackComponentStatus::Missing
    };
    let detail = if detected_path.is_some() {
        ready_detail.to_owned()
    } else {
        missing_detail.to_owned()
    };
    StackComponentCheck {
        id: id.to_owned(),
        name: name.to_owned(),
        status,
        detected_path,
        detail,
        optional,
    }
}

fn find_umu_run(paths: &GamingStackProbePaths) -> Option<PathBuf> {
    find_executable_in_dirs(&paths.path_dirs, "umu-run").or_else(|| {
        paths
            .umu_candidates
            .iter()
            .find(|candidate| candidate.is_file())
            .cloned()
    })
}

fn find_executable_in_dirs(dirs: &[PathBuf], binary_name: &str) -> Option<PathBuf> {
    dirs.iter()
        .map(|dir| dir.join(binary_name))
        .find(|candidate| candidate.is_file())
}

fn discover_proton_runtimes(compat_dirs: &[PathBuf]) -> Vec<DetectedProtonRuntime> {
    let mut found = Vec::new();
    let mut seen_paths = Vec::new();

    for dir in compat_dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(ToOwned::to_owned) else {
                continue;
            };
            let is_proton_dir = path.join("proton").is_file()
                || path.join("compatibilitytool.vdf").is_file()
                || name.to_ascii_lowercase().contains("proton");
            if !is_proton_dir || seen_paths.contains(&path) {
                continue;
            }
            seen_paths.push(path.clone());
            found.push(DetectedProtonRuntime {
                kind: ProtonRuntimeKind::classify(&name),
                name,
                path,
            });
        }
    }

    // Deterministic ordering: Proton-CachyOS -> GE-Proton -> Other, newest version string first.
    found.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| b.name.cmp(&a.name)));
    found
}

fn find_layer_artifact(dirs: &[PathBuf], needles: &[&str]) -> Option<PathBuf> {
    for dir in dirs {
        if dir.is_file() && filename_matches(dir, needles) {
            return Some(dir.clone());
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut matched: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| filename_matches(p, needles))
            .collect();
        matched.sort();
        if let Some(first) = matched.into_iter().next() {
            return Some(first);
        }
    }
    None
}

fn find_nested_dir(root: &Path, needles: &[&str]) -> Option<PathBuf> {
    let candidates = [
        root.join("files/lib64/wine"),
        root.join("files/lib/wine"),
        root.join("files/share"),
    ];
    find_layer_artifact(&candidates, needles)
}

fn filename_matches(path: &Path, needles: &[&str]) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    needles.iter().any(|needle| lower.contains(needle))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!(
            "lottus-gaming-stack-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn probe_discovers_proton_cachyos_ge_proton_ntsync_and_vulkan_layers_in_temp_root() {
        let root = unique_temp_dir("full-stack");
        let bin_dir = root.join("bin");
        let compat_dir = root.join("compatibilitytools.d");
        let layers_dir = root.join("vulkan/implicit_layer.d");
        let ntsync_file = root.join("dev/ntsync");

        fs::create_dir_all(&bin_dir).expect("bin dir");
        fs::create_dir_all(compat_dir.join("proton-cachyos-9.0-20260401")).expect("cachyos dir");
        fs::create_dir_all(compat_dir.join("GE-Proton9-27")).expect("ge dir");
        fs::create_dir_all(compat_dir.join("GE-Proton9-20")).expect("ge old dir");
        fs::create_dir_all(&layers_dir).expect("layers dir");
        fs::create_dir_all(ntsync_file.parent().expect("dev parent")).expect("dev dir");

        fs::write(bin_dir.join("umu-run"), "#!/bin/sh\n").expect("umu-run");
        fs::write(bin_dir.join("gamemoderun"), "#!/bin/sh\n").expect("gamemoderun");
        fs::write(bin_dir.join("mangohud"), "#!/bin/sh\n").expect("mangohud");
        fs::write(
            compat_dir
                .join("proton-cachyos-9.0-20260401")
                .join("proton"),
            "#!/usr/bin/env python3\n",
        )
        .expect("cachyos proton");
        fs::write(
            compat_dir
                .join("GE-Proton9-27")
                .join("compatibilitytool.vdf"),
            "\"compatibilitytools\" {}\n",
        )
        .expect("ge vdf");
        fs::write(
            compat_dir
                .join("GE-Proton9-20")
                .join("compatibilitytool.vdf"),
            "\"compatibilitytools\" {}\n",
        )
        .expect("ge old vdf");
        fs::write(&ntsync_file, "ok").expect("ntsync node");
        fs::write(layers_dir.join("dxvk-gplasync.json"), "{}").expect("dxvk");
        fs::write(layers_dir.join("vkd3d-proton.json"), "{}").expect("vkd3d");
        fs::write(layers_dir.join("VkLayer_LS_frame_generation.json"), "{}").expect("lsfg-vk");
        fs::write(layers_dir.join("OptiScaler.dll"), "stub").expect("optiscaler");

        let probe_paths = GamingStackProbePaths {
            path_dirs: vec![bin_dir.clone()],
            umu_candidates: vec![root.join("missing/umu-run")],
            compat_tool_dirs: vec![compat_dir.clone()],
            dev_ntsync_path: ntsync_file,
            layer_search_dirs: vec![layers_dir],
        };

        let report = probe_gaming_stack_with_paths(&probe_paths);
        assert!(!report.is_windows_dev);
        assert_eq!(report.umu_run_path, Some(bin_dir.join("umu-run")));
        assert!(report.ntsync_available);
        assert_eq!(report.proton_runtimes.len(), 3);
        assert_eq!(
            report.proton_runtimes[0].kind,
            ProtonRuntimeKind::ProtonCachyOs
        );
        assert_eq!(report.proton_runtimes[1].name, "GE-Proton9-27");
        assert_eq!(
            report.preferred_proton_path(GameRuntime::ProtonCachyOs),
            Some(compat_dir.join("proton-cachyos-9.0-20260401").as_path())
        );
        assert_eq!(
            report.preferred_proton_path(GameRuntime::GeProton),
            Some(compat_dir.join("GE-Proton9-27").as_path())
        );

        assert_eq!(report.missing_count(), 0);
        assert_eq!(report.ready_count(), report.components.len());
        assert!(
            report
                .component("lsfg-vk")
                .is_some_and(|c| c.status == StackComponentStatus::Ready)
        );
        assert!(
            report
                .component("optiscaler")
                .is_some_and(|c| c.status == StackComponentStatus::Ready)
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn probe_reports_missing_cleanly_on_empty_headless_root_and_windows_dev_mode() {
        let root = unique_temp_dir("empty-headless");
        let empty_paths = GamingStackProbePaths {
            path_dirs: vec![root.join("no-bin")],
            umu_candidates: vec![root.join("no-umu")],
            compat_tool_dirs: vec![root.join("no-compat")],
            dev_ntsync_path: root.join("no-dev/ntsync"),
            layer_search_dirs: vec![root.join("no-layers")],
        };

        let report = probe_gaming_stack_with_paths(&empty_paths);
        assert!(!report.ntsync_available);
        assert!(report.umu_run_path.is_none());
        assert_eq!(report.proton_runtimes, Vec::new());
        assert!(
            report
                .component("umu-run")
                .is_some_and(|c| c.status == StackComponentStatus::Missing)
        );
        assert!(
            report
                .component("ntsync")
                .is_some_and(|c| c.status == StackComponentStatus::Missing)
        );

        let win_report = probe_gaming_stack_windows_dev();
        assert!(win_report.is_windows_dev);
        assert!(
            win_report
                .components
                .iter()
                .all(|c| c.status == StackComponentStatus::WindowsDevMode)
        );

        let _ = fs::remove_dir_all(&root);
    }
}
