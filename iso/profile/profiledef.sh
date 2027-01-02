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
  ["/usr/bin/lottus-store"]="0:0:755"
  ["/usr/bin/lottus-store-backend"]="0:0:755"
  ["/usr/bin/lottus-welcome"]="0:0:755"
  ["/usr/bin/lottus-welcome-autostart"]="0:0:755"
  ["/usr/bin/lottus-update-center"]="0:0:755"
  ["/usr/bin/lottus-appbox"]="0:0:755"
  ["/usr/bin/lottus-update-pkexec-helper"]="0:0:755"
  ["/usr/bin/lottus-game-run"]="0:0:755"
  ["/usr/lib/lottus/lottus-store-pkexec-helper"]="0:0:755"
  ["/usr/lib/lottus/lottus-calamares-postinstall"]="0:0:755"
  ["/usr/lib/lottus/lottus-calamares-exec"]="0:0:755"
  ["/usr/lib/lottus/lottus-load-optional-modules"]="0:0:755"
  ["/usr/lib/lottus/lottus-configure-shells"]="0:0:755"
  ["/usr/local/bin/lottus-install"]="0:0:755"
  ["/usr/local/bin/lottus-first-boot-check"]="0:0:755"
  ["/usr/local/bin/lottus-install-sf-rounded"]="0:0:755"
  ["/usr/local/bin/lottus-enable-x86-64-v3"]="0:0:755"
  ["/usr/local/bin/lottus-apply-performance"]="0:0:755"
  ["/usr/share/lottus/system-templates/ufw-lottus-rules.sh"]="0:0:755"
)
