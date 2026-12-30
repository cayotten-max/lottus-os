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

## 3. Etapa 2 — `lottus-store` (Loja Unificada Estilo Bazaar / Big Sur Purple)
- Evolução do `lottus-store` como vitrine unificada para pacotes Arch/`[cachyos]`, Flathub/Flatpak e AUR.
- Proteção obrigatória de trava `/var/lib/pacman/db.lck` e execução via daemon `lottusd` / `pkexec`.
- Interface limpa em estética Big Sur Purple com `SF Pro Rounded`, categorias curadas (Gaming, Criatividade, Multimídia, IA Local, Utilitários) e instalação em 1 clique.

## 4. Etapa 3 — Instalador Calamares Btrfs + Lottus Welcome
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
