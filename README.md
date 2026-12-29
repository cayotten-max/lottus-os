# LottusOS 1.0 — *Obsidian*

**Sistema operacional desktop moderno construído em Rust (`#![forbid(unsafe_code)]`) para fluidez nativa a 165Hz (6,06 ms por frame), Wayland 4K HDR em 2 monitores, Gaming de baixa latência e IA Local na NVIDIA RTX 3060 12 GB + Intel Xeon (`x86-64-v3`).**

---

## Visão Geral

O **LottusOS 1.0 Obsidian** combina uma base **Arch Linux** enxuta com um ecossistema completo de **10 aplicativos e serviços nativos 100% em Rust** (`iced` + `wgpu` + `tokio`), desenhados sob estética **Big Sur Purple / Purple Obsidian** (`#0F0B1A`, `#18122B`, `#9D4EDD`, `#C77DFF`) com física de molas sincronizada a **165Hz** e economia estrita de GPU (**`GPU Idle — 0% redraw`** quando em repouso).

### Pilares Arquiteturais

- **100% Safe Rust (`#![forbid(unsafe_code)]`):** todos os 23 pacotes do workspace Cargo proíbem blocos `unsafe`, são auditados com `clippy::pedantic -D warnings` e `rustdoc -D warnings`, e mantêm isolamento limpo `#[cfg(target_os = "windows")]` (ambiente Windows Dev) vs `#[cfg(target_os = "linux")]` (produção Arch Linux).
- **Motor Gráfico & Física 165Hz (`lottus-ui-kit` + `lottus-motion`):** orçamento rigoroso de **6,06 ms**, alternância animada entre **Purple Obsidian (Dark)** e **Lotus Mist (Light)**, 4 wallpapers vetoriais autorais 4K SVG e zero trabalho de I/O na thread de UI.
- **Wayland 4K HDR + 2 Monitores (`lottus-shell`):** sessão Wayland NVIDIA (`nvidia-open-dkms`, Early KMS `nvidia_drm.modeset=1`, `ENABLE_HDR_WSI=1`, Explicit Sync, Direct Scanout), escalas fracionárias independentes por monitor, Dock magnética 165Hz, Spotlight XDG `.desktop` e boot silencioso Plymouth/GRUB **Purple Obsidian**.
- **Kernel `linux-lottus` (`x86-64-v3`):** `1000Hz`, `PREEMPT_DYNAMIC`, `sched_ext` (`scx_lavd` / `scx_rusty`), `BORE`, `NTSYNC` (`/dev/ntsync`), `ZRAM zstd` e `TCP BBR` — 100% desacoplado de módulos experimentais.
- **Gaming Stack & Modo Seguro Online (`LottusGame Center` + `LottusFPS`):** integração nativa com `umu-launcher`, `Proton-CachyOS`, `GE-Proton`, `DXVK-gplasync`, `vkd3d-proton`, `lsfg-vk`, `dlssg-open` e `OptiScaler`, com trava real **Anti-Cheat Safe** que remove `LD_PRELOAD` e bloqueia injetores invasivos em jogos online.
- **Lottus AI Hub & `lottus-gpu-unlock` Atômico:** descoberta automática de **Ollama**, **ComfyUI** e **llama.cpp**, orçamento inteligente dos **12 GB de VRAM da RTX 3060**, **Benchmark FP16** com histórico comparativo A/B (`Baseline` vs `Unlocked`) e módulo DKMS **`lottus-gpu-unlock` estritamente opt-in** (desativado por padrão com rollback instantâneo e trava de emergência `lottus.gpu_unlock=0` no GRUB).

---

## Os 10 Binários Oficiais do LottusOS 1.0

| Binário | Pacote Cargo | Função Principal |
| :--- | :--- | :--- |
| **`lottusd`** | `daemons/lottusd` | Daemon central do sistema com IPC NDJSON (`Named Pipe` no Windows / `Unix Socket` `/run/lottus/lottusd.sock` no Linux) |
| **`lottus`** | `apps/lottus-cli` | CLI unificada (`status`, `gpu`, `display`, `scheduler`, `pkg`, `game`, `fps`, `kernel`, `shell`, `gpu-unlock`, `ai`, `doctor`) com `--json` |
| **`lottus-shell`** | `apps/lottus-shell` | Desktop Shell Wayland 165Hz (Top Bar, Dock magnética, Spotlight `.desktop`, Quick Settings e palco 2 monitores 4K HDR) |
| **`lottus-files`** | `apps/lottus-files` | Gerenciador de arquivos estilo Finder Purple (Abas, Grade/Lista/Miller Columns, busca assíncrona e **QuickLook** na tecla `Espaço`) |
| **`lottus-view`** | `apps/lottus-view` | Visualizador instantâneo de fotos (`zune-image` SIMD) e GIFs/WebPs animados em VRAM com zoom/pan por mola a 165Hz |
| **`lottus-music`** | `apps/lottus-music` | Player de áudio bit-perfect (`symphonia` + `lofty` + PipeWire/ALSA + servidor D-Bus `MPRIS2` + modo Mini Player) |
| **`lottus-store`** | `apps/lottus-store` | Loja unificada SQLite com deduplicação multi-fonte (**Arch / Chaotic-AUR**, **Flathub API v2** e **AUR RPC v5**) e proteção `db.lck` |
| **`lottus-games`** | `apps/lottus-games` | Central de jogos unificada com capas **SteamGridDB**, perfis por jogo, diagnóstico do Gaming Stack e **Modo Seguro Online** |
| **`lottus-control`** | `apps/lottus-control` | Painel do sistema com telemetria real `NVML` (RTX 3060) + `sysinfo` (Xeon), 2 monitores 4K HDR, `sched_ext`, **Lottus AI Hub**, Benchmark FP16 e **GPU Unlock Atômico** |
| **`lottus-fps`** | `apps/lottus-fps` | Overlay HUD minimalista (AMOLED Black / Purple Obsidian, FPS, `1% / 0.1% Low`, gráfico de frametime 6,06 ms e manifesto Vulkan `VK_LAYER_LOTTUS_fps`) |

*(Mais o app auxiliar de laboratório visual `apps/lottus-ui-demo` para inspeção de temas e molas 165Hz).*

---

## Estrutura do Repositório

```text
lottus-os/
├── Cargo.toml                 # Workspace Cargo v1.0.0 (Edition 2024, LTO thin, #![forbid(unsafe_code)])
├── crates/
│   ├── lottus-core/           # Identidade, caminhos, traits multiplataforma, sondas Linux e gpu_unlock atômico
│   ├── lottus-motion/         # Motor físico de molas 165Hz (~6,06 ms) com detecção automática de repouso
│   ├── lottus-ui-kit/         # Design system Purple Obsidian / Lotus Mist + 4 wallpapers 4K SVG
│   ├── lottus-ipc/            # Protocolo NDJSON versionado + transporte Named Pipe / Unix Socket
│   ├── lottus-view-core/      # Decodificação SIMD + cache LRU + motor QuickLook compartilhado
│   ├── lottus-music-core/     # Engine symphonia + ring buffer + PipeWire/WASAPI + MPRIS2 D-Bus
│   ├── lottus-files-core/     # I/O assíncrono, volumes, Miller Columns e busca recursiva cancelável
│   ├── lottus-control-core/   # NVML RTX 3060, Displays HDR, sched_ext, AI Hub e Benchmark FP16
│   ├── lottus-store-core/     # Catálogo SQLite bundled, Flathub/AUR clients, deduplicação e pacman/flatpak
│   ├── lottus-games-core/     # Biblioteca SQLite, SteamGridDB, umu-launcher e Modo Seguro Online
│   ├── lottus-fps-core/       # Estatísticas 1%/0.1% Low, presets HUD e integração Wayland/Vulkan
│   └── lottus-shell-core/     # Física da Dock magnética, 2 monitores, Spotlight XDG e sessão Wayland HDR
├── apps/                      # Os 9 aplicativos nativos + lottus-ui-demo
├── daemons/lottusd/           # Daemon central do sistema
├── assets/wallpapers/         # 4 wallpapers vetoriais 4K autorais (Obsidian Lotus, Neon Petals, Violet Aurora, Crystal Lilac)
├── packaging/
│   ├── kernel/linux-lottus/   # PKGBUILD split + lottus.kconfig (x86-64-v3, 1000Hz, sched_ext, BORE, NTSYNC)
│   ├── wayland/               # lottus.desktop, lottus-session e lottus-compositor.kdl (2 outputs 4K HDR)
│   ├── boot/                  # Tema Plymouth + GRUB Purple Obsidian + greetd/SDDM
│   ├── vulkan/                # Manifesto Khronos VK_LAYER_LOTTUS_fps
│   ├── systemd/               # Units lottusd.service, lottusd-user.service e lottus-shell.service
│   └── gpu-unlock/            # Pacote DKMS atômico opt-in (lottus-gpu-unlock-dkms + lottus-gpu-unlock-ctl)
├── iso/                       # Perfil oficial archiso (lottusos-1.0.0-x86_64.iso) + scripts de staging/boot
├── .github/workflows/         # CI Arch Linux + Windows, Release Binaries, Build Kernel e Build Bootable ISO
└── docs/                      # Guias técnicos oficiais de operação e arquitetura
```

---

## Guia Rápido — Rodando no Windows Dev ou Linux

```powershell
# 1. Validar todo o workspace (157+ testes determinísticos offline)
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# 2. Subir o daemon lottusd em um terminal e consultar pela CLI unificada em outro
cargo run -p lottusd
cargo run -p lottus-cli -- --version
cargo run -p lottus-cli -- status
cargo run -p lottus-cli -- doctor
cargo run -p lottus-cli -- ai status
cargo run -p lottus-cli -- ai bench --quick
cargo run -p lottus-cli -- gpu-unlock status

# 3. Abrir qualquer aplicativo gráfico a 165Hz na sua RTX 3060
cargo run -p lottus-shell
cargo run -p lottus-control
cargo run -p lottus-games
cargo run -p lottus-store
cargo run -p lottus-files
cargo run -p lottus-music
cargo run -p lottus-view
cargo run -p lottus-fps
```

---

## Documentação Oficial (`docs/`)

- [Guia do Primeiro Boot Real via Pendrive Live USB (`Ventoy` / `Rufus DD`)](docs/FIRST_BOOT_LIVE_USB.md)
- [Arquitetura da ISO Bootável `archiso` & Tema de Boot Purple Obsidian](docs/ARCHISO_BOOT.md)
- [Kernel Customizado `linux-lottus` (`x86-64-v3`, `sched_ext`, `BORE`, `NTSYNC`)](docs/KERNEL_LINUX_LOTTUS.md)
- [Desktop Shell `lottus-shell` & Sessão Wayland NVIDIA 4K HDR em 2 Monitores](docs/LOTTUS_SHELL_WAYLAND.md)
- [Módulo `lottus-gpu-unlock` Atômico — Contrato de Segurança Opt-in & Rollback](docs/GPU_UNLOCK_ATOMIC.md)
- [Lottus AI Hub, Perfis de VRAM 12 GB & Comparativo A/B de Benchmark FP16](docs/AI_HUB_BENCHMARK.md)
- [Pipeline CI/CD Multiplataforma & Artifacts no GitHub Actions](docs/CI_GITHUB_ACTIONS.md)
- [Histórico Completo da Release `v1.0.0 — Obsidian`](CHANGELOG.md)
- [Roadmap Oficial Concluído (100.0%)](AI_ROADMAP.md)

---

## Licença

Distribuído sob dupla licença **MIT OR Apache-2.0** (componentes de kernel/DKMS em `packaging/` sob **MIT / GPL-2.0-or-later** conforme cabeçalhos SPDX).
