// LottusOS 1.0 Obsidian — Plasma 6 macOS Big Sur Purple Layout Script
// Builds: thin translucent top bar (Lottus menu, global menu, Wi-Fi/Sound/Bluetooth/Clock)
// + centered floating bottom dock (Firefox, Dolphin, Elisa, Steam, Lottus Store, GOverlay/MangoHud, System Settings, Konsole)
// + LottusOS Glassy Canyon wallpaper (FillMode=2) on auto-detected screen(s).
// Duplicated Rust GUI apps (lottus-control, lottus-fps, lottus-music, lottus-view, lottus-files) are excluded.

var plasma = getApiVersion(1);

// Apply official Big Sur Purple Obsidian wallpaper across all auto-detected desktops
for (var i = 0; i < desktops().length; i++) {
    var d = desktops()[i];
    d.wallpaperPlugin = "org.kde.image";
    d.currentConfigGroup = ["Wallpaper", "org.kde.image", "General"];
    d.writeConfig("Image", "/usr/share/wallpapers/LottusGlassyCanyon/");
    d.writeConfig("FillMode", 2);
}

// 1. Thin Translucent Top Bar (macOS Big Sur style)
var topBar = new Panel;
topBar.location = "top";
topBar.height = 30;
topBar.floating = false;
topBar.hiding = "none";

var launcher = topBar.addWidget("org.kde.plasma.kickoff");
launcher.currentConfigGroup = ["General"];
launcher.writeConfig("icon", "start-here-kde-symbolic");
launcher.writeConfig("menuLabel", "LottusOS");

topBar.addWidget("org.kde.plasma.appmenu");
topBar.addWidget("org.kde.plasma.panelspacer");
topBar.addWidget("org.kde.plasma.systemtray");

var clock = topBar.addWidget("org.kde.plasma.digitalclock");
clock.currentConfigGroup = ["Appearance"];
clock.writeConfig("showDate", true);
clock.writeConfig("dateFormat", "shortDate");

// 2. Centered Floating Bottom Dock (Native Plasma 6 Panel — Zero Latte-Dock Crashes)
var dock = new Panel;
dock.location = "bottom";
dock.alignment = "center";
dock.height = 56;
dock.floating = true;
dock.lengthMode = "fit";
dock.hiding = "dodgewindows";

var tasks = dock.addWidget("org.kde.plasma.icontasks");
tasks.currentConfigGroup = ["General"];
tasks.writeConfig("launchers", [
    "applications:firefox.desktop",
    "applications:org.kde.dolphin.desktop",
    "applications:org.kde.elisa.desktop",
    "applications:steam.desktop",
    "applications:lottus-store.desktop",
    "applications:lottus-mangohud.desktop",
    "applications:systemsettings.desktop",
    "applications:org.kde.konsole.desktop"
]);
tasks.writeConfig("groupingStrategy", 1);
tasks.writeConfig("onlyGroupWhenFull", false);
