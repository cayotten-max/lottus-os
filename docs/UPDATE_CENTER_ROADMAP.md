# Lottus Update Center — Plano Arquitetural (Pós-Validação Live Hardware)

O **Lottus Update Center** será o centralizador seguro e atômico de atualizações do **LottusOS (Lottus Corp — Purple Obsidian)** sobre KDE Plasma 6 Wayland, evoluindo sobre o daemon `lottusd` e a CLI `lottus` sem quebrar a compatibilidade com o terminal Arch (`pacman`/`flatpak`).

## 1. Objetivos Principais
- **Atualizações Seguras com Snapshot Pré-Transação:** antes de aplicar atualizações de kernel (`linux-lottus`/`linux`), driver NVIDIA (`nvidia-open-dkms`) ou Plasma 6, cria automaticamente um snapshot Btrfs read-only (via `snapper`/`btrfs`) registrando entrada de rollback no GRUB.
- **Unificação de Fontes Sem Conflito:** coordena em fila única e verificando `/var/lib/pacman/db.lck`:
  1. Pacotes oficiais Arch (`pacman -Syu`) e repositório `lottus-repo` (`linux-lottus`, `lottusd`, apps nativos);
  2. Aplicativos Flatpak (`flatpak update -y`);
  3. Firmware de placa-mãe/NVMe (`fwupdmgr`, opcional);
  4. Temas visuais Lottus Corp (sincronização de commits fixados de `WhiteSur-kde`, ícones e wallpapers).
- **Respeito Estrito ao Contrato Atômico do `lottus-gpu-unlock`:** nunca ativa o módulo durante updates; se estiver ativo por opt-in, valida reconstrução DKMS contra os novos headers antes de autorizar o reboot e mantém `lottus.gpu_unlock=0` como fallback permanente no GRUB.

## 2. Arquitetura (Rust Backend + Qt/QML / Plasma Tray)
- **Motor (`daemons/lottusd` + `crates/lottus-store-core`):**
  - Agendamento leve (`systemd` timer diário somente leitura `checkupdates` + `flatpak remote-ls --updates`, zero uso de GPU em repouso).
  - Contrato IPC (`IpcRequest::UpdateCheck`, `UpdatePlan`, `UpdateApply`, `UpdateRollbackList`) exposto também via `lottus update check|apply|rollback`.
- **Interface Nativa Plasma 6 (Qt6/QML / Kirigami + Tray Notifier):**
  - Notificação discreta no System Tray do Plasma 6 quando houver atualizações de segurança, driver NVIDIA ou apps.
  - Visualização clara de categorias (*Sistema & Kernel*, *Driver NVIDIA & Gaming*, *Apps & Flatpak*) com changelog resumido, estimativa de download e botão **Criar Snapshot & Atualizar**.
  - Opção **"Atualizar ao Reiniciar"** (`systemd` offline-update) para upgrades críticos de Mesa/NVIDIA/Plasma 6 sem risco de crash na sessão gráfica ativa.

## 3. Fases de Entrega
1. **Fase U1 — Verificador Passivo & CLI (`lottus update check`):** detecção segura sem root (`checkupdates` + `flatpak`) e relatório JSON via `lottusd`.
2. **Fase U2 — Snapshot Btrfs + Fila Transacional (`lottus update apply`):** proteção de `db.lck`, validação DKMS (`nvidia-open-dkms`) e resumo pós-update.
3. **Fase U3 — App Kirigami/QML + Applet Plasma 6:** interface Lottus Obsidian com fonte `SF Pro Rounded`, ícones `WhiteSur-purple-dark` e integração nativa com o System Tray.
