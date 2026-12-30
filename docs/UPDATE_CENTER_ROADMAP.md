# LottusOS — Roadmap de Aplicativos Nativos, Instalador & Update Center

Após a validação em hardware real (Xeon + RTX 3060 via Ventoy), o **LottusOS 1.0 Obsidian** consolidou uma arquitetura limpa sobre **KDE Plasma 6 Wayland** (estética *Lottus Corp — macOS Big Sur Purple* com fonte `SF Pro Rounded`), **eliminando duplicações de interface** com o Plasma.

## 1. Decisão Arquitetural (Zero Duplicação)
- **Configurações, Telas/HDR, Rede, Som e Apps Diários 100% Nativos do KDE Plasma 6:**
  - Configurações de sistema, monitores e HDR via **Configurações do Sistema / KScreen**;
  - Arquivos via **Dolphin**, imagens via **Gwenview**, música via **Elisa**, vídeo via **Haruna**;
  - Overlay de FPS e telemetria em jogos via **MangoHud / GOverlay**.
- **Apps GUI Rust legados removidos da sessão padrão e do dock** (preservados no repositório como legado/referência, fora da instalação padrão): `lottus-control`, `lottus-fps`, `lottus-music`, `lottus-view` e `lottus-files`.
- **Camada Rust enxuta e estratégica mantida na distro:**
  - `lottusd` (daemon IPC/serviços de sistema), `lottus` (`lottus-cli` / `lottus doctor`), **`lottus-store`** (loja unificada) e **`lottus-gpu-unlock`** (DKMS atômico estritamente *opt-in*, `lottus.gpu_unlock=0` por padrão).

## 2. Etapa 1 — Kernel Duplo (`linux-cachyos` + `linux-lts`) & Fundação Anti-Quebra (Concluída)
- Repositório oficial `[cachyos]` genérico `x86_64` (compatível com qualquer CPU; otimização opcional via `lottus-enable-x86-64-v3 --dry-run/--apply` pós-instalação).
- Par de kernels: **`linux-cachyos`** (padrão gaming) + **`linux-lts`** (recuperação estável e modo Safe Graphics), ambos com suporte completo a `nvidia-open-dkms` e early KMS (`nvidia-drm`).
- Fundação anti-quebra instalada na ISO: `btrfs-progs`, `snapper`, `snap-pac`, `grub-btrfs`, `inotify-tools` e `ufw` (templates em `/usr/share/lottus/system-templates/`, sem forçar snapshots sobre o Live ISO overlayfs).
- Boot limpo sem marca KDE (`ksplashrc` `Engine=none`) e sem popup interativo de timezone (`systemd-firstboot.service` mascarado + `/etc/localtime` neutro + `/etc/locale.conf`).

## 3. Etapa 2 & Etapa 2.5 — `lottus-store` Unificada, Energia Máximo Desempenho & Botões `XIA` à Direita (Concluídas)
- **Loja unificada Qt 6/QML + Rust (`lottus-store` + `lottus-store-backend`):** catálogo completo do Flathub API v2 (3.400+ apps paginados), Arch/CachyOS com `archlinux-appstream-data` local, busca AUR RPC v5 opt-in (somente consulta segura com badge âmbar), curadoria expandida de 56 apps validados, ícones em cache persistente (`~/.cache/lottus-store/icons/`), descrições sanitizadas, screenshots, seletor de origem, avaliações reais **ODRS**, aba **Gaming & Proton** (GE-Proton + Proton-CachyOS com SHA-512) e atualizações em 4 camadas via Polkit (`lottus-store-pkexec-helper`, trava `/var/lib/pacman/db.lck`).
- **Energia Máximo Desempenho:** `power-profiles-daemon` nativo no Plasma 6 + `lottus-apply-performance` / `lottus-performance.service` (`performance` + `cpupower`) + `powerdevilrc` compatível com Unlock Turbo Boost da BIOS.
- **Consistência Visual macOS à Direita (`XIA`):** KWin `ButtonsOnRight=XIA` + `WhiteSur-gtk-theme` (`WhiteSur-Dark-purple`) + GTK3/GTK4/dconf `:close,minimize,maximize` + Firefox reversível.

## Política Viva de Documentação (`README.md`)
Toda etapa futura que alterar pacotes, configurações de sistema, interface ou gerar nova ISO **deve atualizar o `README.md`** (inventário da ISO, Changelog cronológico, Roadmap e bloco do Artifact/`SHA256SUMS` após a conclusão do `full-iso`).

## 4. Etapa 3 — Instalador Calamares Btrfs + Lottus Welcome + Lottus Update Center + Firefox AutoConfig (Concluída)
- **Calamares com Btrfs + Snapper + `grub-btrfs`:** `cachyos-calamares-next` (Qt 6, `[cachyos]`) com subvolumes `@` (`/`), `@home` (`/home`), `@snapshots` (`/.snapshots`), `@log` (`/var/log`) e `@pkg` (`/var/cache/pacman/pkg`), `compress=zstd`/`noatime`, pós-instalação `lottus-calamares-postinstall` (dual-kernel `mkinitcpio -P`, GRUB Purple Obsidian com `lottus.gpu_unlock=0`, Snapper + `grub-btrfsd` + UFW com `tailscale0`, snapshot inicial *"Base LottusOS recém-instalada"* e flag `~/.config/lottus/first-boot-pending`).
- **Lottus Welcome (`/usr/bin/lottus-welcome`, Qt 6/QML):** 5 telas em PT-BR (fuso Cuiabá/Brasília + KScreen, players de vídeo/música 0/1/2 + `xdg-mime default`, Gaming extras, Dev & IA sob escolha e Perfis/Resumo em 3 listas com Exportar/Importar `setup-profile.json` e reconciliação com trava offline).
- **Lottus Update Center (`/usr/bin/lottus-update-center`, Qt 6/QML + `/usr/bin/lottus-update-pkexec-helper`):** 4 camadas com snapshot Btrfs pré-update e gate `mkinitcpio` + `dkms status` nos 2 kernels antes de liberar *"Reiniciar agora"*, Pontos de Restauração e Saúde & Avançado (`lottus-gpu-unlock` e `x86-64-v3` opt-in com snapshot).
- **Firefox AutoConfig (`lottus-autoconfig.js` + `lottus.cfg` + `lottus-firefox-vaapi.sh`):** 100% `defaultPref(...)` (GPU/NVDEC 4K, HTTP/3, KDE Portals, zero `lockPref`/pipelining/DoH forçado) + variáveis NVIDIA condicionais.

## 5. Etapa 4 — Repositório `[lottus-repo]` Assinado & Publicação Contínua
- Repositório `[lottus-repo]` assinado com GPG + `publish-repo.yml` / `release-feed.json` + rebuild mensal automatizado.
