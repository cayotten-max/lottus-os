#!/usr/bin/env bash
# LottusOS (Obsidian Lotus) — Idempotent ArchISO Payload Staging Script
# Copies packaging/ (systemd, wayland, vulkan, boot, kernel tuning), assets/wallpapers/,
# and optional compiled Rust release binaries + local [lottus-repo] into a staged archiso profile.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

PROFILE_DIR=""
BIN_DIR=""
KERNEL_REPO_DIR=""

usage() {
  cat <<'EOF'
Usage: stage-lottus-payload.sh --profile-dir <staged-dir> [--bin-dir <target/release>] [--kernel-repo-dir <dir>]
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --profile-dir)
      PROFILE_DIR="$2"
      shift 2
      ;;
    --bin-dir)
      BIN_DIR="$2"
      shift 2
      ;;
    --kernel-repo-dir)
      KERNEL_REPO_DIR="$2"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

if [[ -z "${PROFILE_DIR}" ]]; then
  echo "ERROR: --profile-dir is required." >&2
  usage >&2
  exit 1
fi

echo "[stage-lottus] Staging archiso profile into: ${PROFILE_DIR}"
mkdir -p "${PROFILE_DIR}"
cp -a "${REPO_ROOT}/iso/profile/." "${PROFILE_DIR}/"

AIROOTFS="${PROFILE_DIR}/airootfs"
mkdir -p \
  "${AIROOTFS}/usr/bin" \
  "${AIROOTFS}/usr/local/bin" \
  "${AIROOTFS}/usr/lib/systemd/system" \
  "${AIROOTFS}/usr/lib/systemd/user" \
  "${AIROOTFS}/usr/lib/udev/rules.d" \
  "${AIROOTFS}/usr/lib/modules-load.d" \
  "${AIROOTFS}/usr/lib/sysctl.d" \
  "${AIROOTFS}/usr/share/wayland-sessions" \
  "${AIROOTFS}/usr/share/vulkan/implicit_layer.d" \
  "${AIROOTFS}/usr/share/plymouth/themes/lottus" \
  "${AIROOTFS}/usr/share/lottus/wallpapers" \
  "${AIROOTFS}/usr/share/lottus/packaging/gpu-unlock" \
  "${AIROOTFS}/etc/modprobe.d" \
  "${AIROOTFS}/etc/lottus" \
  "${AIROOTFS}/etc/niri" \
  "${AIROOTFS}/etc/skel/.config/niri" \
  "${AIROOTFS}/etc/plymouth" \
  "${AIROOTFS}/etc/default" \
  "${AIROOTFS}/etc/greetd" \
  "${AIROOTFS}/etc/sddm.conf.d" \
  "${AIROOTFS}/boot/grub/themes/lottus" \
  "${PROFILE_DIR}/grub/themes/lottus"

# 1. Systemd Units (System & User)
install -Dm644 "${REPO_ROOT}/packaging/systemd/lottusd.service" \
  "${AIROOTFS}/usr/lib/systemd/system/lottusd.service"
install -Dm644 "${REPO_ROOT}/packaging/systemd/lottusd-user.service" \
  "${AIROOTFS}/usr/lib/systemd/user/lottusd-user.service"
install -Dm644 "${REPO_ROOT}/packaging/systemd/lottus-shell.service" \
  "${AIROOTFS}/usr/lib/systemd/user/lottus-shell.service"

# 2. Wayland Session, Resilient Shell Wrapper & Rust Compositor Configuration
install -Dm644 "${REPO_ROOT}/packaging/wayland/lottus.desktop" \
  "${AIROOTFS}/usr/share/wayland-sessions/lottus.desktop"
install -Dm755 "${REPO_ROOT}/packaging/wayland/lottus-session" \
  "${AIROOTFS}/usr/bin/lottus-session"
install -Dm755 "${REPO_ROOT}/packaging/wayland/lottus-shell-launch" \
  "${AIROOTFS}/usr/bin/lottus-shell-launch"
install -Dm644 "${REPO_ROOT}/packaging/wayland/lottus-compositor.kdl" \
  "${AIROOTFS}/etc/lottus/lottus-compositor.kdl"
install -Dm644 "${REPO_ROOT}/packaging/wayland/lottus-compositor.kdl" \
  "${AIROOTFS}/etc/niri/config.kdl"
install -Dm644 "${REPO_ROOT}/packaging/wayland/lottus-compositor.kdl" \
  "${AIROOTFS}/etc/skel/.config/niri/config.kdl"
install -Dm644 "${REPO_ROOT}/packaging/wayland/obsidian-lotus-wallpaper.png" \
  "${AIROOTFS}/usr/share/lottus/wallpapers/obsidian-lotus-wallpaper.png"

# 3. LottusFPS Khronos Vulkan Implicit Layer Manifest
install -Dm644 "${REPO_ROOT}/packaging/vulkan/lottus_fps_layer.json" \
  "${AIROOTFS}/usr/share/vulkan/implicit_layer.d/lottus_fps_layer.json"

# 4. Kernel Runtime Tuning (NTSYNC udev/modules-load + sysctl 165Hz/BBR)
install -Dm644 "${REPO_ROOT}/packaging/kernel/linux-lottus/99-lottus-ntsync.rules" \
  "${AIROOTFS}/usr/lib/udev/rules.d/99-lottus-ntsync.rules"
install -Dm644 "${REPO_ROOT}/packaging/kernel/linux-lottus/lottus-ntsync.conf" \
  "${AIROOTFS}/usr/lib/modules-load.d/lottus-ntsync.conf"
install -Dm644 "${REPO_ROOT}/packaging/kernel/linux-lottus/99-lottus-performance.conf" \
  "${AIROOTFS}/usr/lib/sysctl.d/99-lottus-performance.conf"

# 5. Boot Theme: Plymouth Purple Obsidian, GRUB Theme & Greeter
cp -a "${REPO_ROOT}/packaging/boot/plymouth/lottus/." \
  "${AIROOTFS}/usr/share/plymouth/themes/lottus/"
install -Dm644 "${REPO_ROOT}/packaging/boot/plymouth/plymouthd.conf" \
  "${AIROOTFS}/etc/plymouth/plymouthd.conf"
cp -a "${REPO_ROOT}/packaging/boot/grub/themes/lottus/." \
  "${AIROOTFS}/boot/grub/themes/lottus/"
cp -a "${REPO_ROOT}/packaging/boot/grub/themes/lottus/." \
  "${PROFILE_DIR}/grub/themes/lottus/"
install -Dm644 "${REPO_ROOT}/packaging/boot/grub/grub.default" \
  "${AIROOTFS}/etc/default/grub"
install -Dm644 "${REPO_ROOT}/packaging/boot/greeter/greetd-live.toml" \
  "${AIROOTFS}/etc/greetd/config.toml"
install -Dm644 "${REPO_ROOT}/packaging/boot/greeter/sddm-lottus.conf" \
  "${AIROOTFS}/etc/sddm.conf.d/lottus.conf"

# 6. Authorial 4K SVG Wallpapers & Live First-Boot Helper
cp -a "${REPO_ROOT}/assets/wallpapers/." \
  "${AIROOTFS}/usr/share/lottus/wallpapers/"
install -Dm755 "${REPO_ROOT}/iso/scripts/lottus-first-boot-check" \
  "${AIROOTFS}/usr/local/bin/lottus-first-boot-check"

# 6b. Phase 7 Atomic lottus-gpu-unlock DKMS Recipe & Control Tool (STRICTLY OPT-IN / DISABLED BY DEFAULT)
# Keep DKMS source recipe strictly under /usr/share/lottus/packaging/gpu-unlock/ on the Live ISO
# (never pre-staging into /usr/src/ so mkarchiso's 70-dkms-install.hook only builds nvidia-open-dkms).
install -Dm644 "${REPO_ROOT}/packaging/gpu-unlock/99-lottus-gpu-unlock-disabled.conf" \
  "${AIROOTFS}/etc/modprobe.d/99-lottus-gpu-unlock-disabled.conf"
install -Dm755 "${REPO_ROOT}/packaging/gpu-unlock/lottus-gpu-unlock-ctl" \
  "${AIROOTFS}/usr/bin/lottus-gpu-unlock-ctl"
cp -a "${REPO_ROOT}/packaging/gpu-unlock/." \
  "${AIROOTFS}/usr/share/lottus/packaging/gpu-unlock/"
rm -f "${AIROOTFS}/etc/modules-load.d/lottus-gpu-unlock.conf" \
  "${AIROOTFS}/usr/lib/modules-load.d/lottus-gpu-unlock.conf"

# 7. Optional Prebuilt Rust Release Binaries (10 official LottusOS binaries)
if [[ -n "${BIN_DIR}" ]]; then
  BINARIES=(
    lottusd
    lottus
    lottus-view
    lottus-music
    lottus-files
    lottus-control
    lottus-store
    lottus-games
    lottus-fps
    lottus-shell
  )
  for bin in "${BINARIES[@]}"; do
    if [[ -f "${BIN_DIR}/${bin}" ]]; then
      install -Dm755 "${BIN_DIR}/${bin}" "${AIROOTFS}/usr/bin/${bin}"
      echo "[stage-lottus] Staged binary: /usr/bin/${bin}"
    fi
  done
fi

# 8. Optional Local [lottus-repo] with Custom linux-lottus Kernel Packages
if [[ -n "${KERNEL_REPO_DIR}" ]] && [[ -f "${KERNEL_REPO_DIR}/lottus-repo.db.tar.zst" ]]; then
  echo "[stage-lottus] Enabling local [lottus-repo] from ${KERNEL_REPO_DIR} (linux-lottus)"
  cat >> "${PROFILE_DIR}/pacman.conf" <<EOF

[lottus-repo]
SigLevel = Optional TrustAll
Server = file://${KERNEL_REPO_DIR}
EOF
  sed -i 's/^linux$/linux-lottus/' "${PROFILE_DIR}/packages.x86_64"
  sed -i 's/^linux-headers$/linux-lottus-headers/' "${PROFILE_DIR}/packages.x86_64"
  sed -i 's/vmlinuz-linux/vmlinuz-linux-lottus/g; s/initramfs-linux\.img/initramfs-linux-lottus.img/g' \
    "${PROFILE_DIR}/grub/grub.cfg" \
    "${PROFILE_DIR}/grub/loopback.cfg" \
    "${PROFILE_DIR}/syslinux/archiso_sys-linux.cfg"
  install -Dm644 "${REPO_ROOT}/packaging/kernel/linux-lottus/linux-lottus.preset" \
    "${AIROOTFS}/etc/mkinitcpio.d/linux-lottus.preset"
fi

echo "[stage-lottus] Payload staging completed successfully."
