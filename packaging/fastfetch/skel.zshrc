# LottusOS 1.0 Obsidian — Default Zsh Configuration (/etc/skel/.zshrc)
[[ -o interactive ]] || return

HISTFILE="${HOME}/.zsh_history"
HISTSIZE=5000
SAVEHIST=5000
setopt HIST_IGNORE_DUPS SHARE_HISTORY

autoload -Uz compinit && compinit -d "${XDG_CACHE_HOME:-${HOME}/.cache}/zcompdump" 2>/dev/null || true
PROMPT='%F{141}%n@%m%f %F{183}%1~%f %# '

alias ls='ls --color=auto'
alias grep='grep --color=auto'

# LottusOS Official Fastfetch Integration
if [[ -r /usr/share/lottus/shell/lottus-fastfetch.sh ]]; then
  source /usr/share/lottus/shell/lottus-fastfetch.sh
fi
