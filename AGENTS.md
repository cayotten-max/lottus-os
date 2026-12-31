# AGENTS.md — Diretrizes, Arquitetura e Guardrails do LottusOS

Este documento define as regras imutáveis do projeto **LottusOS 1.0 Obsidian** (`cayotten-max/lottus-os`). Qualquer agente ou desenvolvedor atuando neste repositório deve preservar integralmente todos os guardrails abaixo.

---

## 1. Filosofia & Guardrails Imutáveis

- **Base do sistema:** Arch Linux + repositório oficial **`[cachyos]`** genérico `x86_64` para compatibilidade universal na ISO. Otimização `[cachyos-v3]` é **estritamente opt-in pós-instalação** via `/usr/local/bin/lottus-enable-x86-64-v3`.
- **Foco:** uso diário simples (**jogos, vídeos 4K HDR e downloads**), com **estabilidade acima de tudo**.
- **Zero bloat e zero placebo:**
  - **Proibido** instalar ou ativar `ananicy-cpp` em conjunto com `gamemode`.
  - **Proibido** usar `mitigations=off` em qualquer configuração de boot (`grub.cfg`, `loopback.cfg`, `syslinux`, `/etc/default/grub` ou `lottus-calamares-postinstall`).
  - **Proibido** instalar `tuned-ppd` em conflito com `power-profiles-daemon`.
  - **Sem duplicação de apps:** os protótipos GUI Rust legados (`lottus-control`, `lottus-fps`, `lottus-music`, `lottus-view`, `lottus-files`, `lottus-games`, `lottus-shell` e configs `niri`) devem permanecer arquivados fora da sessão padrão, da dock e de `/usr/share/applications/`. Apps diários são 100% nativos KDE/Linux (`Dolphin`, `Gwenview`, `Elisa`/`Strawberry`, `Haruna`/`VLC`, Configurações do Sistema/`KScreen`, `MangoHud`/`GOverlay`).
- **Foco de hardware:** alvo primário atual em **NVIDIA** (Wayland + RTX + `nvidia-open-dkms` + `libva-nvidia-driver`), mantendo arquitetura limpa e **fallback seguro para AMD no futuro** — nada deve exigir GPU NVIDIA para dar boot ou abrir sessão, e ajustes específicos de NVIDIA (ex.: `lottus-firefox-vaapi.sh`) devem ser condicionais à presença de `/sys/module/nvidia` e ausência de `nomodeset`.

---

## 2. Identidade Visual & Experiência Desktop

- **Estética:** minimalismo **macOS Big Sur Roxo** + paleta **Purple Obsidian** (`#0B0714` base, `#130D21` surface, `#8B5CF6` / `#A855F7` violet).
- **Tipografia:** **`SF Pro Rounded`** embarcada (`packaging/fonts/99-lottus-rounded.conf` + `lottus-font-cache.service`); `fc-match sans-serif` deve resolver para `SF Pro Rounded`.
- **Janelas nativas KWin sem chrome duplicado:**
  - Botões macOS **à direita** (`ButtonsOnLeft=` vazio, `ButtonsOnRight=XIA`: vermelha → amarela → verde) consistentes em KWin/Aurorae (`WhiteSur-dark`), GTK3/GTK4 (`WhiteSur-Dark-purple` + `dconf`: `:close,minimize,maximize`) e Firefox (`userChrome.css`).
  - **Proibido** `window_traffic_lights` ou `FramelessWindowHint` nos apps nativos Qt 6/QML (`lottus-store`, `lottus-welcome`, `lottus-update-center`).
- **Boot e sessão limpos:**
  - `ksplashrc` com `Engine=none` e `Theme=None`;
  - `systemd-firstboot.service` mascarado (`/dev/null`) e `/etc/localtime -> /usr/share/zoneinfo/UTC` no Live ISO;
  - Plymouth Purple Obsidian 100% em PNG RGBA8 (proibido `Image.Text`);
  - Plano de energia **Máximo Desempenho** (`power-profiles-daemon` + `lottus-performance.service` + `powerdevilrc`), sem desabilitar Turbo Boost nem escrever MSRs.

---

## 3. Arquitetura & Contratos Preservados (Etapas 1, 2, 2.5 e 3)

- **Core em Safe Rust (`#![forbid(unsafe_code)]`, `argv` puro):**
  - Binários ativos na ISO: `lottusd`, `lottus` (`lottus-cli`) e `lottus-store-backend` (`crates/lottus-core`, `crates/lottus-store-core`, etc.).
- **Interfaces nativas em Qt 6 / QML (não-root + elevação Polkit escopada):**
  - **`lottus-store`** (`packaging/store/qt/`): Flathub API v2 paginado, Arch/CachyOS via `archlinux-appstream-data`, AUR RPC v5 opt-in (nunca compila PKGBUILD como root), avaliações reais ODRS (zero notas inventadas), GE-Proton e Proton-CachyOS com verificação obrigatória **SHA-512**, helper Polkit bloqueando injeção de flags e remoção de pacotes críticos.
  - **`lottus-welcome`** (`packaging/welcome/qt/`): 1º boot instalado condicional (`~/.config/lottus/first-boot-pending`), fuso horário, mídia (0/1/2 players + `xdg-mime default`), Gaming Extras, Dev & IA opt-in, Exportar/Importar perfil e reconciliação com trava offline.
  - **`lottus-update-center`** (`packaging/update-center/qt/`): atualizações em 4 camadas, snapshot Btrfs pré-update, gate dual-kernel `dkms`/`mkinitcpio`, Pontos de Restauração (Snapper/`grub-btrfs`) e Saúde & Avançado com Polkit estrito (`lottus-update-pkexec-helper`).
- **Dual Kernel + `nvidia-open-dkms` + Dual `initramfs`:**
  - `linux-cachyos` (padrão) + `linux-lts` (recuperação), com `nvidia-open-dkms` compilado e validado (`dkms status` + `modinfo`) em **ambos** os kernels.
  - Ambos os `initramfs` (`initramfs-linux-cachyos.img` e `initramfs-linux-lts.img`) devem conter hooks `udev`, `plymouth`, `keymap`, `archiso`, `archiso_loop_mnt` e o módulo `nvidia-drm`, **sem** hooks `systemd` initrd.
- **Instalador Calamares Btrfs (`cachyos-calamares-next`):**
  - Layout obrigatório de **5 subvolumes Btrfs** em `packaging/calamares/modules/mount.conf`: `/@` (`/`), `/@home` (`/home`), `/@snapshots` (`/.snapshots`), `/@log` (`/var/log`) e `/@pkg` (`/var/cache/pacman/pkg`).
  - Os 14 `.conf` de `packaging/calamares/modules/` são preparados em `/usr/share/lottus/calamares/modules/` pelo `iso/scripts/stage-lottus-payload.sh` e aplicados pós-`pacstrap` via hook ALPM `PostTransaction` (`packaging/calamares/99-lottus-calamares-config.hook` → `/etc/pacman.d/hooks/99-lottus-calamares-config.hook`), evitando conflitos de arquivo com `cachyos-calamares-next` no `pacman` e preservando `machineid.conf`, `luksbootkeyfile.conf` e `umount.conf` upstream.
  - `packaging/calamares/lottus-calamares-postinstall` remove artefatos exclusivos do Live (incluindo o hook ALPM e `/usr/share/lottus/calamares/`), regera os dois `initramfs` com Btrfs/Plymouth/`nvidia-drm`, configura GRUB, Snapper, `grub-btrfsd`, UFW e cria o snapshot inicial.
- **Firefox AutoConfig reversível:**
  - `packaging/plasma/firefox/lottus-autoconfig.js` + `lottus.cfg` devem usar **exclusivamente `defaultPref(...)`** (proibido `lockPref`, `network.http.pipelining` e `network.trr.mode` forçado).
  - Variáveis NVDEC/VA-API (`lottus-firefox-vaapi.sh`) são aplicadas apenas quando `/sys/module/nvidia` está carregado e sem `nomodeset`.
- **Hardening & Opt-in:**
  - **UFW** ativo por padrão (`DROP` na entrada, saída/DHCP/DNS/mDNS e `tailscale0` liberados) + **Snapper** / `snap-pac` / `grub-btrfs`.
  - **`lottus.gpu_unlock=0`** obrigatório em todas as entradas de boot, com blacklist padrão em `/etc/modprobe.d/99-lottus-gpu-unlock-disabled.conf` (estritamente opt-in; nunca pré-instalar `gpu-unlock` na ISO).

---

## 4. Fluxo de Build e Validação Local via Docker (Fallback ao GitHub Actions)

Sempre que o GitHub Actions estiver degradado ou para validação rápida em hardware local (Ubuntu/Linux com Docker Engine nativo e **≥ 25–30 GB livres em disco**), reproduza exatamente os gates de `.github/workflows/build-iso.yml` e `.github/workflows/ci.yml` usando um container privilegiado `archlinux:latest`:

1. **Preparar container limpo (repo em `:ro` para evitar sujeira de root no workspace):**
   ```bash
   mkdir -p ./out
   docker run -d --name lottus-iso-builder --privileged \
     -v "$(pwd):/work:ro" \
     -v "$(pwd)/out:/out" \
     archlinux:latest sleep infinity
   ```
   - Mantenha `CARGO_HOME`, `CARGO_TARGET_DIR`, `iso-stage` e `iso-work` em `/build` dentro do container.
2. **Gate 1 — Equivalente a `validate-only` + CI:**
   - Rust: `cargo fmt --all -- --check`, `cargo check --workspace --all-targets --locked`, `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings` e `cargo build --release --locked -p lottusd -p lottus-cli -p lottus-store` + `ldd`.
   - Qt 6/QML: zero chrome duplicado, `qmllint`, build Release + `ldd` + `QT_QPA_PLATFORM=offscreen <bin> --smoke-test` para `lottus-store`, `lottus-welcome` e `lottus-update-center`.
   - Guardrails: `bash -n` em todos os scripts, Polkit Store/Update, YAML Calamares (5 subvolumes Btrfs), Firefox AutoConfig, `xdg-mime default`/`query default`, LF endings, Phase 7 (`lottus.gpu_unlock=0`, zero `mitigations=off`), bootstrap `[cachyos]`, `pacman -Si` em `packages.x86_64` + `catalog.json` + Welcome, e compilação real dual-kernel `nvidia-open-dkms` (`dkms status` + `modinfo` em `linux-cachyos` e `linux-lts`).
3. **Gate 2 — `full-iso` completo em `./out/`:**
   - Executar `stage-lottus-payload.sh --bin-dir /build/target/release --install-github-themes` e `mkarchiso -v -w /build/iso-work -o /out /build/iso-stage`.
   - Antes de remover `/build/iso-work`, validar **dentro do `airootfs`** e dos `initramfs`:
     - `lsinitcpio` nos dois kernels (`archiso`, `archiso_loop_mnt`, `udev`, `nvidia-drm`, sem `systemd` initrd);
     - Os 14 `.conf` do Calamares via `cmp -s` + 5 subvolumes Btrfs em `mount.conf` + integridade de `machineid.conf`, `luksbootkeyfile.conf` e `umount.conf`;
     - `dkms status` + `modinfo` nos dois kernels, `fc-match sans-serif => SF Pro Rounded`, `ldd` e `--smoke-test` headless nos apps Qt 6/QML + checks do `lottus-store-backend`.
   - Salvar a `.iso` **inteira** (sem split local; o split em partes de `1800M` aplica-se apenas ao upload de GitHub Pre-release) + `SHA256SUMS` em `./out/`, ajustar ownership para o usuário host e validar `sha256sum -c SHA256SUMS`.
4. **Limpeza:** remover o container temporário (`docker rm -f lottus-iso-builder`).

---

## 5. Convenções de Git & Documentação

- **Finais de linha:** estritamente **LF** (`\n`) em todos os scripts, YAML, configs e hooks (validado no CI).
- **Artefatos locais fora do Git:** nunca versionar `./out/`, `*.iso`, `target/` ou caches temporários.
- **`README.md` vivo:** toda mudança que alterar pacotes, configurações de sistema/desktop, serviços ou gerar nova ISO deve manter o `README.md` sincronizado (Seção 9).
