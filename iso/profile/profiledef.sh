#!/usr/bin/env bash
# shellcheck disable=SC2034
# LottusOS (Obsidian Lotus) — Official archiso Profile Definition

iso_name="lottusos"
iso_label="LOTTUSOS_$(date --date="@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%Y%m)"
iso_publisher="LottusOS Project <https://github.com/cayotten-max/lottus-os>"
iso_application="LottusOS Live/Install Media"
iso_version="$(date --date="@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%Y.%m.%d)"
install_dir="lottus"
buildmodes=('iso')
bootmodes=('bios.syslinux' 'uefi.grub')
arch="x86_64"
pacman_conf="pacman.conf"
airootfs_image_type="squashfs"
airootfs_image_tool_options=('-comp' 'zstd' '-Xcompression-level' '15' '-b' '1M')
bootstrap_tarball_compression=('zstd' '-c' '-T0' '--auto-threads=logical' '--long' '-19')

file_permissions=(
  ["/etc/sudoers.d/lottus"]="0:0:440"
  ["/root"]="0:0:750"
  ["/usr/bin/lottus-session"]="0:0:755"
  ["/usr/local/bin/lottus-first-boot-check"]="0:0:755"
)
