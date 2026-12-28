# Guia de Preparação do Ambiente (Windows Nativo) — LottusOS

Este guia prepara o seu **Windows** (**Intel Xeon + RTX 3060 12GB**) para desenvolver o **LottusOS** **sem WSL2 e sem máquina virtual**.

* **De 0% a 55% do projeto:** você programa, compila e testa os aplicativos e animações a 165Hz **100% nativo no Windows** (`.exe` acelerado pela RTX 3060).
* **De 55% a 100% do projeto:** o **GitHub Actions** compila gratuitamente o kernel `linux-lottus`, o compositor Wayland e a ISO instalável na nuvem (Arch Linux), e você testa no seu PC via pendrive bootável.
* **De 90% a 100% (Etapa Final):** somente após o LottusOS estar bootando no seu hardware real, integramos o módulo **`gpu-unlock`** para extrair o máximo de IA local na RTX 3060.

---

## 1. Checklist do Ambiente no Windows

Confirme no **PowerShell** se tudo que você baixou está respondendo corretamente:

```powershell
git --version
rustc --version
cargo --version
rustup component add clippy rustfmt
```

---

## 2. Criando a Pasta do Projeto no Windows

Abra o **PowerShell** e inicialize o repositório local:

```powershell
mkdir C:\Projetos\lottus-os
cd C:\Projetos\lottus-os
git init
```

Salve estes dois arquivos dentro de `C:\Projetos\lottus-os\`:
1. `SETUP_AMBIENTE.md`
2. `AI_ROADMAP.md`

---

## 3. Como Trabalhar com o Agente de IA (Antigravity / Claude)

1. Abra a pasta `C:\Projetos\lottus-os` no **Antigravity** ou **Claude**.
2. Envie este prompt inicial:
   > *"Leia o arquivo `AI_ROADMAP.md` integralmente. Estamos desenvolvendo em ambiente Windows Nativo (sem WSL e sem VM), usando compilação condicional (`#[cfg(target_os = ...)]`) para manter 100% de compatibilidade futura com Linux. Vamos iniciar a Etapa 1.1. Siga rigorosamente o protocolo de logs e emita o Relatório de Etapa com a porcentagem ao finalizar."*
3. O agente cria o código, roda `cargo check` / `cargo test` no seu Windows e imprime o **Relatório de Etapa**.
4. **Você cola o Relatório e os logs no chat do Gemini** para auditoria técnica antes de liberar a próxima etapa.
