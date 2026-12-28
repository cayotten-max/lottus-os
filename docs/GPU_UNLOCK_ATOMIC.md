# Módulo `lottus-gpu-unlock` Atômico — Contrato de Segurança da Fase 7

> **Status:** Implementado na **Etapa 7.1 (95.0%)** — estritamente **opt-in**, isolado via `DKMS` e com **rollback instantâneo**.

## 1. Contrato de Segurança Atômica (Fase 7)

Ao avançar das Fases 1–6 (Regra 4) para a Fase 7, o LottusOS adota 4 garantias rígidas para impedir qualquer risco ao boot ou à estabilidade do sistema:

1. **Kernel `linux-lottus` 100% Limpo e Independente:** a receita em `packaging/kernel/linux-lottus/` permanece sem nenhum patch ou código hardcoded de `gpu-unlock`.
2. **Isolamento Total em Pacote DKMS Próprio (`packaging/gpu-unlock/`):** o pacote `lottus-gpu-unlock-dkms` compila contra `linux-lottus-headers` ou `linux-headers` padrão do Arch Linux, com `AUTOINSTALL="yes"` e **`REMAKE_INITRD="no"`** (nunca altera o initramfs automaticamente).
3. **Opt-in Estrito por Padrão:** tanto no Live ISO (`lottus.gpu_unlock=0` no GRUB/Syslinux) quanto na instalação do pacote (`/etc/modprobe.d/99-lottus-gpu-unlock-disabled.conf`), o módulo inicia **desativado (`Gaming Puro — Padrão Seguro`)** até o opt-in explícito do usuário.
4. **Transações Atômicas & Rollback Instantâneo:** toda alteração em `/etc/modprobe.d/` e `/etc/modules-load.d/` cria um snapshot atômico em `/var/lib/lottus/gpu-unlock/backup-latest/`, grava via arquivo temporário + `rename` e restaura o estado seguro imediatamente em caso de erro ou rollback.

---

## 2. Perfis de Boot

| Perfil | Estado do `lottus-gpu-unlock` | Uso Recomendado |
| :--- | :--- | :--- |
| **Gaming Puro (Padrão Seguro)** | Desativado / Blacklisted (`lottus.gpu_unlock=0`) | Uso diário, Live USB e jogos competitivos com anti-cheat |
| **IA + Gaming (Opt-in)** | Ativo via `lottus gpu-unlock enable` | Cargas locais de IA na RTX 3060 12GB (Ollama, `llama.cpp`, ComfyUI) |

---

## 3. Pré-requisitos no Arch Linux / LottusOS

- **GPU NVIDIA:** RTX 3060 12GB (Ampere GA106) com `nvidia-open-dkms` + `nvidia-utils`.
- **Headers do Kernel:** `linux-lottus-headers` (kernel oficial do LottusOS) ou `linux-headers` (kernel padrão Arch).
- **DKMS:** pacote `dkms` instalado e compilação validada.
- **UEFI Secure Boot:**
  - **Desativado (recomendado para desenvolvimento/DKMS):** carrega módulos DKMS sem etapa extra.
  - **Ativo:** exige assinatura do módulo com chave **MOK (Machine Owner Key)** cadastrada no UEFI (`mokutil`) ou desativação do Secure Boot na BIOS/UEFI.

---

## 4. Uso via CLI (`lottus gpu-unlock`) e `Lottus Control`

### Pela CLI unificada (`lottus`)

```bash
# 1. Inspecionar preflight completo (GPU, headers, DKMS, Secure Boot, cmdline)
lottus gpu-unlock status
lottus --json gpu-unlock status

# 2. Simular ativação sem alterar nenhum arquivo em disco (--dry-run)
lottus gpu-unlock enable --dry-run

# 3. Ativar explicitamente (Opt-in -> Perfil IA + Gaming)
sudo lottus gpu-unlock enable

# 4. Desativar com segurança (retorna ao Perfil Gaming Puro)
sudo lottus gpu-unlock disable

# 5. Rollback de emergência (restaura snapshot anterior ou blacklist segura padrão)
sudo lottus gpu-unlock rollback

# 6. Verificar todos os 7 pilares do sistema (incluindo lottus-gpu-unlock)
lottus doctor
```

### Pelo painel gráfico (`Lottus Control`)

Abra **Lottus Control → IA Local & GPU Unlock** para visualizar:
- O card **GPU Unlock (Atômico — RTX 3060)** com badges ao vivo de estado, perfil de boot, headers DKMS e Secure Boot;
- O toggle **Simulação Segura (`--dry-run`)** ligado por padrão;
- Os botões **Ativar (Opt-in)**, **Desativar** e **Rollback de Emergência** com trilha de auditoria da última transação.

---

## 5. Recuperação de Emergência no GRUB (`lottus.gpu_unlock=0`)

Se ocorrer qualquer instabilidade após ativar o opt-in:

1. No menu do **GRUB** (Purple Obsidian), pressione **`e`** sobre a entrada do LottusOS (ou selecione diretamente **`LottusOS (Safe Graphics / nomodeset)`**).
2. Adicione **`lottus.gpu_unlock=0`** ao final da linha `linux ...` e pressione **`Ctrl+X`** ou **`F10`**.
3. O módulo recusa o carregamento imediatamente (`BlockedBySafeMode`) e o sistema sobe limpo no perfil **Gaming Puro**.
4. No terminal, finalize o rollback persistente:

```bash
sudo lottus gpu-unlock rollback
# ou diretamente pelo helper sem depender do daemon:
sudo /usr/bin/lottus-gpu-unlock-ctl rollback
```
