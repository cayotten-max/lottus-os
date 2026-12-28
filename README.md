# LottusOS (*Obsidian Lotus*)

Sistema operacional desktop em desenvolvimento focado em fluidez a **165Hz** (orçamento de frame de 6,06 ms), identidade visual **Purple Obsidian**, aplicativos nativos em **Rust** e otimização para **Intel Xeon (`x86-64-v3`) + NVIDIA RTX 3060 12GB**.

## Arquitetura do Repositório

```text
lottus-os/
├── Cargo.toml           # Workspace Cargo raiz
├── rustfmt.toml         # Padrão oficial de formatação (LF / Edition 2024)
├── crates/              # Bibliotecas compartilhadas
│   └── lottus-core/     # Núcleo multiplataforma (traits Windows Dev / Linux Target)
├── apps/                # Aplicativos nativos em Rust e compositor lottus-shell
├── daemons/             # Serviços de sistema (lottusd)
├── assets/              # Wallpapers vetoriais, ícones, fontes e tema Plymouth
├── packaging/           # Receitas PKGBUILD, kernel linux-lottus e lottus-repo
├── iso-builder/         # Perfil archiso para geração da ISO oficial
└── docs/                # Documentação técnica complementar
```

## Desenvolvimento (Windows Nativo → Linux Target)

Todo código dependente de sistema operacional permanece isolado atrás de *traits* em `lottus-core` usando compilação condicional (`#[cfg(target_os = "windows")]` para desenvolvimento/mocks e `#[cfg(target_os = "linux")]` para produção).

### Comandos de Verificação

```powershell
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all -- --check
```

Consulte [AI_ROADMAP.md](AI_ROADMAP.md) para o roadmap oficial completo (0% → 100%) e [SETUP_AMBIENTE.md](SETUP_AMBIENTE.md) para a configuração do ambiente Windows.
