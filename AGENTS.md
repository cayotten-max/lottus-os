# AGENTS.md — Diretrizes, Arquitetura, Política Anti-Placebo & Roadmap Vivo do LottusOS

Este documento define as regras imutáveis, a política anti-placebo e o roadmap vivo do **LottusOS 1.0 Obsidian** (`cayotten-max/lottus-os`). Qualquer agente ou desenvolvedor atuando neste repositório deve preservar integralmente todos os guardrails abaixo.

---

## 1. Filosofia, Política Anti-Placebo & Guardrails Imutáveis

- **Base do sistema:** Arch Linux + repositório oficial **`[cachyos]`** genérico `x86_64` no LiveBoot (compatibilidade universal em qualquer PC). No sistema instalado, `lottus-calamares-postinstall` detecta a microarquitetura real da CPU via `/lib/ld-linux-x86-64.so.2 --help` + `/proc/cpuinfo` e ativa automaticamente os repositórios otimizados correspondentes (`[cachyos-znver4]`, `[cachyos-v4]` ou `[cachyos-v3]`), com fallback limpo para `[cachyos]` genérico.
- **Foco:** uso diário simples (**jogos, vídeos 4K HDR e downloads**), com **estabilidade acima de tudo**.
- **Política de `gpu-unlock` fora da base:** o `lottus-gpu-unlock` foi **removido definitivamente da base da distribuição** na Etapa 3.6 e permanece apenas em seu repositório próprio/separado para não arriscar quebras a cada atualização do kernel ou driver NVIDIA.
- **Lista Oficial de Proibições (Anti-Placebo & Segurança — Bloqueadas no CI):**
  - **Sem `lottus-gpu-unlock` na base da distro** (nem em bootloaders, nem em scripts, nem em crates/apps).
  - **Proibido `mitigations=off`** em qualquer configuração de boot (`grub.cfg`, `loopback.cfg`, `syslinux`, `/etc/default/grub` ou `lottus-calamares-postinstall`).
  - **Proibido `ananicy-cpp`** instalado ou ativado junto com `gamemode`/`scx_loader`.
  - **Proibido `vm.unprivileged_userfaultfd=1`** em qualquer sysctl.
  - **Proibido `intel_idle.max_cstate=1`**, **`pcie_aspm.policy=performance`**, **`__GL_VRR_ALLOWED=0`** e **`__GL_SYNC_TO_VBLANK=0`** globais.
  - **Proibido forçar `QT_QPA_PLATFORM=wayland` ou `GDK_BACKEND=wayland` globalmente** (quebra Wine, Java e apps legados; overrides por app ficam estritamente no espaço do usuário via **Lottus App Harmonizer**).
  - **Proibido injetar temas GTK 4 / Libadwaita pesados** que deformam geometria/padding de botões (use apenas `@define-color` seguros em `~/.config/gtk-4.0/gtk.css`).
  - **Proibido instalar `qt5ct` ou `qt6ct`** (conflitam com a integração nativa `plasma5-integration` / `kde-gtk-config` do KDE Plasma 6).
  - **Proibido modificar binários em `/usr/bin/`** para compatibilidade individual por app (somente overrides reversíveis em `~/.local/share/applications/` ou `~/.local/share/flatpak/overrides/`).
  - **Proibido `AppImageLauncher`, hooks `binfmt_misc`, daemons em segundo plano ou exigir `sudo`/root para instalar AppImages:** o **Lottus AppBox** opera 100% no espaço do usuário (`~/Applications/`, `~/.local/share/applications/`, `~/.local/share/icons/lottus-appbox/`) com extração segura via ELF + `unsquashfs` sem executar o binário antes da confirmação do usuário.
  - **Proibido Latte Dock, docks de terceiros e plugins C++ externos no KWin** (ex.: Better Blur, Rounded Corners externos): quebram foco/Wayland ou ABI a cada atualização do KWin. Todo o visual **Liquid Glass**, Dock flutuante, barra superior, animações e blur dos apps Qt 6 usam 100% recursos nativos do KDE Plasma 6 / KWin 6 / `KF6WindowSystem`.
  - **Proibido `tuned-ppd`** em conflito com `power-profiles-daemon`, e **proibido `neofetch`** (use `fastfetch`).
  - **Zero conflito de `pacstrap`:** nunca sobrescrever diretamente no `airootfs/` arquivos rastreados por pacotes `pacman` (ex.: `/etc/calamares/modules/*.conf`, `/etc/skel/.bashrc`, `/etc/systemd/system.conf`); usar sempre drop-ins `.d/`, `/etc/skel/` não rastreados ou hooks ALPM `PostTransaction`.
  - **Zero serviço degradado no `linux-lts`:** `scx_loader.service` usa `ConditionPathExists=/sys/kernel/sched_ext`, e módulos opcionais (`ntsync`, `tcp_bbr`) são carregados por `lottus-optional-modules.service` (`/usr/lib/lottus/lottus-load-optional-modules`) antes de `systemd-sysctl.service` para que `systemd-modules-load.service` nunca falhe.
- **Foco de hardware:** alvo primário atual em **NVIDIA** (Wayland + RTX + `nvidia-open-dkms` + `libva-nvidia-driver` + Shader Cache global de 10 GB), mantendo arquitetura limpa e **fallback seguro para AMD/Intel** — nada exige NVIDIA para boot ou desktop.

---

## 2. Identidade Visual & Experiência Desktop

- **Estética:** minimalismo **macOS Big Sur Roxo** + **Lottus Liquid Glass Obsidian** (`#0B0714` base, `#130D21` surface, `#8B5CF6` / `#A855F7` / `#C084FC` violet), com alternância em 1 clique entre `Lottus-LiquidGlass-Obsidian` (padrão translúcido com blur nativo KWin) e `Lottus-Obsidian-Solid` (opaco de alto contraste para notebooks/VMs) via `lottus theme set` e `lottus-welcome`.
- **Dock & Barra Superior 100% Nativos do Plasma 6 (`org.kde.plasma.desktop-layout.js`):**
  - Barra superior fina (`28px`) com lançador usando ícone oficial `lottus-os.svg` + `org.kde.plasma.appmenu` à esquerda, `digitalclock` centralizado e `systemtray` compacto à direita.
  - Dock inferior flutuante centralizada (`floating = true`, `lengthMode = "fit"`, `hiding = "dodgewindows"`) com `icontasks` fixado apenas em `.desktop`s verificados (`firefox`, `dolphin`, `konsole`, `lottus-store`, `lottus-appbox`, `systemsettings`) + `marginsseparator` + `trash`.
- **Animações Fluidas Nativas KWin 6 & Custo 0 FPS em Jogos:**
  - `magiclampEnabled=true` (`AnimationDuration=180`, `squashEnabled=false`), `scaleEnabled=true` (`fadeEnabled=false`, `glideEnabled=false`), `overviewEnabled=true`, `slideEnabled=true`, `blurEnabled=true` (`BlurStrength=8`, `NoiseStrength=1`), `contrastEnabled=true` e `kdeglobals` `AnimationDurationFactor=0.8`.
  - **KWin 6 Wayland Gaming preservado:** `AllowTearing=true`, `LatencyPolicy=Low` (*Direct Scanout* em tela cheia) e `AdaptiveSync=Automatic`.
- **Tipografia:** **`SF Pro Rounded`** embarcada (`packaging/fonts/99-lottus-rounded.conf` + `lottus-font-cache.service`); `fc-match sans-serif` deve resolver para `SF Pro Rounded`.
- **Janelas nativas KWin sem chrome duplicado & Blur Nativo nos 4 apps Qt 6/QML:**
  - Botões macOS **à direita** (`ButtonsOnLeft=` vazio, `ButtonsOnRight=XIA`: vermelha → amarela → verde) consistentes em KWin/Aurorae (`WhiteSur-dark`), GTK3/GTK4 (`WhiteSur-Dark-purple` + `dconf`: `:close,minimize,maximize`) e Firefox (`userChrome.css`).
  - **Blur nativo (`KF6WindowSystem` / `KWindowEffects::enableBlurBehind`):** aplicado nos 4 apps nativos Qt 6/QML (`lottus-store`, `lottus-welcome`, `lottus-update-center`, `lottus-appbox`) via `packaging/common/qt/LottusGlassWindow.h` com fallback opaco limpo em `obsidian-solid` e em `--smoke-test` (`QT_QPA_PLATFORM=offscreen`).
  - **Proibido** `window_traffic_lights` ou `FramelessWindowHint` nos apps nativos Qt 6/QML.
- **Identidade no Terminal (`Fastfetch` oficial — arte aprimorada na Etapa 5):**
  - `fastfetch` pré-instalado com flor de lótus Unicode simétrica em degradê **Purple Obsidian** 4 tons (`#F5F3FF` → `#C084FC` → `#8B5CF6` → `#5B21B6`, `/usr/share/lottus/fastfetch/logo.txt`), ícones Nerd Font validados em `ttf-jetbrains-mono-nerd` (zero `□`), alias `neofetch='fastfetch'` e guarda interativa (`/usr/share/lottus/shell/lottus-fastfetch.sh` + hook ALPM `98-lottus-shell-fastfetch.hook` + `/etc/skel/.zshrc`).
- **Boot limpo:** `nowatchdog` nos parâmetros de boot, `ksplashrc` (`Engine=none`), `systemd-firstboot` mascarado no Live e Plymouth 100% PNG RGBA8 (zero `Image.Text`).

---

## 3. Arquitetura & Contratos Preservados (Etapas 1 → 6.1)

- **Core em Safe Rust (`#![forbid(unsafe_code)]`, `argv` puro):**
  - Binários ativos na ISO: `lottusd`, `lottus` (`lottus gaming`, `lottus harmonize`, `lottus appbox`, `lottus theme`, resumo **Hardware Tuning**) e `lottus-store-backend`.
- **Interfaces nativas em Qt 6 / QML (não-root + Polkit escopado + `KF6WindowSystem` Liquid Glass blur):**
  - **`lottus-store`** (incluindo aba **Compatibilidade Visual / App Harmonizer** e atalho para **Lottus AppBox**), **`lottus-appbox`** (instalador/gerenciador drag-and-drop de AppImage sem root), **`lottus-welcome`** (incluindo seletor **Liquid Glass / Obsidian Solid** e card **Lottus Gaming Pro & Hardware Tuning**) e **`lottus-update-center`** (4 camadas, Snapper/`grub-btrfs`, gate dual-kernel DKMS/`mkinitcpio`).
- **Lottus AppBox — AppImage Nativo sem Root (Etapa 5.1):**
  - Pacotes base `fuse2`, `squashfs-tools` (`unsquashfs`) e `desktop-file-utils` (`update-desktop-database`); MIME padrão em `/etc/skel/.config/mimeapps.list` (`application/vnd.appimage`, `application/x-iso9660-appimage` → `lottus-appbox.desktop`).
  - Core `crates/lottus-core/src/appbox.rs` valida cabeçalho ELF e calcula offset `SquashFS` em Rust puro, extrai `.desktop` e ícone sem executar código do AppImage, instala/atualiza em `~/Applications/` (preservando perfis ativos do App Harmonizer), desinstala sem lixo órfão e integra direto ao CLI `lottus appbox` e ao app nativo Qt 6/QML `lottus-appbox`.
- **Lottus App Harmonizer em 3 Camadas (Etapa 5):**
  - **Camada 1 (Fábrica):** `/etc/environment.d/90-lottus-wayland-apps.conf` (`ELECTRON_OZONE_PLATFORM_HINT=auto`), pontes oficiais `plasma5-integration` + `breeze5` + `kvantum-qt5` + `qt5-wayland` + `kde-gtk-config` + portais KDE/GTK, variáveis seguras `@define-color` Purple Obsidian em `/etc/skel/.config/gtk-4.0/gtk.css` e bridge Flatpak somente leitura (`:ro`) em `/var/lib/flatpak/overrides/global`.
  - **Camada 2 (KWin 6 Nativo):** regras cirúrgicas em `/etc/skel/.config/kwinrulesrc` para diálogos/janelas problemáticas de Steam, Heroic, Wine/Proton e Java/Swing (zero daemons extras).
  - **Camada 3 (Por App em Safe Rust + UI):** `crates/lottus-core/src/app_harmonizer.rs`, CLI `lottus harmonize` e aba **Compatibilidade Visual** no `lottus-store`, operando exclusivamente em `~/.local/share/applications/` e `~/.local/share/flatpak/overrides/` com restauração em 1 clique.
- **Dual Kernel + `nvidia-open-dkms` + Dual `initramfs`:**
  - `linux-cachyos` (padrão) + `linux-lts` (recuperação), ambos com `nvidia-open-dkms` e `ntsync`/`tcp_bbr` validados.
- **Instalador Calamares Btrfs (`cachyos-calamares-next`) + Limpeza Pós-Install:**
  - 5 subvolumes Btrfs (`/@`, `/@home`, `/@snapshots`, `/@log`, `/@pkg`) montados com `noatime,compress=zstd:1`, aplicados via hook ALPM `99-lottus-calamares-config.hook` no LiveBoot.
  - `lottus-calamares-postinstall` molda o sistema instalado ao hardware real (`znver4`/`v4`/`v3`/`x86-64`, Desktop vs. Notebook, grupo `gamemode`, `/etc/lottus/hardware-tuning.env`), configura Snapper + `grub-btrfs` + UFW e **remove 100% dos artefatos do instalador** (`Instalar LottusOS` da Área de Trabalho e menu, `cachyos-calamares-next`, `/etc/calamares`, `/usr/share/lottus/calamares` e o hook ALPM).
- **Lottus Gaming Pro & Hardware Tuning (Etapas 3.5 + 3.6):**
  - ZRAM `lz4` (`min(ram / 2, 8192)` + `99-lottus-zram.conf`), `scx_loader` (`scx_lavd` com fallback silencioso EEVDF no `linux-lts`), `gamemode` + `/usr/bin/lottus-game-run %command%`;
  - `60-ioschedulers.rules` (`none` NVMe, `mq-deadline` SSD SATA/SCSI, `bfq` HDD);
  - `99-lottus-tuning.conf` (`kernel.split_lock_mitigate = 0`, `vm.max_map_count = 1048576`, `net.ipv4.tcp_congestion_control = bbr`);
  - Drop-ins `NOFILE` (`/etc/systemd/system.conf.d/90-lottus-limits.conf` `2048:2097152` e `user.conf.d` `1024:1048576`);
  - Cache global NVIDIA 10 GB (`/etc/environment.d/90-lottus-nvidia-shaders.conf`);
  - Piso PipeWire anti-estalo (`/etc/pipewire/pipewire.conf.d/10-lottus-quantum.conf`: `min-quantum = 256`).
- **Firefox AutoConfig reversível (`defaultPref` apenas)** + **UFW** + **Snapper**.

---

## 4. Roadmap Vivo & Evolutivo

> Este roadmap é um **guia vivo e evolutivo**: novos recursos úteis podem ser incorporados mediante aprovação, sempre respeitando a trava rígida de **estabilidade, zero bloat e zero efeito placebo**.

- ✅ **Base → Etapa 3.5:** KDE Plasma 6 Wayland, Big Sur Purple Obsidian, Dual Kernel + NVIDIA Open DKMS, `lottus-store`, Calamares Btrfs, Lottus Welcome, Lottus Update Center, Firefox NVDEC AutoConfig e Lottus Gaming Pro.
- ✅ **Etapa 3.6 (Concluída):** Faxina completa do `gpu-unlock` da base, **Lottus Post-Install Hardware Tuning** (`x86-64-v3`/`v4`/`znver4` automático, `NTSYNC` seguro, `split_lock_mitigate=0`, `max_map_count`, BBR, `NOFILE`, Shader Cache 10 GB, I/O dinâmico por disco, PipeWire anti-estalo, KWin Direct Scanout/VRR, Desktop vs. Notebook), remoção 100% do `"Instalar LottusOS"`/Calamares pós-instalação e **Fastfetch oficial LottusOS**.
- ✅ **Etapa 5 — Lottus App Harmonizer & Upgrade do Fastfetch (Concluída):** integração visual em **3 camadas** (Camada 1: Electron Wayland `ELECTRON_OZONE_PLATFORM_HINT=auto`, pontes `plasma5-integration`/`breeze5`/`kvantum-qt5`, Libadwaita `@define-color` seguros em `gtk-4.0/gtk.css` e `/var/lib/flatpak/overrides/global` `:ro`; Camada 2: regras cirúrgicas KWin 6 em `kwinrulesrc`; Camada 3: motor Safe Rust `app_harmonizer.rs` + CLI `lottus harmonize` + aba **Compatibilidade Visual** no `lottus-store` com restauração em 1 clique) e **nova arte simétrica Purple Obsidian do Fastfetch** (4 tons, zero `□`).
- ✅ **Etapa 5.1 — Lottus AppBox (Concluída):** instalador e gerenciador drag-and-drop de `.AppImage` em Safe Rust (`appbox.rs`) + app nativo Qt 6/QML (`lottus-appbox`) com `fuse2`, `squashfs-tools`, clique duplo no Dolphin (`mimeapps.list`), extração segura sem root/sem executar o binário, atualização preservando perfil do App Harmonizer e desinstalação 100% limpa.
- ✅ **Etapa 6.1 — Lottus Liquid Glass & macOS Motion (Concluída):** temas nativos Plasma 6 `Lottus-LiquidGlass-Obsidian` (padrão) e `Lottus-Obsidian-Solid` (opaco), Dock inferior flutuante (`dodgewindows`, `fit`) + barra superior fina (`28px` com `lottus-os.svg`, `appmenu`, relógio central e `systemtray`) 100% nativos do Plasma 6, animações fluidas KWin 6 (`magiclamp`, `scale`, `overview`, `slide`, `0.8x`) preservando `AllowTearing`/`AdaptiveSync`/*Direct Scanout* (0 FPS de custo), blur nativo `KF6WindowSystem` nos 4 apps Qt 6/QML e seletor `Liquid Glass` / `Obsidian Solid` em Safe Rust (`theme_mode.rs`, CLI `lottus theme`) + `lottus-welcome`.
- 📋 **Etapa 6.2 — Pente Fino & Auditoria Profunda:** varredura geral anti-bugs (código morto, scripts órfãos, erros no `journalctl`/`systemd`, permissões e dependências sobrando).
- ⏸️ **Etapa 6.3 *(antiga Etapa 4)*:** Repositório próprio **`[lottus-repo]`** assinado com GPG + `publish-repo.yml` / `release-feed.json` + rebuild mensal automatizado.
- 📋 **Etapa 6.4:** Validação em uso diário real no SSD (sistema completo instalado, rollback Btrfs via `grub-btrfs` e fallback completo no `linux-lts`).
- 📋 **Etapa 7:** Beta fechado, screenshots oficiais (Liquid Glass + Fastfetch) na vitrine e release pública consolidada do LottusOS 1.0 Obsidian.

---

## 5. Fluxo de Build e Validação Local via Docker (Fallback ao GitHub Actions)

Sempre que o GitHub Actions estiver degradado ou para validação rápida em hardware local (Docker Engine nativo + **≥ 25–30 GB livres**):

```bash
mkdir -p ./out
docker run -d --name lottus-iso-builder --privileged \
  -v "$(pwd):/work:ro" \
  -v "$(pwd)/out:/out" \
  archlinux:latest sleep infinity
```

1. **Gate 1 (`validate-only` + CI):** Rust (`fmt`, `check`, `test`, `clippy -D warnings`, `doc -D warnings`, `build --release` + `ldd`), Qt 6/QML (`qmllint`, `ldd`, `--smoke-test`), guardrails Etapas 1–3.6 (zero `gpu-unlock`, zero flags banidas, `NOFILE`, `99-lottus-tuning.conf`, `60-ioschedulers.rules`, Shader Cache 10 GB, Fastfetch JSONC + execução limpa, Calamares YAML, `pacman -Si`) e dual-kernel `nvidia-open-dkms`.
2. **Gate 2 (`full-iso` em `./out/`):** `stage-lottus-payload.sh --bin-dir /build/target/release --install-github-themes` → `mkarchiso` → Hard Boot Integrity Gate dentro do `airootfs` (`lsinitcpio` dual-kernel com `nvidia-drm`, `nowatchdog`, zero `gpu_unlock`, Calamares 14+3, `chroot /usr/bin/lottus --json gaming status`, teste de execução limpa do `fastfetch` com `config.jsonc`) → `.iso` inteira + `SHA256SUMS` em `./out/`.
3. **Limpeza:** `(cd ./out && sha256sum -c SHA256SUMS)` e `docker rm -f lottus-iso-builder`.

---

## 6. Convenções de Git & Documentação

- **Finais de linha:** estritamente **LF** (`\n`) em todos os scripts, YAML, JSONC, configs e hooks.
- **Artefatos fora do Git:** nunca versionar `./out/`, `*.iso`, `target/` ou caches temporários.
- **`README.md` vivo:** toda mudança relevante de arquitetura, pacotes, configs ou nova ISO deve manter `README.md` sincronizado com fatos reais verificados.
