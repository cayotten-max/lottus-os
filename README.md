<div align="center">

<img src="packaging/boot/plymouth/lottus/logo.png" alt="LottusOS Logo" width="120" />

# LottusOS 1.0 Obsidian

**Distribuição Linux baseada em Arch com KDE Plasma 6 Wayland, visual macOS Big Sur Roxo (*Purple Obsidian*), instalador Calamares Btrfs com rollback, Lottus Welcome (instalação enxuta sob escolha), Lottus Update Center, Firefox NVDEC/HTTP3, botões macOS à direita (`XIA`), plano de energia Máximo Desempenho, dual kernel CachyOS/LTS, gaming pronto de fábrica e `lottus-store` unificada em Qt 6/QML + Rust.**

[![CI Multiplataforma](https://github.com/cayotten-max/lottus-os/actions/workflows/ci.yml/badge.svg)](https://github.com/cayotten-max/lottus-os/actions/workflows/ci.yml)
![Base Arch Linux](https://img.shields.io/badge/Base-Arch%20Linux%20%2B%20%5Bcachyos%5D-8B5CF6?style=flat-square&logo=archlinux&logoColor=white)
![KDE Plasma 6.8.4](https://img.shields.io/badge/Desktop-KDE%20Plasma%206.8.4%20(Wayland)-A855F7?style=flat-square&logo=kde&logoColor=white)
![Dual Kernel](https://img.shields.io/badge/Dual%20Kernel-CachyOS%207.3.9%20%2B%20LTS%206.18.71-6D28D9?style=flat-square&logo=linux&logoColor=white)
![Status](https://img.shields.io/badge/Status-Instal%C3%A1vel%20(Calamares%20Btrfs)%20%E2%80%A2%20Etapa%203-130D21?style=flat-square&labelColor=8B5CF6)
![Licença](https://img.shields.io/badge/Licen%C3%A7a-MIT%20OR%20Apache--2.0-5B21B6?style=flat-square)

</div>

---

## 1. Visão Geral & Evolução Arquitetural

O **LottusOS 1.0 Obsidian** (*Lottus Corp — Purple Obsidian*) é uma distribuição desktop voltada para uso diário simples, **gaming de baixa latência em Wayland + NVIDIA RTX**, **4K HDR**, **áudio PipeWire** e identidade visual consistente inspirada no **macOS Big Sur Roxo**.

A arquitetura combina **KDE Plasma 6.8.4 (Wayland)** + aplicativos nativos KDE/Linux com uma camada enxuta de **Safe Rust (`#![forbid(unsafe_code)]`)** apenas onde faz sentido (`lottusd`, `lottus-cli`, `lottus-store-backend` e `lottus-gpu-unlock` opt-in), evitando duplicação de interfaces.

| Aspecto | Arquitetura Inicial (Legado) | Estado Atual (Etapa 3 — Instalável Btrfs) |
| :--- | :--- | :--- |
| **Desktop & Janelas** | `niri` + `lottus-shell` (`iced`) | **KDE Plasma 6.8.4 (Wayland)** + `sddm` + visual **Big Sur Purple**, botões macOS **à direita** (`ButtonsOnRight=XIA`: vermelha → amarela → verde) no KWin, GTK3/GTK4 (`WhiteSur-Dark-purple`) e Firefox |
| **Instalador & 1º Boot** | Apenas Live ISO sem instalador gráfico | **Calamares Btrfs** (`cachyos-calamares-next 3.4.2-16` com subvolumes `@`, `@home`, `@snapshots`, `@log`, `@pkg` + Snapper/`grub-btrfs` + UFW) + **Lottus Welcome** (1º boot com instalação enxuta e reconciliação de escolhas) |
| **Atualizações & Rollback** | Manual via terminal | **Lottus Update Center** (Qt 6/QML + Polkit): 4 camadas, snapshot Btrfs pré-update, gate dual-kernel `mkinitcpio`/`dkms`, Pontos de Restauração e Saúde & Avançado |
| **Apps Diários & Configs** | 5 GUIs Rust duplicadas (`lottus-control`, `lottus-fps`, `lottus-music`, `lottus-view`, `lottus-files`) | **100% nativos do KDE/Linux** (`Dolphin`, `Gwenview`, `Elisa`/`Strawberry`, `Haruna`/`VLC`, Configurações do Sistema/`KScreen`, `MangoHud`/`GOverlay`) |
| **Energia & CPU** | Sem perfil de energia integrado ao Plasma | **`power-profiles-daemon 0.30-4`** nativo + **`lottus-performance.service`** fixando **Máximo Desempenho** (`performance` + `cpupower`) respeitando Unlock Turbo Boost da BIOS |
| **Loja de Aplicativos** | Protótipo `iced` curto sem ícones/avaliações | **`lottus-store` unificada (Qt 6/QML + Rust)**: Flathub completo (**3.443+ apps** paginados), Arch/CachyOS com **`archlinux-appstream-data`** (**1.427 apps locais**), AUR RPC v5 opt-in, ícones em cache, screenshots, descrições limpas, avaliações reais **ODRS**, **GE-Proton/Proton-CachyOS** (SHA-512) e atualizações em 4 camadas |
| **Kernels na Live ISO** | Kernel único | **Dual Kernel oficial**: **`linux-cachyos 7.3.9-1`** (gaming) + **`linux-lts 6.18.71-2`** (recuperação) com `nvidia-open-dkms 620.85.02-1` compilado nos dois |

> **Marco atual (Etapa 3):** o LottusOS 1.0 Obsidian agora é **instalável em disco com Btrfs + Snapper + `grub-btrfs`** via **Calamares**, trazendo o **Lottus Welcome** no 1º boot instalado, o **Lottus Update Center** integrado à `lottus-store` e o ajuste completo e reversível do **Firefox (NVDEC 4K + HTTP/3 + KDE Portals)**. Próximo marco: **Etapa 4** (`[lottus-repo]` assinado com GPG + `publish-repo.yml` — veja [Roadmap Atual](#8-roadmap-atual) e [docs/UPDATE_CENTER_ROADMAP.md](docs/UPDATE_CENTER_ROADMAP.md)).

---

## 2. Inventário Completo do Que Vem Dentro da ISO

### Visual Big Sur Purple & Consistência de Janelas (`XIA` à Direita)
- **Paleta oficial:** `#0B0714` (Obsidian Base), `#130D21` (Surface), `#8B5CF6` e `#A855F7` (Lottus Violet).
- **Botões estilo macOS no lado DIREITO em todas as janelas (sequência `XIA`: vermelha → amarela → verde):**
  - **KWin / Qt / Plasma 6:** [`kwinrc`](packaging/plasma/skel/.config/kwinrc) e Look-and-Feel [`org.lottus.obsidian.desktop`](packaging/plasma/look-and-feel/org.lottus.obsidian.desktop/contents/defaults) configurados com `ButtonsOnLeft=` (vazio) e `ButtonsOnRight=XIA` sobre Aurorae `WhiteSur-dark`.
  - **GTK3 / GTK4 & `dconf`:** tema **`WhiteSur-Dark-purple`** (`vinceliuice/WhiteSur-gtk-theme`), [`gtk-3.0/settings.ini`](packaging/plasma/skel/.config/gtk-3.0/settings.ini), [`gtk-4.0/settings.ini`](packaging/plasma/skel/.config/gtk-4.0/settings.ini) e banco [`dconf`](packaging/plasma/dconf/00-lottus-gtk) configurados com `gtk-decoration-layout=:close,minimize,maximize` + `xdg-desktop-portal-gtk` (sem puxar GNOME).
  - **Firefox (AutoConfig reversível + NVDEC 4K + HTTP/3 + KDE Portals):** [`lottus-autoconfig.js`](packaging/plasma/firefox/lottus-autoconfig.js) + [`lottus.cfg`](packaging/plasma/firefox/lottus.cfg) usam **exclusivamente `defaultPref(...)`** (zero `lockPref`, zero `network.http.pipelining`, zero `network.trr.mode` forçado para respeitar DNS local/Tailscale), ativando WebRender, `media.hardware-video-decoding.force-enabled=true` (Firefox 137+ / 162.0.2), AV1, HTTP/3, buffers 4K, portais XDG do KDE e o CSS reversível [`userChrome.css`](packaging/plasma/firefox/userChrome.css) para botões macOS à direita (`#FF5F56` → `#FFBD2E` → `#27C93F`). Variáveis NVIDIA (`LIBVA_DRIVER_NAME=nvidia`, `NVD_BACKEND=direct` e `MOZ_DISABLE_RDD_SANDBOX=1`) são exportadas **condicionalmente** via [`lottus-firefox-vaapi.sh`](packaging/plasma/firefox/lottus-firefox-vaapi.sh) apenas quando `/sys/module/nvidia` está ativo e sem `nomodeset`.
    - **Tradeoff de segurança (`MOZ_DISABLE_RDD_SANDBOX=1`) e verificação:** o `libva-nvidia-driver` (`elFarto/nvidia-vaapi-driver 0.0.19`) exige desativar a sandbox do processo RDD do Firefox para falar com o decodificador CUDA/NVDEC. Quem priorizar isolamento estrito do RDD pode remover `/etc/profile.d/lottus-firefox-vaapi.sh` e `/etc/xdg/plasma-workspace/env/lottus-firefox-vaapi.sh` ou reverter qualquer pref no `about:config`. Para validar em hardware real, abra **`about:support`** (seção *Mídia* / *HARDWARE_VIDEO_DECODING*), **`about:media`** durante vídeo 4K e rode **`nvidia-smi`** no Konsole.
- **Temas fixados por SHA ([`install-lottus-themes.sh`](packaging/plasma/install-lottus-themes.sh)):** `WhiteSur-kde`, `WhiteSur-gtk-theme` (`WhiteSur-Dark-purple`), `WhiteSur-icon-theme` (`WhiteSur-purple-dark`), `WhiteSur-cursors` e `plasma-panel-colorizer`.
- **Tipografia & Wallpapers:** fonte **`SF Pro Rounded`** embarcada ([`99-lottus-rounded.conf`](packaging/fonts/99-lottus-rounded.conf) + `lottus-font-cache.service` + [`lottus-install-sf-rounded`](packaging/fonts/lottus-install-sf-rounded), `fc-match sans-serif => SF Pro Rounded`), **GRUB Purple Obsidian**, **Plymouth** em PNG RGBA8 (sem `Image.Text`), `ksplashrc` (`Engine=none`), e **3 wallpapers reais** (`LottusGlassyCanyon` padrão `3344×1882`, `LottusCanion` `1672×941`, `LottusBigSurAlt` `2688×1512`).

### Dual Kernel, NVIDIA Wayland & Plano de Energia Máximo Desempenho
- **Repositório `[cachyos]` genérico `x86-64`:** compatibilidade universal na ISO; script opt-in pós-instalação [`/usr/local/bin/lottus-enable-x86-64-v3`](packaging/system/lottus-enable-x86-64-v3) (`--dry-run` / `--apply`).
- **Dual Kernel + DKMS:** **`linux-cachyos 7.3.9-1`** + **`linux-lts 6.18.71-2`** (+ headers), **`nvidia-open-dkms 620.85.02-1`** + `nvidia-utils` + `lib32-nvidia-utils` + `egl-wayland` + `egl-gbm` + **`libva-nvidia-driver 0.0.19-1`** compilado nos dois kernels (`clang`/`llvm`/`lld` + `gcc`), com `nvidia-drm` confirmado nos dois `initramfs`.
- **Energia em Máximo Desempenho Sempre (Desktop / Gaming):**
  - **`power-profiles-daemon 0.30-4`** expõe nativamente o seletor de plano de energia no KDE Plasma 6 (`powerdevil` + bandeja) sem conflito com `tuned-ppd`.
  - **`/usr/local/bin/lottus-apply-performance`** ([`lottus-apply-performance`](packaging/system/lottus-apply-performance)) + **`lottus-performance.service`** ([`lottus-performance.service`](packaging/systemd/lottus-performance.service)) ativam `powerprofilesctl set performance`, `cpupower frequency-set -g performance` e `energy_performance_preference=performance` em ambos os kernels — **sem desativar o Turbo Boost** (100% compatível com Unlock Turbo Boost na BIOS de Intel Xeon E5-2690 v3, sem escrever MSRs nem fazer overclock/undervolt).
  - **[`powerdevilrc`](packaging/plasma/skel/.config/powerdevilrc):** AC/Desktop em `PowerProfile=performance`, suspensão automática desligada e tela sem apagar durante vídeos/jogos (mantendo o seletor livre para notebooks na bateria).
- **Escalonamento:** `scx-scheds 1.1.5-1` (serviços desabilitados por padrão) e `cpupower 7.4-1`.

### Gaming, Mídia & Fundação Anti-Quebra ([`iso/profile/packages.x86_64`](iso/profile/packages.x86_64))
- **Gaming Stack pré-instalado:** `cachyos-gaming-meta 1:1.0.0-9` (`proton-cachyos-slr`, `wine-cachyos-opt`, `umu-launcher`, `protontricks`, `winetricks`, `vulkan-tools`, libs 32-bit), `steam`, `gamemode`, `mangohud`, `goverlay`, `gamescope`, `vulkan-icd-loader` (64/32-bit), `flatpak`, `pacman-contrib` e **`archlinux-appstream-data`**.
- **Áudio & Codecs:** `pipewire`, `pipewire-pulse`, `pipewire-alsa`, `pipewire-jack`, `wireplumber`, `rtkit`, `easyeffects`, `ffmpeg`, `gst-plugins-{base,good,bad,ugly,libav}` + regras `CachyOS-Settings` em `packaging/system/`.
- **Instalador Calamares Btrfs, Lottus Welcome & Lottus Update Center (Etapa 3):**
  - **Calamares Btrfs ([`packaging/calamares/`](packaging/calamares/settings.conf)):** usa `cachyos-calamares-next` (Qt 6, `[cachyos]`) com subvolumes `@` (`/`), `@home` (`/home`), `@snapshots` (`/.snapshots`), `@log` (`/var/log`) e `@pkg` (`/var/cache/pacman/pkg`), `compress=zstd`/`noatime` + detecção SSD/NVMe, branding Purple Obsidian em PT-BR e pós-instalação [`lottus-calamares-postinstall`](packaging/calamares/lottus-calamares-postinstall) (remove artefatos do Live, regera ambos os `initramfs` com `btrfs`/Plymouth/`nvidia-drm`, ativa Snapper + `grub-btrfsd` + UFW com suporte a `tailscale0`, cria o snapshot inicial *"Base LottusOS recém-instalada"* e agenda o Lottus Welcome no 1º boot). Atalho **"Instalar LottusOS"** no Desktop do Live (não bloqueia o teste Live).
  - **Lottus Welcome ([`packaging/welcome/qt/`](packaging/welcome/qt/CMakeLists.txt)):** abre automaticamente **somente** no 1º boot instalado (`~/.config/lottus/first-boot-pending`) com 5 telas em PT-BR (*Região & Tela* com Cuiabá UTC-4 / Brasília UTC-3 + `kscreen`, *Mídia* Haruna/VLC e Elisa/Strawberry com 0/1/2 players + `xdg-mime default`, *Gaming Extras*, *Dev & IA* sob escolha incluindo `antigravity`, `claude-code`, `openai-codex`, `ollama-cuda` e guias oficiais transparentes para Flutter SDK e ComfyUI, e *Perfis 1-Clique + Resumo em 3 listas*). Suporta Exportar/Importar `~/.config/lottus/setup-profile.json` e **reconciliação real** com trava offline/falha de download que impede remover o player atual antes de instalar o substituto.
  - **Lottus Update Center ([`packaging/update-center/qt/`](packaging/update-center/qt/CMakeLists.txt)):** 3 abas em PT-BR (*Atualizações em 4 camadas* com snapshot pré-update + validação `mkinitcpio`/`dkms status` em ambos os kernels antes de liberar *"Reiniciar agora"*, *Pontos de Restauração* Snapper/`grub-btrfs`, e *Saúde & Avançado* com relatório copiável + cartões opt-in discretos para `lottus-gpu-unlock` e `x86-64-v3`), operado via Polkit [`lottus-update-pkexec-helper`](packaging/update-center/polkit/lottus-update-pkexec-helper) + [`org.lottus.update.policy`](packaging/update-center/polkit/org.lottus.update.policy) e acessível diretamente pela aba *Atualizações* da `lottus-store`.
- **Fundação Anti-Quebra:** `btrfs-progs`, `snapper 0.13.2-3`, `snap-pac 3.0.1-3`, `grub-btrfs 4.14-1`, `inotify-tools` e `ufw 0.36.2-7`, com templates em `/usr/share/lottus/system-templates/` ([`snapper-root.conf`](packaging/system-templates/snapper-root.conf), [`grub-btrfs.conf`](packaging/system-templates/grub-btrfs.conf), [`ufw-lottus-rules.sh`](packaging/system-templates/ufw-lottus-rules.sh)).

---

## 3. `lottus-store` Unificada (Etapa 2.5)

- **Interface nativa Qt 6 / QML ([`packaging/store/qt/`](packaging/store/qt/CMakeLists.txt)):** zero barra/semáforos falsos (herda KWin/Aurorae `ButtonsOnRight=XIA`), `SF Pro Rounded`, ícone próprio ([`lottus-store.svg`](packaging/store/icons/lottus-store.svg)), 6 abas em PT-BR (*Descobrir*, *Categorias*, *Gaming & Proton*, *Buscar*, *Instalados*, *Atualizações*), página completa de detalhes ([`AppDetailView.qml`](packaging/store/qt/qml/AppDetailView.qml)), `GridView` virtualizado com paginação ("Carregar mais"), busca com *debounce* de 300 ms e botão **"↻ Atualizar catálogo"**.
- **Multi-repositórios reais (`/usr/bin/lottus-store-backend`, `#![forbid(unsafe_code)]`, `argv` puro):**
  - **Flathub completo (API v2):** navegação paginada em **3.443+ aplicativos** (`collection/popular`, categorias oficiais, busca paginada, `/appstream/{id}` e `/summary/{id}`).
  - **Arch (`core`/`extra`/`multilib`) + `[cachyos]`:** metadados, ícones e descrições locais offline via **`archlinux-appstream-data 20261227-1`** (**1.427 apps desktop locais** confirmados no `airootfs` via `/usr/share/swcatalog/xml/*.xml.gz`) + busca `pacman -Ss` / `-Si`.
  - **AUR (Comunidade — opt-in / somente consulta segura):** busca via **AUR RPC v5** (`/search` e `/info`) marcada com badge âmbar de aviso, nunca compila PKGBUILDs como root.
  - **`[lottus-repo]`:** gancho reservado para a Etapa 4 (*Em breve*).
  - **Curadoria validada ([`packaging/store/catalog.json`](packaging/store/catalog.json)):** **56 aplicativos essenciais** em **9 categorias** e **4 prateleiras** (*54 com `flatpak_id` validados HTTP 200 no Flathub + 32 com `pacman_pkg` validados via `pacman -Si`; 30 com ambas as fontes, 24 somente Flatpak e 2 somente `pacman`: `strawberry` e `ollama-cuda`*).
- **Ícones reais & cache persistente:** prioridade *AppStream local → cache persistente `~/.cache/lottus-store/icons/` (com validação de `Content-Type` e limite de 2 MiB) → tema `WhiteSur-purple-dark` / `hicolor` → fallback monograma roxo* (nunca quadrado quebrado).
- **Descrições, screenshots & avaliações reais (ODRS):** sanitização HTML limpa (zero tags cruas), galeria de screenshots em cache, seletor de origem (Flatpak × Arch/CachyOS), permissões Flatpak resumidas e notas/avaliações reais via **Open Desktop Ratings Service (`odrs.gnome.org`)** com cache SQLite local — **zero notas inventadas** (exibe *"Sem avaliações"* quando indisponível).
- **Gaming & Atualizações unificadas:** aba **Gaming & Proton** (Steam, Heroic, Lutris, Bottles + **GE-Proton** e **Proton-CachyOS** com verificação obrigatória **SHA-512** e proteção contra *path traversal*) e aba **Atualizações** em 4 camadas com proteção no Live ISO e gancho `has_btrfs_snapper`.

---

## 4. Apps Ativos × Nativos KDE × Legado

| Categoria | Componentes | Função / Status na ISO Padrão |
| :--- | :--- | :--- |
| **Ativos do LottusOS** | `lottus-store`, `lottus-welcome`, `lottus-update-center` (Qt 6/QML) + `lottus-store-backend` (Rust) | Loja unificada (Flathub 3.443+, AppStream 1.427, AUR opt-in, ODRS, Proton), assistente de 1º boot com reconciliação e Central de Atualizações/Snapshots |
| **Ativos do LottusOS** | `lottusd`, `lottus` (`lottus-cli`), `lottus-gpu-unlock-ctl`, `lottus-install` (Calamares Btrfs) | Daemon IPC, CLI de diagnóstico (`lottus doctor`, `lottus ai`, `lottus gpu-unlock`), controle opt-in de GPU Unlock e instalador gráfico Btrfs |
| **Helpers de Sistema** | `lottus-apply-performance`, `lottus-first-boot-check`, `lottus-install-sf-rounded`, `lottus-enable-x86-64-v3` | Máximo Desempenho no boot, checagem Live, cache `SF Pro Rounded` e opt-in `[cachyos-v3]` pós-instalação |
| **Nativos KDE / Linux** | `Dolphin`, `Gwenview`, `Elisa`, `Haruna`, `Konsole`, `Kate`, `Spectacle`, `Firefox`, Configurações do Sistema / `KScreen`, `MangoHud` / `GOverlay` | Apps diários, configurações de tela/HDR/energia/som/rede e overlay de FPS sem duplicação |
| **Legado / Fora da Sessão** | `lottus-control`, `lottus-fps`, `lottus-music`, `lottus-view`, `lottus-files`, `lottus-games`, `lottus-shell`, `/usr/share/lottus/legacy-niri/` | Arquivados no código-fonte e isolados fora da sessão padrão, dock e `/usr/share/applications/` |

---

## 5. Segurança & Princípios de Design

- **Mitigações de CPU preservadas:** `mitigations=off` é estritamente proibido (validado no CI).
- **`lottus-gpu-unlock` estritamente opt-in:** todas as entradas de boot passam `lottus.gpu_unlock=0` com blacklist padrão em `/etc/modprobe.d/99-lottus-gpu-unlock-disabled.conf` ([docs/GPU_UNLOCK_ATOMIC.md](docs/GPU_UNLOCK_ATOMIC.md)).
- **Boot limpo:** `systemd-firstboot.service` mascarado (`/dev/null`), `/etc/localtime -> UTC`, `/etc/locale.conf` (`LANG=C.UTF-8`) e `ksplashrc` (`Engine=none`).
- **Firewall UFW:** habilitado por padrão (`DEFAULT_INPUT_POLICY="DROP"`, saída/DHCP/DNS/mDNS `5353/udp` liberados).
- **UI da loja não-root + Polkit:** [`org.lottus.store.policy`](packaging/store/polkit/org.lottus.store.policy) + [`lottus-store-pkexec-helper`](packaging/store/polkit/lottus-store-pkexec-helper) validam `/var/lib/pacman/db.lck`, rejeitam injeção de flags e bloqueiam remoção de pacotes críticos (`linux-cachyos`, `linux-lts`, `nvidia*`, `plasma-desktop`, `glibc`, `systemd`, `pacman`, `snapper`, `btrfs-progs`).
- **Conta `root` no Live ISO:** `root::` (`0400`) desbloqueado apenas na mídia Live para evitar travamento do `sulogin` em depuração de hardware.

---

## 6. Build Atual & Como Testar no Ventoy

> **Distribuição via GitHub Pre-releases (0 MB em Actions Artifacts):** a partir da Etapa 3, a ISO completa (~5 GB) é publicada como **GitHub Pre-release** dividida em partes de `1800M` (`lottusos-1.0.0-x86_64.iso.part-aa`, `.part-ab`, `.part-ac`...) acompanhadas de `SHA256SUMS` (com hash das partes e da ISO remontada), mantendo automaticamente as 2 últimas Pre-releases de desenvolvimento.

- **Última ISO publicada (Etapa 2.5 — em atualização pela Etapa 3):** commit `537c287` — Workflow [`#52755088350`](https://github.com/cayotten-max/lottus-os/actions/runs/52755088350)
- **`SHA256SUMS` (Etapa 2.5):**
  ```text
  5a3848929a5ea75ee5b618317d60a839bb1f0305cdb8daf3d045e86396a10b1a  lottusos-1.0.0-x86_64.iso
  ```

### Como remontar e validar a ISO dividida (1 linha)

```bat
:: Windows (Prompt de Comando / CMD)
copy /b lottusos-1.0.0-x86_64.iso.part-* lottusos-1.0.0-x86_64.iso && certutil -hashfile lottusos-1.0.0-x86_64.iso SHA256
```

```bash
# Linux / macOS
cat lottusos-1.0.0-x86_64.iso.part-* > lottusos-1.0.0-x86_64.iso && sha256sum -c SHA256SUMS
```

> **Ventoy (> 4 GB):** use partição **exFAT** (padrão do Ventoy) ou NTFS. **Hardware de referência:** Intel Xeon E5-2690 v3 (Unlock Turbo Boost na BIOS) + NVIDIA GeForce RTX 3060 12 GB (padrão 1 monitor auto-detectado; HDR/multi-monitor via `kscreen`).

### Entradas do Menu GRUB ([`iso/profile/grub/grub.cfg`](iso/profile/grub/grub.cfg))
1. **`LottusOS (CachyOS Gaming — 4K HDR / NVIDIA Wayland)`** *(padrão)*
2. **`LottusOS LTS (Recuperação / Estável)`**
3. **`LottusOS (Debug / Verbose - sem quiet splash)`**
4. **`LottusOS (Safe Graphics / nomodeset)`**

### Checklist Rápido Pós-Boot (Konsole)

```bash
uname -r                                                  # 7.3.9-1-cachyos (ou 6.18.71-2-lts)
nvidia-smi                                                # Driver 620.85.02 ativo na RTX 3060
dkms status                                               # nvidia/620.85.02 installed nos dois kernels
sudo ufw status                                           # Status: active
cat /proc/cmdline                                         # lottus.gpu_unlock=0 e sem mitigations=off
fc-match sans-serif                                       # SF Pro Rounded
powerprofilesctl get                                      # performance
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor # performance
```

Guia detalhado: [docs/FIRST_BOOT_LIVE_USB.md](docs/FIRST_BOOT_LIVE_USB.md).

---

## 7. Changelog e Histórico de Builds

| Etapa | Commit Base | Principais Mudanças |
| :--- | :--- | :--- |
| **Base (Pré-1)** | `82fe15f` | Rebase para **KDE Plasma 6.8.4 Wayland** + visual Big Sur Purple + 3 wallpapers reais + fonte `SF Pro Rounded`; saída do compositor `niri` padrão (movido para legado). |
| **Etapa 1** | `3eb7ae2` | Dual kernel **`linux-cachyos` + `linux-lts`** com `nvidia-open-dkms` em ambos; remoção dos 5 apps GUI Rust duplicados da sessão/dock; fim do `ksplash` KDE e do `systemd-firstboot` bugado; fundação Btrfs/Snapper/UFW. |
| **Etapa 2** | `97a6baa` | Nova **`lottus-store` unificada** em Qt 6/QML + Rust (`lottus-store-backend`, zero chrome duplicado, Polkit, GE-Proton + Proton-CachyOS SHA-512, atualizações em 4 camadas) + `cachyos-gaming-meta`, `libva-nvidia-driver` e `pacman-contrib`. |
| **Etapa 2.5** | `537c287` | Revisão profunda da `lottus-store` (Flathub **3.443+** paginado, `archlinux-appstream-data` com **1.427 apps locais**, AUR RPC v5 opt-in, 56 apps curados, ícones em cache, screenshots, página de detalhes e avaliações reais **ODRS**); **Máximo Desempenho** (`power-profiles-daemon 0.30-4` + `lottus-performance.service` + `powerdevilrc`); botões macOS **à direita (`XIA`)** em KWin + GTK (`WhiteSur-Dark-purple`) + Firefox; Artifact **`lottusos-iso-full-iso-23`** + política viva do `README.md`. |
| **Etapa 3** | *Em build* | Instalador **Calamares Btrfs** (`cachyos-calamares-next`, subvolumes `@`/`@home`/`@snapshots`/`@log`/`@pkg`, dual-kernel `mkinitcpio`, Snapper + `grub-btrfs` + UFW); **Lottus Welcome** (Qt 6/QML, 1º boot enxuto com reconciliação 0/1/2 players + trava offline + `xdg-mime default` + Dev & IA); **Lottus Update Center** (Qt 6/QML + Polkit, 4 camadas + snapshot pré-update + gate dual-kernel DKMS/`mkinitcpio` + Pontos de Restauração + Saúde/opt-in); **Firefox AutoConfig** (`defaultPref` NVDEC 4K, HTTP/3, KDE Portals e VA-API NVIDIA condicional). |

---

## 8. Roadmap Atual

- ✅ **Base (`82fe15f`):** Rebase KDE Plasma 6.8.4 Wayland + Big Sur Purple + 3 wallpapers + `SF Pro Rounded`.
- ✅ **Etapa 1 (`3eb7ae2`):** Dual kernel `linux-cachyos` + `linux-lts`, `nvidia-open-dkms` dual, limpeza de apps duplicados, fim do `ksplash`/`systemd-firstboot`, fundação Btrfs/UFW.
- ✅ **Etapa 2 (`97a6baa`):** `lottus-store` unificada (Qt 6/QML + Rust, GE-Proton/Proton-CachyOS SHA-512, 4 camadas) + `cachyos-gaming-meta`.
- ✅ **Etapa 2.5 (`537c287`):** Catálogo amplo na `lottus-store` (Flathub 3.443+, AppStream 1.427 locais, ODRS, ícones/detalhes/AUR opt-in), plano **Máximo Desempenho** (`power-profiles-daemon`), botões macOS à direita (`XIA` em KWin + GTK/Firefox) e `README.md` vivo (`lottusos-iso-full-iso-23`).
- ✅ **Etapa 3 (Atual):** Instalador **Calamares Btrfs** (`@`, `@home`, `@snapshots`, `@log`, `@pkg`), **Lottus Welcome** (1º boot enxuto + reconciliação de escolhas), **Lottus Update Center** (4 camadas + Snapper + Saúde) e **Firefox AutoConfig** (NVDEC 4K + HTTP/3 + KDE Portals).
- 🔜 **Etapa 4:** Repositório `[lottus-repo]` assinado com GPG + `publish-repo.yml` / `release-feed.json` + rebuild mensal.
- 📋 **Etapa 5:** Polimento GTK/Electron/Flatpak/Firefox + testes pesados de 4K HDR, Proton, áudio e benchmark A/B do `lottus-gpu-unlock` opt-in.
- 📋 **Etapa 6:** Uso diário real, teste de rollback Btrfs e validação de fallback `linux-lts`.
- 📋 **Etapa 7:** Beta fechado e release consolidada.

---

## 9. Política de Atualização do README / Changelog

> **Regra obrigatória para todas as próximas etapas (Etapas 3 a 7 e patches):**
> Toda alteração que modificar pacotes (`packages.x86_64`), configurações de sistema/desktop, interface da `lottus-store`, serviços systemd ou gerar uma nova ISO **deve manter este `README.md` sincronizado**, atualizando:
> 1. O inventário real da ISO e eventuais contagens programáticas (`catalog.json`);
> 2. O [Changelog e Histórico de Builds](#7-changelog-e-histórico-de-builds) e o [Roadmap Atual](#8-roadmap-atual);
> 3. Após a conclusão do `full-iso`, um commit final somente de documentação (`[skip ci]`) gravando o commit do build, Run ID, nome do Artifact, tamanho exato e `SHA256SUMS` real.

---

## 10. Estrutura do Repositório, CI & Validação Local

```text
lottus-os/
├── Cargo.toml                         # Workspace Cargo v1.0.0 (Edition 2024, MIT OR Apache-2.0, #![forbid(unsafe_code)])
├── crates/                            # 12 bibliotecas Rust (lottus-core, lottus-store-core com AppStream/ODRS/AUR, etc.)
├── apps/
│   ├── lottus-cli/                    # CLI unificada `lottus` (ativa na ISO)
│   ├── lottus-store/                  # Backend unificado `lottus-store-backend` (ativo na ISO)
│   └── lottus-{control,files,fps,games,music,shell,ui-demo,view}/  # Apps legados/referência (fora da ISO padrão)
├── daemons/lottusd/                   # Daemon IPC central `lottusd` (ativo na ISO)
├── assets/                            # SF-Pro-Rounded-Regular.otf + 3 wallpapers reais Big Sur Purple
├── packaging/
│   ├── boot/                          # GRUB Purple Obsidian, Plymouth PNG RGBA8 e SDDM
│   ├── calamares/                     # Configs Btrfs (@/@home/@snapshots/@log/@pkg), branding Purple Obsidian, Polkit e pós-instalação
│   ├── desktop/                       # Atalhos ativos (lottus-store, lottus-welcome, lottus-update-center, lottus-install)
│   ├── fonts/                         # 99-lottus-rounded.conf + lottus-install-sf-rounded
│   ├── gpu-unlock/                    # Receita DKMS atômica opt-in + lottus-gpu-unlock-ctl
│   ├── pacman/                        # cachyos-mirrorlist oficial
│   ├── plasma/                        # Look-and-Feel, skel (kwinrc, powerdevilrc, gtk-3.0/4.0), dconf, firefox AutoConfig e install-lottus-themes.sh
│   ├── store/                         # UI Qt 6/QML (qt/), catalog.json, Polkit, ícone SVG e STORE_SOURCES_MANIFEST.txt
│   ├── system/                        # CachyOS-Settings sysctl/limits/udev, lottus-apply-performance e lottus-enable-x86-64-v3
│   ├── system-templates/              # Templates pós-instalação: snapper-root.conf, grub-btrfs.conf e ufw-lottus-rules.sh
│   ├── systemd/                       # Units lottusd, lottus-font-cache, lottus-pacman-init e lottus-performance
│   ├── update-center/                 # UI Qt 6/QML (qt/) + helper Polkit escopado (lottus-update-pkexec-helper)
│   ├── wayland/                       # Configurações niri arquivadas em /usr/share/lottus/legacy-niri/
│   └── welcome/                       # UI Qt 6/QML (qt/) + wrapper condicional de 1º boot (lottus-welcome-autostart)
├── iso/                               # Perfil archiso (packages.x86_64, profiledef.sh, grub/, syslinux/) + stage-lottus-payload.sh
├── .github/workflows/                 # ci.yml, build-iso.yml, build-kernel.yml, build-linux-artifacts.yml
└── docs/                              # Guias técnicos oficiais
```

```powershell
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
$env:RUSTDOCFLAGS="-D warnings"; cargo doc --workspace --no-deps
```

---

## 11. Fontes Open Source, Créditos & Licença

### Temas & Ajustes Fixados ([`install-lottus-themes.sh`](packaging/plasma/install-lottus-themes.sh) & `packaging/system/`)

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

**Licença:** código-fonte do workspace Rust e scripts próprios do LottusOS em [`Cargo.toml`](Cargo.toml) sob **`MIT OR Apache-2.0`**; temas, ícones e referências upstream seguem suas respectivas licenças SPDX originais (`MIT`, `GPL-2.0`, `GPL-3.0`, `LGPL-2.1-or-later`, `BSD-3-Clause`).

**Documentação complementar:** [UPDATE_CENTER_ROADMAP.md](docs/UPDATE_CENTER_ROADMAP.md) · [FIRST_BOOT_LIVE_USB.md](docs/FIRST_BOOT_LIVE_USB.md) · [ARCHISO_BOOT.md](docs/ARCHISO_BOOT.md) · [GPU_UNLOCK_ATOMIC.md](docs/GPU_UNLOCK_ATOMIC.md) · [CI_GITHUB_ACTIONS.md](docs/CI_GITHUB_ACTIONS.md) · [CHANGELOG.md](CHANGELOG.md) · [AI_ROADMAP.md](AI_ROADMAP.md).
