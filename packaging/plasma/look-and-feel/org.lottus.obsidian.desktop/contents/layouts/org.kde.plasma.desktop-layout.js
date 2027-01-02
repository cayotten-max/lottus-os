// LottusOS 1.0 Obsidian — Plasma 6 Native Liquid Glass & macOS Motion Layout Script
// Builds:
//   1. Thin translucent top bar (LottusOS launcher, Global Menu, centered clock, compact system tray)
//   2. Centered floating bottom dock (fit-to-content, dodgewindows, verified launchers + separator + trash)
//   3. Official LottusGlassyCanyon Purple Obsidian wallpaper (FillMode=2) on every auto-detected screen
// 100% native KDE Plasma 6 panels and applets (update-proof on Wayland; zero third-party docks).

var plasma = getApiVersion(1);

// Apply official Big Sur Purple Obsidian wallpaper across all auto-detected desktops
for (var i = 0; i < desktops().length; i++) {
    var d = desktops()[i];
    d.wallpaperPlugin = "org.kde.image";
    d.currentConfigGroup = ["Wallpaper", "org.kde.image", "General"];
    d.writeConfig("Image", "/usr/share/wallpapers/LottusGlassyCanyon/");
    d.writeConfig("FillMode", 2);
}

// 1. Thin Translucent Top Bar (macOS style: Left launcher + AppMenu, Center Clock, Right System Tray)
var topBar = new Panel;
topBar.location = "top";
topBar.height = 28;
topBar.floating = false;
topBar.hiding = "none";

var launcher = topBar.addWidget("org.kde.plasma.kickoff");
launcher.currentConfigGroup = ["General"];
launcher.writeConfig("icon", "lottus-os");
launcher.writeConfig("menuLabel", "");

topBar.addWidget("org.kde.plasma.appmenu");
topBar.addWidget("org.kde.plasma.panelspacer");

var clock = topBar.addWidget("org.kde.plasma.digitalclock");
clock.currentConfigGroup = ["Appearance"];
clock.writeConfig("showDate", true);
clock.writeConfig("dateFormat", "shortDate");

topBar.addWidget("org.kde.plasma.panelspacer");
topBar.addWidget("org.kde.plasma.systemtray");

// 2. Centered Floating Bottom Dock (Native Plasma 6 Panel — Dodge Windows for Zero Gaming Obstruction)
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
    "applications:org.kde.konsole.desktop",
    "applications:lottus-store.desktop",
    "applications:lottus-appbox.desktop",
    "applications:systemsettings.desktop"
]);
tasks.writeConfig("groupingStrategy", 1);
tasks.writeConfig("onlyGroupWhenFull", false);

dock.addWidget("org.kde.plasma.marginsseparator");
dock.addWidget("org.kde.plasma.trash");
