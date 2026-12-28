//! Authorial 4K vector SVG wallpaper catalog and zero-blocking renderer for `LottusOS`.

use iced::widget::{container, stack, svg};
use iced::{Background, Border, ContentFit, Element, Length, Shadow, Theme};
use lottus_core::ThemeMode;

use crate::tokens::{PurpleObsidianTokens, with_alpha};

const OBSIDIAN_LOTUS_DARK: &[u8] =
    include_bytes!("../../../assets/wallpapers/obsidian-lotus-dark.svg");
const OBSIDIAN_LOTUS_LIGHT: &[u8] =
    include_bytes!("../../../assets/wallpapers/obsidian-lotus-light.svg");
const NEON_PETALS_DARK: &[u8] = include_bytes!("../../../assets/wallpapers/neon-petals-dark.svg");
const NEON_PETALS_LIGHT: &[u8] = include_bytes!("../../../assets/wallpapers/neon-petals-light.svg");
const VIOLET_AURORA_DARK: &[u8] =
    include_bytes!("../../../assets/wallpapers/violet-aurora-dark.svg");
const VIOLET_AURORA_LIGHT: &[u8] =
    include_bytes!("../../../assets/wallpapers/violet-aurora-light.svg");
const CRYSTAL_LILAC_DARK: &[u8] =
    include_bytes!("../../../assets/wallpapers/crystal-lilac-dark.svg");
const CRYSTAL_LILAC_LIGHT: &[u8] =
    include_bytes!("../../../assets/wallpapers/crystal-lilac-light.svg");

/// Identifier for each official first-party `LottusOS` vector wallpaper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WallpaperId {
    /// Signature **Obsidian Lotus** blossom over Big Sur curves.
    #[default]
    ObsidianLotus,
    /// Flowing **Neon Petals** ribbons in amethyst and magenta.
    NeonPetals,
    /// Atmospheric **Violet Aurora** drapes over an obsidian horizon.
    VioletAurora,
    /// Geometric **Crystal Lilac** faceted quartz prisms.
    CrystalLilac,
}

impl WallpaperId {
    /// Ordered list of all bundled authorial wallpapers.
    pub const ALL: [Self; 4] = [
        Self::ObsidianLotus,
        Self::NeonPetals,
        Self::VioletAurora,
        Self::CrystalLilac,
    ];

    /// Zero-based index inside [`Self::ALL`].
    pub const fn index(self) -> usize {
        match self {
            Self::ObsidianLotus => 0,
            Self::NeonPetals => 1,
            Self::VioletAurora => 2,
            Self::CrystalLilac => 3,
        }
    }

    /// Returns static metadata for this wallpaper.
    pub const fn metadata(self) -> WallpaperMeta {
        match self {
            Self::ObsidianLotus => WallpaperMeta {
                id: Self::ObsidianLotus,
                name: "Obsidian Lotus",
                subtitle: "Flor de lótus sobre ondas abstratas Big Sur",
                palette_tags: ["#0F0B1A", "#9D4EDD", "#C77DFF"],
                dark_asset_path: "assets/wallpapers/obsidian-lotus-dark.svg",
                light_asset_path: "assets/wallpapers/obsidian-lotus-light.svg",
            },
            Self::NeonPetals => WallpaperMeta {
                id: Self::NeonPetals,
                name: "Neon Petals",
                subtitle: "Fitas translúcidas de alta energia em ametista e orquídea",
                palette_tags: ["#170E2E", "#FF70E0", "#9D4EDD"],
                dark_asset_path: "assets/wallpapers/neon-petals-dark.svg",
                light_asset_path: "assets/wallpapers/neon-petals-light.svg",
            },
            Self::VioletAurora => WallpaperMeta {
                id: Self::VioletAurora,
                name: "Violet Aurora",
                subtitle: "Cortinas de aurora violeta e ciano sobre horizonte suave",
                palette_tags: ["#070512", "#5CE1E6", "#C77DFF"],
                dark_asset_path: "assets/wallpapers/violet-aurora-dark.svg",
                light_asset_path: "assets/wallpapers/violet-aurora-light.svg",
            },
            Self::CrystalLilac => WallpaperMeta {
                id: Self::CrystalLilac,
                name: "Crystal Lilac",
                subtitle: "Prismas facetados de quartzo ametista e anéis de vidro",
                palette_tags: ["#191030", "#E0AAFF", "#7B2CBF"],
                dark_asset_path: "assets/wallpapers/crystal-lilac-dark.svg",
                light_asset_path: "assets/wallpapers/crystal-lilac-light.svg",
            },
        }
    }

    /// Returns the embedded SVG bytes for a specific [`ThemeMode`].
    pub const fn svg_bytes(self, mode: ThemeMode) -> &'static [u8] {
        match (self, mode) {
            (Self::ObsidianLotus, ThemeMode::Dark) => OBSIDIAN_LOTUS_DARK,
            (Self::ObsidianLotus, ThemeMode::Light) => OBSIDIAN_LOTUS_LIGHT,
            (Self::NeonPetals, ThemeMode::Dark) => NEON_PETALS_DARK,
            (Self::NeonPetals, ThemeMode::Light) => NEON_PETALS_LIGHT,
            (Self::VioletAurora, ThemeMode::Dark) => VIOLET_AURORA_DARK,
            (Self::VioletAurora, ThemeMode::Light) => VIOLET_AURORA_LIGHT,
            (Self::CrystalLilac, ThemeMode::Dark) => CRYSTAL_LILAC_DARK,
            (Self::CrystalLilac, ThemeMode::Light) => CRYSTAL_LILAC_LIGHT,
        }
    }
}

/// Descriptive metadata for a bundled `LottusOS` vector wallpaper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WallpaperMeta {
    /// Canonical wallpaper identifier.
    pub id: WallpaperId,
    /// Display title.
    pub name: &'static str,
    /// Short artistic description.
    pub subtitle: &'static str,
    /// Three signature hex color tags.
    pub palette_tags: [&'static str; 3],
    /// Repository path of the dark SVG variant.
    pub dark_asset_path: &'static str,
    /// Repository path of the light SVG variant.
    pub light_asset_path: &'static str,
}

#[derive(Debug, Clone)]
struct WallpaperHandles {
    dark: svg::Handle,
    light: svg::Handle,
}

/// Pre-loaded, zero-disk-I/O catalog of all bundled `LottusOS` 4K vector SVG wallpapers.
///
/// Reuses stable [`svg::Handle`] instances so `iced_wgpu` caches rasterized textures in VRAM
/// without re-parsing SVGs on every 165Hz frame.
#[derive(Debug, Clone)]
pub struct WallpaperCatalog {
    entries: [WallpaperHandles; 4],
}

impl WallpaperCatalog {
    /// Builds the catalog from embedded static SVG bytes without touching the filesystem.
    pub fn bundled() -> Self {
        let make = |id: WallpaperId| WallpaperHandles {
            dark: svg::Handle::from_memory(id.svg_bytes(ThemeMode::Dark)),
            light: svg::Handle::from_memory(id.svg_bytes(ThemeMode::Light)),
        };

        Self {
            entries: [
                make(WallpaperId::ObsidianLotus),
                make(WallpaperId::NeonPetals),
                make(WallpaperId::VioletAurora),
                make(WallpaperId::CrystalLilac),
            ],
        }
    }

    /// Returns a cloned (cheap `Arc`-backed) [`svg::Handle`] for `id` and `mode`.
    pub fn handle(&self, id: WallpaperId, mode: ThemeMode) -> svg::Handle {
        let entry = &self.entries[id.index()];
        match mode {
            ThemeMode::Dark => entry.dark.clone(),
            ThemeMode::Light => entry.light.clone(),
        }
    }

    /// Returns static metadata for every bundled wallpaper.
    pub fn all_metadata() -> [WallpaperMeta; 4] {
        WallpaperId::ALL.map(WallpaperId::metadata)
    }
}

impl Default for WallpaperCatalog {
    fn default() -> Self {
        Self::bundled()
    }
}

/// Renders a crisp 4K scalable SVG wallpaper behind `content` with smooth 165Hz crossfading
/// between Dark (`light_blend = 0.0`) and Light (`light_blend = 1.0`) variants.
pub fn wallpaper_backdrop<'a, Message: 'a>(
    catalog: &WallpaperCatalog,
    wallpaper: WallpaperId,
    light_blend: f32,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let blend = light_blend.clamp(0.0, 1.0);

    let bg_layer: Element<'a, Message> = if blend <= 0.001 {
        svg(catalog.handle(wallpaper, ThemeMode::Dark))
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Cover)
            .into()
    } else if blend >= 0.999 {
        svg(catalog.handle(wallpaper, ThemeMode::Light))
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Cover)
            .into()
    } else {
        let dark_svg = svg(catalog.handle(wallpaper, ThemeMode::Dark))
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Cover);
        let light_svg = svg(catalog.handle(wallpaper, ThemeMode::Light))
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Cover)
            .opacity(blend);

        stack![dark_svg, light_svg]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    // Subtle readability veil so frosted glass cards maintain crisp contrast over every art piece.
    let veil = container(iced::widget::space())
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |theme: &Theme| {
            let tokens = PurpleObsidianTokens::from_theme(theme);
            let tint = with_alpha(tokens.obsidian_deep, 0.16);
            container::Style {
                background: Some(Background::Color(tint)),
                border: Border::default(),
                shadow: Shadow::default(),
                text_color: None,
                snap: true,
            }
        });

    stack![bg_layer, veil, content.into()]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Renders a crisp scalable preview thumbnail of a bundled wallpaper for live pickers.
pub fn wallpaper_preview<'a, Message: 'a>(
    catalog: &WallpaperCatalog,
    wallpaper: WallpaperId,
    mode: ThemeMode,
    height: f32,
) -> Element<'a, Message> {
    svg(catalog.handle(wallpaper, mode))
        .width(Length::Fill)
        .height(Length::Fixed(height))
        .content_fit(ContentFit::Cover)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_four_wallpapers_contain_valid_4k_svg_headers_for_dark_and_light() {
        let metas = WallpaperCatalog::all_metadata();
        assert_eq!(metas.len(), 4);

        for meta in metas {
            for mode in [ThemeMode::Dark, ThemeMode::Light] {
                let bytes = meta.id.svg_bytes(mode);
                let text = std::str::from_utf8(bytes).expect("SVG asset must be valid UTF-8");
                assert!(text.contains("<svg"), "{} missing <svg tag", meta.name);
                assert!(
                    text.contains("viewBox=\"0 0 3840 2160\""),
                    "{} ({mode:?}) must target 4K 16:9 viewBox",
                    meta.name
                );
                assert!(text.contains("</svg>"), "{} missing closing tag", meta.name);
            }
        }
    }

    #[test]
    fn catalog_builds_handles_for_every_wallpaper_variant() {
        let catalog = WallpaperCatalog::bundled();
        for id in WallpaperId::ALL {
            let _dark = catalog.handle(id, ThemeMode::Dark);
            let _light = catalog.handle(id, ThemeMode::Light);
        }
    }
}
