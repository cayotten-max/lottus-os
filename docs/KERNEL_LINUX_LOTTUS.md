# Kernel `linux-lottus` — Arquitetura, Otimizações & Build na Nuvem

O **`linux-lottus`** é o kernel Linux oficial do **LottusOS (*Obsidian Lotus*)**, empacotado nativamente para Arch Linux em formato *split package* (`linux-lottus` + `linux-lottus-headers`) pronto para DKMS (`nvidia-open-dkms` / `nvidia-dkms`) e `archiso`.

> **Regra 4 do Roadmap (Segurança de Fase):** Esta receita **não inclui** módulos ou patches de `gpu-unlock`. O `gpu-unlock` permanece estritamente reservado para a **Fase 7 (90% → 100%)**, somente após validarmos o primeiro boot real em hardware na Fase 6.

---

## 1. Estrutura da Receita (`packaging/kernel/linux-lottus/`)

| Arquivo | Destino no Sistema | Função |
| --- | --- | --- |
| `PKGBUILD` | Receita `makepkg` | Gera `linux-lottus` + `linux-lottus-headers` (DKMS) partindo do `config.x86_64` oficial do Arch Linux |
| `lottus.kconfig` | Mesclado via `scripts/kconfig/merge_config.sh -m` + `make olddefconfig` | Fragmento modular de otimizações sem perder drivers essenciais (NVMe, SATA, X99, USB, rede) |
| `99-lottus-ntsync.rules` | `/usr/lib/udev/rules.d/99-lottus-ntsync.rules` | Libera acesso direto (`/dev/ntsync`) para sessões desktop/Wine/Proton/umu-launcher |
| `lottus-ntsync.conf` | `/usr/lib/modules-load.d/lottus-ntsync.conf` | Carregamento automático do módulo `ntsync` no boot (no-op seguro quando embutido `=y`) |
| `99-lottus-performance.conf` | `/usr/lib/sysctl.d/99-lottus-performance.conf` | `vm.max_map_count`, `BBR`, `fq`, `vm.swappiness=10` e `kernel.nmi_watchdog=0` |
| `linux-lottus.preset` | `/etc/mkinitcpio.d/linux-lottus.preset` | Geração automática de `initramfs-linux-lottus.img` e fallback via `mkinitcpio` |

---

## 2. Otimizações Escolhidas (Intel Xeon + 165Hz + Gaming)

- **Microarquitetura `x86-64-v3` (AVX2 / BMI2 / FMA):** aplicada explicitamente via `KCFLAGS='-march=x86-64-v3 -O2'`, `KCPPFLAGS='-march=x86-64-v3'` e `CONFIG_X86_64_VERSION=3`.
- **Responsividade 165Hz (`~6,06 ms`):** `CONFIG_HZ_1000=y`, `CONFIG_PREEMPT=y`, `CONFIG_PREEMPT_DYNAMIC=y`, `CONFIG_TICK_CPU_ACCOUNTING=y` e `CONFIG_NO_HZ_FULL=y`.
- **Escalonadores Modernos (`sched_ext` + BORE opcional):**
  - `CONFIG_SCHED_CLASS_EXT=y`, `CONFIG_BPF_SYSCALL=y`, `CONFIG_BPF_JIT=y` e `CONFIG_DEBUG_INFO_BTF=y` prontos para `scx_lavd` e `scx_rusty`.
  - Patchset **CachyOS BORE** habilitado por padrão (`LOTTUS_ENABLE_BORE=1`) e desativável com `LOTTUS_ENABLE_BORE=0` para compilar com EEVDF puro + `sched_ext`.
- **Sincronização de Jogos (`NTSYNC`):** `CONFIG_NTSYNC=y` + regra `udev` `99-lottus-ntsync.rules` reduzindo drasticamente overhead de CPU no Proton/Wine.
- **Memória, Rede & Boot UEFI:** `CONFIG_ZRAM=m` + `ZSTD`, `TCP BBR` + `fq`, `CONFIG_DRM_SIMPLEDRM=y` e `CONFIG_FB_EFI=y` (essenciais para Plymouth roxo e Wayland limpos no boot UEFI).
- **DKMS Completo (`linux-lottus-headers`):** instala `.config`, `Module.symvers`, `System.map`, `vmlinux`, `scripts/`, `include/`, `arch/x86/include/`, `objtool`, `resolve_btfids` e link `/usr/src/linux-lottus`.

---

## 3. Como Compilar ou Validar no GitHub Actions

O workflow [`.github/workflows/build-kernel.yml`](../.github/workflows/build-kernel.yml) suporta dois modos:

### A. Modo Rápido: `validate-only` (Padrão)
Executa em menos de 2 minutos no runner `ubuntu-latest` + container `archlinux:base-devel`:
1. Libera ~25 GB de espaço em disco no runner.
2. Verifica sintaxe (`bash -n PKGBUILD` e `bash -n linux-lottus.preset`).
3. Audita a **Regra 4** (zero ocorrências de `gpu-unlock` na receita).
4. Valida todas as flags obrigatórias de `lottus.kconfig`, `udev`, `sysctl` e checksums SHA-256 dos arquivos locais.
5. Gera `.SRCINFO` com usuário não-root `builder` via `makepkg --printsrcinfo` confirmando os split packages `linux-lottus` e `linux-lottus-headers`.

### B. Modo Completo: `full-build` (Compilação Real `.pkg.tar.zst`)
1. No GitHub: aba **Actions** → **Build Kernel linux-lottus (Arch Linux)** → **Run workflow** → escolha `build_mode = full-build` (ou crie/envie uma tag `kernel-v6.14.11-1`).
2. Compila com `ccache` + `MAKEFLAGS="-j$(nproc)"` sob usuário não-root `builder`.
3. Gera o repositório local `lottus-repo.db.tar.zst` via `repo-add` + `SHA256SUMS` e publica tudo como **Artifact** pronto para a Etapa 6.1 (`archiso`).

---

## 4. Diagnóstico em Tempo Real via CLI (`lottus kernel`)

Com o daemon `lottusd` em execução:

```bash
lottus kernel
lottus kernel --json
lottus status
```

O comando inspeciona `/proc/sys/kernel/osrelease`, `/proc/version`, `/proc/cmdline`, `/sys/kernel/sched_ext/*`, `/proc/sys/kernel/sched_bore` e `/dev/ntsync`, confirmando se o host está executando `linux-lottus` e indicando explicitamente que `gpu-unlock` está reservado para a Fase 7.
