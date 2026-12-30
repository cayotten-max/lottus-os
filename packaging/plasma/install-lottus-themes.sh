#!/usr/bin/env bash
# LottusOS 1.0 Obsidian — Reproducible Big Sur Purple KDE Plasma 6 Theme Installer
# Fetches pinned commits from GitHub and installs into target --airootfs cleanly.

set -euo pipefail

# Pinned upstream commits for reproducible ISO builds
WHITESUR_KDE_REPO="https://github.com/vinceliuice/WhiteSur-kde.git"
WHITESUR_KDE_COMMIT="cf4df59ce91004f7ea39358b1b8ff917d5c329f7"

WHITESUR_ICONS_REPO="https://github.com/vinceliuice/WhiteSur-icon-theme.git"
WHITESUR_ICONS_COMMIT="73d8040da51a9ed74e47c7366e7e9ff437601a5c"

WHITESUR_CURSORS_REPO="https://github.com/vinceliuice/WhiteSur-cursors.git"
WHITESUR_CURSORS_COMMIT="e190baf618ed95ee217d2fd45589bd309b37672b"

WHITESUR_GTK_REPO="https://github.com/vinceliuice/WhiteSur-gtk-theme.git"
WHITESUR_GTK_COMMIT="d5782652d412137e26fb8ff55b55a5572e4c6995"

PANEL_COLORIZER_REPO="https://github.com/luisbocanegra/plasma-panel-colorizer.git"
PANEL_COLORIZER_COMMIT="ea9a6d0fa8f5983674f0dd65eb0c0751598c7633"

AIROOTFS=""
WORK_TMP=""

usage() {
  cat <<'EOF'
Usage: install-lottus-themes.sh --airootfs <path> [--work-dir <tmp-dir>]
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --airootfs) AIROOTFS="$2"; shift 2 ;;
    --work-dir) WORK_TMP="$2"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown argument: $1" >&2; usage >&2; exit 1 ;;
  esac
done

if [[ -z "${AIROOTFS}" ]]; then
  echo "ERROR: --airootfs is required." >&2
  usage >&2
  exit 1
fi

CLEANUP_TMP=0
if [[ -z "${WORK_TMP}" ]]; then
  WORK_TMP="$(mktemp -d /tmp/lottus-themes-XXXXXX)"
  CLEANUP_TMP=1
else
  mkdir -p "${WORK_TMP}"
fi
trap 'if [[ "${CLEANUP_TMP}" -eq 1 ]]; then rm -rf "${WORK_TMP}"; fi' EXIT

clone_pinned() {
  local repo="$1"
  local commit="$2"
  local dest="$3"
  echo "[lottus-themes] Fetching ${repo} @ ${commit}"
  rm -rf "${dest}"
  mkdir -p "${dest}"
  git -C "${dest}" init -q
  git -C "${dest}" remote add origin "${repo}"
  git -C "${dest}" fetch --depth 1 origin "${commit}"
  git -C "${dest}" checkout -q FETCH_HEAD
}

mkdir -p \
  "${AIROOTFS}/usr/share/aurorae/themes" \
  "${AIROOTFS}/usr/share/color-schemes" \
  "${AIROOTFS}/usr/share/plasma/desktoptheme" \
  "${AIROOTFS}/usr/share/plasma/look-and-feel" \
  "${AIROOTFS}/usr/share/plasma/plasmoids" \
  "${AIROOTFS}/usr/share/Kvantum" \
  "${AIROOTFS}/usr/share/icons" \
  "${AIROOTFS}/usr/share/themes" \
  "${AIROOTFS}/usr/share/sddm/themes" \
  "${AIROOTFS}/usr/share/lottus"

# 1. vinceliuice/WhiteSur-kde (Plasma 6 Dark + Aurorae round-blur + Kvantum + SDDM WhiteSur-6.2)
WK_DIR="${WORK_TMP}/WhiteSur-kde"
clone_pinned "${WHITESUR_KDE_REPO}" "${WHITESUR_KDE_COMMIT}" "${WK_DIR}"

cp -a "${WK_DIR}/color-schemes/." "${AIROOTFS}/usr/share/color-schemes/"
rm -rf "${AIROOTFS}/usr/share/plasma/desktoptheme/WhiteSur-dark"
cp -a "${WK_DIR}/plasma/desktoptheme/WhiteSur-dark" "${AIROOTFS}/usr/share/plasma/desktoptheme/"
cp -a "${WK_DIR}/plasma/desktoptheme/icons" "${AIROOTFS}/usr/share/plasma/desktoptheme/WhiteSur-dark/"
cp -a "${WK_DIR}/plasma/desktoptheme/weather" "${AIROOTFS}/usr/share/plasma/desktoptheme/WhiteSur-dark/"
rm -rf "${AIROOTFS}/usr/share/plasma/look-and-feel/com.github.vinceliuice.WhiteSur-dark"
cp -a "${WK_DIR}/plasma/look-and-feel/com.github.vinceliuice.WhiteSur-dark" "${AIROOTFS}/usr/share/plasma/look-and-feel/"

AUR_DEST="${AIROOTFS}/usr/share/aurorae/themes/WhiteSur-dark"
rm -rf "${AUR_DEST}"
mkdir -p "${AUR_DEST}"
cp -a "${WK_DIR}/aurorae/main/WhiteSur-dark/." "${AUR_DEST}/"
cp -a "${WK_DIR}/aurorae/common/assets-dark/"*.svg "${AUR_DEST}/"
cp -a "${WK_DIR}/aurorae/metadata.desktop" "${WK_DIR}/aurorae/metadata.json" "${AUR_DEST}/"
cp -a "${WK_DIR}/aurorae/main/WhiteSur-darkrc" "${AUR_DEST}/WhiteSur-darkrc"
sed -i 's/WhiteSur/WhiteSur-dark/g' "${AUR_DEST}/metadata.desktop" "${AUR_DEST}/metadata.json"

cp -a "${WK_DIR}/Kvantum/WhiteSur" "${AIROOTFS}/usr/share/Kvantum/"
if [[ -d "${WK_DIR}/Kvantum/WhiteSurDark" ]]; then
  cp -a "${WK_DIR}/Kvantum/WhiteSurDark" "${AIROOTFS}/usr/share/Kvantum/"
fi

if [[ -d "${WK_DIR}/sddm/WhiteSur-6.2" ]]; then
  rm -rf "${AIROOTFS}/usr/share/sddm/themes/WhiteSur-6.2"
  cp -a "${WK_DIR}/sddm/WhiteSur-6.2" "${AIROOTFS}/usr/share/sddm/themes/WhiteSur-6.2"
fi

# 2. vinceliuice/WhiteSur-icon-theme (Purple + Dark + Bold panel icons)
WI_DIR="${WORK_TMP}/WhiteSur-icon-theme"
clone_pinned "${WHITESUR_ICONS_REPO}" "${WHITESUR_ICONS_COMMIT}" "${WI_DIR}"
if ! command -v gtk-update-icon-cache >/dev/null 2>&1; then
  echo "[lottus-themes] WARNING: gtk-update-icon-cache not found; using no-op shim during staging." >&2
  mkdir -p "${WORK_TMP}/bin"
  printf '#!/usr/bin/env bash\nexit 0\n' > "${WORK_TMP}/bin/gtk-update-icon-cache"
  chmod +x "${WORK_TMP}/bin/gtk-update-icon-cache"
  export PATH="${WORK_TMP}/bin:${PATH}"
fi
bash "${WI_DIR}/install.sh" -d "${AIROOTFS}/usr/share/icons" -t purple -b

# 3. vinceliuice/WhiteSur-cursors (macOS crisp HiDPI cursors)
WC_DIR="${WORK_TMP}/WhiteSur-cursors"
clone_pinned "${WHITESUR_CURSORS_REPO}" "${WHITESUR_CURSORS_COMMIT}" "${WC_DIR}"
rm -rf "${AIROOTFS}/usr/share/icons/WhiteSur-cursors"
cp -a "${WC_DIR}/dist" "${AIROOTFS}/usr/share/icons/WhiteSur-cursors"

# 4. vinceliuice/WhiteSur-gtk-theme (Purple Obsidian GTK3/GTK4 theme for Firefox & GTK apps)
WG_DIR="${WORK_TMP}/WhiteSur-gtk-theme"
clone_pinned "${WHITESUR_GTK_REPO}" "${WHITESUR_GTK_COMMIT}" "${WG_DIR}"
USER="${USER:-root}" TERM="xterm-256color" \
  bash "${WG_DIR}/install.sh" -d "${AIROOTFS}/usr/share/themes" -c dark -o normal -t purple --silent-mode
rm -rf "${AIROOTFS}/usr/share/themes/WhiteSur-Dark-purple-hdpi" \
       "${AIROOTFS}/usr/share/themes/WhiteSur-Dark-purple-xhdpi"
test -f "${AIROOTFS}/usr/share/themes/WhiteSur-Dark-purple/gtk-3.0/gtk.css"
test -f "${AIROOTFS}/usr/share/themes/WhiteSur-Dark-purple/gtk-4.0/gtk.css"
if [[ -f "${AIROOTFS}/usr/share/themes/WhiteSur-Dark-purple/index.theme" ]]; then
  sed -i 's|^ButtonLayout=.*|ButtonLayout=:close,minimize,maximize|' "${AIROOTFS}/usr/share/themes/WhiteSur-Dark-purple/index.theme"
  sed -i 's|^IconTheme=.*|IconTheme=WhiteSur-purple-dark|' "${AIROOTFS}/usr/share/themes/WhiteSur-Dark-purple/index.theme"
fi

# 5. luisbocanegra/plasma-panel-colorizer (Plasma 6.0+ optional floating/blur panel colorizer)
PC_DIR="${WORK_TMP}/plasma-panel-colorizer"
clone_pinned "${PANEL_COLORIZER_REPO}" "${PANEL_COLORIZER_COMMIT}" "${PC_DIR}"
if [[ -f "${PC_DIR}/package/metadata.json" ]] && grep -Fq '"X-Plasma-API-Minimum-Version": "6.0"' "${PC_DIR}/package/metadata.json"; then
  rm -rf "${AIROOTFS}/usr/share/plasma/plasmoids/luisbocanegra.panel.colorizer"
  cp -a "${PC_DIR}/package" "${AIROOTFS}/usr/share/plasma/plasmoids/luisbocanegra.panel.colorizer"
  echo "[lottus-themes] Installed Plasma 6 plasmoid: luisbocanegra.panel.colorizer"
fi

cat > "${AIROOTFS}/usr/share/lottus/THEMES_MANIFEST.txt" <<EOF
vinceliuice/WhiteSur-kde=${WHITESUR_KDE_COMMIT}
vinceliuice/WhiteSur-gtk-theme=${WHITESUR_GTK_COMMIT}
vinceliuice/WhiteSur-icon-theme=${WHITESUR_ICONS_COMMIT}
vinceliuice/WhiteSur-cursors=${WHITESUR_CURSORS_COMMIT}
luisbocanegra/plasma-panel-colorizer=${PANEL_COLORIZER_COMMIT}
EOF

echo "[lottus-themes] All pinned Big Sur Purple themes installed cleanly into ${AIROOTFS}."
