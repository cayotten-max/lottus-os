# Primeiro Boot Real — Pendrive Live USB do LottusOS (Obsidian Lotus)

Este guia prático conduz o teste completo da **primeira ISO bootável real do LottusOS** em hardware físico (**Intel Xeon + NVIDIA RTX 3060 + 2 Monitores 4K HDR**) **sem alterar nem formatar o seu Windows**.

> **Segurança de Fase (Regra 4):** Esta ISO Live ainda não inclui `gpu-unlock`. Após validar o boot real estável, avançaremos para a **Fase 7** (`lottus-gpu-unlock` atômico + Lottus AI Hub).

---

## 1. Baixar a `.iso` e Conferir a Integridade (`SHA256SUMS`)

1. No GitHub, abra a aba **Actions** → **Build LottusOS Bootable ISO (archiso)** → clique no run concluído em modo **`full-iso`**.
2. Em **Artifacts**, baixe `lottusos-iso-full-iso-<numero>.zip` e extraia em uma pasta (ex.: `C:\Downloads\lottusos-iso\`).
3. No **Windows PowerShell**, confira o checksum SHA-256 antes de gravar no pendrive:

```powershell
Set-Location C:\Downloads\lottusos-iso
Get-Content SHA256SUMS
Get-FileHash -Algorithm SHA256 .\lottusos-*.iso
```

O hash exibido por `Get-FileHash` deve coincidir caractere por caractere com o arquivo `SHA256SUMS`.

---

## 2. Gravar no Pendrive (Sem Tocar no Windows)

### Opção A — **Ventoy** *(Recomendado)*
1. Instale o **Ventoy** em um pendrive de 8 GB ou maior (ele cria uma partição de dados comum onde você apenas copia ISOs).
2. Copie o arquivo `lottusos-*.iso` diretamente para a raiz do pendrive Ventoy.
3. Reinicie o PC, abra o menu de boot da placa-mãe (`F8` / `F11` / `F12` / `Del`), selecione o pendrive em modo **UEFI** e escolha `lottusos-*.iso` (a ISO possui `grub/loopback.cfg` compatível com Ventoy).

### Opção B — **Rufus (Modo Imagem DD)**
1. Abra o **Rufus** no Windows e selecione seu pendrive (8 GB+).
2. Em **Seleção de boot**, escolha `lottusos-*.iso`.
3. Clique em **INICIAR** e, quando o Rufus perguntar o modo de gravação, escolha obrigatoriamente **Gravar no modo Imagem DD** (necessário para o layout híbrido `archiso` UEFI/BIOS).
4. Reinicie o PC e dê boot pelo pendrive em modo **UEFI** (com **Secure Boot desativado** na BIOS para módulos NVIDIA DKMS).

---

## 3. Checklist Objetivo do Primeiro Boot Real

Ao ligar pelo pendrive Live (usuário automático `lottus`, senha em branco, `sudo` liberado apenas no Live):

- [ ] **GRUB Purple Obsidian:** verificar o menu gráfico roxo (`#0B0714` / `#8B5CF6`) com as duas opções:
  - **LottusOS (4K HDR / NVIDIA Wayland)** *(padrão — selecione esta primeiro)*
  - **LottusOS (Safe Graphics / nomodeset)** *(rede de segurança caso precise depurar vídeo)*
- [ ] **Plymouth Splash Silencioso:** confirmar o logotipo da flor de lótus em **Purple Obsidian** e barra de progresso suave sem texto de log poluindo a tela.
- [ ] **Sessão Wayland na RTX 3060 + `lottus-shell`:** validar entrada automática no compositor Rust (`niri`) + **`lottus-shell`** (Barra Superior, Dock Magnética 165Hz, Spotlight com `Alt+Space` e Quick Settings).
- [ ] **2 Monitores & 4K HDR 165Hz:** testar `Ctrl+M` no `lottus-shell`, conferir ambos os monitores em `lottus display list` e `lottus control`.
- [ ] **Áudio PipeWire & Rede:** confirmar áudio em `lottus-music` / `wpctl status` e conexão via `NetworkManager`.
- [ ] **Diagnóstico Oficial (`lottus-first-boot-check` / `lottus doctor`):** abra o terminal no Live e rode:

```bash
lottus-first-boot-check
```

O comando executa `lottus doctor --save-report /home/lottus/lottus-first-boot-report.txt` checando todos os **6 pilares** (Kernel/NTSYNC/`sched_ext`, Vídeo NVIDIA/Wayland Early KMS, Monitores, PipeWire, Daemon `lottusd`/IPC e Gaming Stack/Vulkan ICD) e salva o relatório limpo pronto para copiar ao pendrive ou enviar de volta ao Windows para auditoria.
