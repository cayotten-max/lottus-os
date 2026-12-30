#!/usr/bin/env bash
# LottusOS 1.0 Obsidian — Safe UFW Firewall Baseline (Post-Install & Live Compatible)
# Default policy: deny incoming, allow outgoing (preserves DHCP, DNS, Wi-Fi, Steam, Flatpak, mDNS/LAN & Tailscale).

set -euo pipefail

CHROOT_MODE=0
if [[ "${1:-}" == "--chroot" ]]; then
  CHROOT_MODE=1
fi

if [[ "${EUID:-$(id -u)}" -ne 0 ]]; then
  echo "Execute como root (sudo)." >&2
  exit 1
fi

ufw default deny incoming
ufw default allow outgoing
# Local mDNS discovery (printers, Chromecast, local PipeWire/KDE Connect discovery)
ufw allow in proto udp to 224.0.0.251 port 5353 comment 'mDNS local'
# Allow trusted Tailscale mesh traffic when tailscale0 interface is present or configured
if [[ -d /sys/class/net/tailscale0 ]] || command -v tailscale >/dev/null 2>&1; then
  ufw allow in on tailscale0 comment 'Tailscale mesh VPN' || true
fi
ufw --force enable

if [[ "${CHROOT_MODE}" -eq 1 ]]; then
  systemctl enable ufw.service
else
  systemctl enable --now ufw.service
  ufw status verbose
fi
