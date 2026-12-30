#!/usr/bin/env bash
# LottusOS 1.0 Obsidian — Safe UFW Firewall Baseline (Post-Install & Live Compatible)
# Default policy: deny incoming, allow outgoing (preserves DHCP, DNS, Wi-Fi, Steam, Flatpak, mDNS/LAN).

set -euo pipefail

if [[ "${EUID:-$(id -u)}" -ne 0 ]]; then
  echo "Execute como root (sudo)." >&2
  exit 1
fi

ufw default deny incoming
ufw default allow outgoing
# Local mDNS discovery (printers, Chromecast, local PipeWire/KDE Connect discovery)
ufw allow in proto udp to 224.0.0.251 port 5353 comment 'mDNS local'
ufw --force enable
systemctl enable --now ufw.service
ufw status verbose
