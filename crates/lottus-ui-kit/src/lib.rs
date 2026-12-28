//! # `lottus-ui-kit`
//!
//! GPU-accelerated (`wgpu`) UI kit for **`LottusOS` (*Obsidian Lotus*)**, styled after
//! macOS Big Sur with dynamic **Purple Obsidian (Dark)** and **Lotus Mist (Light)**
//! translucent glassmorphism themes, 165Hz `SpringColor` transitions, and bundled 4K
//! authorial SVG wallpapers.

#![forbid(unsafe_code)]

pub mod components;
pub mod theme;
pub mod tokens;
pub mod wallpapers;

pub use components::{
    BadgePalette, BadgeTone, ButtonVariant, CardElevation, DEFAULT_SIDEBAR_WIDTH, badge_palette,
    badge_palette_for_tokens, big_sur_sidebar, button_style, card_style, glass_card, glass_input,
    glass_input_style, glass_toggle, glass_toggle_style, lottus_button, sidebar_item,
    sidebar_item_style, sidebar_item_themed, sidebar_panel_style, sidebar_section_title,
    sidebar_section_title_themed, status_badge, status_badge_themed, window_backdrop,
    window_traffic_lights,
};
pub use theme::{
    AnimatedTheme, LOTUS_MIST_THEME_NAME, PURPLE_OBSIDIAN_THEME_NAME, divider_style,
    glass_scrollable_style, lotus_mist_theme, purple_obsidian_theme, theme_for_mode,
    theme_from_tokens, window_backdrop_style,
};
pub use tokens::{
    PurpleObsidianTokens, color_from_core, color_from_core_alpha, lerp_color, radius, spacing,
    with_alpha,
};
pub use wallpapers::{
    WallpaperCatalog, WallpaperId, WallpaperMeta, wallpaper_backdrop, wallpaper_preview,
};
