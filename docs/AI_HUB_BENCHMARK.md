# Lottus AI Hub & Benchmark FP16 (RTX 3060 12 GB + Intel Xeon)

> **Status:** Implementado na **Etapa 7.2 (98.0%)** — `#![forbid(unsafe_code)]`, 100% assíncrono fora da thread de UI (`165Hz`) e com histórico comparativo A/B automático.

## 1. Visão Geral do Lottus AI Hub

O **Lottus AI Hub** integra a gestão de runtimes locais de IA, o orçamento de VRAM da **RTX 3060 12 GB (Ampere GA106)** e o módulo atômico **`lottus-gpu-unlock`** em uma experiência única acessível tanto pela CLI (`lottus ai ...`) quanto pelo painel gráfico (`Lottus Control → AI Hub & GPU Unlock`).

### Descoberta Automática de Runtimes Locais

| Runtime | Detecção | Endpoint Padrão |
| :--- | :--- | :--- |
| **Ollama** | Binário `ollama` no `$PATH` + sonda TCP leve em `127.0.0.1:11434` (timeout 120 ms, off-thread) | `http://127.0.0.1:11434` |
| **ComfyUI** | Diretórios padrão (`~/ComfyUI`, `/opt/ComfyUI`, `<data_dir>/ComfyUI`) contendo `main.py` | `http://127.0.0.1:8188` |
| **llama.cpp** | Binários `llama-server` ou `llama-cli` no `$PATH` | `http://127.0.0.1:8080` |

---

## 2. Perfis de Execução & Orçamento de VRAM (12 GB)

Para manter o compositor Wayland fluido a **165Hz** sem travamentos durante inferência local, o Lottus AI Hub calcula dinamicamente o **orçamento seguro de VRAM** a partir da telemetria `NVML` real (com fallback seguro em ambiente headless):

### Perfis de IA

| Perfil | Reserva Desktop | KV Cache Padrão | Escalonador Recomendado | Ideal Para |
| :--- | :--- | :--- | :--- | :--- |
| **`Balanced`** | `768 MiB` | `Q8_0` | `scx_rusty` | Uso diário com desktop 165Hz + LLMs 7B–12B |
| **`MaxVRAM`** | `384 MiB` | `Q4_0` | `BORE` | Modelos 12B–14B Q4 e Flux.1 Dev FP8 em 12 GB |
| **`LowLatency`** | `768 MiB` | `FP16` | `scx_lavd` | Menor TTFT (Time-To-First-Token) e chat ágil |

### Faixas de Modelos Recomendadas na RTX 3060 12 GB

- **LLM 7B–8B (Llama 3.1 / Qwen 2.5 / Mistral) — `Q4_K_M / Q8_0` (~6 GiB):** **Ideal** — roda 100% em VRAM com contexto amplo (`8k–32k`) e Flash Attention.
- **LLM 12B–14B (Qwen 2.5 14B / Gemma 2 / Mistral Nemo) — `Q4_K_M + KV Q4_0` (~9.4 GiB):** **Ideal** em 12 GB com perfil `MaxVRAM`.
- **Difusão SDXL / Flux.1 Dev (ComfyUI) — `FP8 / FP16` (~10 GiB):** **Ideal / Ajustado** sem swap para RAM do sistema.
- **LLM 27B–32B — `Q4_K_M` (~18 GiB):** exige **Offload Híbrido** de camadas para a RAM / Intel Xeon.

---

## 3. Benchmark FP16 & Comparativo A/B (`Baseline` vs `Unlocked`)

O motor em `crates/lottus-control-core/src/benchmark.rs` suporta dois modos:

1. **Modo `Fp16Compute` (Host com GPU NVIDIA / `NVML`):** mede o throughput de compute + telemetria real (clocks, temperatura, VRAM pico) registrando o estado exato do `lottus-gpu-unlock` (`Enabled` vs `Disabled`).
2. **Modo `CpuFp16Emulated` (`--quick` / Headless CI):** executa multiplicação de matrizes com emulação de precisão `FP16` em Rust puro, validando métricas estatísticas (`p50`, `p95`, `GFLOPS`/`TFLOPS`, `tokens/s` estimado) e persistência JSON sem travar nem exigir GPU física.

Todos os resultados são gravados atomicamente em:
- **Linux:** `~/.local/share/lottus/benchmarks/fp16_history.json`
- **Windows Dev:** `%LOCALAPPDATA%\LottusOS\data\benchmarks\fp16_history.json`

### Fluxo Recomendado de Comparativo A/B (Antes vs Depois do `gpu-unlock`)

```bash
# 1. Conferir runtimes, VRAM 12 GB e confirmar gpu-unlock desativado (Baseline)
lottus ai status

# 2. Rodar o benchmark Baseline (Gaming Puro / gpu_unlock=Disabled)
lottus ai bench
# (ou versão instantânea determinística para checagem rápida)
lottus ai bench --quick

# 3. Ativar o módulo atômico opt-in (requer headers DKMS no Linux)
sudo lottus gpu-unlock enable

# 4. Rodar o benchmark Unlocked (IA + Gaming / gpu_unlock=Enabled)
#    O delta percentual (+X.X% FP16) é calculado automaticamente!
lottus ai bench

# 5. Consultar todo o histórico salvo e o comparativo A/B
lottus ai history
lottus --json ai history

# 6. Retornar ao perfil padrão seguro quando terminar os testes de IA
sudo lottus gpu-unlock rollback
```

No **`Lottus Control`**, basta abrir a aba **AI Hub & GPU Unlock** e clicar em **Rodar Benchmark Rápido** — o cálculo roda em background (`tokio::task::spawn_blocking`), preserva os **165Hz** da interface e atualiza automaticamente o badge de ganho A/B (`Baseline` vs `Unlocked`) e a tabela de histórico.
