//! Command-line argument definitions (`clap` derive) for the unified `lottus` binary.

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use lottus_core::GpuUnlockAction;
use lottus_ipc::{DisplayProfileArg, GamingModeArg, IpcRequest, SchedulerChoiceArg};

/// Unified `LottusOS` command-line interface (`lottus`) talking to `lottusd` over local IPC.
#[derive(Debug, Parser)]
#[command(
    name = "lottus",
    version = concat!(env!("CARGO_PKG_VERSION"), " (Obsidian)"),
    about = "CLI unificada do LottusOS 1.0 Obsidian (conversa com lottusd via IPC local).",
    long_about = "CLI oficial do LottusOS 1.0 Obsidian para inspecionar GPU RTX 3060, displays 4K HDR, sched_ext, pacotes LottusStore, planos de jogos umu-launcher, Lottus AI Hub, lottus-gpu-unlock atômico e status do daemon lottusd."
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
    /// Controle atômico opt-in do módulo `lottus-gpu-unlock` (Fase 7 — RTX 3060).
    #[command(name = "gpu-unlock")]
    GpuUnlock {
        /// Ação do módulo `lottus-gpu-unlock`.
        #[command(subcommand)]
        action: GpuUnlockCommand,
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

/// Subcommands under `lottus shell`.
#[derive(Debug, Subcommand)]
pub enum ShellCommand {
    /// Exibe o status da sessão `Wayland`, compositor alvo, monitores, HDR/165Hz e `lottus-shell`.
    Status,
}

/// Subcommands under `lottus gpu-unlock`.
#[derive(Debug, Subcommand)]
pub enum GpuUnlockCommand {
    /// Exibe o preflight de segurança e estado atual do módulo `lottus-gpu-unlock`.
    Status,
    /// Ativa o módulo `lottus-gpu-unlock` (estritamente opt-in, após passar pelo preflight).
    Enable {
        /// Simula o plano atômico sem modificar nenhum arquivo em disco.
        #[arg(long)]
        dry_run: bool,
    },
    /// Desativa o módulo `lottus-gpu-unlock` restaurando a blacklist padrão segura.
    Disable {
        /// Simula a desativação sem modificar nenhum arquivo em disco.
        #[arg(long)]
        dry_run: bool,
    },
    /// Executa rollback imediato para o perfil seguro (Gaming Puro / blacklisted).
    Rollback {
        /// Simula o rollback sem modificar nenhum arquivo em disco.
        #[arg(long)]
        dry_run: bool,
    },
}

/// Subcommands under `lottus ai`.
#[derive(Debug, Subcommand)]
pub enum AiCommand {
    /// Exibe runtimes locais de IA, telemetria de VRAM 12 GB, orçamento de modelos e estado do `gpu-unlock`.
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
            Self::Fps => IpcRequest::FpsOverlayStatus,
            Self::Kernel => IpcRequest::KernelInfo,
            Self::Shell { action } => match action {
                ShellCommand::Status => IpcRequest::ShellStatus,
            },
            Self::Doctor { .. } => IpcRequest::Doctor,
            Self::GpuUnlock { action } => match action {
                GpuUnlockCommand::Status => IpcRequest::GpuUnlockStatus,
                GpuUnlockCommand::Enable { dry_run } => IpcRequest::GpuUnlockAction {
                    action: GpuUnlockAction::Enable,
                    dry_run,
                },
                GpuUnlockCommand::Disable { dry_run } => IpcRequest::GpuUnlockAction {
                    action: GpuUnlockAction::Disable,
                    dry_run,
                },
                GpuUnlockCommand::Rollback { dry_run } => IpcRequest::GpuUnlockAction {
                    action: GpuUnlockAction::Rollback,
                    dry_run,
                },
            },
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
