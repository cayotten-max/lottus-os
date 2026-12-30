# LottusOS 1.0 Obsidian — Conditional Firefox Wayland + NVIDIA NVDEC (VA-API) Environment
# Installed at /etc/profile.d/lottus-firefox-vaapi.sh (sourced cleanly by login shells).
# Guardrail: Applies NVIDIA VA-API variables ONLY when the NVIDIA kernel module is actually loaded
# and Safe Graphics (`nomodeset`) is NOT active — never breaks AMD, Intel, or VM displays.

if [ -n "${WAYLAND_DISPLAY:-}" ] || [ "${XDG_SESSION_TYPE:-}" = "wayland" ]; then
  export MOZ_ENABLE_WAYLAND=1
fi

if [ -d /sys/module/nvidia ] && ! grep -qw 'nomodeset' /proc/cmdline 2>/dev/null; then
  export LIBVA_DRIVER_NAME=nvidia
  export NVD_BACKEND=direct
  # Tradeoff documented in README.md: elFarto/nvidia-vaapi-driver (libva-nvidia-driver 0.0.19)
  # requires disabling the RDD process sandbox so Firefox's RDD process can talk to CUDA/NVDEC.
  # Unset MOZ_DISABLE_RDD_SANDBOX or remove this script if you prioritize strict RDD sandboxing over NVDEC.
  export MOZ_DISABLE_RDD_SANDBOX=1
fi
