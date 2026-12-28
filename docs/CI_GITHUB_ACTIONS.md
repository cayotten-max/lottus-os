# CI/CD Arch Linux no GitHub Actions — LottusOS

Este guia descreve como conectar o repositório local (Windows Nativo) ao GitHub, validar o build nativo **Arch Linux (`x86_64-unknown-linux-gnu`)** na nuvem e baixar os pacotes release compilados.

## 1. Conectar o repositório ao GitHub

1. Crie um repositório vazio no GitHub (ex.: `lottus-os`) **sem** inicializar `README` ou `.gitignore`.
2. Ajuste sua identidade Git local (caso ainda não tenha configurado) e envie a branch principal:

```powershell
cd C:\Projetos\lottus-os

# Opcional: configure seu nome e e-mail do GitHub
git config user.name "Seu Nome"
git config user.email "seu-email@users.noreply.github.com"

# Renomeie para main (se preferir) e conecte o remoto
git branch -M main
git remote add origin https://github.com/<seu-usuario>/lottus-os.git
git push -u origin main
```

## 2. Disparar o CI Multiplataforma (`ci.yml`)

O workflow [`.github/workflows/ci.yml`](../.github/workflows/ci.yml) executa automaticamente em todo `push` ou `pull_request` nas branches `main` e `master`, e também manualmente em **Actions → LottusOS CI (Arch Linux & Windows) → Run workflow**:

- **Job `arch-linux` (`archlinux:base-devel`)**: valida `cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo test --workspace` (headless, sem GPU NVIDIA nem placa de som), `cargo clippy --workspace --all-targets -- -D warnings` e `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`.
- **Job `windows-dev` (`windows-latest`)**: valida `cargo fmt --check`, `cargo check`, `cargo test` e `cargo clippy -D warnings` no ambiente Windows Nativo.

## 3. Gerar e baixar os binários Linux Release (`build-linux-artifacts.yml`)

O workflow [`.github/workflows/build-linux-artifacts.yml`](../.github/workflows/build-linux-artifacts.yml) compila em `--release` no Arch Linux os **9 binários oficiais** (`lottusd`, `lottus`, `lottus-view`, `lottus-music`, `lottus-files`, `lottus-control`, `lottus-store`, `lottus-games`, `lottus-fps`), inclui `assets/wallpapers/` e gera `SHA256SUMS` dentro de um pacote `.tar.zst`.

### Como disparar
- **Manual:** no GitHub, abra **Actions → Build LottusOS Linux Release Artifacts → Run workflow**.
- **Por Tag de versão:**
  ```powershell
  git tag v0.1.0
  git push origin v0.1.0
  ```

### Como baixar e verificar
1. Abra a execução concluída na aba **Actions** do GitHub.
2. Na seção **Artifacts**, baixe `lottus-os-linux-x86_64-<versão>`.
3. Em qualquer máquina Linux (ou ao montar a ISO na Fase 6), extraia e valide os hashes:
   ```bash
   tar --zstd -xf lottus-os-linux-x86_64-*.tar.zst
   cd lottus-os-linux-x86_64-*
   sha256sum -c SHA256SUMS
   ```

> **Nota de Arquitetura (Regra 4 do `AI_ROADMAP.md`):** nenhum módulo `gpu-unlock` é compilado ou ativado neste pipeline — essa integração fica reservada exclusivamente para a Fase 7, após o primeiro boot real em hardware.
