<div align="center">

<img src="packaging/boot/plymouth/lottus/logo.png" alt="LottusOS 1.0 Obsidian Logo" width="128" />

# LottusOS 1.0 Obsidian

### Distribuição Linux Brasileira focada em Gaming de Alta Performance e Uso Diário

*Minimalismo **macOS Big Sur Roxo** (*Purple Obsidian*) sobre **Arch Linux + `[cachyos]`**, **KDE Plasma 6 Wayland**, **Dual Kernel + NVIDIA Open DKMS**, **Post-Install Hardware Tuning** automático, instalador **Calamares Btrfs** com rollback instantâneo, apps nativos em **Safe Rust + Qt 6/QML**, **Fastfetch oficial** e a pilha **Lottus Gaming Pro** — estabilidade acima de tudo, zero bloat e zero placebo.*

<br />

[![Feito no Brasil](https://img.shields.io/badge/Feito%20no%20Brasil-🇧🇷-0B0714?style=for-the-badge&labelColor=8B5CF6)](https://github.com/cayotten-max/lottus-os)
[![Base Arch + CachyOS](https://img.shields.io/badge/Base-Arch%20Linux%20%2B%20%5Bcachyos%5D-0B0714?style=for-the-badge&logo=archlinux&logoColor=white&labelColor=8B5CF6)](iso/profile/pacman.conf)
[![KDE Plasma 6](https://img.shields.io/badge/Desktop-KDE%20Plasma%206%20Wayland-0B0714?style=for-the-badge&logo=kde&logoColor=white&labelColor=7C3AED)](packaging/plasma/)
[![Rust + Qt 6/QML](https://img.shields.io/badge/Stack-Safe%20Rust%20%2B%20Qt%206%2FQML-0B0714?style=for-the-badge&logo=rust&logoColor=white&labelColor=6D28D9)](Cargo.toml)
[![Dual Kernel + NVIDIA](https://img.shields.io/badge/Kernel-CachyOS%20%2B%20LTS%20%2B%20NVIDIA%20DKMS-0B0714?style=for-the-badge&logo=nvidia&logoColor=white&labelColor=5B21B6)](iso/profile/packages.x86_64)
[![CI Multiplataforma](https://img.shields.io/github/actions/workflow/status/cayotten-max/lottus-os/ci.yml?branch=master&style=for-the-badge&label=CI&color=8B5CF6&labelColor=0B0714)](https://github.com/cayotten-max/lottus-os/actions/workflows/ci.yml)
[![Licença](https://img.shields.io/badge/Licen%C3%A7a-MIT%20%2F%20Apache--2.0-0B0714?style=for-the-badge&labelColor=4C1D95)](Cargo.toml)

</div>

---

## Manifesto & Filosofia

O **LottusOS 1.0 Obsidian** nasceu com um objetivo direto: oferecer um sistema Linux brasileiro bonito, consistente e rápido para **jogar, assistir vídeos em 4K HDR, fazer downloads e trabalhar no dia a dia** — sem exigir horas de configuração manual e sem quebrar na próxima atualização.

### Os 4 Pilares Inegociáveis

1. **Clareza Visual Consistente (*Lottus Liquid Glass & Big Sur Purple Obsidian*):**
   - Paleta unificada **`#0B0714`** (Obsidian Base), **`#130D21`** (Surface) e **`#8B5CF6` / `#C084FC`** (Lottus Violet) com fonte **`SF Pro Rounded`** embarcada (`fc-match sans-serif => SF Pro Rounded`), temas nativos Plasma 6 **`Lottus-LiquidGlass-Obsidian`** (vidro translúcido padrão com borda especular `1px`) e **`Lottus-Obsidian-Solid`** (opaco alto contraste para notebooks/VMs) alternáveis em 1 clique (`lottus theme set` ou `lottus-welcome`).
   - **Dock flutuante + Barra superior fina 100% nativos do KDE Plasma 6** (`dodgewindows`, `lengthMode="fit"`, ícone oficial `lottus-os.svg`, Menu Global `appmenu`, relógio centralizado, Lixeira na dock e 0 dependências de Latte Dock ou plugins C++ externos no KWin).
   - **Animações fluidas estilo macOS no KWin 6** (`Lâmpada Mágica`, `Scale`, `Overview`, `Slide`, ritmo `0.8x`) + blur nativo (`KF6WindowSystem`) nos **4 apps Qt 6/QML**, mantendo **custo 0 FPS em jogos** (`AllowTearing=true`, `LatencyPolicy=Low`, `AdaptiveSync=Automatic` e *Direct Scanout*).
   - Janelas nativas **KWin / Aurorae** com botões macOS **à direita (`ButtonsOnRight=XIA`: vermelha → amarela → verde)** consistentes em Qt/Plasma (`WhiteSur-dark`), GTK3/GTK4 (`WhiteSur-Dark-purple` + `dconf`) e Firefox (`userChrome.css`), com **zero barras/semáforos duplicados**.
   - **Fastfetch oficial LottusOS** no terminal (Konsole / Bash / Zsh) com flor de lótus Unicode simétrica em degradê **Purple Obsidian** 4 tons (`#F5F3FF` → `#C084FC` → `#8B5CF6` → `#5B21B6`), ícones Nerd Font verificados (`ttf-jetbrains-mono-nerd`, zero `□`), alias `neofetch='fastfetch'` e proteção contra scripts não-interativos/IDEs.
   - **Lottus App Harmonizer (3 Camadas):** integração invisível de fábrica para Electron/Chromium Wayland, Qt 5/6, GTK 3/4/Libadwaita (`@define-color` seguros) e Flatpak (`:ro`), regras cirúrgicas nativas do KWin 6 (`kwinrulesrc`) e ajuste reversível por app em 1 clique via **`lottus harmonize`** e **`lottus-store` → Compatibilidade Visual**.
   - Boot limpo e direto ao desktop: `nowatchdog`, Plymouth 100% PNG RGBA8 (sem `Image.Text`), `ksplashrc` desativado (`Engine=none`) e `systemd-firstboot` mascarado no Live.
2. **Estabilidade Acima de Tudo:**
   - **Dual Kernel real** (`linux-cachyos` padrão para jogos + `linux-lts` pronto para recuperação) com `nvidia-open-dkms`, `ntsync` e `tcp_bbr` validados nos dois kernels e **zero serviços degradados** no `linux-lts`.
   - **Btrfs com 5 subvolumes (`noatime,compress=zstd:1`) + Snapper + `grub-btrfs`** instalados pelo Calamares para rollback imediato direto do menu GRUB, somados ao firewall **UFW** ativo de fábrica.
   - Após instalar no disco, o pós-instalação **remove 100% do `"Instalar LottusOS"` e do Calamares** do sistema final, deixando o desktop e o menu limpos.
3. **Política Anti-Placebo & Segurança (Engenharia, não Mitos):**
   O LottusOS aplica apenas otimizações mensuráveis, verificáveis e sem risco de regressão. São **estritamente proibidos** (e bloqueados automaticamente no CI):
   - **Sem `lottus-gpu-unlock` na base da distro:** mantido fora do LottusOS (em seu repositório próprio) para garantir estabilidade a cada atualização de kernel e driver NVIDIA;
   - **Proibido `mitigations=off`:** segurança de CPU nunca é sacrificada por placebo de benchmark;
   - **Proibido `ananicy-cpp` junto com `gamemode`/`scx_loader`:** elimina disputa de prioridades que causa *micro-stutter*;
   - **Proibido `vm.unprivileged_userfaultfd=1`:** preserva superfície segura do kernel;
   - **Proibido `intel_idle.max_cstate=1`, `pcie_aspm.policy=performance`, `__GL_VRR_ALLOWED=0` e `__GL_SYNC_TO_VBLANK=0` globais:** evita desperdício térmico/elétrico e preserva VRR/Direct Scanout;
   - **Proibido forçar `QT_QPA_PLATFORM=wayland` ou `GDK_BACKEND=wayland` globalmente, instalar `qt5ct`/`qt6ct`, injetar temas GTK 4 que deformam widgets, mutar `/usr/bin/`, usar `AppImageLauncher`/daemons/`binfmt_misc` ou instalar Latte Dock / plugins C++ externos no KWin:** tudo opera nativamente no Plasma 6 / KWin 6 e no espaço do usuário sem quebrar ABI nem exigir root;
   - **Sem apps duplicados:** gerenciador de arquivos, visualizador de imagens, players, monitores/HDR e overlay são nativos KDE/Linux (`Dolphin`, `Gwenview`, `Elisa`/`Strawberry`, `Haruna`/`VLC`, `KScreen`, `MangoHud`/`GOverlay`).
4. **Foco Atual em NVIDIA com Fallback Limpo para AMD/Intel:**
   - O alvo principal atual é **NVIDIA Wayland + RTX** (`nvidia-open-dkms`, `egl-wayland`, `libva-nvidia-driver` para NVDEC 4K no Firefox, Cache Global de Shaders de **10 GB** e NVAPI no `lottus-game-run`).
   - Todos os scripts e probes detectam `/sys/module/nvidia` em tempo de execução — em GPUs **AMD** ou **Intel** (ou boot `nomodeset`), o sistema aplica fallback limpo para Mesa/RADV sem injetar variáveis NVIDIA.

---

## Arquitetura & Stack Técnica

| Camada | Implementação Real no LottusOS 1.0 Obsidian |
| :--- | :--- |
| **Base & CPU Tuning** | **Arch Linux** (`[core]`, `[extra]`, `[multilib]`) + **`[cachyos]`** genérico `x86_64` no LiveBoot (universal); pós-instalação auto-detecta CPU (`znver4`, `x86-64-v4`, `x86-64-v3` ou fallback `x86-64`) e habilita os repositórios otimizados correspondentes |
| **Dual Kernel** | **`linux-cachyos`** (gaming principal com `sched_ext` + `NTSYNC` + `tcp_bbr`) + **`linux-lts`** (recuperação estável), ambos com `headers`, `nvidia-open-dkms` e `initramfs` completos |
| **GPU, Wayland & Shaders** | **`nvidia-open-dkms`** + `nvidia-utils` + `lib32-nvidia-utils` + `egl-wayland` + `egl-gbm` + `libva-nvidia-driver`; **Shader Cache global de 10 GB** (`/etc/environment.d/90-lottus-nvidia-shaders.conf`); KWin 6 com `AllowTearing=true`, `AdaptiveSync=Automatic` e *Direct Scanout*; fallback limpo AMD/Intel |
| **Desktop, Áudio & Terminal** | **KDE Plasma 6 (Wayland)** + `sddm`, **`Lottus-LiquidGlass-Obsidian`** / **`Lottus-Obsidian-Solid`**, Dock flutuante + Barra superior nativas Plasma 6, animações macOS KWin 6 (`magiclamp`, `scale`, `0.8x`), `plasma5-integration`/`breeze5`/`kvantum-qt5`, GTK3 + Libadwaita `@define-color`, Flatpak (`:ro`), `kwinrulesrc`, `SF Pro Rounded`, 3 wallpapers Big Sur Purple, **PipeWire** (`min-quantum = 256`) e **Fastfetch oficial LottusOS** |
| **Instalador & Rollback** | **Calamares Btrfs** (`cachyos-calamares-next`) com 5 subvolumes (`/@`, `/@home`, `/@snapshots`, `/@log`, `/@pkg` com `noatime,compress=zstd:1`), **Snapper**, **`snap-pac`**, **`grub-btrfs`**, **UFW** e remoção completa do instalador no sistema final |
| **Core em Safe Rust** | Workspace Rust Edition 2024 com **`#![forbid(unsafe_code)]`**: `lottusd` (daemon IPC), `lottus` (CLI com `lottus gaming`, `lottus harmonize`, `lottus appbox`, `lottus theme` + **Hardware Tuning**) e `lottus-store-backend` (`argv` puro, Flathub v2, AppStream, ODRS, AUR opt-in) |
| **Apps Nativos Qt 6/QML** | Blur nativo **`KF6WindowSystem`** nos 4 apps: **`lottus-store`** (loja unificada + aba **Compatibilidade Visual**), **`lottus-appbox`** (AppImage drag-and-drop com `fuse2`, sem root), **`lottus-welcome`** (1º boot + seletor **Liquid Glass / Obsidian Solid** + card Gaming Pro) e **`lottus-update-center`** (4 camadas, snapshots e gate dual-kernel) |
| **Gaming Pro & Hardware Tuning** | **ZRAM `lz4`** (`min(ram / 2, 8192)` + `99-lottus-zram.conf`), **`scx_loader` (`scx_lavd` / fallback EEVDF)**, **`gamemode`** (zero `ananicy-cpp`), **`lottus-game-run %command%`**, `NTSYNC` seguro, `split_lock_mitigate=0`, `vm.max_map_count=1048576`, TCP **BBR**, `NOFILE` `2048:2097152`, `60-ioschedulers.rules` (`none`/`mq-deadline`/`bfq`) e perfil automático Desktop/Notebook |

---

## Lottus Gaming Pro & Hardware Tuning na Prática (Etapas 3.5 + 3.6)

### Wrapper `/usr/bin/lottus-game-run` na Steam, Heroic ou Lutris

```bash
# Modo padrão (GameMode + scx_lavd Gaming + power-profiles performance + Shader Cache 10 GB/NVAPI em NVIDIA)
lottus-game-run %command%

# Com overlay de FPS/frametime MangoHud sob demanda
LOTTUS_HUD=1 lottus-game-run %command%
```

### Controle & Diagnóstico pela CLI (`lottus gaming`) e Terminal (`fastfetch`)

```bash
# Resumo de GPU, escalonador, ZRAM LZ4, GameMode e Hardware Tuning (CPU tier, NTSYNC, Shader Cache 10 GB, I/O)
lottus gaming status
lottus --json gaming status

# Alternar modo ativo (auto, gaming, balanced)
lottus gaming mode gaming

# Lottus App Harmonizer (Camada 3 — compatibilidade visual reversível por aplicativo)
lottus harmonize list
lottus harmonize apply discord --backend wayland --scale auto --appearance purple-obsidian
lottus harmonize reset discord

# Lottus AppBox (Etapa 5.1 — instalar/gerenciar AppImages sem root)
lottus appbox inspect ~/Downloads/MeuApp.AppImage
lottus appbox install ~/Downloads/MeuApp.AppImage
lottus appbox list
lottus appbox remove meuapp

# Lottus Liquid Glass / Obsidian Solid (Etapa 6.1 — alternar vidro translúcido vs. opaco)
lottus theme status
lottus theme set liquid-glass
lottus theme set obsidian-solid

# Identidade oficial do sistema no terminal (alias `neofetch` também aponta para `fastfetch`)
fastfetch
```

---

## Implementações Concluídas (Linha do Tempo Real)

| Etapa | Marco Entregue | Principais Entregas Verificadas no Código & ISO |
| :--- | :--- | :--- |
| **Base** | **Rebase KDE Plasma 6 Wayland** (`82fe15f`) | Migração para **KDE Plasma 6 Wayland** + visual Big Sur Purple Obsidian + 3 wallpapers reais + fonte `SF Pro Rounded` com binding forte no fontconfig. |
| **Etapa 1** | **Dual Kernel & Fundação Anti-Quebra** (`3eb7ae2`) | Dual kernel **`linux-cachyos` + `linux-lts`** com `nvidia-open-dkms` compilado nos dois; limpeza dos apps GUI duplicados; fim do `ksplash` e `systemd-firstboot`; base Btrfs + Snapper + `grub-btrfs` + UFW. |
| **Etapa 2** | **`lottus-store` Unificada** (`97a6baa`) | Loja nativa em **Qt 6/QML + Safe Rust** (zero chrome duplicado, Polkit escopado, GE-Proton + Proton-CachyOS com **SHA-512**, atualizações em 4 camadas) + `cachyos-gaming-meta` e `libva-nvidia-driver`. |
| **Etapa 2.5** | **Catálogo Amplo, Desempenho & `XIA`** (`537c287`) | Flathub v2 paginado (**3.443+ apps**), `archlinux-appstream-data` (**1.427 apps**), AUR opt-in, 56 apps curados, screenshots e avaliações reais **ODRS**; `power-profiles-daemon` + `lottus-performance.service`; botões **`XIA`** à direita unificados em KWin, GTK3/4 e Firefox. |
| **Etapa 3** | **Instalável Btrfs, Welcome & Update Center** (`0822bf9` / `87b19cd`) | **Calamares Btrfs** (5 subvolumes `/@`, `/@home`, `/@snapshots`, `/@log`, `/@pkg` + hook ALPM `99-lottus-calamares-config.hook` sem conflito no `pacstrap`); **Lottus Welcome** (1º boot + `xdg-mime`); **Lottus Update Center** (4 camadas + gate dual-kernel DKMS/`mkinitcpio`); **Firefox AutoConfig** (`defaultPref` NVDEC 4K + HTTP/3 + KDE Portals). |
| **Etapa 3.5** | **Lottus Gaming Pro & Vitrine** (`955e0e9`) | **ZRAM `lz4`** (`99-lottus-zram.conf`), **`scx_loader` (`scx_lavd`)** com `ConditionPathExists=/sys/kernel/sched_ext` (fallback EEVDF no `linux-lts`), **`/usr/bin/lottus-game-run`**, CLI **`lottus gaming`** + card no `lottus-welcome`, `AGENTS.md` e `README.md`. |
| **Etapa 3.6** | **Post-Install Hardware Tuning, Limpeza do Instalador & Fastfetch** (`0afc1ad`) | Faxina completa do `gpu-unlock` fora da base; auto-detecção de CPU no pós-instalação (**`znver4` / `x86-64-v4` / `x86-64-v3` / `x86-64`**) + `/etc/lottus/hardware-tuning.env`; remoção 100% do `"Instalar LottusOS"` e do Calamares no sistema instalado; **`60-ioschedulers.rules`** (`none`/`mq-deadline`/`bfq`); `noatime,compress=zstd:1`; perfil automático Desktop (`performance`) vs. Notebook (`balanced`) + grupo `gamemode`; **`NTSYNC`** + **`tcp_bbr`** via loader seguro (zero falha no `linux-lts`); **`99-lottus-tuning.conf`** (`split_lock_mitigate=0`, `max_map_count=1048576`, `bbr`); drop-ins **`NOFILE`**; `nowatchdog`; **Shader Cache NVIDIA 10 GB**; KWin 6 VRR/Direct Scanout; **PipeWire** anti-estalo (`min-quantum=256`); **Fastfetch oficial LottusOS** + selo Hardware Tuning no Rust e `lottus-welcome`. |
| **Etapa 5** | **Lottus App Harmonizer (3 Camadas) & Upgrade do Fastfetch** (`67cbd78`) | **Camada 1:** `90-lottus-wayland-apps.conf` (`ELECTRON_OZONE_PLATFORM_HINT=auto`), pontes `plasma5-integration`/`breeze5`/`kvantum-qt5`, variáveis seguras `@define-color` Purple Obsidian em `gtk-4.0/gtk.css` e `/var/lib/flatpak/overrides/global` (`:ro`). **Camada 2:** regras cirúrgicas KWin 6 em `kwinrulesrc` (Steam, Heroic, Wine/Proton, Java/Swing). **Camada 3:** `app_harmonizer.rs` em Safe Rust (`#![forbid(unsafe_code)]`), CLI **`lottus harmonize`** (`list`/`status`/`apply`/`reset`) e aba **Compatibilidade Visual** em PT-BR no **`lottus-store`** com perfis curados e restauração em 1 clique. **Fastfetch:** nova flor de lótus Unicode simétrica em degradê 4 tons Purple Obsidian (`#F5F3FF` → `#5B21B6`) e ícones Nerd Font validados (zero `□`). |
| **Etapa 5.1** | **Lottus AppBox (AppImage Drag-and-Drop Nativo)** (`b99cba5`) | Suporte completo na ISO (`fuse2`, `squashfs-tools`, `desktop-file-utils`, clique duplo no Dolphin via `/etc/skel/.config/mimeapps.list`); core **`appbox.rs`** em Safe Rust (parser ELF + offset `SquashFS` puro, extração segura via `unsquashfs` sem executar o binário, instalação/atualização em `~/Applications/` preservando perfis do App Harmonizer e remoção 100% limpa); CLI **`lottus appbox`** (`list`/`inspect`/`install`/`remove`); app nativo Qt 6/QML **`lottus-appbox`** com `DropArea`, `FileDialog`, toggle sem-FUSE e integração direta com o App Harmonizer + atalho no `lottus-store`. |
| **Etapa 6.1** | **Lottus Liquid Glass & macOS Motion** *(Atual)* | Temas oficiais Plasma 6 **`Lottus-LiquidGlass-Obsidian`** (vidro translúcido + borda especular `1px` + blur mask arredondada) e **`Lottus-Obsidian-Solid`** (opaco alto contraste); Dock inferior flutuante (`dodgewindows`, `fit`, 6 lançadores verificados + separador + Lixeira) e barra superior fina (`28px` com ícone `lottus-os.svg`, `appmenu`, relógio central e `systemtray`) 100% nativos do Plasma 6; animações macOS nativas KWin 6 (`magiclamp`, `scale`, `overview`, `slide`, ritmo `0.8x`) preservando `AllowTearing=true`/`LatencyPolicy=Low`/`AdaptiveSync=Automatic` (*Direct Scanout* com 0 FPS de perda); blur nativo `KF6WindowSystem` nos **4 apps Qt 6/QML**; módulo Safe Rust **`theme_mode.rs`**, CLI **`lottus theme`** e seletor **Liquid Glass / Obsidian Solid** no `lottus-welcome`. |

---

## Roadmap Vivo & Evolutivo

> O roadmap do LottusOS é um **guia vivo e evolutivo**: aberto a melhorias reais de usabilidade, desempenho e acabamento, sempre sujeito à trava rígida de **estabilidade, zero bloat e zero placebo**.

- ✅ **Etapa 3.6 (Concluída):** Faxina do `gpu-unlock`, **Lottus Post-Install Hardware Tuning** (`x86-64-v3`/`v4`/`znver4` automático, `NTSYNC`, `split_lock_mitigate=0`, `max_map_count`, BBR, `NOFILE`, Shader Cache 10 GB, I/O dinâmico por disco, KWin Direct Scanout/VRR, PipeWire anti-estalo), remoção 100% do `"Instalar LottusOS"`/Calamares pós-instalação e **Fastfetch oficial LottusOS**.
- ✅ **Etapa 5 — Lottus App Harmonizer & Upgrade do Fastfetch (Concluída):** integração visual em **3 camadas** (Electron Wayland, Qt 5/6, Libadwaita `@define-color` Purple Obsidian, Flatpak `:ro`, regras KWin 6 em `kwinrulesrc` e compatibilidade por app reversível em 1 clique via `lottus harmonize` + `lottus-store`) e nova flor de lótus simétrica no Fastfetch.
- ✅ **Etapa 5.1 — Lottus AppBox (Concluída):** instalador e gerenciador drag-and-drop de `.AppImage` em Rust + Qt 6/QML (`lottus-appbox`) com `fuse2`, clique duplo no Dolphin, extração segura sem root, desinstalação limpa e integração direta com o App Harmonizer.
- ✅ **Etapa 6.1 — Lottus Liquid Glass & macOS Motion (Concluída):** temas Plasma 6 `Lottus-LiquidGlass-Obsidian` & `Lottus-Obsidian-Solid`, Dock flutuante e barra superior 100% nativas do Plasma 6, animações fluidas estilo macOS com custo 0 FPS em jogos, blur nativo `KF6WindowSystem` nos 4 apps Qt 6/QML e seletor `Liquid Glass` / `Obsidian Solid` via `lottus theme` e `lottus-welcome`.
- 📋 **Etapa 6.2 — Pente Fino & Auditoria Profunda:** varredura geral anti-bugs (código morto, scripts órfãos, erros no `journalctl`/`systemd`, permissões e dependências sobrando).
- ⏸️ **Etapa 6.3 *(antiga Etapa 4)*:** Repositório próprio **`[lottus-repo]`** assinado com GPG + `publish-repo.yml` / `release-feed.json` + rebuild mensal automatizado.
- 📋 **Etapa 6.4:** Validação em uso diário real no SSD (sistema completo instalado, rollback Btrfs via `grub-btrfs` e fallback completo no `linux-lts`).
- 📋 **Etapa 7:** Beta fechado, screenshots oficiais (Liquid Glass + Fastfetch) na vitrine e release pública consolidada do LottusOS 1.0 Obsidian.

---

## Como Testar no Ventoy & Compilar Localmente

### 1. Download via GitHub Pre-releases (ISO dividida em partes de `1800M`)

```bat
:: Windows (Prompt de Comando / CMD)
copy /b lottusos-1.0.0-x86_64.iso.part-* lottusos-1.0.0-x86_64.iso && certutil -hashfile lottusos-1.0.0-x86_64.iso SHA256
```

```bash
# Linux / macOS
cat lottusos-1.0.0-x86_64.iso.part-* > lottusos-1.0.0-x86_64.iso && sha256sum -c SHA256SUMS
```

> **Ventoy (> 4 GB):** copie `lottusos-1.0.0-x86_64.iso` para uma partição **exFAT** (padrão do Ventoy) ou **NTFS**.

### 2. Checklist Rápido Pós-Boot (Konsole)

```bash
fastfetch                                                 # Identidade oficial LottusOS Purple Obsidian
uname -r                                                  # linux-cachyos (ou linux-lts)
nvidia-smi                                                # Driver NVIDIA Open ativo
dkms status                                               # nvidia installed nos dois kernels
lottus gaming status                                      # GPU, scx_loader/EEVDF, ZRAM lz4, GameMode & Hardware Tuning
zramctl                                                   # /dev/zram0 com algoritmo lz4
ls -l /dev/ntsync                                         # NTSYNC pronto para Proton/Wine
sysctl kernel.split_lock_mitigate vm.max_map_count net.ipv4.tcp_congestion_control
systemctl --failed                                        # 0 unidades falhas (inclusive no linux-lts)
sudo ufw status                                           # Status: active
cat /proc/cmdline                                         # nowatchdog, zero mitigations=off
fc-match sans-serif                                       # SF Pro Rounded
```

### 3. Compilar & Validar Localmente via Docker (Linux / Ubuntu)

Pré-requisitos: Docker Engine nativo funcionando e **≥ 25–30 GB livres em disco**.

```bash
mkdir -p ./out
docker run -d --name lottus-iso-builder --privileged \
  -v "$(pwd):/work:ro" \
  -v "$(pwd)/out:/out" \
  archlinux:latest sleep infinity
# Execute dentro do container os gates de .github/workflows/build-iso.yml e ao final:
(cd ./out && sha256sum -c SHA256SUMS)
docker rm -f lottus-iso-builder
```

Validação rápida do workspace Rust:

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
├── AGENTS.md                          # Filosofia, política anti-placebo, roadmap vivo e fluxo Docker
├── Cargo.toml                         # Workspace Cargo v1.0.0 (Edition 2024, MIT OR Apache-2.0, #![forbid(unsafe_code)])
├── crates/                            # 12 bibliotecas Rust (lottus-core + gaming_pro/hardware_tuning, lottus-ipc, lottus-store-core, etc.)
├── apps/
│   ├── lottus-cli/                    # CLI unificada `lottus` (`status`, `gaming`, `doctor`, `ai`, ...)
│   ├── lottus-store/                  # Backend unificado `lottus-store-backend` (Store, Welcome, Update Center)
│   └── lottus-{control,files,fps,games,music,shell,ui-demo,view}/  # Referências legadas (fora da ISO padrão)
├── daemons/lottusd/                   # Daemon IPC central `lottusd`
├── assets/                            # SF-Pro-Rounded-Regular.otf + 3 wallpapers reais Big Sur Purple
├── packaging/
│   ├── boot/                          # GRUB Purple Obsidian (`nowatchdog`), Plymouth PNG RGBA8 e SDDM
│   ├── calamares/                     # Calamares Btrfs (5 subvolumes), hook ALPM e pós-install (CPU tuning + limpeza 100%)
│   ├── desktop/                       # Atalhos ativos (lottus-store, lottus-welcome, lottus-update-center, lottus-install)
│   ├── fastfetch/                     # Tema oficial Fastfetch Purple Obsidian, logo ASCII, shell guard e hook ALPM bash
│   ├── fonts/                         # 99-lottus-rounded.conf + lottus-install-sf-rounded
│   ├── pacman/                        # cachyos-mirrorlist oficial
│   ├── plasma/                        # Look-and-Feel, skel (kwinrc XIA/VRR/Tearing, powerdevilrc, gtk-3.0/4.0), dconf, Firefox AutoConfig
│   ├── store/                         # UI Qt 6/QML, catalog.json, Polkit, ícone SVG e STORE_SOURCES_MANIFEST.txt
│   ├── system/                        # 99-lottus-zram.conf, 99-lottus-tuning.conf, 60-ioschedulers.rules, 90-lottus-nvidia-shaders.conf, 10-lottus-pipewire-quantum.conf, scx_loader.toml, lottus-game-run
│   ├── system-templates/              # Templates pós-instalação: snapper-root.conf, grub-btrfs.conf e ufw-lottus-rules.sh
│   ├── systemd/                       # Units lottusd, lottus-optional-modules, lottus-performance, drop-ins NOFILE e scx_loader
│   ├── update-center/                 # UI Qt 6/QML + helper Polkit escopado
│   └── welcome/                       # UI Qt 6/QML (card Gaming Pro + selo Hardware Tuning) + autostart de 1º boot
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
- **Documentação complementar:** [AGENTS.md](AGENTS.md) · [docs/FIRST_BOOT_LIVE_USB.md](docs/FIRST_BOOT_LIVE_USB.md) · [docs/UPDATE_CENTER_ROADMAP.md](docs/UPDATE_CENTER_ROADMAP.md) · [docs/ARCHISO_BOOT.md](docs/ARCHISO_BOOT.md) · [docs/CI_GITHUB_ACTIONS.md](docs/CI_GITHUB_ACTIONS.md) · [CHANGELOG.md](CHANGELOG.md).
