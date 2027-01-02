#!/usr/bin/env bash
# LottusOS 1.0 Obsidian — Idempotent ArchISO Payload Staging Script (KDE Plasma 6 Wayland)
# Stages:
#   - Dual kernel presets (linux-cachyos + linux-lts) + official [cachyos] base generic x86_64 repo
#   - KDE Plasma 6 Big Sur Purple Obsidian Look-and-Feel, color scheme, skel configs (ksplash disabled) & SDDM
#   - Timezone/firstboot fix: /etc/localtime -> UTC, /etc/locale.conf, systemd-firstboot.service masked
#   - 3 real Big Sur Purple wallpapers (assets/wallpapers/bigsur-purple/) as native Plasma 6 packages
#   - SF Pro Rounded font (assets/fonts/sf-rounded/SF-Pro-Rounded-Regular.otf), fontconfig & installer helper
#   - CachyOS-inspired safe gaming/audio sysctl, limits, udev rules, environment defaults & x86-64-v3 helper
#   - Anti-breakage post-install templates (Snapper, grub-btrfs, UFW) under /usr/share/lottus/system-templates/
#   - Plymouth Purple Obsidian (100% font-free RGBA8 PNG sprites) & GRUB Purple Obsidian
#   - Lean Rust binaries by default: lottusd, lottus (CLI), lottus-store-backend + Qt 6/QML Store, Welcome & Update Center
#   - Post-install hardware tuning (v3/v4/znver4, NTSYNC, NOFILE, 10 GB NVIDIA Shader Cache, PipeWire floor, Fastfetch)
#   - Legacy duplicated GUI apps (lottus-control/fps/music/view/files) and niri configs stay isolated out of default ISO

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

PROFILE_DIR=""
BIN_DIR=""
KERNEL_REPO_DIR=""
INSTALL_GITHUB_THEMES=0
INCLUDE_LEGACY_GUI=0

usage() {
  cat <<'EOF'
Usage: stage-lottus-payload.sh --profile-dir <staged-dir> [--bin-dir <target/release>] [--kernel-repo-dir <dir>] [--install-github-themes] [--include-legacy-gui]
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --profile-dir) PROFILE_DIR="$2"; shift 2 ;;
    --bin-dir) BIN_DIR="$2"; shift 2 ;;
    --kernel-repo-dir) KERNEL_REPO_DIR="$2"; shift 2 ;;
    --install-github-themes) INSTALL_GITHUB_THEMES=1; shift 1 ;;
    --include-legacy-gui) INCLUDE_LEGACY_GUI=1; shift 1 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown argument: $1" >&2; usage >&2; exit 1 ;;
  esac
done

if [[ -z "${PROFILE_DIR}" ]]; then
  echo "ERROR: --profile-dir is required." >&2
  usage >&2
  exit 1
fi

echo "[stage-lottus] Staging KDE Plasma 6 Wayland (dual-kernel CachyOS + LTS) profile into: ${PROFILE_DIR}"
mkdir -p "${PROFILE_DIR}"
cp -a "${REPO_ROOT}/iso/profile/." "${PROFILE_DIR}/"

AIROOTFS="${PROFILE_DIR}/airootfs"
mkdir -p \
  "${AIROOTFS}/usr/bin" \
  "${AIROOTFS}/usr/lib/lottus" \
  "${AIROOTFS}/usr/local/bin" \
  "${AIROOTFS}/usr/lib/systemd/system" \
  "${AIROOTFS}/usr/lib/systemd/user" \
  "${AIROOTFS}/usr/lib/udev/rules.d" \
  "${AIROOTFS}/usr/lib/modules-load.d" \
  "${AIROOTFS}/usr/lib/sysctl.d" \
  "${AIROOTFS}/usr/share/applications" \
  "${AIROOTFS}/usr/share/icons/hicolor/scalable/apps" \
  "${AIROOTFS}/usr/share/polkit-1/actions" \
  "${AIROOTFS}/usr/share/vulkan/implicit_layer.d" \
  "${AIROOTFS}/usr/share/plymouth/themes/lottus" \
  "${AIROOTFS}/usr/share/fonts/sf-rounded" \
  "${AIROOTFS}/usr/share/color-schemes" \
  "${AIROOTFS}/usr/share/plasma/desktoptheme/Lottus-LiquidGlass-Obsidian" \
  "${AIROOTFS}/usr/share/plasma/desktoptheme/Lottus-Obsidian-Solid" \
  "${AIROOTFS}/usr/share/plasma/look-and-feel/org.lottus.obsidian.desktop" \
  "${AIROOTFS}/usr/share/wallpapers/LottusGlassyCanyon/contents/images" \
  "${AIROOTFS}/usr/share/wallpapers/LottusCanion/contents/images" \
  "${AIROOTFS}/usr/share/wallpapers/LottusBigSurAlt/contents/images" \
  "${AIROOTFS}/usr/share/sddm/themes/WhiteSur-6.2" \
  "${AIROOTFS}/usr/share/sddm/themes/breeze" \
  "${AIROOTFS}/usr/share/lottus/store" \
  "${AIROOTFS}/usr/share/lottus/wallpapers" \
  "${AIROOTFS}/usr/share/lottus/fastfetch" \
  "${AIROOTFS}/usr/share/lottus/shell" \
  "${AIROOTFS}/usr/share/lottus/system-templates" \
  "${AIROOTFS}/usr/share/lottus/legacy-niri" \
  "${AIROOTFS}/usr/share/lottus/reference" \
  "${AIROOTFS}/etc/systemd/system" \
  "${AIROOTFS}/etc/systemd/system/scx_loader.service.d" \
  "${AIROOTFS}/etc/systemd/system.conf.d" \
  "${AIROOTFS}/etc/systemd/user.conf.d" \
  "${AIROOTFS}/etc/pipewire/pipewire.conf.d" \
  "${AIROOTFS}/etc/scx_loader" \
  "${AIROOTFS}/etc/polkit-1/rules.d" \
  "${AIROOTFS}/etc/modprobe.d" \
  "${AIROOTFS}/etc/fonts/conf.d" \
  "${AIROOTFS}/etc/security/limits.d" \
  "${AIROOTFS}/etc/environment.d" \
  "${AIROOTFS}/var/lib/flatpak/overrides" \
  "${AIROOTFS}/etc/plymouth" \
  "${AIROOTFS}/etc/default" \
  "${AIROOTFS}/etc/sddm.conf.d" \
  "${AIROOTFS}/etc/dconf/profile" \
  "${AIROOTFS}/etc/dconf/db/local.d" \
  "${AIROOTFS}/etc/skel/.config/fastfetch" \
  "${AIROOTFS}/etc/skel/.config/Kvantum" \
  "${AIROOTFS}/etc/skel/.config/gtk-3.0" \
  "${AIROOTFS}/etc/skel/.config/gtk-4.0" \
  "${AIROOTFS}/etc/skel/Desktop" \
  "${AIROOTFS}/etc/skel/.mozilla/firefox/lottus.default-release/chrome" \
  "${AIROOTFS}/etc/profile.d" \
  "${AIROOTFS}/etc/xdg/plasma-workspace/env" \
  "${AIROOTFS}/etc/pacman.d/hooks" \
  "${AIROOTFS}/etc/calamares/branding/lottusos" \
  "${AIROOTFS}/usr/share/calamares/branding/lottusos" \
  "${AIROOTFS}/usr/share/lottus/calamares/modules" \
  "${AIROOTFS}/usr/share/lottus/autostart" \
  "${AIROOTFS}/usr/lib/firefox/defaults/pref" \
  "${AIROOTFS}/boot/grub/themes/lottus" \
  "${PROFILE_DIR}/grub/themes/lottus"

# 0. Neutral Timezone Default & Elimination of Interactive systemd-firstboot TTY Prompt
# (Pretty timezone selector will be provided by Lottus Welcome & Calamares in Stage 3.)
ln -snf /usr/share/zoneinfo/UTC "${AIROOTFS}/etc/localtime"
ln -snf /dev/null "${AIROOTFS}/etc/systemd/system/systemd-firstboot.service"

# 1. Systemd Units (System & User)
install -Dm644 "${REPO_ROOT}/packaging/systemd/lottusd.service" \
  "${AIROOTFS}/usr/lib/systemd/system/lottusd.service"
install -Dm644 "${REPO_ROOT}/packaging/systemd/lottus-font-cache.service" \
  "${AIROOTFS}/usr/lib/systemd/system/lottus-font-cache.service"
install -Dm644 "${REPO_ROOT}/packaging/systemd/lottus-pacman-init.service" \
  "${AIROOTFS}/usr/lib/systemd/system/lottus-pacman-init.service"
install -Dm644 "${REPO_ROOT}/packaging/systemd/lottus-performance.service" \
  "${AIROOTFS}/usr/lib/systemd/system/lottus-performance.service"
install -Dm644 "${REPO_ROOT}/packaging/systemd/lottus-optional-modules.service" \
  "${AIROOTFS}/usr/lib/systemd/system/lottus-optional-modules.service"
install -Dm644 "${REPO_ROOT}/packaging/systemd/90-lottus-system-limits.conf" \
  "${AIROOTFS}/etc/systemd/system.conf.d/90-lottus-limits.conf"
install -Dm644 "${REPO_ROOT}/packaging/systemd/90-lottus-user-limits.conf" \
  "${AIROOTFS}/etc/systemd/user.conf.d/90-lottus-limits.conf"
install -Dm644 "${REPO_ROOT}/packaging/systemd/lottusd-user.service" \
  "${AIROOTFS}/usr/lib/systemd/user/lottusd-user.service"

# 2. KDE Plasma 6 Big Sur Purple Obsidian Theme, Color Scheme, Look-and-Feel & Skel Overrides (ksplash disabled)
install -Dm644 "${REPO_ROOT}/packaging/plasma/color-schemes/LottusObsidian.colors" \
  "${AIROOTFS}/usr/share/color-schemes/LottusObsidian.colors"
cp -a "${REPO_ROOT}/packaging/plasma/look-and-feel/org.lottus.obsidian.desktop/." \
  "${AIROOTFS}/usr/share/plasma/look-and-feel/org.lottus.obsidian.desktop/"
cp -a "${REPO_ROOT}/packaging/plasma/skel/.config/." \
  "${AIROOTFS}/etc/skel/.config/"
# GTK3/GTK4 dconf system defaults (WhiteSur-Dark-purple + right-side XIA button-layout)
install -Dm644 "${REPO_ROOT}/packaging/plasma/dconf/user" \
  "${AIROOTFS}/etc/dconf/profile/user"
install -Dm644 "${REPO_ROOT}/packaging/plasma/dconf/00-lottus-gtk" \
  "${AIROOTFS}/etc/dconf/db/local.d/00-lottus-gtk"
if command -v dconf >/dev/null 2>&1; then
  dconf compile "${AIROOTFS}/etc/dconf/db/local" "${AIROOTFS}/etc/dconf/db/local.d"
fi
# Reversible Firefox AutoConfig (defaultPref ONLY: GPU/NVDEC 4K, HTTP/3, KDE portals & right-side Big Sur buttons)
rm -f "${AIROOTFS}/usr/lib/firefox/browser/defaults/preferences/lottus-firefox.js"
install -Dm644 "${REPO_ROOT}/packaging/plasma/firefox/lottus-autoconfig.js" \
  "${AIROOTFS}/usr/lib/firefox/defaults/pref/lottus-autoconfig.js"
install -Dm644 "${REPO_ROOT}/packaging/plasma/firefox/lottus.cfg" \
  "${AIROOTFS}/usr/lib/firefox/lottus.cfg"
install -Dm755 "${REPO_ROOT}/packaging/plasma/firefox/lottus-firefox-vaapi.sh" \
  "${AIROOTFS}/etc/profile.d/lottus-firefox-vaapi.sh"
install -Dm755 "${REPO_ROOT}/packaging/plasma/firefox/lottus-firefox-vaapi.sh" \
  "${AIROOTFS}/etc/xdg/plasma-workspace/env/lottus-firefox-vaapi.sh"
install -Dm644 "${REPO_ROOT}/packaging/plasma/firefox/profiles.ini" \
  "${AIROOTFS}/etc/skel/.mozilla/firefox/profiles.ini"
install -Dm644 "${REPO_ROOT}/packaging/plasma/firefox/userChrome.css" \
  "${AIROOTFS}/etc/skel/.mozilla/firefox/lottus.default-release/chrome/userChrome.css"
# Keep plasma-org.kde.plasma.desktop-appletsrc as reference only so plasmashell executes
# org.lottus.obsidian.desktop/contents/layouts/org.kde.plasma.desktop-layout.js on first login
# with the real kactivitymanagerd activity UUID and auto-detected screen(s).
if [[ -f "${AIROOTFS}/etc/skel/.config/plasma-org.kde.plasma.desktop-appletsrc" ]]; then
  mv "${AIROOTFS}/etc/skel/.config/plasma-org.kde.plasma.desktop-appletsrc" \
    "${AIROOTFS}/usr/share/lottus/reference/plasma-org.kde.plasma.desktop-appletsrc"
fi
install -Dm755 "${REPO_ROOT}/packaging/plasma/install-lottus-themes.sh" \
  "${AIROOTFS}/usr/share/lottus/install-lottus-themes.sh"

# Optional online installation of pinned GitHub themes (WhiteSur-kde, WhiteSur-icon-theme, WhiteSur-cursors, plasma-panel-colorizer)
if [[ "${INSTALL_GITHUB_THEMES}" -eq 1 ]]; then
  bash "${REPO_ROOT}/packaging/plasma/install-lottus-themes.sh" --airootfs "${AIROOTFS}"
fi

# Official LottusOS Plasma 6 Desktop Themes (Liquid Glass default + Obsidian Solid opaque variant) & Launcher Icon
install -Dm644 "${REPO_ROOT}/packaging/plasma/icons/lottus-os.svg" \
  "${AIROOTFS}/usr/share/icons/hicolor/scalable/apps/lottus-os.svg"
cp -a "${REPO_ROOT}/packaging/plasma/desktoptheme/Lottus-LiquidGlass-Obsidian/." \
  "${AIROOTFS}/usr/share/plasma/desktoptheme/Lottus-LiquidGlass-Obsidian/"
cp -a "${REPO_ROOT}/packaging/plasma/desktoptheme/Lottus-Obsidian-Solid/." \
  "${AIROOTFS}/usr/share/plasma/desktoptheme/Lottus-Obsidian-Solid/"

# SDDM Wayland Purple Obsidian theme config + default Big Sur Canyon wallpaper override
install -Dm644 "${REPO_ROOT}/packaging/boot/greeter/sddm-lottus.conf" \
  "${AIROOTFS}/etc/sddm.conf.d/00-lottus-theme.conf"
install -Dm644 "${REPO_ROOT}/packaging/plasma/sddm-theme.conf.user" \
  "${AIROOTFS}/usr/share/sddm/themes/WhiteSur-6.2/theme.conf.user"
install -Dm644 "${REPO_ROOT}/assets/wallpapers/bigsur-purple/01-lottusos-glassy-canyon.jpg" \
  "${AIROOTFS}/usr/share/sddm/themes/WhiteSur-6.2/background.jpeg"
install -Dm644 "${REPO_ROOT}/packaging/plasma/sddm-theme.conf.user" \
  "${AIROOTFS}/usr/share/sddm/themes/breeze/theme.conf.user"

# Preserve legacy niri/lottus-shell assets strictly outside /usr/bin and default session paths
cp -a "${REPO_ROOT}/packaging/wayland/." "${AIROOTFS}/usr/share/lottus/legacy-niri/"

# 3. Native KDE Plasma 6 Wallpaper Packages (3 real Big Sur Purple images from assets/wallpapers/bigsur-purple/)
install -Dm644 "${REPO_ROOT}/assets/wallpapers/bigsur-purple/01-lottusos-glassy-canyon.jpg" \
  "${AIROOTFS}/usr/share/wallpapers/LottusGlassyCanyon/contents/images/3344x1882.jpg"
cat > "${AIROOTFS}/usr/share/wallpapers/LottusGlassyCanyon/metadata.json" <<'EOF'
{
    "KPlugin": {
        "Authors": [{ "Name": "Lottus Corp" }],
        "Id": "LottusGlassyCanyon",
        "License": "CC-BY-SA-4.0",
        "Name": "LottusOS Glassy Canyon (Big Sur Purple)"
    }
}
EOF

install -Dm644 "${REPO_ROOT}/assets/wallpapers/bigsur-purple/02-lottusos-canion.png" \
  "${AIROOTFS}/usr/share/wallpapers/LottusCanion/contents/images/1672x941.png"
cat > "${AIROOTFS}/usr/share/wallpapers/LottusCanion/metadata.json" <<'EOF'
{
    "KPlugin": {
        "Authors": [{ "Name": "Lottus Corp" }],
        "Id": "LottusCanion",
        "License": "CC-BY-SA-4.0",
        "Name": "LottusOS Canion (Big Sur Purple)"
    }
}
EOF

install -Dm644 "${REPO_ROOT}/assets/wallpapers/bigsur-purple/03-lottusos-bigsur-alt.jpeg" \
  "${AIROOTFS}/usr/share/wallpapers/LottusBigSurAlt/contents/images/2688x1512.jpeg"
cat > "${AIROOTFS}/usr/share/wallpapers/LottusBigSurAlt/metadata.json" <<'EOF'
{
    "KPlugin": {
        "Authors": [{ "Name": "Lottus Corp" }],
        "Id": "LottusBigSurAlt",
        "License": "CC-BY-SA-4.0",
        "Name": "LottusOS Big Sur Alt (Obsidian)"
    }
}
EOF

# Also keep all authorial SVG/PNG wallpapers in /usr/share/lottus/wallpapers/
cp -a "${REPO_ROOT}/assets/wallpapers/." "${AIROOTFS}/usr/share/lottus/wallpapers/"

# 4. SF Pro Rounded System Font, Fontconfig & Weight Installer Utility
install -Dm644 "${REPO_ROOT}/assets/fonts/sf-rounded/SF-Pro-Rounded-Regular.otf" \
  "${AIROOTFS}/usr/share/fonts/sf-rounded/SF-Pro-Rounded-Regular.otf"
install -Dm644 "${REPO_ROOT}/packaging/fonts/99-lottus-rounded.conf" \
  "${AIROOTFS}/etc/fonts/conf.d/99-lottus-rounded.conf"
install -Dm755 "${REPO_ROOT}/packaging/fonts/lottus-install-sf-rounded" \
  "${AIROOTFS}/usr/local/bin/lottus-install-sf-rounded"

# 5. Lottus Store, Welcome, Update Center, Calamares Btrfs & Polkit Helpers
install -Dm644 "${REPO_ROOT}/packaging/store/catalog.json" \
  "${AIROOTFS}/usr/share/lottus/store/catalog.json"
install -Dm644 "${REPO_ROOT}/packaging/store/STORE_SOURCES_MANIFEST.txt" \
  "${AIROOTFS}/usr/share/lottus/STORE_SOURCES_MANIFEST.txt"
install -Dm644 "${REPO_ROOT}/packaging/store/polkit/org.lottus.store.policy" \
  "${AIROOTFS}/usr/share/polkit-1/actions/org.lottus.store.policy"
install -Dm755 "${REPO_ROOT}/packaging/store/polkit/lottus-store-pkexec-helper" \
  "${AIROOTFS}/usr/lib/lottus/lottus-store-pkexec-helper"
install -Dm644 "${REPO_ROOT}/packaging/store/icons/lottus-store.svg" \
  "${AIROOTFS}/usr/share/icons/hicolor/scalable/apps/lottus-store.svg"
install -Dm644 "${REPO_ROOT}/packaging/appbox/icons/lottus-appbox.svg" \
  "${AIROOTFS}/usr/share/icons/hicolor/scalable/apps/lottus-appbox.svg"
install -Dm644 "${REPO_ROOT}/packaging/update-center/polkit/org.lottus.update.policy" \
  "${AIROOTFS}/usr/share/polkit-1/actions/org.lottus.update.policy"
install -Dm755 "${REPO_ROOT}/packaging/update-center/polkit/lottus-update-pkexec-helper" \
  "${AIROOTFS}/usr/bin/lottus-update-pkexec-helper"
install -Dm755 "${REPO_ROOT}/packaging/welcome/lottus-welcome-autostart" \
  "${AIROOTFS}/usr/bin/lottus-welcome-autostart"
install -Dm644 "${REPO_ROOT}/packaging/welcome/lottus-welcome-autostart.desktop" \
  "${AIROOTFS}/usr/share/lottus/autostart/lottus-welcome-autostart.desktop"

# Calamares Btrfs Purple Obsidian configuration, branding, Wayland Polkit launcher & post-install hook
# Stage module overrides under /usr/share/lottus/calamares/modules/ and apply them via an ALPM
# PostTransaction hook after cachyos-calamares-next installs (avoids pacstrap file conflicts while
# preserving upstream machineid.conf, luksbootkeyfile.conf, and umount.conf).
install -Dm644 "${REPO_ROOT}/packaging/calamares/settings.conf" \
  "${AIROOTFS}/etc/calamares/settings.conf"
for cmod in "${REPO_ROOT}/packaging/calamares/modules/"*.conf; do
  [[ -f "${cmod}" ]] || continue
  install -Dm644 "${cmod}" "${AIROOTFS}/usr/share/lottus/calamares/modules/$(basename "${cmod}")"
done
install -Dm644 "${REPO_ROOT}/packaging/calamares/99-lottus-calamares-config.hook" \
  "${AIROOTFS}/etc/pacman.d/hooks/99-lottus-calamares-config.hook"
cp -a "${REPO_ROOT}/packaging/calamares/branding/lottusos/." \
  "${AIROOTFS}/etc/calamares/branding/lottusos/"
install -Dm644 "${REPO_ROOT}/packaging/boot/plymouth/lottus/logo.png" \
  "${AIROOTFS}/etc/calamares/branding/lottusos/logo.png"
cp -a "${AIROOTFS}/etc/calamares/branding/lottusos/." \
  "${AIROOTFS}/usr/share/calamares/branding/lottusos/"
install -Dm755 "${REPO_ROOT}/packaging/calamares/lottus-calamares-postinstall" \
  "${AIROOTFS}/usr/lib/lottus/lottus-calamares-postinstall"
install -Dm755 "${REPO_ROOT}/packaging/calamares/lottus-calamares-exec" \
  "${AIROOTFS}/usr/lib/lottus/lottus-calamares-exec"
install -Dm755 "${REPO_ROOT}/packaging/calamares/lottus-install" \
  "${AIROOTFS}/usr/local/bin/lottus-install"
install -Dm644 "${REPO_ROOT}/packaging/calamares/org.lottus.calamares.policy" \
  "${AIROOTFS}/usr/share/polkit-1/actions/org.lottus.calamares.policy"
install -Dm755 "${REPO_ROOT}/packaging/desktop/lottus-install.desktop" \
  "${AIROOTFS}/etc/skel/Desktop/lottus-install.desktop"

for desk in "${REPO_ROOT}/packaging/desktop/"*.desktop; do
  [[ -f "${desk}" ]] || continue
  install -Dm644 "${desk}" "${AIROOTFS}/usr/share/applications/$(basename "${desk}")"
done

# 6. LottusFPS Khronos Vulkan Implicit Layer Manifest (opt-in via env only)
install -Dm644 "${REPO_ROOT}/packaging/vulkan/lottus_fps_layer.json" \
  "${AIROOTFS}/usr/share/vulkan/implicit_layer.d/lottus_fps_layer.json"

# 7. Kernel, Gaming, Audio, PipeWire, NVIDIA Shader Cache, Fastfetch & Anti-Breakage Templates
install -Dm644 "${REPO_ROOT}/packaging/kernel/linux-lottus/99-lottus-ntsync.rules" \
  "${AIROOTFS}/usr/lib/udev/rules.d/99-lottus-ntsync.rules"
install -Dm755 "${REPO_ROOT}/packaging/system/lottus-load-optional-modules" \
  "${AIROOTFS}/usr/lib/lottus/lottus-load-optional-modules"
install -Dm644 "${REPO_ROOT}/packaging/kernel/linux-lottus/99-lottus-performance.conf" \
  "${AIROOTFS}/usr/lib/sysctl.d/99-lottus-performance.conf"
install -Dm644 "${REPO_ROOT}/packaging/system/99-lottus-gaming-audio.conf" \
  "${AIROOTFS}/usr/lib/sysctl.d/99-lottus-gaming-audio.conf"
install -Dm644 "${REPO_ROOT}/packaging/system/99-lottus-tuning.conf" \
  "${AIROOTFS}/usr/lib/sysctl.d/99-lottus-tuning.conf"
install -Dm644 "${REPO_ROOT}/packaging/system/99-lottus-zram.conf" \
  "${AIROOTFS}/usr/lib/sysctl.d/99-lottus-zram.conf"
install -Dm644 "${REPO_ROOT}/packaging/system/scx_loader.toml" \
  "${AIROOTFS}/etc/scx_loader/config.toml"
install -Dm644 "${REPO_ROOT}/packaging/systemd/scx_loader-sched-ext-fallback.conf" \
  "${AIROOTFS}/etc/systemd/system/scx_loader.service.d/10-lottus-sched-ext-fallback.conf"
install -Dm644 "${REPO_ROOT}/packaging/system/50-lottus-scx-loader.rules" \
  "${AIROOTFS}/etc/polkit-1/rules.d/50-lottus-scx-loader.rules"
install -Dm755 "${REPO_ROOT}/packaging/system/lottus-game-run" \
  "${AIROOTFS}/usr/bin/lottus-game-run"
install -Dm644 "${REPO_ROOT}/packaging/system/20-lottus-audio.conf" \
  "${AIROOTFS}/etc/security/limits.d/20-lottus-audio.conf"
install -Dm644 "${REPO_ROOT}/packaging/system/40-lottus-audio-hpet.rules" \
  "${AIROOTFS}/usr/lib/udev/rules.d/40-lottus-audio-hpet.rules"
install -Dm644 "${REPO_ROOT}/packaging/system/60-ioschedulers.rules" \
  "${AIROOTFS}/usr/lib/udev/rules.d/60-ioschedulers.rules"
install -Dm644 "${REPO_ROOT}/packaging/system/99-lottus-cpu-dma-latency.rules" \
  "${AIROOTFS}/usr/lib/udev/rules.d/99-lottus-cpu-dma-latency.rules"
install -Dm644 "${REPO_ROOT}/packaging/system/90-lottus-gaming.conf" \
  "${AIROOTFS}/etc/environment.d/90-lottus-gaming.conf"
install -Dm644 "${REPO_ROOT}/packaging/system/90-lottus-wayland-apps.conf" \
  "${AIROOTFS}/etc/environment.d/90-lottus-wayland-apps.conf"
install -Dm644 "${REPO_ROOT}/packaging/system/90-lottus-nvidia-shaders.conf" \
  "${AIROOTFS}/etc/environment.d/90-lottus-nvidia-shaders.conf"
install -Dm644 "${REPO_ROOT}/packaging/system/flatpak-global-overrides" \
  "${AIROOTFS}/var/lib/flatpak/overrides/global"
install -Dm644 "${REPO_ROOT}/packaging/system/10-lottus-pipewire-quantum.conf" \
  "${AIROOTFS}/etc/pipewire/pipewire.conf.d/10-lottus-quantum.conf"
install -Dm755 "${REPO_ROOT}/packaging/system/lottus-enable-x86-64-v3" \
  "${AIROOTFS}/usr/local/bin/lottus-enable-x86-64-v3"
install -Dm755 "${REPO_ROOT}/packaging/system/lottus-apply-performance" \
  "${AIROOTFS}/usr/local/bin/lottus-apply-performance"

# Official LottusOS Fastfetch theme & shell hooks (zero pacstrap conflict with bash /etc/skel/.bashrc)
install -Dm644 "${REPO_ROOT}/packaging/fastfetch/logo.txt" \
  "${AIROOTFS}/usr/share/lottus/fastfetch/logo.txt"
install -Dm644 "${REPO_ROOT}/packaging/fastfetch/config.jsonc" \
  "${AIROOTFS}/etc/skel/.config/fastfetch/config.jsonc"
install -Dm644 "${REPO_ROOT}/packaging/fastfetch/lottus-fastfetch.sh" \
  "${AIROOTFS}/usr/share/lottus/shell/lottus-fastfetch.sh"
install -Dm755 "${REPO_ROOT}/packaging/fastfetch/lottus-configure-shells" \
  "${AIROOTFS}/usr/lib/lottus/lottus-configure-shells"
install -Dm644 "${REPO_ROOT}/packaging/fastfetch/98-lottus-shell-fastfetch.hook" \
  "${AIROOTFS}/etc/pacman.d/hooks/98-lottus-shell-fastfetch.hook"
install -Dm644 "${REPO_ROOT}/packaging/fastfetch/skel.zshrc" \
  "${AIROOTFS}/etc/skel/.zshrc"

# Post-install Btrfs/Snapper/grub-btrfs/UFW templates (NOT forced onto Live ISO squashfs/overlayfs)
install -Dm644 "${REPO_ROOT}/packaging/system-templates/snapper-root.conf" \
  "${AIROOTFS}/usr/share/lottus/system-templates/snapper-root.conf"
install -Dm644 "${REPO_ROOT}/packaging/system-templates/grub-btrfs.conf" \
  "${AIROOTFS}/usr/share/lottus/system-templates/grub-btrfs.conf"
install -Dm755 "${REPO_ROOT}/packaging/system-templates/ufw-lottus-rules.sh" \
  "${AIROOTFS}/usr/share/lottus/system-templates/ufw-lottus-rules.sh"
install -Dm644 "${REPO_ROOT}/packaging/pacman/cachyos-mirrorlist" \
  "${AIROOTFS}/usr/share/lottus/system-templates/cachyos-mirrorlist"

# 8. Boot Theme: Plymouth Purple Obsidian (100% PNG, zero Image.Text) & GRUB Purple Obsidian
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

# 9. Live First-Boot Diagnostic Helper
install -Dm755 "${REPO_ROOT}/iso/scripts/lottus-first-boot-check" \
  "${AIROOTFS}/usr/local/bin/lottus-first-boot-check"

# 10. Active LottusOS Binaries (Rust backend/CLI + Native Qt 6/QML Store, Welcome & Update Center)
if [[ -n "${BIN_DIR}" ]]; then
  BINARIES=(
    lottusd
    lottus
    lottus-store-backend
    lottus-store
    lottus-welcome
    lottus-update-center
    lottus-appbox
  )
  if [[ "${INCLUDE_LEGACY_GUI}" -eq 1 ]]; then
    BINARIES+=(lottus-view lottus-music lottus-files lottus-control lottus-games lottus-fps lottus-shell)
  fi
  for bin in "${BINARIES[@]}"; do
    if [[ -f "${BIN_DIR}/${bin}" ]]; then
      install -Dm755 "${BIN_DIR}/${bin}" "${AIROOTFS}/usr/bin/${bin}"
      echo "[stage-lottus] Staged binary: /usr/bin/${bin}"
    fi
  done
fi

# 12. Optional Local [lottus-repo] with Custom linux-lottus Kernel Packages
if [[ -n "${KERNEL_REPO_DIR}" ]] && [[ -f "${KERNEL_REPO_DIR}/lottus-repo.db.tar.zst" ]]; then
  echo "[stage-lottus] Enabling local [lottus-repo] from ${KERNEL_REPO_DIR} (linux-lottus)"
  cat >> "${PROFILE_DIR}/pacman.conf" <<EOF

[lottus-repo]
SigLevel = Optional TrustAll
Server = file://${KERNEL_REPO_DIR}
EOF
  sed -i 's/^linux-cachyos$/linux-lottus/' "${PROFILE_DIR}/packages.x86_64"
  sed -i 's/^linux-cachyos-headers$/linux-lottus-headers/' "${PROFILE_DIR}/packages.x86_64"
  sed -i 's/vmlinuz-linux-cachyos/vmlinuz-linux-lottus/g; s/initramfs-linux-cachyos\.img/initramfs-linux-lottus.img/g' \
    "${PROFILE_DIR}/grub/grub.cfg" \
    "${PROFILE_DIR}/grub/loopback.cfg" \
    "${PROFILE_DIR}/syslinux/archiso_sys-linux.cfg"
  install -Dm644 "${REPO_ROOT}/packaging/kernel/linux-lottus/linux-lottus.preset" \
    "${AIROOTFS}/etc/mkinitcpio.d/linux-lottus.preset"
fi

echo "[stage-lottus] KDE Plasma 6 Wayland (dual-kernel CachyOS + LTS) payload staging completed successfully."
