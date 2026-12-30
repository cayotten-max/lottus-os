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

## 4. Etapa 3 — Instalador Calamares Btrfs + Lottus Welcome + Update Center
- **Calamares com Btrfs + Snapper + `grub-btrfs`:** layout automático de subvolumes (`@`, `@home`, `@cache`, `@log`, `@.snapshots`), aplicando `/usr/share/lottus/system-templates/{snapper-root.conf,grub-btrfs.conf}` e configurando GRUB com rollback nativo de snapshots.
- **Lottus Welcome (Primeiro Login Pós-Instalação):**
  - Seletor visual de fuso horário (timezone) e idioma;
  - Perfis de aplicativos curados (Gaming, Produtividade, Criatividade, IA Local);
  - Detecção de CPU com botão opcional seguro para habilitar `x86-64-v3` (`lottus-enable-x86-64-v3`);
  - Atalho seguro para documentação e opt-in explícito do `lottus-gpu-unlock`.

## 5. Etapa 4 — Lottus Update Center em Camadas
- **Camada 1 — Verificador Passivo & CLI (`lottus update check`):** checagem leve (`checkupdates` + `flatpak remote-ls --updates`) sem consumo de GPU em repouso.
- **Camada 2 — Fila Transacional com Snapshot Pré-Update (`lottus update apply`):**
  1. Cria snapshot Btrfs pré-transação via `snapper`/`snap-pac`;
  2. Atualiza sistema/kernels (`linux-cachyos`, `linux-lts`) e valida rebuild DKMS do `nvidia-open-dkms` (e do `lottus-gpu-unlock` se ativo por opt-in) antes de liberar o reboot;
  3. Atualiza aplicativos Flatpak (`flatpak update -y`) e firmware (`fwupdmgr`, opcional);
  4. Atualiza entradas do GRUB (`grub-btrfs`).
- **Camada 3 — Notificador Plasma 6 (System Tray / Kirigami):** integração nativa ao System Tray com opção *"Atualizar ao Reiniciar"* para upgrades críticos de kernel/NVIDIA/Plasma 6.
