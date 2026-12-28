//! Domain types for **`LottusGame Center`**: platforms, runtimes, per-game profiles, and Online Safe Mode.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Upstream storefront or source from which a game entered the unified library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum GamePlatform {
    /// Valve Steam library (`Proton` / Native).
    #[default]
    Steam,
    /// Heroic Games Launcher (`Epic Games`, `GOG`, `Amazon Games`).
    Heroic,
    /// Lutris managed game.
    Lutris,
    /// Native Linux binary or `AppImage`.
    NativeLinux,
    /// Custom imported Windows `.exe` executable.
    CustomExe,
}

impl GamePlatform {
    /// All platforms in filter display order.
    pub const ALL: [Self; 5] = [
        Self::Steam,
        Self::Heroic,
        Self::Lutris,
        Self::NativeLinux,
        Self::CustomExe,
    ];

    /// Localized Portuguese label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Heroic => "Heroic (Epic/GOG)",
            Self::Lutris => "Lutris",
            Self::NativeLinux => "Nativo Linux",
            Self::CustomExe => "Executável .exe",
        }
    }

    /// Short badge label.
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Heroic => "Heroic",
            Self::Lutris => "Lutris",
            Self::NativeLinux => "Nativo",
            Self::CustomExe => ".EXE",
        }
    }

    /// Stable SQLite key.
    pub const fn storage_key(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::Heroic => "heroic",
            Self::Lutris => "lutris",
            Self::NativeLinux => "native_linux",
            Self::CustomExe => "custom_exe",
        }
    }

    /// Parses a persisted SQLite platform key.
    pub fn from_storage_key(key: &str) -> Self {
        match key {
            "heroic" => Self::Heroic,
            "lutris" => Self::Lutris,
            "native_linux" => Self::NativeLinux,
            "custom_exe" => Self::CustomExe,
            _ => Self::Steam,
        }
    }
}

/// Selected compatibility or native execution runtime per game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum GameRuntime {
    /// Performance-tuned `Proton-CachyOS` (`NTSYNC`, Wayland, low latency).
    #[default]
    ProtonCachyOs,
    /// Community `GE-Proton` with expanded media codecs and game fixes.
    GeProton,
    /// Direct native Linux execution without Wine/Proton translation.
    NativeLinux,
    /// Direct native Windows execution for local `.exe` development testing.
    WindowsDirect,
}

impl GameRuntime {
    /// All selectable runtimes in editor order.
    pub const ALL: [Self; 4] = [
        Self::ProtonCachyOs,
        Self::GeProton,
        Self::NativeLinux,
        Self::WindowsDirect,
    ];

    /// Human-readable display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::ProtonCachyOs => "Proton-CachyOS",
            Self::GeProton => "GE-Proton",
            Self::NativeLinux => "Nativo Linux",
            Self::WindowsDirect => "Windows Direto (Dev)",
        }
    }

    /// Default Linux `PROTONPATH` token emitted for `umu-launcher`.
    pub const fn proton_path_env(self) -> Option<&'static str> {
        match self {
            Self::ProtonCachyOs => Some("/usr/share/steam/compatibilitytools.d/proton-cachyos"),
            Self::GeProton => Some("GE-Proton"),
            Self::NativeLinux | Self::WindowsDirect => None,
        }
    }
}

/// Kernel synchronization primitive used by Wine/Proton.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SyncBackend {
    /// Native Linux kernel `NTSYNC` driver (`linux-lottus`, lowest CPU overhead).
    #[default]
    Ntsync,
    /// Futex-based `Fsync`.
    Fsync,
    /// Eventfd-based `Esync`.
    Esync,
}

impl SyncBackend {
    /// All sync backends in priority order.
    pub const ALL: [Self; 3] = [Self::Ntsync, Self::Fsync, Self::Esync];

    /// Concise display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ntsync => "NTSYNC",
            Self::Fsync => "Fsync",
            Self::Esync => "Esync",
        }
    }
}

/// Graphics API translation and presentation toggles for a game profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphicsLayers {
    /// Enable `DXVK-gplasync` shader compilation (`DX9`/`DX10`/`DX11` -> Vulkan).
    pub dxvk_gplasync: bool,
    /// Enable `vkd3d-proton` (`DirectX 12` -> Vulkan).
    pub vkd3d_proton: bool,
    /// Active kernel synchronization primitive (`NTSYNC` / `Fsync` / `Esync`).
    pub sync_backend: SyncBackend,
    /// Enable Wayland `wp-color-management-v1` HDR10 output (`ENABLE_HDR_WSI=1`).
    pub hdr_wayland: bool,
}

impl Default for GraphicsLayers {
    fn default() -> Self {
        Self {
            dxvk_gplasync: true,
            vkd3d_proton: true,
            sync_backend: SyncBackend::Ntsync,
            hdr_wayland: false,
        }
    }
}

/// Optional upscaling & frame-generation injectors (strictly blocked under Online Safe Mode).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FrameEnhancers {
    /// Enable Lossless Scaling Frame Generation on Vulkan (`lsfg-vk`).
    pub lsfg_vk: bool,
    /// Enable open DLSS Frame Generation translation (`dlssg-open`).
    pub dlssg_open: bool,
    /// Enable `OptiScaler` (`DLSS`/`FSR`/`XeSS` bridge).
    pub optiscaler: bool,
}

impl FrameEnhancers {
    /// Returns `true` if any invasive DLL/Vulkan injector is currently enabled.
    pub const fn any_enabled(&self) -> bool {
        self.lsfg_vk || self.dlssg_open || self.optiscaler
    }

    /// Disables every invasive injector unconditionally.
    pub const fn disable_all(&mut self) {
        self.lsfg_vk = false;
        self.dlssg_open = false;
        self.optiscaler = false;
    }
}

/// Per-game execution and optimization profile persisted in SQLite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameProfile {
    /// Selected runtime (`Proton-CachyOS`, `GE-Proton`, `Nativo Linux`, `Windows Direto`).
    pub runtime: GameRuntime,
    /// Graphics translation layers and HDR settings.
    pub graphics: GraphicsLayers,
    /// Upscaling & frame generation injectors (`lsfg-vk`, `dlssg-open`, `OptiScaler`).
    pub enhancers: FrameEnhancers,
    /// Enable lightweight `LottusFPS` performance overlay.
    pub lottus_fps_overlay: bool,
    /// **Modo Seguro Online (Anti-Cheat Safe)**: blocks invasive DLL/Vulkan injectors and unsafe flags.
    pub online_safe_mode: bool,
    /// Optional user launch arguments appended to the game executable.
    pub custom_args: String,
}

impl Default for GameProfile {
    fn default() -> Self {
        Self {
            runtime: GameRuntime::ProtonCachyOs,
            graphics: GraphicsLayers::default(),
            enhancers: FrameEnhancers::default(),
            lottus_fps_overlay: true,
            online_safe_mode: false,
            custom_args: String::new(),
        }
    }
}

impl GameProfile {
    /// Enables or disables **Modo Seguro Online**, automatically neutralizing invasive injectors.
    pub const fn set_online_safe_mode(&mut self, enabled: bool) {
        self.online_safe_mode = enabled;
        if enabled {
            self.enhancers.disable_all();
        }
    }

    /// Enforces Anti-Cheat safety invariants in place (call before persisting or launching).
    pub const fn enforce_safety(&mut self) {
        if self.online_safe_mode {
            self.enhancers.disable_all();
        }
    }

    /// Returns a clear user alert message when **Modo Seguro Online** is protecting this game.
    pub const fn online_safe_notice(&self) -> Option<&'static str> {
        if self.online_safe_mode {
            Some(
                "Modo Seguro Online ativo: OptiScaler, lsfg-vk, dlssg-open, DXVK_ASYNC e variáveis de injeção (LD_PRELOAD / WINEDLLOVERRIDES) estão bloqueados para evitar conflitos com anti-cheat (EAC / BattlEye / VAC).",
            )
        } else {
            None
        }
    }
}

/// Unified library entry persisted in SQLite and rendered in **`LottusGame Center`**.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameEntry {
    /// Stable unique identifier (slug).
    pub id: String,
    /// Display title.
    pub title: String,
    /// Source storefront / origin.
    pub platform: GamePlatform,
    /// Executable path (`.exe`, Linux binary, or `AppID` launch target).
    pub executable_path: PathBuf,
    /// Optional isolated Wine/Proton prefix directory (`WINEPREFIX`).
    pub wine_prefix: Option<PathBuf>,
    /// Optional Steam `AppID` (`GAMEID=umu-<appid>`).
    pub steam_app_id: Option<u32>,
    /// Pinned to Favorites view.
    pub favorite: bool,
    /// User/genre tags (`RPG`, `Competitivo`, `HDR`, `Anti-Cheat`).
    pub tags: Vec<String>,
    /// Accumulated playtime in minutes.
    pub playtime_minutes: u32,
    /// Unix epoch seconds of the most recent launch (`None` if never played).
    pub last_played_epoch: Option<i64>,
    /// Cached or locally selected vertical cover artwork path (`600x900`).
    pub cover_path: Option<PathBuf>,
    /// Cached or locally selected wide hero banner path.
    pub hero_path: Option<PathBuf>,
    /// Cached or locally selected transparent logo path.
    pub logo_path: Option<PathBuf>,
    /// Signature RGB fallback color for stylized Purple Obsidian cover tiles.
    pub accent_rgb: [u8; 3],
    /// Complete per-game execution profile.
    pub profile: GameProfile,
}

impl GameEntry {
    /// Formats accumulated playtime concisely (`"42h 15m"`, `"35m"`, `"Nunca jogado"`).
    pub fn playtime_label(&self) -> String {
        if self.playtime_minutes == 0 {
            return "Novo na biblioteca".to_owned();
        }
        let hours = self.playtime_minutes / 60;
        let mins = self.playtime_minutes % 60;
        if hours > 0 {
            format!("{hours}h {mins:02}m")
        } else {
            format!("{mins}m")
        }
    }
}
