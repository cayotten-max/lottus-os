# LottusOS — Manual Mestre & Roadmap de Desenvolvimento (0% → 100%)

> **INSTRUÇÃO PARA O AGENTE DE IA (Antigravity / Claude):**
> Você é o engenheiro principal responsável por implementar o **LottusOS** etapa por etapa ao longo de 1 ano.
> **NÃO pule etapas.** Execute apenas a etapa solicitada pelo usuário, valide com testes/compilação reais e finalize **obrigatoriamente** com o **Relatório de Etapa** no formato exigido na Seção 4.

---

## 1. Visão Geral & Hardware Alvo

* **Nome:** LottusOS (Codinome: *Obsidian Lotus*)
* **Hardware Alvo:** Intel Xeon (multi-core `x86-64-v3`, AVX2) + NVIDIA RTX 3060 12GB (Ampere GA106)
* **Ambiente de Desenvolvimento Atual:** **Windows Nativo** (sem WSL2 e sem VM nas Fases 1 a 4). A compilação Linux/Kernel/ISO será feita via **GitHub Actions** nas Fases 5 a 7.
* **Identidade Visual:** Estilo macOS Big Sur original, tema **Purple Obsidian** (`#0F0B1A`, `#18122B`, `#9D4EDD`, `#C77DFF`, *frosted glass*), wallpapers autorais LottusOS e animações físicas a **165Hz**.
* **Stack Principal:**
  * Interface e apps nativos em **Rust** (`iced` + `wgpu`, `tokio`, `symphonia`, `zune-image`, `nvml-wrapper`).
  * Multi-monitor heterogêneo + **4K HDR** (Wayland `wp-color-management-v1`, Explicit Sync, Direct Scanout).
  * **LottusStore** (`lottus-pkg`: `libalpm` + Chaotic-AUR + `libflatpak` + compatibilidade 100% com o terminal).
  * **LottusGame Center** (`umu-launcher`, `Proton-CachyOS`, `GE-Proton`, `DXVK-gplasync`, `vkd3d-proton`, `lsfg-vk`, `dlssg-open`, `OptiScaler`).
  * **Kernel `linux-lottus`** (`x86-64-v3`, `sched_ext`, `NTSYNC`) + **`gpu-unlock`** integrado na fase final (após o primeiro boot real).

---

## 2. Regras de Ouro de Arquitetura (Obrigatórias)

1. **Multiplataforma Limpo (Windows Dev → Linux Target):** Todo código dependente de sistema operacional (PipeWire vs WASAPI, `libalpm`, `sched_ext`, Wayland, `gpu-unlock`) **DEVE** ficar isolado atrás de *traits* em Rust com `#[cfg(target_os = "windows")]` (mock/dev) e `#[cfg(target_os = "linux")]` (produção). Nada do que for feito no Windows pode quebrar o build Linux.
2. **Zero Bloat & Performance 165Hz:** Orçamento de frame de **6,06 ms**. Nenhuma operação de disco, rede ou decodificação pesada pode rodar na thread de UI. Use `tokio` e filas assíncronas.
3. **Qualidade de Código:** Toda etapa em Rust só é considerada concluída se `cargo check --workspace`, `cargo test --workspace` e `cargo clippy --workspace` passarem sem erros.
4. **GPU Unlock por Último:** Não tente compilar ou ativar `gpu-unlock` antes da Fase 7 (90% → 100%), quando o LottusOS já estiver bootando nativamente no hardware real.

---

## 3. Roadmap Oficial com Porcentagens (0% → 100%)

### FASE 1 — Fundação & Motor Gráfico 165Hz (Windows Nativo) [0% → 15%]
* **[3.0%] Etapa 1.1:** Criar o Workspace Cargo (`lottus-os`), estrutura de pastas oficial, `.gitignore`, `rustfmt.toml`, crate `lottus-core` (traits de plataforma Windows/Linux) e primeiro `cargo test` passando.
* **[7.5%] Etapa 1.2:** Criar o crate `lottus-ui-kit` em `iced` + `wgpu` com a paleta **Purple Obsidian**, componentes *glassmorphism* (botões, cards, barras laterais, inputs) e janela de demonstração rodando no Windows.
* **[12.0%] Etapa 1.3:** Criar o motor `lottus-motion` (física de molas *spring physics* com amortecimento crítico sincronizado a **165Hz**) e validar fluidez no app de demonstração na RTX 3060.
* **[15.0%] Etapa 1.4:** Adicionar sistema de temas dinâmicos (Purple Obsidian / Light-Dark) e pacote inicial de wallpapers vetoriais autorais do LottusOS.

### FASE 2 — Aplicativos Nativos Essenciais em Rust (Windows Nativo) [15% → 35%]
* **[20.0%] Etapa 2.1 — Lottus View (Fotos & GIFs):** Visualizador instantâneo em Rust (`zune-image` + `wgpu`) com abertura rápida, zoom/pan a 165Hz, suporte a GIFs/WebP animados em VRAM (pausar, frame-a-frame, velocidade) e painel de metadados.
* **[25.0%] Etapa 2.2 — Lottus Music:** Player minimalista (`symphonia` + `lofty` + saída `cpal`/WASAPI no Windows com trait pronta para PipeWire no Linux), navegação por pastas/álbuns, fila drag-and-drop e modo Mini Player flutuante.
* **[31.0%] Etapa 2.3 — Lottus Files:** Gerenciador de arquivos estilo Big Sur Purple (barra lateral translúcida, abas, visualização em grade/lista/colunas, busca assíncrona rápida e **QuickLook** na tecla `Espaço` usando o motor do Lottus View).
* **[35.0%] Etapa 2.4 — Lottus Control + Telemetria Real:** Painel de controle em `iced` integrado ao `nvml-wrapper` lendo **temperatura, uso, clocks e VRAM reais da RTX 3060** no Windows, mais abas de Displays/HDR, IA e Escalonador (com mocks no Windows).

### FASE 3 — LottusStore & LottusGame Center (UI + APIs no Windows) [35% → 55%]
* **[41.0%] Etapa 3.1 — LottusStore (Core & Vitrine):** Criar índice local SQLite + buscas online reais (Flathub API / AUR RPC), vitrine fluida a 165Hz sem duplicatas e seletor de fonte.
* **[47.0%] Etapa 3.2 — LottusGame Center (Biblioteca & Capas):** Criar biblioteca unificada de jogos, integração de capas/logos (SteamGridDB), gerenciador de perfis por jogo (Vulkan/DX, `lsfg-vk`, `OptiScaler`, `Modo Seguro Online`) e fluxo de adicionar `.exe`.
* **[52.0%] Etapa 3.3 — LottusFPS (Overlay Base):** Implementar estrutura do overlay minimalista de métricas (FPS, frametime, CPU, RTX 3060 VRAM) e janela de prévia.
* **[55.0%] Etapa 3.4 — Lottus CLI (`lottus`) & Daemon (`lottusd`):** Estruturar o daemon de sistema e a CLI unificada com comunicação IPC local funcionando no Windows (prontos para receber os backends Linux).

### FASE 4 — Pipeline de Nuvem (GitHub Actions) & Backends Linux [55% → 70%]
* **[60.0%] Etapa 4.1 — CI/CD Arch Linux no GitHub Actions:** Criar workflows `.github/workflows/` para compilar automaticamente todo o workspace Rust para `x86_64-unknown-linux-gnu` a cada `git push` e validar testes Linux na nuvem.
* **[65.0%] Etapa 4.2 — Backends Linux Reais:** Implementar os módulos `#[cfg(target_os = "linux")]` para `lottus-pkg` (`libalpm` + `libflatpak` + proteção `db.lck`), `PipeWire` no Lottus Music, `MPRIS2` e `sched_ext` no `lottusd`.
* **[70.0%] Etapa 4.3 — Gaming Stack Linux:** Implementar integração real do `LottusGame Center` com `umu-launcher`, `Proton-CachyOS`, `GE-Proton`, `DXVK-gplasync`, `vkd3d-proton`, `lsfg-vk` e `OptiScaler`.

### FASE 5 — Kernel `linux-lottus` & Compositor Wayland 165Hz / 4K HDR [70% → 82%]
* **[75.0%] Etapa 5.1 — Kernel `linux-lottus` (Sem GPU Unlock ainda):** Criar `PKGBUILD` e `.config` enxuto para Xeon (`x86-64-v3`, `PREEMPT_DYNAMIC`, `1000Hz`, `sched_ext`, `NTSYNC`) + workflow no GitHub Actions que compila e gera os pacotes `.pkg.tar.zst`.
* **[82.0%] Etapa 5.2 — `lottus-shell` (Wayland + 2 Monitores + 4K HDR):** Configurar compositor Wayland em Rust (base Smithay/COSMIC) com Dual-Kawase blur em Vulkan, `wp-color-management-v1` (4K HDR), Explicit Sync, Direct Scanout e perfis multi-monitor.

### FASE 6 — Primeira ISO Bootável & Testes em Hardware Real [82% → 90%]
* **[86.0%] Etapa 6.1 — Perfil `archiso` + Tema Boot:** Montar receita `iso-builder/` com `lottus-repo`, Plymouth roxo da flor de lótus, `greetd` e workflow do GitHub Actions para gerar a ISO oficial do LottusOS.
* **[90.0%] Etapa 6.2 — Primeiro Boot Real (Pendrive Live):** Validar boot no Intel Xeon + RTX 3060, testar 2 monitores, 4K HDR a 165Hz, áudio PipeWire, LottusStore, terminal e jogos via Proton-GE.

### FASE 7 — Integração Final: GPU Unlock & IA Local [90% → 100%]
* **[95.0%] Etapa 7.1 — Módulo `lottus-gpu-unlock` Atômico:** Empacotar o `gpu-unlock` versionado atomicamente com o `linux-lottus` e o driver NVIDIA, criando os dois perfis de boot (*IA + Gaming* e *Gaming Puro*).
* **[98.0%] Etapa 7.2 — Lottus AI Hub & Benchmark FP16:** Integrar gerenciamento nativo de Ollama / `llama.cpp` / ComfyUI com Flash Attention, KV Cache quantizado e verificador de TFLOPS no `lottus-control`.
* **[100.0%] Etapa 7.3 — Release LottusOS 1.0 Obsidian:** Polimento final, auditoria completa de estabilidade e geração da ISO 1.0 final.

---

## 4. Protocolo Obrigatório de Relatório e Logs

Ao finalizar **qualquer etapa**, você DEVE encerrar sua resposta exatamente neste formato para que o arquiteto (Gemini) possa auditar os logs:

```text
==================================================
RELATÓRIO DE ETAPA — LOTTUSOS
==================================================
Etapa Concluída: [Ex: Etapa 1.1]
Progresso Total: [Ex: 3.0%] do projeto feito
Ambiente: Windows Nativo / GitHub Actions
Arquivos Criados/Modificados:
- caminho/do/arquivo1
- caminho/do/arquivo2

Comandos Executados & Status:
- cargo check --workspace -> [OK / ERRO]
- cargo test --workspace  -> [OK / ERRO]
- cargo clippy            -> [OK / WARNINGS]

Logs Relevantes (erros, warnings ou saídas importantes):
[Colar aqui a saída resumida do terminal]

Próxima Etapa Sugerida: [Ex: Etapa 1.2 (7.5%)]
==================================================
```
