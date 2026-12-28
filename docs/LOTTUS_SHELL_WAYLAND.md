# `lottus-shell` — Desktop Shell Wayland 165Hz, 2 Monitores & 4K HDR

O **`lottus-shell`** é o ambiente de área de trabalho oficial do **LottusOS (*Obsidian Lotus*)**, construído 100% em Rust seguro (`#![forbid(unsafe_code)]`) sobre `iced` (`wgpu`), `lottus-ui-kit`, `lottus-motion` (165Hz / orçamento de `6,06 ms`) e `lottus-shell-core`.

---

## 1. Arquitetura Modular

| Componente | Caminho | Responsabilidade |
| --- | --- | --- |
| **Motor do Shell** | `crates/lottus-shell-core` | Física magnética da Dock 165Hz (`dock.rs`), gerenciador multi-monitor/workspaces (`workspace.rs`), Spotlight + parser XDG `.desktop` (`launcher.rs`), estado da Barra Superior/Quick Settings (`panel.rs`) e gerador de ambiente NVIDIA Wayland 4K HDR (`wayland_session.rs`) |
| **App Desktop** | `apps/lottus-shell` | Interface gráfica 165Hz (Top Bar, Dock Magnética, Spotlight, Quick Settings e Simulador/Palco de 2 Monitores) — roda tanto em sessão Wayland Linux quanto como prévia interativa nativa no Windows |
| **Sessão Wayland** | `packaging/wayland/` | `lottus.desktop` (SDDM/greetd), `lottus-session` (variáveis NVIDIA + 4K HDR + D-Bus/systemd) e `lottus-compositor.kdl` (layout 2 monitores para compositor Rust `niri`) |
| **Serviço User** | `packaging/systemd/lottus-shell.service` | Unit `systemd --user` integrada a `graphical-session.target` e `lottusd-user.service` |
| **Telemetria & CLI** | `lottus-ipc` + `lottusd` + `lottus-cli` | Comando `lottus shell status [--json]` para diagnóstico instantâneo da sessão |

---

## 2. Fluxo da Sessão Wayland NVIDIA + 2 Monitores + 4K HDR

Ao selecionar **LottusOS (Wayland 4K HDR)** no display manager (`greetd` / `SDDM`), `/usr/share/wayland-sessions/lottus.desktop` inicia `/usr/bin/lottus-session`:

1. Exporta todas as variáveis de ambiente canônicas para **NVIDIA Explicit Sync + Wayland + 4K HDR**:
   - `XDG_SESSION_TYPE=wayland`, `XDG_CURRENT_DESKTOP=Lottus`, `XDG_SESSION_DESKTOP=lottus`
   - `GBM_BACKEND=nvidia-drm`, `__GLX_VENDOR_LIBRARY_NAME=nvidia`, `WLR_RENDERER=vulkan`
   - `ENABLE_HDR_WSI=1`, `DXVK_HDR=1`
   - `ELECTRON_OZONE_PLATFORM_HINT=auto`, `QT_QPA_PLATFORM=wayland`, `MOZ_ENABLE_WAYLAND=1`
2. Propaga o ambiente ao `dbus-update-activation-environment` e ao `systemd --user`, iniciando `lottusd-user.service`.
3. Carrega o compositor Wayland em Rust maduro (`niri` com `lottus-compositor.kdl` de 2 monitores `DP-1` 4K HDR @ 165Hz 150% + `HDMI-A-1` 1440p @ 165Hz 100%, ou fallback para `cosmic-comp` / sessão Wayland ativa).
4. Inicia `/usr/bin/lottus-shell` sobre o compositor com bordas arredondadas Purple Obsidian (`#9D4EDD` → `#C77DFF`) e política estrita de **GPU Idle (0 redraws)** quando todas as molas de 165Hz estão em repouso.

---

## 3. Atalhos de Teclado

### Dentro do `lottus-shell` (Windows Prévia & Linux)
| Atalho | Ação |
| --- | --- |
| `Alt + Space` ou `Super` | Abrir / fechar o **Spotlight** |
| `↑` / `↓` + `Enter` | Navegar e executar resultados do **Spotlight** |
| `Esc` | Fechar Spotlight ou Quick Settings |
| `Ctrl + 1` .. `Ctrl + 4` | Alternar workspace no monitor focado |
| `Ctrl + M` | Alternar visão **Monitor Focado** ↔ **2 Monitores Lado a Lado** |
| `Ctrl + Shift + Q` | Abrir / fechar **Quick Settings** |

### Compositor `niri` (`packaging/wayland/lottus-compositor.kdl`)
- `Mod + Space`: abre Spotlight (`lottus-shell --spotlight`)
- `Mod + F` / `Mod + G` / `Mod + M` / `Mod + S` / `Mod + C`: abre `lottus-files`, `lottus-games`, `lottus-music`, `lottus-store`, `lottus-control`
- `Mod + 1..4` / `Mod + ← / →`: troca de workspace e foco entre Monitor 1 (4K HDR) e Monitor 2

---

## 4. Executando & Diagnosticando

```bash
# Prévia desktop interativa ao vivo (Windows RTX 3060 ou Linux):
cargo run -p lottus-shell

# Diagnóstico de sessão Wayland, compositor, monitores e HDR via daemon lottusd:
lottus shell status
lottus shell status --json
```
