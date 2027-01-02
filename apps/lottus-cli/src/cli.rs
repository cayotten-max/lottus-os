//! Command-line argument definitions (`clap` derive) for the unified `lottus` binary.

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use lottus_core::{
    AppAppearanceMode, AppBoxInstallOptions, AppScaleFactor, HarmonizerProfile, RenderBackend,
    VisualThemeMode,
};
use lottus_ipc::{DisplayProfileArg, GamingModeArg, IpcRequest, SchedulerChoiceArg};

/// Unified `LottusOS` command-line interface (`lottus`) talking to `lottusd` over local IPC.
#[derive(Debug, Parser)]
#[command(
    name = "lottus",
    version = concat!(env!("CARGO_PKG_VERSION"), " (Obsidian)"),
    about = "CLI unificada do LottusOS 1.0 Obsidian (conversa com lottusd via IPC local).",
    long_about = "CLI oficial do LottusOS 1.0 Obsidian para inspecionar GPU, displays 4K HDR, sched_ext, Lottus Gaming Pro, pacotes LottusStore, planos de jogos umu-launcher, Lottus AI Hub e status do daemon lottusd."
)]
pub struct LottusCli {
    /// Emite saída estruturada em JSON válido para scripts e automação.
    #[arg(long, global = true)]
    pub json: bool,

    /// Sobrescreve o endpoint IPC (`\\.\pipe\lottusd` no Windows ou `lottusd.sock` no Linux).
    #[arg(long, global = true, value_name = "CAMINHO")]
    pub endpoint: Option<String>,

    /// Subcomando a executar.
    #[command(subcommand)]
    pub command: Command,
}

/// Top-level subcommands of `lottus`.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Resumo geral do `LottusOS` (versão, uptime, GPU, CPU/RAM e escalonador).
    Status,
    /// Telemetria detalhada da GPU (NVML Real vs Simulado, temp, VRAM, clocks, watts e fan).
    Gpu,
    /// Gerenciamento de monitores, 165Hz e perfis 4K HDR.
    Display {
        /// Ação de display.
        #[command(subcommand)]
        action: DisplayCommand,
    },
    /// Controle do escalonador de CPU (`sched_ext` / `BORE`).
    Scheduler {
        /// Ação do escalonador.
        #[command(subcommand)]
        action: SchedulerCommand,
    },
    /// Gerenciador de pacotes unificado (`LottusStore` / SQLite + `libalpm`/`libflatpak`).
    Pkg {
        /// Ação de pacotes.
        #[command(subcommand)]
        action: PkgCommand,
    },
    /// Biblioteca de jogos e gerador de plano `umu-launcher` (`LottusGame Center`).
    Game {
        /// Ação de jogos.
        #[command(subcommand)]
        action: GameCommand,
    },
    /// **Lottus Gaming Pro** (Etapa 3.5) — status e modo de desempenho (`scx_loader`, ZRAM LZ4, `GameMode`, GPU e `lottus-game-run`).
    Gaming {
        /// Ação do Lottus Gaming Pro.
        #[command(subcommand)]
        action: GamingCommand,
    },
    /// **Lottus App Harmonizer** (Etapa 5) — compatibilidade visual reversível por aplicativo (renderização, escala e aparência).
    Harmonize {
        /// Ação do Lottus App Harmonizer.
        #[command(subcommand)]
        action: HarmonizeCommand,
    },
    /// **Lottus `AppBox`** (Etapa 5.1) — instalador e gerenciador seguro de `AppImage` no espaço do usuário (sem root).
    Appbox {
        /// Ação do Lottus `AppBox`.
        #[command(subcommand)]
        action: AppBoxCommand,
    },
    /// **Lottus Liquid Glass & Obsidian Solid** (Etapa 6.1) — alterna o tema visual `Plasma` 6 e o blur nativo do `KWin`.
    Theme {
        /// Ação de tema visual.
        #[command(subcommand)]
        action: ThemeCommand,
    },
    /// Status e plano de variáveis do overlay `LottusFPS`.
    Fps,
    /// Diagnóstico do kernel (`linux-lottus`, `PREEMPT_DYNAMIC`, `sched_ext`, `BORE` e `NTSYNC`).
    Kernel,
    /// Diagnóstico da sessão `Wayland`, compositor Rust e `lottus-shell` (2 monitores + 4K HDR).
    Shell {
        /// Ação do desktop shell.
        #[command(subcommand)]
        action: ShellCommand,
    },
    /// Diagnóstico completo de hardware e sessão do Primeiro Boot Real (`lottus doctor`).
    Doctor {
        /// Salva o relatório gerado em disco (texto ou JSON se combinado com `--json`).
        #[arg(long, value_name = "CAMINHO")]
        save_report: Option<PathBuf>,
    },
    /// **Lottus AI Hub** — runtimes locais (`Ollama`, `ComfyUI`, `llama.cpp`), orçamento VRAM 12 GB e Benchmark FP16.
    Ai {
        /// Ação do Lottus AI Hub.
        #[command(subcommand)]
        action: AiCommand,
    },
    /// Controle e diagnóstico de conectividade do daemon `lottusd`.
    Daemon {
        /// Ação do daemon.
        #[command(subcommand)]
        action: DaemonCommand,
    },
}

/// Subcommands under `lottus display`.
#[derive(Debug, Subcommand)]
pub enum DisplayCommand {
    /// Lista os monitores detectados/simulados e seu estado de HDR, VRR e escala.
    List,
    /// Aplica um perfil rápido multi-monitor (`4k-hdr`, `competitive`, `dual`).
    Profile {
        /// Perfil alvo.
        #[arg(value_enum)]
        profile: CliDisplayProfile,
    },
}

/// Display preset values accepted by `lottus display profile`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliDisplayProfile {
    /// 4K HDR10 (`BT.2020 PQ`) com 280 nits SDR e escala 150%.
    #[value(name = "4k-hdr")]
    FourKHdr,
    /// 165Hz competitivo, VRR ON, HDR OFF e escala 100%.
    #[value(name = "competitive")]
    Competitive,
    /// Dual equilibrado (165Hz principal + 4K HDR secundário).
    #[value(name = "dual")]
    Dual,
}

impl From<CliDisplayProfile> for DisplayProfileArg {
    fn from(value: CliDisplayProfile) -> Self {
        match value {
            CliDisplayProfile::FourKHdr => Self::FourKHdr,
            CliDisplayProfile::Competitive => Self::Competitive,
            CliDisplayProfile::Dual => Self::Dual,
        }
    }
}

/// Subcommands under `lottus scheduler`.
#[derive(Debug, Subcommand)]
pub enum SchedulerCommand {
    /// Exibe o escalonador e perfil atualmente ativos.
    Status,
    /// Altera o escalonador ativo (`scx-lavd`, `scx-rusty`, `bore`).
    Set {
        /// Escalonador alvo.
        #[arg(value_enum)]
        engine: CliSchedulerEngine,
    },
}

/// Scheduler engines accepted by `lottus scheduler set`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliSchedulerEngine {
    /// `scx_lavd` (latência ultrabaixa 165Hz).
    #[value(name = "scx-lavd", alias = "scx_lavd")]
    ScxLavd,
    /// `scx_rusty` (escalabilidade multi-core Xeon).
    #[value(name = "scx-rusty", alias = "scx_rusty")]
    ScxRusty,
    /// `BORE` (Burst-Oriented Response Enhancer).
    #[value(name = "bore")]
    Bore,
}

impl From<CliSchedulerEngine> for SchedulerChoiceArg {
    fn from(value: CliSchedulerEngine) -> Self {
        match value {
            CliSchedulerEngine::ScxLavd => Self::ScxLavd,
            CliSchedulerEngine::ScxRusty => Self::ScxRusty,
            CliSchedulerEngine::Bore => Self::Bore,
        }
    }
}

/// Subcommands under `lottus pkg`.
#[derive(Debug, Subcommand)]
pub enum PkgCommand {
    /// Busca pacotes no catálogo local unificado da `LottusStore`.
    Search {
        /// Termo de busca.
        query: String,
    },
    /// Lista os pacotes atualmente instalados.
    List,
    /// Instala um pacote pelo ID ou nome canônico.
    Install {
        /// Identificador do pacote (ex.: `blender`, `firefox`, `obs-studio`).
        id: String,
    },
    /// Remove um pacote instalado pelo ID ou nome canônico.
    Remove {
        /// Identificador do pacote.
        id: String,
    },
}

/// Subcommands under `lottus game`.
#[derive(Debug, Subcommand)]
pub enum GameCommand {
    /// Lista todos os jogos cadastrados no `LottusGame Center`.
    List,
    /// Exibe o plano `umu-launcher` e o estado do Modo Seguro Online para um jogo.
    Plan {
        /// ID ou título do jogo (ex.: `cyberpunk-2077`, `apex-legends`).
        id: String,
    },
    /// Exibe o diagnóstico completo de saúde do Gaming Stack Linux (`umu-run`, `Proton`, `NTSYNC`, `lsfg-vk`, `OptiScaler`).
    Stack,
    /// Executa (ou simula com `--dry-run`) um jogo cadastrado via `lottusd`.
    Launch {
        /// ID ou título do jogo (ex.: `cyberpunk-2077`, `apex-legends`).
        id: String,
        /// Executa apenas simulação segura sem iniciar processo externo.
        #[arg(long)]
        dry_run: bool,
    },
}

/// Subcommands under `lottus gaming` (**Lottus Gaming Pro** — Stage 3.5).
#[derive(Debug, Subcommand)]
pub enum GamingCommand {
    /// Exibe o resumo de GPU, escalonador (`scx_loader`/EEVDF), ZRAM LZ4, `GameMode` e `lottus-game-run`.
    Status,
    /// Define o modo ativo do Lottus Gaming Pro (`auto`, `gaming`, `balanced`).
    Mode {
        /// Modo alvo.
        #[arg(value_enum)]
        mode: CliGamingMode,
    },
}

/// Modes accepted by `lottus gaming mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliGamingMode {
    /// Padrão adaptativo desktop + gaming (`scx_lavd` Auto + `performance`).
    #[value(name = "auto")]
    Auto,
    /// Latência mínima em jogos (`scx_lavd` Gaming + `performance`).
    #[value(name = "gaming")]
    Gaming,
    /// Equilibrado para uso leve/bateria (`scx_lavd` Auto + `balanced`).
    #[value(name = "balanced")]
    Balanced,
}

impl From<CliGamingMode> for GamingModeArg {
    fn from(value: CliGamingMode) -> Self {
        match value {
            CliGamingMode::Auto => Self::Auto,
            CliGamingMode::Gaming => Self::Gaming,
            CliGamingMode::Balanced => Self::Balanced,
        }
    }
}

/// Subcommands under `lottus harmonize` (**Lottus App Harmonizer** — Stage 5).
#[derive(Debug, Clone, Subcommand)]
pub enum HarmonizeCommand {
    /// Lista os aplicativos instalados (`.desktop` e `Flatpak`) e indica perfis harmonizados ou recomendados.
    List,
    /// Exibe o perfil ativo de compatibilidade visual de um aplicativo.
    Status {
        /// ID ou nome do aplicativo (ex.: `discord`, `code`, `com.discordapp.Discord`).
        app: String,
    },
    /// Aplica um perfil reversível em espaço do usuário (renderização, escala e aparência).
    Apply {
        /// ID ou nome do aplicativo.
        app: String,
        /// Modo de renderização (`auto`, `wayland`, `x11`).
        #[arg(long, value_enum, default_value_t = CliRenderBackend::Auto)]
        backend: CliRenderBackend,
        /// Escala individual (`auto`, `100`, `125`, `150`, `175`, `200`).
        #[arg(long, value_enum, default_value_t = CliAppScale::Auto)]
        scale: CliAppScale,
        /// Aparência visual (`auto`, `purple-obsidian`).
        #[arg(long, value_enum, default_value_t = CliAppAppearance::Auto)]
        appearance: CliAppAppearance,
    },
    /// Remove o override gerenciado pelo `LottusOS` e restaura o aplicativo ao padrão original.
    Reset {
        /// ID ou nome do aplicativo.
        app: String,
    },
}

/// Render backend choices accepted by `lottus harmonize apply --backend`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliRenderBackend {
    /// Padrão do sistema/aplicativo.
    #[value(name = "auto")]
    Auto,
    /// Wayland nativo (mais nítido em telas `HiDPI`/4K).
    #[value(name = "wayland")]
    Wayland,
    /// Compatibilidade X11 / `XWayland` (para apps antigos que piscam ou redimensionam mal).
    #[value(name = "x11")]
    X11,
}

impl From<CliRenderBackend> for RenderBackend {
    fn from(value: CliRenderBackend) -> Self {
        match value {
            CliRenderBackend::Auto => Self::Auto,
            CliRenderBackend::Wayland => Self::Wayland,
            CliRenderBackend::X11 => Self::X11,
        }
    }
}

/// Per-app scaling choices accepted by `lottus harmonize apply --scale`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliAppScale {
    /// Escala automática do sistema.
    #[value(name = "auto")]
    Auto,
    /// 100%.
    #[value(name = "100")]
    Scale100,
    /// 125%.
    #[value(name = "125")]
    Scale125,
    /// 150%.
    #[value(name = "150")]
    Scale150,
    /// 175%.
    #[value(name = "175")]
    Scale175,
    /// 200%.
    #[value(name = "200")]
    Scale200,
}

impl From<CliAppScale> for AppScaleFactor {
    fn from(value: CliAppScale) -> Self {
        match value {
            CliAppScale::Auto => Self::Auto,
            CliAppScale::Scale100 => Self::Scale100,
            CliAppScale::Scale125 => Self::Scale125,
            CliAppScale::Scale150 => Self::Scale150,
            CliAppScale::Scale175 => Self::Scale175,
            CliAppScale::Scale200 => Self::Scale200,
        }
    }
}

/// Appearance choices accepted by `lottus harmonize apply --appearance`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliAppAppearance {
    /// Padrão do sistema.
    #[value(name = "auto")]
    Auto,
    /// Reforça tema escuro Purple Obsidian e portais KDE.
    #[value(name = "purple-obsidian", alias = "purple_obsidian")]
    PurpleObsidian,
}

impl From<CliAppAppearance> for AppAppearanceMode {
    fn from(value: CliAppAppearance) -> Self {
        match value {
            CliAppAppearance::Auto => Self::Auto,
            CliAppAppearance::PurpleObsidian => Self::PurpleObsidian,
        }
    }
}

/// Subcommands under `lottus appbox` (**Lottus `AppBox`** — Stage 5.1).
#[derive(Debug, Clone, Subcommand)]
pub enum AppBoxCommand {
    /// Lista os `AppImage`s instalados em `~/Applications/` gerenciados pelo Lottus `AppBox`.
    List,
    /// Inspeciona cabeçalho ELF, tipo `AppImage`, metadados e ícone sem executar o binário.
    Inspect {
        /// Caminho do arquivo `.AppImage`.
        file: PathBuf,
    },
    /// Instala ou atualiza um `.AppImage` em `~/Applications/` com atalho no menu (sem root).
    Install {
        /// Caminho do arquivo `.AppImage`.
        file: PathBuf,
        /// Move o arquivo original para `~/Applications/` em vez de copiar.
        #[arg(long = "move")]
        move_file: bool,
        /// Ativa fallback `--appimage-extract-and-run` (modo compatibilidade sem FUSE).
        #[arg(long)]
        extract_and_run: bool,
    },
    /// Desinstala completamente um `AppImage` (binário, ícone, `.desktop` e override Harmonizer).
    Remove {
        /// Slug, ID `.desktop` ou nome do aplicativo instalado.
        id: String,
    },
}

/// Subcommands under `lottus theme` (Stage 6.1 — Liquid Glass vs Obsidian Solid).
#[derive(Debug, Clone, Copy, Subcommand)]
pub enum ThemeCommand {
    /// Exibe o modo visual ativo (`liquid-glass` ou `obsidian-solid`), efeitos `KWin` e segurança Gaming.
    Status,
    /// Alterna entre `liquid-glass` (vidro translúcido + blur) e `obsidian-solid` (opaco alto contraste).
    Set {
        /// Perfil visual alvo.
        #[arg(value_enum)]
        mode: CliVisualThemeMode,
    },
}

/// Visual theme modes accepted by `lottus theme set`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliVisualThemeMode {
    /// Vidro líquido translúcido (`Lottus-LiquidGlass-Obsidian`) + blur nativo do `KWin`.
    #[value(name = "liquid-glass", alias = "glass")]
    LiquidGlass,
    /// Opaco de alto contraste (`Lottus-Obsidian-Solid`) com blur desativado (ideal para notebooks/VMs).
    #[value(name = "obsidian-solid", alias = "solid")]
    ObsidianSolid,
}

impl From<CliVisualThemeMode> for VisualThemeMode {
    fn from(value: CliVisualThemeMode) -> Self {
        match value {
            CliVisualThemeMode::LiquidGlass => Self::LiquidGlass,
            CliVisualThemeMode::ObsidianSolid => Self::ObsidianSolid,
        }
    }
}

/// Subcommands under `lottus shell`.
#[derive(Debug, Subcommand)]
pub enum ShellCommand {
    /// Exibe o status da sessão `Wayland`, compositor alvo, monitores, HDR/165Hz e `lottus-shell`.
    Status,
}

/// Subcommands under `lottus ai`.
#[derive(Debug, Subcommand)]
pub enum AiCommand {
    /// Exibe runtimes locais de IA, telemetria de VRAM 12 GB e orçamento de modelos.
    Status,
    /// Executa o benchmark FP16 / Compute, grava no histórico JSON e exibe o comparativo A/B.
    Bench {
        /// Força o modo rápido determinístico (`CpuFp16Emulated`, ideal para CI e checagem instantânea).
        #[arg(long)]
        quick: bool,
    },
    /// Lista os últimos resultados salvos em `fp16_history.json` com comparativo A/B.
    History,
}

/// Subcommands under `lottus daemon`.
#[derive(Debug, Subcommand)]
pub enum DaemonCommand {
    /// Verifica se o daemon `lottusd` está ativo e respondendo ao IPC.
    Ping,
    /// Solicita o encerramento seguro (graceful shutdown) do daemon `lottusd`.
    Stop,
}

impl Command {
    /// Translates the parsed CLI command into a versioned [`IpcRequest`].
    pub fn into_ipc_request(self) -> IpcRequest {
        match self {
            Self::Status => IpcRequest::SystemStatus,
            Self::Gpu => IpcRequest::GpuTelemetry,
            Self::Display { action } => match action {
                DisplayCommand::List => IpcRequest::DisplayList,
                DisplayCommand::Profile { profile } => IpcRequest::DisplaySetProfile {
                    profile: profile.into(),
                },
            },
            Self::Scheduler { action } => match action {
                SchedulerCommand::Status => IpcRequest::SchedulerStatus,
                SchedulerCommand::Set { engine } => IpcRequest::SchedulerSet {
                    engine: engine.into(),
                },
            },
            Self::Pkg { action } => match action {
                PkgCommand::Search { query } => IpcRequest::PkgSearch { query },
                PkgCommand::List => IpcRequest::PkgListInstalled,
                PkgCommand::Install { id } => IpcRequest::PkgInstall { id },
                PkgCommand::Remove { id } => IpcRequest::PkgRemove { id },
            },
            Self::Game { action } => match action {
                GameCommand::List => IpcRequest::GameList,
                GameCommand::Plan { id } => IpcRequest::GamePlan { id },
                GameCommand::Stack => IpcRequest::GameStack,
                GameCommand::Launch { id, dry_run } => IpcRequest::GameLaunch { id, dry_run },
            },
            Self::Gaming { action } => match action {
                GamingCommand::Status => IpcRequest::GamingProStatus,
                GamingCommand::Mode { mode } => IpcRequest::GamingProSetMode { mode: mode.into() },
            },
            Self::Harmonize { action } => match action {
                HarmonizeCommand::List => IpcRequest::HarmonizeList,
                HarmonizeCommand::Status { app } => IpcRequest::HarmonizeStatus { app },
                HarmonizeCommand::Apply {
                    app,
                    backend,
                    scale,
                    appearance,
                } => IpcRequest::HarmonizeApply {
                    app,
                    profile: HarmonizerProfile {
                        backend: backend.into(),
                        scale: scale.into(),
                        appearance: appearance.into(),
                    },
                },
                HarmonizeCommand::Reset { app } => IpcRequest::HarmonizeReset { app },
            },
            Self::Appbox { action } => match action {
                AppBoxCommand::List => IpcRequest::AppBoxList,
                AppBoxCommand::Inspect { file } => IpcRequest::AppBoxInspect {
                    file: file.to_string_lossy().into_owned(),
                },
                AppBoxCommand::Install {
                    file,
                    move_file,
                    extract_and_run,
                } => IpcRequest::AppBoxInstall {
                    file: file.to_string_lossy().into_owned(),
                    options: AppBoxInstallOptions {
                        move_file,
                        extract_and_run,
                        custom_name: None,
                    },
                },
                AppBoxCommand::Remove { id } => IpcRequest::AppBoxRemove { id },
            },
            Self::Theme { action } => match action {
                ThemeCommand::Status => IpcRequest::ThemeStatus,
                ThemeCommand::Set { mode } => IpcRequest::ThemeSet { mode: mode.into() },
            },
            Self::Fps => IpcRequest::FpsOverlayStatus,
            Self::Kernel => IpcRequest::KernelInfo,
            Self::Shell { action } => match action {
                ShellCommand::Status => IpcRequest::ShellStatus,
            },
            Self::Doctor { .. } => IpcRequest::Doctor,
            Self::Ai { action } => match action {
                AiCommand::Status => IpcRequest::AiStatus,
                AiCommand::Bench { quick } => IpcRequest::AiBench { quick },
                AiCommand::History => IpcRequest::AiHistory,
            },
            Self::Daemon { action } => match action {
                DaemonCommand::Ping => IpcRequest::Ping,
                DaemonCommand::Stop => IpcRequest::DaemonStop,
            },
        }
    }
}
