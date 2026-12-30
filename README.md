<div align="center">

<img src="packaging/boot/plymouth/lottus/logo.png" alt="LottusOS Logo" width="120" />

# LottusOS 1.0 Obsidian

**Distribuição Linux baseada em Arch com KDE Plasma 6 Wayland, visual macOS Big Sur Roxo (*Purple Obsidian*), dual kernel CachyOS/LTS, gaming pronto de fábrica e loja unificada em Qt 6/QML + Rust.**

[![CI Multiplataforma](https://github.com/cayotten-max/lottus-os/actions/workflows/ci.yml/badge.svg)](https://github.com/cayotten-max/lottus-os/actions/workflows/ci.yml)
![Base Arch Linux](https://img.shields.io/badge/Base-Arch%20Linux%20%2B%20%5Bcachyos%5D-8B5CF6?style=flat-square&logo=archlinux&logoColor=white)
![KDE Plasma 6.8.4](https://img.shields.io/badge/Desktop-KDE%20Plasma%206.8.4%20(Wayland)-A855F7?style=flat-square&logo=kde&logoColor=white)
![Dual Kernel](https://img.shields.io/badge/Dual%20Kernel-CachyOS%207.3.9%20%2B%20LTS%206.18.71-6D28D9?style=flat-square&logo=linux&logoColor=white)
![Status](https://img.shields.io/badge/Status-Live%20ISO%20%E2%80%A2%20Pr%C3%A9--Etapa%203-130D21?style=flat-square&labelColor=8B5CF6)
![Licença](https://img.shields.io/badge/Licen%C3%A7a-MIT%20OR%20Apache--2.0-5B21B6?style=flat-square)

</div>

---

## 1. Visão Geral & Evolução Arquitetural

O **LottusOS 1.0 Obsidian** (*Lottus Corp — Purple Obsidian*) nasceu para ser uma distribuição diária bonita, simples de usar, otimizada para **gaming em Wayland + NVIDIA RTX**, **HDR**, **áudio PipeWire de alta qualidade** e visual consistente estilo **macOS Big Sur Roxo**.

Após testes reais em hardware (Intel Xeon + NVIDIA RTX 3060 via Ventoy), o projeto passou por um rebase arquitetural decisivo: **eliminamos a duplicação de interface** com o ambiente gráfico, adotando o **KDE Plasma 6.8.4 (Wayland)** como desktop oficial e mantendo o **Rust (`#![forbid(unsafe_code)]`)** onde ele entrega mais valor (daemon IPC, CLI de sistema, backend unificado da loja e controle atômico de GPU).

| Aspecto | Arquitetura Inicial (Legado) | Estado Atual (`97a6baa` — Etapa 2 Concluída) |
| :--- | :--- | :--- |
| **Desktop & Compositor** | `niri` + `lottus-shell` customizado (`iced`) | **KDE Plasma 6.8.4 (Wayland)** + `sddm` (autologin Live) + visual **Big Sur Purple** |
| **Apps Diários & Configurações** | 5 GUIs Rust duplicando configs/apps (`lottus-control`, `lottus-fps`, `lottus-music`, `lottus-view`, `lottus-files`) | **100% nativos do KDE/Linux** (`Dolphin`, `Gwenview`, `Elisa`, `Haruna`, Configurações do Sistema/KScreen, `MangoHud`/`GOverlay`) |
| **Loja de Aplicativos** | Protótipo `iced` com semáforos desenhados dentro da UI | **`lottus-store` unificada**: UI nativa **Qt 6 / QML** (janela nativa KWin/Aurorae) + backend Rust `/usr/bin/lottus-store-backend` + Polkit |
| **Kernels na Live ISO** | Kernel único `linux` / receita isolada `linux-lottus` | **Dual Kernel oficial**: **`linux-cachyos 7.3.9-1`** (padrão gaming) + **`linux-lts 6.18.71-2`** (recuperação) com `nvidia-open-dkms 620.85.02-1` em ambos |
| **Gaming & Runners** | Configuração manual de layers/Proton | **`cachyos-gaming-meta`** pré-instalado + gerenciador integrado de **GE-Proton** e **Proton-CachyOS** com SHA-512 |

> **Transparência sobre o momento atual:** o projeto está atualmente em estado de **Live ISO testável (Etapa 2 concluída)**. O instalador gráfico **Calamares com Btrfs/Snapper**, o assistente pós-instalação **Lottus Welcome** (seletor visual de fuso horário, perfis de apps e IA) e o **Lottus Update Center** completo integrado à 4ª camada da loja entram na **Etapa 3** (veja o [Roadmap Atual](#7-roadmap-atual) e [docs/UPDATE_CENTER_ROADMAP.md](docs/UPDATE_CENTER_ROADMAP.md)).

---

## 2. Principais Recursos (Validados no Commit `97a6baa`)

### Visual Big Sur Purple (*Purple Obsidian*)
- **Paleta oficial:** `#0B0714` (Obsidian Base), `#130D21` (Surface), `#8B5CF6` e `#A855F7` (Lottus Violet).
- **Layout KDE Plasma 6 Wayland:** barra superior fina + dock flutuante centralizado (`dodgewindows`) com botões de janela à esquerda (**`XIA`** — Fechar, Minimizar, Maximizar) e tema **KWin/Aurorae `WhiteSur-dark`** + desfoque (*blur*).
- **Pacote visual reproduzível (commits fixados em [`install-lottus-themes.sh`](packaging/plasma/install-lottus-themes.sh)):** `WhiteSur-kde`, ícones `WhiteSur-purple-dark`, cursores `WhiteSur-cursors` e `plasma-panel-colorizer`.
- **Tipografia `SF Pro Rounded`:** fonte embarcada em `assets/fonts/sf-rounded/SF-Pro-Rounded-Regular.otf`, configurada via [`99-lottus-rounded.conf`](packaging/fonts/99-lottus-rounded.conf) + `lottus-font-cache.service` + helper [`lottus-install-sf-rounded`](packaging/fonts/lottus-install-sf-rounded), validada no `airootfs` com `fc-match sans-serif => SF Pro Rounded`.
- **Boot limpo sem marca KDE:** tema **GRUB Purple Obsidian**, **Plymouth** renderizado 100% via sprites PNG RGBA8 (sem dependência de `Image.Text`/fontconfig no `initramfs`) e splash do KDE desativado (`ksplashrc` com `Engine=none`).
- **Pack de 3 wallpapers reais Big Sur Roxo** (instalados como pacotes nativos do Plasma 6):
  - **`LottusGlassyCanyon`** (padrão — `3344×1882`, `assets/wallpapers/bigsur-purple/01-lottusos-glassy-canyon.jpg`)
  - **`LottusCanion`** (`1672×941`, `assets/wallpapers/bigsur-purple/02-lottusos-canion.png`)
  - **`LottusBigSurAlt`** (`2688×1512`, `assets/wallpapers/bigsur-purple/03-lottusos-bigsur-alt.jpeg`)

### Dual Kernel & Stack NVIDIA Wayland
- **Repositório `[cachyos]` genérico `x86-64`:** compatibilidade ampla na ISO sem forçar `v3`/`v4`; script opt-in pós-instalação [`/usr/local/bin/lottus-enable-x86-64-v3`](packaging/system/lottus-enable-x86-64-v3) (`--dry-run` / `--apply`) para CPUs compatíveis.
- **Dual Kernel na ISO:** **`linux-cachyos 7.3.9-1`** (+ headers) como boot principal e **`linux-lts 6.18.71-2`** (+ headers) como fallback estável/recuperação.
- **Driver NVIDIA Wayland + Early KMS:** **`nvidia-open-dkms 620.85.02-1`** + `nvidia-utils` + `lib32-nvidia-utils` + `egl-wayland` + `egl-gbm` + **`libva-nvidia-driver 0.0.19-1`**, compilado via DKMS nos **dois kernels** (`clang`/`llvm`/`lld` + `gcc`) com `nvidia-drm` verificado dentro dos dois `initramfs` (`initramfs-linux-cachyos.img` e `initramfs-linux-lts.img`).
- **Escalonamento & Energia:** **`scx-scheds 1.1.5-1`** (serviços desabilitados por padrão até escolha explícita) e **`cpupower 7.4-1`**.

### Gaming & Mídia Prontos de Fábrica
- **Gaming Stack pré-instalado ([`iso/profile/packages.x86_64`](iso/profile/packages.x86_64)):** **`cachyos-gaming-meta 1:1.0.0-9`** (trazendo `proton-cachyos-slr 1:11.0.20261204-1`, `wine-cachyos-opt 2:10.0.20260425-1`, `umu-launcher 1.4.4-2`, `protontricks`, `winetricks`, `vulkan-tools` e libs 32-bit), **`steam`**, **`gamemode`**, **`mangohud`**, **`goverlay`**, **`gamescope`**, **`vulkan-icd-loader`** (64/32-bit), **`flatpak`** e **`pacman-contrib 1.13.1-2.1`**.
- **Áudio & Codecs:** **`pipewire`**, `pipewire-pulse`, `pipewire-alsa`, `pipewire-jack`, **`wireplumber`**, `rtkit`, **`easyeffects`**, **`ffmpeg`** e suíte **`gst-plugins-{base,good,bad,ugly,libav}`**, acompanhados de regras de baixa latência adaptadas do `CachyOS-Settings` em `packaging/system/`.

### `lottus-store` Unificada (Etapa 2)
- **Interface nativa Qt 6 / QML ([`packaging/store/qt/`](packaging/store/qt/CMakeLists.txt)):** visual **Bazaar + Big Sur Purple** com ícone próprio ([`lottus-store.svg`](packaging/store/icons/lottus-store.svg)), `SF Pro Rounded`, **zero barra/semáforos falsos** (usa decoração nativa do KWin/Aurorae `WhiteSur-dark`) e validação automatizada com `qmllint` + `QT_QPA_PLATFORM=offscreen /usr/bin/lottus-store --smoke-test`.
- **Backend unificado em Safe Rust (`/usr/bin/lottus-store-backend`):** `#![forbid(unsafe_code)]`, comunicação assíncrona JSON/NDJSON via `argv` puro (sem concatenação de shell) e isolamento de privilégios por Polkit ([`org.lottus.store.policy`](packaging/store/polkit/org.lottus.store.policy) + [`lottus-store-pkexec-helper`](packaging/store/polkit/lottus-store-pkexec-helper)).
- **6 abas em Português do Brasil:** *Descobrir*, *Categorias*, *Gaming & Proton*, *Buscar*, *Instalados* e *Atualizações* (com barra de progresso ao vivo e botão **Cancelar**).
- **Catálogo curado validado ([`packaging/store/catalog.json`](packaging/store/catalog.json)):** **32 aplicativos curados** em **9 categorias** e **4 prateleiras** na aba *Descobrir* — sendo **30 com `flatpak_id`** validados via API v2 do Flathub (HTTP 200) e **19 com `pacman_pkg`** validados via `pacman -Si` em `[cachyos]` (2) e `[extra]` (17) (*17 disponíveis em ambas as fontes, 13 somente Flatpak e 2 somente `pacman`: `strawberry` e `ollama-cuda`*), além de espaço reservado para `[lottus-repo]` (*Em breve*).
- **Runners Gaming integrados:** detecção automática de **Steam**, **Heroic**, **Lutris** e **Bottles**, listagem online direta das releases oficiais de **GE-Proton** e **Proton-CachyOS**, download com **verificação obrigatória de checksum SHA-512** e proteção contra *path traversal* / *symlink escape* na extração.
- **Atualizações em 4 camadas ("Atualizar Tudo"):** *(1) Apps Flatpak*, *(2) Runners Gaming*, *(3) Mídia & Gaming do Sistema* e *(4) Base do Sistema / Kernels / NVIDIA* — protegida em modo Live ISO e preparada com detecção `has_btrfs_snapper` para os snapshots Btrfs da Etapa 3.

### Fundação Anti-Quebra (Pré-Etapa 3)
- Pacotes já presentes na ISO: **`btrfs-progs`**, **`snapper 0.13.2-3`**, **`snap-pac 3.0.1-3`**, **`grub-btrfs 4.14-1`**, **`inotify-tools`** e **`ufw 0.36.2-7`**.
- Templates prontos em `/usr/share/lottus/system-templates/` ([`snapper-root.conf`](packaging/system-templates/snapper-root.conf), [`grub-btrfs.conf`](packaging/system-templates/grub-btrfs.conf) e [`ufw-lottus-rules.sh`](packaging/system-templates/ufw-lottus-rules.sh)). Snapshots Btrfs **não** são forçados sobre o `overlayfs`/`squashfs` do Live ISO — entram em operação automática após a instalação Btrfs via Calamares na Etapa 3.

---

## 3. Apps Ativos × Nativos KDE × Legado

| Categoria | Componentes | Função / Status na ISO Padrão (`97a6baa`) |
| :--- | :--- | :--- |
| **Ativos do LottusOS** | `lottus-store` (Qt 6/QML) + `lottus-store-backend` (Rust) | Loja unificada (Flatpak, Arch/CachyOS, GE-Proton/Proton-CachyOS e atualizações em 4 camadas) |
| **Ativos do LottusOS** | `lottusd`, `lottus` (`lottus-cli`) | Daemon IPC (`Unix Socket` / `Named Pipe`) e CLI de diagnóstico (`lottus status`, `lottus doctor`, `lottus ai`, `lottus gpu-unlock`) |
| **Ativos do LottusOS** | `lottus-gpu-unlock-ctl` | Controle atômico opt-in do módulo DKMS de GPU Unlock (desativado por padrão na ISO) |
| **Helpers de Sistema** | `lottus-first-boot-check`, `lottus-install-sf-rounded`, `lottus-enable-x86-64-v3` | Diagnóstico de primeiro boot, reinstalação de cache da fonte `SF Pro Rounded` e opt-in seguro de `[cachyos-v3]` pós-instalação |
| **Nativos KDE / Linux** | `Dolphin`, `Gwenview`, `Elisa`, `Haruna`, `Konsole`, `Kate`, `Spectacle`, `Firefox`, Configurações do Sistema / `KScreen`, `MangoHud` / `GOverlay` | Assumem arquivos, fotos, música, vídeo, terminal, navegador, monitores/HDR, som/rede e overlay de FPS sem duplicação |
| **Legado / Fora da Sessão** | `lottus-control`, `lottus-fps`, `lottus-music`, `lottus-view`, `lottus-files`, `lottus-games`, `lottus-shell`, `/usr/share/lottus/legacy-niri/` | Preservados no código-fonte (e configs `niri` isoladas em `/usr/share/lottus/legacy-niri/`), **excluídos** da sessão padrão, do dock e de `/usr/share/applications/` |

---

## 4. Segurança & Princípios de Design

- **Mitigações de CPU preservadas:** `mitigations=off` é estritamente proibido nas configurações do GRUB e Syslinux (validado por teste automatizado no CI).
- **`lottus-gpu-unlock` estritamente opt-in:** todas as entradas de boot da Live ISO passam `lottus.gpu_unlock=0`; o módulo não é pré-instalado nem ativado automaticamente e mantém blacklist em `/etc/modprobe.d/99-lottus-gpu-unlock-disabled.conf` (detalhes em [docs/GPU_UNLOCK_ATOMIC.md](docs/GPU_UNLOCK_ATOMIC.md)).
- **Boot sem prompts interativos quebrados:** `systemd-firstboot.service` mascarado (`/dev/null`), `/etc/localtime -> /usr/share/zoneinfo/UTC` e `/etc/locale.conf` (`LANG=C.UTF-8`) neutros na sessão Live até a chegada do **Lottus Welcome** e **Calamares** na Etapa 3.
- **Firewall UFW seguro por padrão:** `ufw.service` habilitado com política padrão `DEFAULT_INPUT_POLICY="DROP"` e saída liberada, mantendo DHCP, DNS, Wi-Fi, Steam, Flatpak e mDNS local (`5353/udp`) operacionais.
- **Privilégio mínimo na `lottus-store`:** a interface Qt 6/QML **nunca** roda como `root`; operações `pacman` passam por Polkit via `/usr/lib/lottus/lottus-store-pkexec-helper`, com checagem de `/var/lib/pacman/db.lck`, rejeição de injeção de flags e bloqueio explícito contra remoção de pacotes críticos (`linux-cachyos`, `linux-lts`, `nvidia*`, `plasma-desktop`, `glibc`, `systemd`, `pacman`, `snapper`, `btrfs-progs`).
- **Conta `root` no ambiente Live ISO:** apenas na mídia Live, `root` permanece desbloqueado (`root::` em `/etc/shadow`, permissão `0400`) exclusivamente para evitar travamento do console de emergência (`sulogin`) durante testes de hardware; sistemas instalados via Calamares (Etapa 3) utilizarão senha/usuário configurados pelo instalador.

---

## 5. Como Baixar e Testar no Ventoy (Build Atual)

- **Build validado:** commit `97a6baa` — Workflow [`#52684359452`](https://github.com/cayotten-max/lottus-os/actions/runs/52684359452)
- **Artifact no GitHub Actions:** **`lottusos-iso-full-iso-20`** (~**4,8 GiB** / `5.067.268.331` bytes)
- **`SHA256SUMS`:**
  ```text
  c212f916127ae76765c487f82b833a339cec19cb547b0f4bde2250f5e89c526d  lottusos-1.0.0-x86_64.iso
  ```

### Validar a integridade antes de copiar para o pendrive

```powershell
# Windows (PowerShell)
Get-FileHash .\lottusos-1.0.0-x86_64.iso -Algorithm SHA256
```

```bash
# Linux
sha256sum -c SHA256SUMS
```

> **Nota para Ventoy:** como a imagem possui ~4,8 GiB (> 4 GB), a partição de dados do pendrive Ventoy precisa estar formatada em **exFAT** (padrão do Ventoy) ou NTFS — partições FAT32 não suportam arquivos acima de 4 GB.
>
> **Hardware de referência validado:** Intel Xeon E5-2690 v3 + NVIDIA GeForce RTX 3060 12 GB (comportamento padrão de **1 monitor com detecção automática**; suporte completo a HDR e múltiplos monitores via **Configurações do Sistema / `kscreen`**).

### Entradas do Menu GRUB ([`iso/profile/grub/grub.cfg`](iso/profile/grub/grub.cfg))
1. **`LottusOS (CachyOS Gaming — 4K HDR / NVIDIA Wayland)`** — `linux-cachyos 7.3.9-1` + `nvidia_drm.modeset=1 nvidia_drm.fbdev=1 lottus.gpu_unlock=0` *(padrão)*
2. **`LottusOS LTS (Recuperação / Estável)`** — `linux-lts 6.18.71-2` + NVIDIA Wayland
3. **`LottusOS (Debug / Verbose - sem quiet splash)`** — `linux-cachyos` com `loglevel=7 debug` para diagnóstico
4. **`LottusOS (Safe Graphics / nomodeset)`** — `linux-lts` com `nomodeset` e blacklist do driver NVIDIA para contingência

### Checklist Rápido Pós-Boot (Konsole)

```bash
uname -r                  # Esperado: 7.3.9-1-cachyos (ou 6.18.71-2-lts no fallback)
nvidia-smi                # Driver 620.85.02 ativo na RTX 3060
dkms status               # nvidia/620.85.02 installed em 7.3.9-1-cachyos e 6.18.71-2-lts
sudo ufw status           # Status: active
cat /proc/cmdline         # Confirma lottus.gpu_unlock=0 e ausência de mitigations=off
fc-match sans-serif       # Esperado: SF-Pro-Rounded-Regular.otf: "SF Pro Rounded" "Regular"
```

Mais detalhes práticos no guia [docs/FIRST_BOOT_LIVE_USB.md](docs/FIRST_BOOT_LIVE_USB.md).

---

## 6. Estrutura do Repositório & Build / CI

```text
lottus-os/
├── Cargo.toml                         # Workspace Cargo v1.0.0 (Edition 2024, MIT OR Apache-2.0, #![forbid(unsafe_code)])
├── crates/                            # 12 bibliotecas Rust (lottus-core, lottus-store-core, lottus-ipc, etc.)
├── apps/
│   ├── lottus-cli/                    # CLI unificada `lottus` (ativa na ISO)
│   ├── lottus-store/                  # Backend unificado `lottus-store-backend` (ativo na ISO)
│   └── lottus-{control,files,fps,games,music,shell,ui-demo,view}/  # Apps legados/referência (fora da ISO padrão)
├── daemons/lottusd/                   # Daemon IPC central `lottusd` (ativo na ISO)
├── assets/
│   ├── fonts/sf-rounded/              # SF-Pro-Rounded-Regular.otf embarcada
│   └── wallpapers/bigsur-purple/      # 3 wallpapers reais Big Sur Purple (Glassy Canyon, Canion, BigSur Alt)
├── packaging/
│   ├── boot/                          # GRUB Purple Obsidian, Plymouth PNG RGBA8 e SDDM
│   ├── desktop/                       # lottus-store.desktop (StartupWMClass=lottus-store)
│   ├── fonts/                         # 99-lottus-rounded.conf + lottus-install-sf-rounded
│   ├── gpu-unlock/                    # Receita DKMS atômica opt-in + lottus-gpu-unlock-ctl
│   ├── kernel/linux-lottus/           # Receita PKGBUILD/kconfig histórica do kernel customizado
│   ├── pacman/                        # cachyos-mirrorlist oficial
│   ├── plasma/                        # Look-and-Feel org.lottus.obsidian.desktop, skel, ksplashrc e install-lottus-themes.sh
│   ├── store/                         # UI Qt 6/QML (qt/), catalog.json, Polkit, ícone SVG e STORE_SOURCES_MANIFEST.txt
│   ├── system/                        # Regras sysctl/limits/udev (CachyOS-Settings) + lottus-enable-x86-64-v3
│   ├── system-templates/              # Templates pós-instalação: snapper-root.conf, grub-btrfs.conf e ufw-lottus-rules.sh
│   ├── systemd/                       # Units lottusd, lottus-font-cache e lottus-pacman-init
│   ├── vulkan/                        # Manifesto de camada Vulkan opcional
│   └── wayland/                       # Configurações niri arquivadas em /usr/share/lottus/legacy-niri/
├── iso/                               # Perfil archiso (packages.x86_64, profiledef.sh, grub/, syslinux/) + stage-lottus-payload.sh
├── .github/workflows/                 # ci.yml, build-iso.yml, build-kernel.yml, build-linux-artifacts.yml
└── docs/                              # Guias técnicos e roadmap de evolução
```

### Validação Local (Windows Dev ou Linux)

```powershell
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
$env:RUSTDOCFLAGS="-D warnings"; cargo doc --workspace --no-deps
```

### Pipelines no GitHub Actions
- **[`.github/workflows/ci.yml`](.github/workflows/ci.yml):** roda em `Arch Linux` (`archlinux:base-devel`) e `Windows Dev` (`windows-latest`) validando Rust (`fmt`, `check`, `test`, `clippy -D warnings`, `doc -D warnings`), compilação **Qt 6/QML** da `lottus-store` (`qmllint` + `--smoke-test` headless), guardrails do Polkit, staging do perfil `archiso` e contratos de segurança.
- **[`.github/workflows/build-iso.yml`](.github/workflows/build-iso.yml):**
  - `build_mode=validate-only`: valida todos os pacotes de `packages.x86_64` e `pacman_pkg` do `catalog.json` via `pacman -Si`, compila e testa a `lottus-store` Qt 6, e executa build real do `nvidia-open-dkms` em `linux-cachyos` + `linux-lts` com prova de `modinfo` e `fc-match`.
  - `build_mode=full-iso`: compila os binários release ativos (`lottusd`, `lottus`, `lottus-store-backend`, `lottus-store` Qt 6), gera a ISO completa via `mkarchiso`, aplica gates de integridade (`lsinitcpio` nos dois `initramfs`, `dkms status`, `ldd`, `chroot --smoke-test`, zero apps duplicados) e publica o Artifact + `SHA256SUMS`.

---

## 7. Roadmap Atual

- ✅ **Base (Pré-1 — `82fe15f`):** Rebase para KDE Plasma 6.8.4 Wayland + visual Big Sur Purple + 3 wallpapers reais + fonte `SF Pro Rounded`.
- ✅ **Etapa 1 (`3eb7ae2`):** Dual kernel `linux-cachyos` + `linux-lts`, `nvidia-open-dkms` compilado em ambos, limpeza dos 5 apps Rust duplicados, remoção do `ksplash` KDE e do `systemd-firstboot` bugado, fundação Btrfs/UFW.
- ✅ **Etapa 2 (`97a6baa`):** `lottus-store` unificada (Qt 6/QML + Rust, estilo Bazaar, catálogo validado, GE-Proton/Proton-CachyOS com SHA-512, atualizações em 4 camadas) + stack gaming/mídia (`cachyos-gaming-meta`, `libva-nvidia-driver`, `pacman-contrib`).
- 🔜 **Etapa 3:** Instalador **Calamares** (Btrfs com subvolumes `@`, `@home`, `@snapshots`, `@log`, `@pkg`), **Lottus Welcome** (fuso horário Cuiabá/Brasília, vídeo/música, extras gamer, stack Dev & IA) e **Lottus Update Center** conectado à 4ª camada da `lottus-store`.
- 📋 **Etapa 4:** Repositório `[lottus-repo]` assinado com GPG + `publish-repo.yml` / `release-feed.json` + rebuild mensal.
- 📋 **Etapa 5:** Polimento GTK/Electron/Flatpak/Firefox + testes pesados de 4K HDR, Proton, áudio PipeWire e benchmark A/B do `lottus-gpu-unlock` opt-in.
- 📋 **Etapa 6:** Uso diário real, teste de rollback Btrfs e validação de fallback `linux-lts`.
- 📋 **Etapa 7:** Beta fechado e release consolidada.

---

## 8. Fontes Open Source, Créditos & Documentação

### Temas & Ajustes de Sistema Fixados ([`install-lottus-themes.sh`](packaging/plasma/install-lottus-themes.sh) & `packaging/system/`)

| Repositório | Commit SHA Fixado | Licença SPDX | Uso no LottusOS |
| :--- | :--- | :--- | :--- |
| `vinceliuice/WhiteSur-kde` | `cf4df59ce91004f7ea39358b1b8ff917d5c329f7` | `GPL-3.0` | Tema Plasma 6 Dark, Aurorae `WhiteSur-dark`, Kvantum e SDDM |
| `vinceliuice/WhiteSur-icon-theme` | `73d8040da51a9ed74e47c7366e7e9ff437601a5c` | `GPL-3.0` | Ícones `WhiteSur-purple-dark` |
| `vinceliuice/WhiteSur-cursors` | `e190baf618ed95ee217d2fd45589bd309b37672b` | `GPL-3.0` | Cursores HiDPI `WhiteSur-cursors` |
| `luisbocanegra/plasma-panel-colorizer` | `ea9a6d0fa8f5983674f0dd65eb0c0751598c7633` | `GPL-3.0` | Plasmoid Plasma 6 de personalização de painel |
| `CachyOS/CachyOS-Settings` | `578bc742aeb54e0287d138d25ec6a59f51845ed` | `GPL-3.0` | Regras sysctl, realtime limits de áudio e udev I/O/DMA |

### Referências & Feeds da `lottus-store` ([`packaging/store/STORE_SOURCES_MANIFEST.txt`](packaging/store/STORE_SOURCES_MANIFEST.txt))

| Repositório | Commit SHA Auditado | Licença SPDX | Papel na `lottus-store` |
| :--- | :--- | :--- | :--- |
| `kolunmi/bazaar` | `3d347d5d0fb828a0ff6ff0c1dcd356b26ddfdd33` | `GPL-3.0` | Referência de UX/prateleiras rápidas (sem vínculo GTK4) |
| `KDE/discover` | `523cfa7eb867cea572d878f402b4ffb60319008b` | `GPL-2.0-or-later / LGPL-2.1-or-later` | Padrões nativos Qt 6 / QML / Plasma 6 Wayland |
| `CachyOS/packageinstaller` | `7cd852a57c507110d69a83ab197eaf202fda315c` | `GPL-3.0` | Curadoria Arch/CachyOS e `cachyos-gaming-meta` |
| `aarnt/octopi` | `3119d47ca6d2be05bd43803a8b1e758a2737276c` | `GPL-2.0` | Fronteira UI não-root + elevação Polkit para `pacman` |
| `DavidoTek/ProtonUp-Qt` | `c24d7d41d0e5ff480b98996603b681a064a63cd7` | `GPL-3.0` | Descoberta de `compatibilitytools.d` e fluxo de checksum |
| `Vysp3r/ProtonPlus` | `a9d92b6130655df747361ce8c1341182437920ef` | `GPL-3.0` | Organização de ferramentas de compatibilidade multi-launcher |
| `topgrade-rs/topgrade` | `f18375a52342585f7ae600aca5202d38b0bf7e95` | `GPL-3.0` | Padrão de orquestração de atualizações em camadas |
| `GloriousEggroll/proton-ge-custom` | `3201fec565fac9403f9980b140e60afcc4dffa2f` | `BSD-3-Clause / Valve Proton` | Feed oficial de releases **GE-Proton** (`.tar.gz` + `.sha512sum`) |
| `CachyOS/proton-cachyos` | `5aff08ddfe4acbe85e1be58e5d2cc42d3f4d0944` | `BSD-3-Clause / Valve Proton` | Feed oficial de releases **Proton-CachyOS** (`.tar.xz` + `.sha512sum`) |

### Documentação Adicional (`docs/`)
- [Roadmap de Apps Nativos, Instalador & Update Center](docs/UPDATE_CENTER_ROADMAP.md)
- [Guia do Primeiro Boot via Live USB (Ventoy)](docs/FIRST_BOOT_LIVE_USB.md)
- [Arquitetura da ISO Bootável `archiso` & Boot Purple Obsidian](docs/ARCHISO_BOOT.md)
- [Contrato de Segurança Atômica `lottus-gpu-unlock` (Opt-in)](docs/GPU_UNLOCK_ATOMIC.md)
- [Pipeline CI/CD Multiplataforma no GitHub Actions](docs/CI_GITHUB_ACTIONS.md)
- [Histórico de Versões (`CHANGELOG.md`)](CHANGELOG.md) · [Roadmap Histórico da Fase 1–7 (`AI_ROADMAP.md`)](AI_ROADMAP.md)

---

## Licença

Código-fonte do workspace Rust e scripts próprios do LottusOS declarados em [`Cargo.toml`](Cargo.toml) sob **`MIT OR Apache-2.0`**. Temas, ícones, receitas de empacotamento e projetos upstream listados nas tabelas acima seguem suas respectivas licenças SPDX originais (`GPL-2.0`, `GPL-3.0`, `LGPL-2.1-or-later`, `BSD-3-Clause`).
