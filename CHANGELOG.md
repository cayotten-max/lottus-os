# Changelog — LottusOS

Todas as entregas notáveis do projeto **LottusOS** são documentadas neste arquivo.
O projeto segue [Versionamento Semântico](https://semver.org/lang/pt-BR/).

---

## [1.0.0] — Obsidian (2026-12-28)

Primeira release oficial completa (**100.0% do Roadmap**) do **LottusOS 1.0 Obsidian**, validada ponta a ponta em **Windows Dev** e **Arch Linux (`x86_64-unknown-linux-gnu`)** via GitHub Actions, incluindo geração automatizada da imagem Live/Install bootável **`lottusos-1.0.0-x86_64.iso`**.

### Fase 1 — Fundação & Motor Gráfico 165Hz (`0% → 15%`)
- **`lottus-core`:** identidade visual **Purple Obsidian** (`#0F0B1A`, `#18122B`, `#9D4EDD`, `#C77DFF`), orçamento de frame de **165Hz (`6,06 ms`)**, caminhos multiplataforma (`LottusPaths`) e traits isoladas por SO (`#![forbid(unsafe_code)]`).
- **`lottus-ui-kit` & `apps/lottus-ui-demo`:** design system *glassmorphism* estilo Big Sur em `iced` + `wgpu`, alternância dinâmica **Purple Obsidian (Dark)** / **Lotus Mist (Light)** e 4 wallpapers vetoriais autorais 4K SVG (`Obsidian Lotus`, `Neon Petals`, `Violet Aurora`, `Crystal Lilac`).
- **`lottus-motion`:** motor físico de molas numericamente estável com preservação de inércia em interrupções e repouso automático (**`GPU Idle — 0 redraws`**).

### Fase 2 — Aplicativos Nativos Essenciais em Rust (`15% → 35%`)
- **`Lottus View` (`lottus-view-core` + `apps/lottus-view`):** decodificação SIMD (`zune-image`) + GIFs/WebPs animados em VRAM, pré-carregamento assíncrono de vizinhos e zoom/pan por mola a 165Hz.
- **`Lottus Music` (`lottus-music-core` + `apps/lottus-music`):** decodificação nativa `symphonia` (FLAC/WAV/MP3/Opus/OGG/AAC), tags/capas `lofty`, ring buffer dedicado e modo Mini Player.
- **`Lottus Files` (`lottus-files-core` + `apps/lottus-files`):** gerenciador com abas, Grade/Lista/Miller Columns, busca recursiva assíncrona cancelável e **QuickLook instantâneo na tecla `Espaço`**.
- **`Lottus Control` (`lottus-control-core` + `apps/lottus-control`):** telemetria real da **RTX 3060 12 GB** via `nvml-wrapper` (com fallback seguro) + **Intel Xeon / RAM** via `sysinfo`, layout de 2 monitores 4K HDR e controle `sched_ext`.

### Fase 3 — LottusStore, LottusGame Center, LottusFPS & IPC (`35% → 55%`)
- **`LottusStore` (`lottus-store-core` + `apps/lottus-store`):** catálogo SQLite local (`rusqlite bundled`) + buscas online reais na **Flathub API v2** e **AUR RPC v5** com deduplicação multi-fonte.
- **`LottusGame Center` (`lottus-games-core` + `apps/lottus-games`):** biblioteca SQLite unificada, cliente **SteamGridDB API v2**, perfis por jogo (`Proton-CachyOS`, `GE-Proton`, `DXVK-gplasync`, `vkd3d-proton`, `lsfg-vk`, `dlssg-open`, `OptiScaler`) e **Modo Seguro Online (Anti-Cheat Safe)**.
- **`LottusFPS` (`lottus-fps-core` + `apps/lottus-fps`):** cálculo preciso de FPS médio, `1% Low` e `0.1% Low`, gráfico de frametime em GPU e estilos AMOLED Black / Purple Obsidian.
- **`lottus-ipc`, `daemons/lottusd` & `apps/lottus-cli` (`lottus`):** protocolo NDJSON versionado sobre `Named Pipe` (Windows) e `Unix Socket` (Linux) integrando todos os subsistemas.

### Fase 4 — Pipeline Arch Linux & Backends Linux Reais (`55% → 70%`)
- **CI/CD Multiplataforma (`.github/workflows/ci.yml` & `build-linux-artifacts.yml`):** compilação, testes headless, `clippy -D warnings` e `rustdoc -D warnings` em container oficial `archlinux:base-devel` e `windows-latest`.
- **Backends Linux Reais:** parser nativo `/var/lib/pacman/local/*/desc`, proteção real `/var/lib/pacman/db.lck`, transações `pacman`/`paru`/`flatpak`, saída de áudio PipeWire/ALSA bit-perfect, servidor D-Bus **`MPRIS2`** (`zbus`), sondas `sysfs` para `sched_ext`/`BORE` e conectores DRM/Wayland, mais units `systemd`.
- **Gaming Stack Linux Real:** preflight completo (`umu-run`, `Proton-CachyOS`, `GE-Proton`, `/dev/ntsync`, `lsfg-vk`, `OptiScaler`), `LinuxGameLauncher` real com sanitização `.env_remove(...)` no Modo Seguro Online e manifesto Khronos `VK_LAYER_LOTTUS_fps`.

### Fase 5 — Kernel `linux-lottus` & `lottus-shell` Wayland 4K HDR (`70% → 82%`)
- **Kernel `linux-lottus` (`packaging/kernel/linux-lottus/` + `build-kernel.yml`):** split package `linux-lottus` + `linux-lottus-headers` com `-march=x86-64-v3`, `CONFIG_HZ_1000=y`, `CONFIG_PREEMPT_DYNAMIC=y`, `CONFIG_SCHED_CLASS_EXT=y`, `CONFIG_NTSYNC=y`, BORE ready, regras `udev`/`sysctl` e comando `lottus kernel`.
- **`lottus-shell` (`lottus-shell-core` + `apps/lottus-shell` + `packaging/wayland/`):** ambiente desktop Wayland 165Hz com Top Bar, Dock magnética, Spotlight XDG `.desktop`, Quick Settings, suporte nativo a **2 monitores + 4K HDR** e sessão `lottus-session`.

### Fase 6 — ISO Bootável `archiso` & Diagnóstico de Primeiro Boot (`82% → 90%`)
- **Tema de Boot Silencioso Purple Obsidian (`packaging/boot/`):** splash **Plymouth** 4K, tema gráfico **GRUB** (`quiet splash` + `nvidia_drm.modeset=1 nvidia_drm.fbdev=1` + modo `Safe Graphics`) e auto-login Live via `greetd`.
- **Perfil Oficial `archiso` (`iso/` + `build-iso.yml`) & `lottus doctor`:** pipeline completo `mkarchiso` em container privilegiado gerando a `.iso` híbrida UEFI/BIOS com `SHA256SUMS`, script Live `lottus-first-boot-check` e guia de gravação Live USB (`Ventoy` / `Rufus DD`).

### Fase 7 — `lottus-gpu-unlock` Atômico, Lottus AI Hub & Release 1.0 (`90% → 100%`)
- **Módulo `lottus-gpu-unlock` Atômico (`packaging/gpu-unlock/` + `lottus-core`):** pacote `lottus-gpu-unlock-dkms` desacoplado do kernel, estritamente **opt-in** (blacklist padrão + `lottus.gpu_unlock=0` no Live ISO), preflight de Secure Boot/headers/DKMS, backup atômico e rollback instantâneo (`lottus gpu-unlock status|enable|disable|rollback`).
- **Lottus AI Hub & Benchmark FP16 (`lottus-control-core` + `lottus ai` + `Lottus Control`):** descoberta off-thread de **Ollama**, **ComfyUI** e **llama.cpp**, perfis `Balanced` / `MaxVRAM` / `LowLatency`, orçamento de modelos para **12 GB de VRAM** e **Benchmark FP16** com persistência em `fp16_history.json` e comparativo A/B automático (`Baseline` vs `Unlocked`).
- **Release `v1.0.0 — Obsidian`:** unificação da versão `1.0.0` em todo o workspace, documentação definitiva, tag `v1.0.0` e ISO oficial **`lottusos-1.0.0-x86_64.iso`**.
