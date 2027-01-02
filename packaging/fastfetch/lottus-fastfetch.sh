# LottusOS 1.0 Obsidian — Official Fastfetch Shell Integration (Bash & Zsh)
# Installed at /usr/share/lottus/shell/lottus-fastfetch.sh.
# Strictly guarded against non-interactive shells, pipes, IDEs (VS Code) and opt-out LOTTUS_NO_FASTFETCH=1.

if command -v fastfetch >/dev/null 2>&1; then
  alias neofetch='fastfetch'

  if [[ $- == *i* ]] && [[ -t 1 ]] && [[ -z "${VSCODE_INJECTION:-}" ]] && [[ -z "${LOTTUS_NO_FASTFETCH:-}" ]] && [[ -z "${LOTTUS_FASTFETCH_SHOWN:-}" ]]; then
    export LOTTUS_FASTFETCH_SHOWN=1
    fastfetch
  fi
fi
