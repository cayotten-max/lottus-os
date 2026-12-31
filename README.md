<div align="center">

<img src="packaging/boot/plymouth/lottus/logo.png" alt="LottusOS 1.0 Obsidian Logo" width="128" />

# LottusOS 1.0 Obsidian

### Distribuição Linux Brasileira focada em Gaming de Alta Performance e Uso Diário

*Minimalismo **macOS Big Sur Roxo** (*Purple Obsidian*) sobre **Arch Linux + `[cachyos]`**, **KDE Plasma 6 Wayland**, **Dual Kernel + NVIDIA Open DKMS**, instalador **Calamares Btrfs** com rollback instantâneo, apps nativos em **Safe Rust + Qt 6/QML** e a pilha **Lottus Gaming Pro** — estabilidade acima de tudo, zero bloat e zero placebo.*

<br />

[![Feito no Brasil](https://img.shields.io/badge/Feito%20no%20Brasil-🇧🇷-0B0714?style=for-the-badge&labelColor=8B5CF6)](https://github.com/cayotten-max/lottus-os)
[![Base Arch + CachyOS](https://img.shields.io/badge/Base-Arch%20Linux%20%2B%20%5Bcachyos%5D-0B0714?style=for-the-badge&logo=archlinux&logoColor=white&labelColor=8B5CF6)](iso/profile/pacman.conf)
[![KDE Plasma 6.8.4](https://img.shields.io/badge/Desktop-KDE%20Plasma%206%20Wayland-0B0714?style=for-the-badge&logo=kde&logoColor=white&labelColor=7C3AED)](packaging/plasma/)
[![Rust + Qt 6/QML](https://img.shields.io/badge/Stack-Safe%20Rust%20%2B%20Qt%206%2FQML-0B0714?style=for-the-badge&logo=rust&logoColor=white&labelColor=6D28D9)](Cargo.toml)
[![Dual Kernel + NVIDIA](https://img.shields.io/badge/Kernel-CachyOS%20%2B%20LTS%20%2B%20NVIDIA%20DKMS-0B0714?style=for-the-badge&logo=nvidia&logoColor=white&labelColor=5B21B6)](iso/profile/packages.x86_64)
[![CI Multiplataforma](https://img.shields.io/github/actions/workflow/status/cayotten-max/lottus-os/ci.yml?branch=master&style=for-the-badge&label=CI&color=8B5CF6&labelColor=0B0714)](https://github.com/cayotten-max/lottus-os/actions/workflows/ci.yml)
[![Licença](https://img.shields.io/badge/Licen%C3%A7a-MIT%20%2F%20Apache--2.0-0B0714?style=for-the-badge&labelColor=4C1D95)](Cargo.toml)

</div>

---

## Manifesto & Filosofia

O **LottusOS 1.0 Obsidian** nasceu com um objetivo direto: oferecer um sistema Linux brasileiro bonito, consistente e rápido para **jogar, assistir vídeos em 4K HDR, fazer downloads e trabalhar no dia a dia** — sem exigir horas de configuração manual e sem quebrar na próxima atualização.

### Os 4 Pilares Inegociáveis

1. **Clareza Visual Consistente (*Big Sur Purple Obsidian*):**
   - Paleta unificada **`#0B0714`** (Obsidian Base), **`#130D21`** (Surface) e **`#8B5CF6` / `#A855F7`** (Lottus Violet) com fonte **`SF Pro Rounded`** embarcada (`fc-match sans-serif => SF Pro Rounded`).
   - Janelas nativas **KWin / Aurorae** com botões macOS **à direita (`ButtonsOnRight=XIA`: vermelha → amarela → verde)** consistentes em Qt/Plasma (`WhiteSur-dark`), GTK3/GTK4 (`WhiteSur-Dark-purple` + `dconf`) e Firefox (`userChrome.css`), com **zero barras/semáforos duplicados**.
   - Boot limpo e direto ao desktop: Plymouth 100% PNG RGBA8 (sem `Image.Text`), `ksplashrc` desativado (`Engine=none`) e `systemd-firstboot` mascarado no Live.
2. **Estabilidade Acima de Tudo:**
   - **Dual Kernel real** (`linux-cachyos` padrão para jogos + `linux-lts` pronto para recuperação) com `nvidia-open-dkms` compilado e validado nos dois `initramfs`.
   - **Btrfs com 5 subvolumes + Snapper + `grub-btrfs`** instalados pelo Calamares para rollback imediato direto do menu GRUB, somados ao firewall **UFW** ativo de fábrica.
3. **Zero Bloat & Zero Placebo (Engenharia, não Mitos):**
   - **Nunca empilhamos daemons conflitantes:** `gamemode` é usado com `scx_loader`, e **`ananicy-cpp` é estritamente proibido** (evitando disputa de niceness/prioridades que gera *micro-stutter* em vez de ganho real).
   - **Nunca desligamos segurança de CPU:** `mitigations=off` é estritamente proibido e bloqueado no CI — manter estabilidade e segurança vale mais do que placebo de benchmark.
   - **Sem apps duplicados:** gerenciador de arquivos, visualizador de imagens, players, monitores/HDR e overlay são nativos do KDE/Linux (`Dolphin`, `Gwenview`, `Elisa`/`Strawberry`, `Haruna`/`VLC`, `KScreen`, `MangoHud`/`GOverlay`). A camada customizada existe apenas onde agrega valor real (`lottus-store`, `lottus-welcome`, `lottus-update-center`, `lottusd`, `lottus` CLI e `lottus-game-run`).
   - **`lottus-gpu-unlock` estritamente opt-in:** todas as entradas de boot passam `lottus.gpu_unlock=0` com blacklist padrão.
4. **Foco Atual em NVIDIA com Fallback Limpo para AMD/Intel:**
   - O alvo principal atual é **NVIDIA Wayland + RTX** (`nvidia-open-dkms`, `egl-wayland`, `libva-nvidia-driver` para NVDEC 4K no Firefox e flags seguras de shader cache/NVAPI no `lottus-game-run`).
   - Todos os scripts e probes detectam `/sys/module/nvidia` em tempo de execução — em GPUs **AMD** ou **Intel** (ou boot `nomodeset`), o sistema aplica fallback limpo para Mesa/RADV sem injetar variáveis NVIDIA nem degradar serviços.

---

## Arquitetura & Stack Técnica

| Camada | Implementação Real no LottusOS 1.0 Obsidian |
| :--- | :--- |
| **Base & Repositórios** | **Arch Linux** (`[core]`, `[extra]`, `[multilib]`) + **`[cachyos]`** genérico `x86_64` (compatibilidade universal na ISO; `[cachyos-v3]` opt-in pós-instalação via `lottus-enable-x86-64-v3`) |
| **Dual Kernel** | **`linux-cachyos`** (gaming principal com `sched_ext` + `NTSYNC`) + **`linux-lts`** (recuperação estável), ambos com `headers` e `initramfs` completos |
| **GPU & Vídeo 4K** | **`nvidia-open-dkms`** + `nvidia-utils` + `lib32-nvidia-utils` + `egl-wayland` + `egl-gbm` + **`libva-nvidia-driver`**; fallback limpo Mesa/Vulkan para AMD e Intel; Firefox AutoConfig reversível (`defaultPref` apenas: WebRender, NVDEC 4K, AV1, HTTP/3 e KDE Portals) |
| **Desktop & Visual** | **KDE Plasma 6 (Wayland)** + `sddm` + Look-and-Feel `org.lottus.obsidian.desktop`, `WhiteSur-kde`, `WhiteSur-Dark-purple` (GTK3/GTK4 + `dconf`), `WhiteSur-purple-dark` (ícones), `WhiteSur-cursors`, `SF Pro Rounded` e 3 wallpapers reais Big Sur Purple |
| **Instalador & Rollback** | **Calamares Btrfs** (`cachyos-calamares-next`) com 5 subvolumes (`/@`, `/@home`, `/@snapshots`, `/@log`, `/@pkg`), compressão `zstd`, hook ALPM `99-lottus-calamares-config.hook`, **Snapper**, **`snap-pac`**, **`grub-btrfs`** e **UFW** |
| **Core em Safe Rust** | Workspace Rust Edition 2024 com **`#![forbid(unsafe_code)]`**: `lottusd` (daemon IPC local), `lottus` (CLI unificada) e `lottus-store-backend` (`argv` puro, SQLite, AppStream, Flathub v2, ODRS, AUR RPC v5 opt-in) |
| **Apps Nativos Qt 6/QML** | **`lottus-store`** (loja unificada), **`lottus-welcome`** (assistente de 1º boot com reconciliação + card Gaming Pro) e **`lottus-update-center`** (atualizações em 4 camadas, snapshots pré-update, gate dual-kernel DKMS/`mkinitcpio` e saúde do sistema) |
| **Lottus Gaming Pro (Etapa 3.5)** | **ZRAM `lz4`** (`min(ram / 2, 8192)`, `vm.swappiness=100`, `vm.page-cluster=0`, watermarks otimizados), **`scx_loader` (`scx_lavd`)** com `ConditionPathExists=/sys/kernel/sched_ext` (fallback silencioso para EEVDF no `linux-lts`), **`gamemode`** (zero `ananicy-cpp`), **`lottus-game-run %command%`**, `cachyos-gaming-meta`, `steam`, `mangohud`, `goverlay`, `gamescope` e **`lottus gaming`** |

---

## Lottus Gaming Pro na Prática (Etapa 3.5)

### Wrapper `/usr/bin/lottus-game-run` na Steam, Heroic ou Lutris

Nas **Opções de Inicialização** de qualquer jogo:

```bash
# Modo padrão (GameMode + scx_lavd Gaming + power-profiles performance + shader cache/NVAPI em NVIDIA)
lottus-game-run %command%

# Com overlay de FPS/frametime MangoHud sob demanda
LOTTUS_HUD=1 lottus-game-run %command%
```

**O que o `lottus-game-run` faz automaticamente (e desfaz ao fechar o jogo):**
- Aciona `gamemoderun` (com garantia de ausência de `ananicy-cpp`);
- Detecta `/sys/module/nvidia` em runtime: em GPUs NVIDIA ativa `__GL_SHADER_DISK_CACHE=1`, `__GL_SHADER_DISK_CACHE_SKIP_CLEANUP=1`, `PROTON_ENABLE_NVAPI=1` e `DXVK_NVAPI_ALLOW_OTHER_DRIVERS=0`; em GPUs **AMD/Intel** faz fallback limpo sem injetar flags NVIDIA;
- Ativa o perfil `gaming` no `scx_loader` (`scx_lavd`) **apenas** quando `/sys/kernel/sched_ext` está presente (silencioso no `linux-lts` com EEVDF) e garante o perfil `performance` no `power-profiles-daemon`;
- Restaura o estado anterior do escalonador e do plano de energia via `trap` assim que o jogo encerra;
- Mantém `lottus.gpu_unlock=0` intacto (estritamente opt-in).

### Controle pela CLI Unificada (`lottus gaming`)

```bash
# Resumo completo de GPU, escalonador (scx_loader/EEVDF), ZRAM LZ4, GameMode e wrapper
lottus gaming status
lottus --json gaming status

# Alternar modo ativo (funciona via lottusd IPC ou standalone no terminal)
lottus gaming mode auto       # Padrão adaptativo desktop + gaming (scx_lavd Auto + performance)
lottus gaming mode gaming     # Latência mínima dedicada a jogos (scx_lavd Gaming + performance)
lottus gaming mode balanced   # Equilibrado para uso leve/bateria (scx_lavd Auto + balanced)
```

---

## Implementações Concluídas (Linha do Tempo Real)

| Etapa | Marco Entregue | Principais Entregas Verificadas no Código & ISO |
| :--- | :--- | :--- |
| **Base** | **Rebase KDE Plasma 6 Wayland** (`82fe15f`) | Migração do compositor legado `niri` para **KDE Plasma 6 Wayland** + visual Big Sur Purple Obsidian + 3 wallpapers reais + fonte `SF Pro Rounded` com binding forte no fontconfig. |
| **Etapa 1** | **Dual Kernel & Fundação Anti-Quebra** (`3eb7ae2`) | Dual kernel **`linux-cachyos` + `linux-lts`** com `nvidia-open-dkms` compilado nos dois; remoção dos 5 apps GUI Rust duplicados da sessão/dock; fim do `ksplash` e `systemd-firstboot`; base Btrfs + Snapper + `grub-btrfs` + UFW. |
| **Etapa 2** | **`lottus-store` Unificada** (`97a6baa`) | Loja nativa em **Qt 6/QML + Safe Rust** (`lottus-store-backend`, zero chrome duplicado, Polkit escopado, GE-Proton + Proton-CachyOS com verificação **SHA-512**, atualizações em 4 camadas) + `cachyos-gaming-meta`, `libva-nvidia-driver` e `pacman-contrib`. |
| **Etapa 2.5** | **Catálogo Amplo, Máximo Desempenho & `XIA`** (`537c287`) | Flathub v2 paginado (**3.443+ apps**), `archlinux-appstream-data` (**1.427 apps locais**), AUR RPC v5 opt-in, 56 apps curados, ícones em cache, galeria de screenshots e avaliações reais **ODRS**; `power-profiles-daemon` + `lottus-performance.service`; botões macOS **à direita (`XIA`)** unificados em KWin, GTK3/GTK4 (`WhiteSur-Dark-purple`) e Firefox. |
| **Etapa 3** | **Instalável Btrfs, Welcome, Update Center & Firefox NVDEC** (`0822bf9` / `87b19cd`) | **Calamares Btrfs** (`cachyos-calamares-next` com 5 subvolumes `/@`, `/@home`, `/@snapshots`, `/@log`, `/@pkg` + hook ALPM `99-lottus-calamares-config.hook` sem conflito no `pacstrap` + `lottus-calamares-postinstall`); **Lottus Welcome** (1º boot condicional com reconciliação 0/1/2 players, trava offline e `xdg-mime default`); **Lottus Update Center** (4 camadas + snapshot pré-update + gate dual-kernel DKMS/`mkinitcpio` + Pontos de Restauração); **Firefox AutoConfig** (`defaultPref` NVDEC 4K + HTTP/3 + KDE Portals). |
| **Etapa 3.5** | **Lottus Gaming Pro & Vitrine** *(Atual)* | **ZRAM `lz4`** (`min(ram / 2, 8192)` + `99-lottus-zram.conf` com `vm.swappiness=100`, `vm.page-cluster=0` e watermarks); **`scx-tools` / `scx_loader` (`scx_lavd`)** com drop-in `ConditionPathExists=/sys/kernel/sched_ext` (fallback limpo para EEVDF no `linux-lts`) + regra Polkit local; wrapper **`/usr/bin/lottus-game-run`** (`gamemoderun` sem `ananicy-cpp`, NVIDIA dinâmico + fallback AMD/Intel, `LOTTUS_HUD=1` e `trap` de restauração); CLI **`lottus gaming status/mode`** + IPC `lottusd` + card **Lottus Gaming Pro** no `lottus-welcome`; `AGENTS.md` e novo `README.md`. |

---

## Roadmap

- ✅ **Base → Etapa 3.5:** KDE Plasma 6 Wayland, Big Sur Purple Obsidian, Dual Kernel + NVIDIA Open DKMS, `lottus-store`, Calamares Btrfs, Lottus Welcome, Lottus Update Center, Firefox NVDEC AutoConfig e **Lottus Gaming Pro** (`ZRAM lz4`, `scx_loader` com fallback EEVDF, `lottus-game-run` e `lottus gaming`).
- 🔜 **Etapa 4:** Repositório próprio **`[lottus-repo]`** assinado com GPG + `publish-repo.yml` / `release-feed.json` + rebuild mensal automatizado.
- 📋 **Etapa 5:** Polimento fino de GTK/Electron/Flatpak/Firefox + testes de estresse 4K HDR, Proton, PipeWire e benchmark A/B do `lottus-gpu-unlock` opt-in.
- 📋 **Etapa 6:** Validação em uso diário contínuo, testes reais de rollback Btrfs via `grub-btrfs` e fallback completo no `linux-lts`.
- 📋 **Etapa 7:** Beta fechado e release pública consolidada do LottusOS 1.0 Obsidian.

---

## Como Testar no Ventoy & Compilar Localmente

### 1. Download via GitHub Pre-releases (ISO dividida em partes de `1800M`)

As builds publicadas no GitHub Releases são divididas em partes de `1800M` (`lottusos-1.0.0-x86_64.iso.part-*`) acompanhadas de `SHA256SUMS` (com o hash das partes e da ISO remontada):

```bat
:: Windows (Prompt de Comando / CMD)
copy /b lottusos-1.0.0-x86_64.iso.part-* lottusos-1.0.0-x86_64.iso && certutil -hashfile lottusos-1.0.0-x86_64.iso SHA256
```

```bash
# Linux / macOS
cat lottusos-1.0.0-x86_64.iso.part-* > lottusos-1.0.0-x86_64.iso && sha256sum -c SHA256SUMS
```

> **Ventoy (> 4 GB):** copie `lottusos-1.0.0-x86_64.iso` para uma partição **exFAT** (padrão do Ventoy) ou **NTFS**.

### 2. Entradas do Menu GRUB ([`iso/profile/grub/grub.cfg`](iso/profile/grub/grub.cfg))

1. **`LottusOS (CachyOS Gaming — 4K HDR / NVIDIA Wayland)`** *(padrão)*
2. **`LottusOS LTS (Recuperação / Estável)`** *(fallback automático para EEVDF se sem `sched_ext`)*
3. **`LottusOS (Debug / Verbose - sem quiet splash)`**
4. **`LottusOS (Safe Graphics / nomodeset)`**

### 3. Checklist Rápido Pós-Boot (Konsole)

```bash
uname -r                                                  # linux-cachyos (ou linux-lts)
nvidia-smi                                                # Driver NVIDIA Open ativo
dkms status                                               # nvidia installed nos dois kernels
lottus gaming status                                      # Resumo GPU, scx_loader/EEVDF, ZRAM lz4 e GameMode
zramctl                                                   # /dev/zram0 com algoritmo lz4
sudo ufw status                                           # Status: active
cat /proc/cmdline                                         # lottus.gpu_unlock=0 e zero mitigations=off
fc-match sans-serif                                       # SF Pro Rounded
```

Guia detalhado: [docs/FIRST_BOOT_LIVE_USB.md](docs/FIRST_BOOT_LIVE_USB.md).

### 4. Compilar & Validar a ISO Localmente via Docker (Linux / Ubuntu)

Pré-requisitos: Docker Engine nativo funcionando para seu usuário e **≥ 25–30 GB livres em disco**.

```bash
# 1. Criar pasta de saída local (ignorada pelo .gitignore) e subir container privilegiado Arch
mkdir -p ./out
docker run -d --name lottus-iso-builder --privileged \
  -v "$(pwd):/work:ro" \
  -v "$(pwd)/out:/out" \
  archlinux:latest sleep infinity

# 2. Executar dentro do container os passos de .github/workflows/build-iso.yml
#    (validate-only -> cargo test/clippy -> Qt 6/QML qmllint/smoke-test -> mkarchiso ->
#     Hard Boot Integrity Gate no airootfs -> gerar ./out/lottusos-1.0.0-x86_64.iso + SHA256SUMS)

# 3. Validar checksum no host e remover container temporário
(cd ./out && sha256sum -c SHA256SUMS)
docker rm -f lottus-iso-builder
```

Validação rápida do workspace Rust em qualquer máquina com toolchain instalada:

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```

---

## Estrutura do Repositório

```text
lottus-os/
├── AGENTS.md                          # Filosofia, guardrails imutáveis e fluxo Docker de build local
├── Cargo.toml                         # Workspace Cargo v1.0.0 (Edition 2024, MIT OR Apache-2.0, #![forbid(unsafe_code)])
├── crates/                            # 12 bibliotecas Rust (lottus-core + gaming_pro, lottus-ipc, lottus-store-core, etc.)
├── apps/
│   ├── lottus-cli/                    # CLI unificada `lottus` (`status`, `gaming`, `doctor`, `ai`, `gpu-unlock`, ...)
│   ├── lottus-store/                  # Backend unificado `lottus-store-backend` (Store, Welcome, Update Center)
│   └── lottus-{control,files,fps,games,music,shell,ui-demo,view}/  # Referências legadas (fora da ISO padrão)
├── daemons/lottusd/                   # Daemon IPC central `lottusd`
├── assets/                            # SF-Pro-Rounded-Regular.otf + 3 wallpapers reais Big Sur Purple
├── packaging/
│   ├── boot/                          # GRUB Purple Obsidian, Plymouth PNG RGBA8 e SDDM
│   ├── calamares/                     # Calamares Btrfs (5 subvolumes), hook ALPM 99-lottus-calamares-config.hook e pós-install
│   ├── desktop/                       # Atalhos ativos (lottus-store, lottus-welcome, lottus-update-center, lottus-install)
│   ├── fonts/                         # 99-lottus-rounded.conf + lottus-install-sf-rounded
│   ├── gpu-unlock/                    # Receita DKMS atômica opt-in + lottus-gpu-unlock-ctl
│   ├── pacman/                        # cachyos-mirrorlist oficial
│   ├── plasma/                        # Look-and-Feel, skel (kwinrc XIA, powerdevilrc, gtk-3.0/4.0), dconf, Firefox AutoConfig e temas
│   ├── store/                         # UI Qt 6/QML, catalog.json, Polkit, ícone SVG e STORE_SOURCES_MANIFEST.txt
│   ├── system/                        # 99-lottus-zram.conf, scx_loader.toml, 50-lottus-scx-loader.rules, lottus-game-run, CachyOS-Settings
│   ├── system-templates/              # Templates pós-instalação: snapper-root.conf, grub-btrfs.conf e ufw-lottus-rules.sh
│   ├── systemd/                       # Units lottusd, lottus-font-cache, lottus-pacman-init, lottus-performance e drop-in scx_loader
│   ├── update-center/                 # UI Qt 6/QML + helper Polkit escopado
│   └── welcome/                       # UI Qt 6/QML (com card Lottus Gaming Pro) + autostart condicional de 1º boot
├── iso/                               # Perfil archiso (packages.x86_64, profiledef.sh, zram-generator.conf, grub/, syslinux/)
└── .github/workflows/                 # ci.yml, build-iso.yml, build-kernel.yml, build-linux-artifacts.yml
```

---

## Créditos Open Source, Licença & Política de Documentação

### Temas & Ajustes Fixados por SHA ([`install-lottus-themes.sh`](packaging/plasma/install-lottus-themes.sh) & `packaging/system/`)

| Repositório | Commit SHA Fixado | Licença SPDX | Uso no LottusOS |
| :--- | :--- | :--- | :--- |
| `vinceliuice/WhiteSur-kde` | `cf4df59ce91004f7ea39358b1b8ff917d5c329f7` | `GPL-3.0` | Tema Plasma 6 Dark, Aurorae `WhiteSur-dark`, Kvantum e SDDM |
| `vinceliuice/WhiteSur-gtk-theme` | `d5782652d412137e26fb8ff55b55a5572e4c6995` | `MIT` | Tema GTK3/GTK4 `WhiteSur-Dark-purple` para Firefox e apps GTK |
| `vinceliuice/WhiteSur-icon-theme` | `73d8040da51a9ed74e47c7366e7e9ff437601a5c` | `GPL-3.0` | Ícones `WhiteSur-purple-dark` |
| `vinceliuice/WhiteSur-cursors` | `e190baf618ed95ee217d2fd45589bd309b37672b` | `GPL-3.0` | Cursores HiDPI `WhiteSur-cursors` |
| `luisbocanegra/plasma-panel-colorizer` | `ea9a6d0fa8f5983674f0dd65eb0c0751598c7633` | `GPL-3.0` | Plasmoid Plasma 6 de personalização de painel |
| `CachyOS/CachyOS-Settings` | `578bc742aeb54e0287d138d25ec6a59f51845ed` | `GPL-3.0` | Regras sysctl, realtime limits de áudio e udev I/O/DMA |

### Referências & Feeds da `lottus-store` ([`STORE_SOURCES_MANIFEST.txt`](packaging/store/STORE_SOURCES_MANIFEST.txt))

| Repositório | Commit SHA Auditado | Licença SPDX | Papel na `lottus-store` |
| :--- | :--- | :--- | :--- |
| `kolunmi/bazaar` | `3d347d5d0fb828a0ff6ff0c1dcd356b26ddfdd33` | `GPL-3.0` | Referência de UX/prateleiras rápidas (sem vínculo GTK4) |
| `KDE/discover` | `523cfa7eb867cea572d878f402b4ffb60319008b` | `GPL-2.0-or-later / LGPL-2.1-or-later` | Padrões nativos Qt 6 / QML / Plasma 6 Wayland |
| `CachyOS/packageinstaller` | `7cd852a57c507110d69a83ab197eaf202fda315c` | `GPL-3.0` | Curadoria Arch/CachyOS e `cachyos-gaming-meta` |
| `aarnt/octopi` | `3119d47ca6d2be05bd43803a8b1e758a2737276c` | `GPL-2.0` | Fronteira UI não-root + elevação Polkit para `pacman` |
| `DavidoTek/ProtonUp-Qt` | `c24d7d41d0e5ff480b98996603b681a064a63cd7` | `GPL-3.0` | Descoberta de `compatibilitytools.d` e fluxo de checksum |
| `Vysp3r/ProtonPlus` | `a9d92b6130655df747361ce8c1341182437920ef` | `GPL-3.0` | Organização de ferramentas de compatibilidade multi-launcher |
| `topgrade-rs/topgrade` | `f18375a52342585f7ae600aca5202d38b0bf7e95` | `GPL-3.0` | Padrão de orquestração de atualizações em camadas |
| `GloriousEggroll/proton-ge-custom` | `3201fec565fac9403f9980b140e60afcc4dffa2f` | `BSD-3-Clause / Valve Proton` | Feed oficial **GE-Proton** (`.tar.gz` + `.sha512sum`) |
| `CachyOS/proton-cachyos` | `5aff08ddfe4acbe85e1be58e5d2cc42d3f4d0944` | `BSD-3-Clause / Valve Proton` | Feed oficial **Proton-CachyOS** (`.tar.xz` + `.sha512sum`) |

- **Licença:** código-fonte do workspace Rust e scripts próprios do LottusOS em [`Cargo.toml`](Cargo.toml) sob **`MIT OR Apache-2.0`**; temas, ícones e referências upstream seguem suas licenças SPDX originais.
- **Política de `README.md` vivo:** toda alteração em pacotes, configs de sistema/desktop, serviços ou nova ISO deve manter este `README.md` sincronizado com fatos reais verificados.
- **Documentação complementar:** [AGENTS.md](AGENTS.md) · [docs/FIRST_BOOT_LIVE_USB.md](docs/FIRST_BOOT_LIVE_USB.md) · [docs/UPDATE_CENTER_ROADMAP.md](docs/UPDATE_CENTER_ROADMAP.md) · [docs/ARCHISO_BOOT.md](docs/ARCHISO_BOOT.md) · [docs/GPU_UNLOCK_ATOMIC.md](docs/GPU_UNLOCK_ATOMIC.md) · [docs/CI_GITHUB_ACTIONS.md](docs/CI_GITHUB_ACTIONS.md) · [CHANGELOG.md](CHANGELOG.md).
