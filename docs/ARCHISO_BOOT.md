# LottusOS ArchISO & Tema de Boot Silencioso Purple Obsidian

Este documento descreve a arquitetura oficial da imagem bootável (`.iso`) do **LottusOS (*Obsidian Lotus*)**, o tema de boot silencioso **Purple Obsidian** (GRUB + Plymouth + `greetd`) e como validar ou gerar a ISO completa no GitHub Actions.

> **Regra 4 do Roadmap:** O `gpu-unlock` **não é incluído** nesta ISO inicial. Ele permanece reservado para a **Fase 7 (90% → 100%)**, após a validação do primeiro boot real em hardware na Etapa 6.2.

---

## 1. Estrutura da Receita ISO & Boot

| Caminho | Função |
| --- | --- |
| `packaging/boot/plymouth/lottus/` | Tema Plymouth **Purple Obsidian** (`#0B0714` → `#140E24`, acento `#8B5CF6`/`#A855F7`, escala HiDPI/4K automática, sprites `logo.png` / `progress-bg.png` / `progress-bar.png`) |
| `packaging/boot/plymouth/plymouthd.conf` | Define `Theme=lottus` e `ShowDelay=0` para boot sem cintilação |
| `packaging/boot/grub/` | Tema gráfico GRUB (`theme.txt` + `background.png`) e `grub.default` com parâmetros de boot silencioso + NVIDIA Early KMS (`nvidia_drm.modeset=1 nvidia_drm.fbdev=1`) |
| `packaging/boot/greeter/` | `greetd-live.toml` (auto-login na sessão `lottus-session` do Live ISO + fallback `tuigreet`), `greetd-installed.toml` e perfil opcional `sddm-lottus.conf` |
| `iso/profile/` | Perfil oficial `mkarchiso` (`profiledef.sh`, `pacman.conf`, `packages.x86_64`, `grub/`, `syslinux/`, `airootfs/`) |
| `iso/scripts/stage-lottus-payload.sh` | Script idempotente que copia todo o `packaging/`, `assets/wallpapers/`, os 10 binários release e o `[lottus-repo]` opcional para o `airootfs` antes do `mkarchiso` |

---

## 2. Modos de Boot da ISO (UEFI GRUB & BIOS Syslinux)

Ambos os bootloaders (`uefi.grub` + `bios.syslinux`, além de `loopback.cfg` compatível com Ventoy) oferecem dois perfis imediatos:

1. **LottusOS (4K HDR / NVIDIA Wayland)** *(Padrão)*:
   - Parâmetros: `quiet splash loglevel=3 rd.udev.log_priority=3 vt.global_cursor_default=0 nvidia_drm.modeset=1 nvidia_drm.fbdev=1`
   - Early KMS configurado em `/etc/mkinitcpio.conf.d/lottus.conf` (`nvidia nvidia_modeset nvidia_uvm nvidia_drm` + hook `plymouth`) e `/etc/modprobe.d/nvidia-lottus.conf`.
   - Inicia automaticamente o compositor Rust `niri` + **`lottus-shell`** em 165Hz sob o usuário live `lottus` (criado declarativamente via `systemd-sysusers` sem sobrescrever contas de sistema).
2. **LottusOS (Safe Graphics / nomodeset)** *(Rede de Segurança)*:
   - Parâmetros: `nomodeset nouveau.modeset=0 nvidia_drm.modeset=0 loglevel=3`
   - Garante boot limpo para diagnóstico ou instalação em placas de vídeo diversas.

---

## 3. Como Validar ou Gerar a ISO no GitHub Actions

O workflow [`.github/workflows/build-iso.yml`](../.github/workflows/build-iso.yml) opera em dois modos:

### A. `validate-only` (Padrão Rápido)
- Libera ~25 GB no runner `ubuntu-latest`.
- Sobe `archlinux:base-devel`, instala `archiso`, valida `bash -n`, finais de linha **LF**, **Regra 4** (zero `gpu-unlock`), executa `stage-lottus-payload.sh` em `/tmp/lottus-iso-stage`, verifica todos os arquivos finais de `airootfs/`, valida `profiledef.sh` / `mkarchiso` e publica `ISO_VALIDATION_REPORT.txt`.

### B. `full-iso` (ISO Bootável Real)
- Acionável via **Actions → Build LottusOS Bootable ISO (archiso) → Run workflow → `build_mode = full-iso`** (ou via tag `iso-v*`).
- Roda `docker run --privileged` em `archlinux:base-devel`, compila os **10 binários Rust em `--release`**, executa `stage-lottus-payload.sh`, gera `lottusos-*.iso` via `mkarchiso -v`, calcula `SHA256SUMS` e publica como Artifact para gravação em pendrive Live (Etapa 6.2).
