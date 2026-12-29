#!/usr/bin/env bash
# shellcheck disable=SC2034
# LottusOS 1.0 Obsidian — Official archiso Profile Definition

iso_name="lottusos"
iso_label="LOTTUSOS_10"
iso_publisher="LottusOS Project <https://github.com/cayotten-max/lottus-os>"
iso_application="LottusOS 1.0 Obsidian Live/Install Media"
iso_version="1.0.0"
install_dir="lottus"
buildmodes=('iso')
bootmodes=('bios.syslinux' 'uefi.grub')
arch="x86_64"
pacman_conf="pacman.conf"
airootfs_image_type="squashfs"
airootfs_image_tool_options=('-comp' 'zstd' '-Xcompression-level' '15' '-b' '1M')
bootstrap_tarball_compression=('zstd' '-c' '-T0' '--auto-threads=logical' '--long' '-19')

file_permissions=(
  ["/etc/shadow"]="0:0:400"
  ["/etc/sudoers.d/lottus"]="0:0:440"
  ["/root"]="0:0:750"
  ["/usr/bin/lottusd"]="0:0:755"
  ["/usr/bin/lottus"]="0:0:755"
  ["/usr/bin/lottus-view"]="0:0:755"
  ["/usr/bin/lottus-music"]="0:0:755"
  ["/usr/bin/lottus-files"]="0:0:755"
  ["/usr/bin/lottus-control"]="0:0:755"
  ["/usr/bin/lottus-store"]="0:0:755"
  ["/usr/bin/lottus-games"]="0:0:755"
  ["/usr/bin/lottus-fps"]="0:0:755"
  ["/usr/bin/lottus-shell"]="0:0:755"
  ["/usr/bin/lottus-session"]="0:0:755"
  ["/usr/bin/lottus-shell-launch"]="0:0:755"
  ["/usr/bin/lottus-gpu-unlock-ctl"]="0:0:755"
  ["/usr/local/bin/lottus-first-boot-check"]="0:0:755"
  ["/usr/local/bin/lottus-install-sf-rounded"]="0:0:755"
)
