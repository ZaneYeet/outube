use gpui_kit::{
    App,
    component::{Theme, ThemeMode},
    rgb,
};

/// Obsidian Studio palette tokens: crisp tonal elevation with subtle hairline
/// borders, primary orange accent, and secondary red accent.
pub mod palette {
    use gpui_kit::{Hsla, rgb};

    /// Deep obsidian window canvas `#050507`.
    pub fn bg() -> Hsla {
        rgb(0x050507).into()
    }

    /// Elevated card / panel surface `#0B0B0F`.
    pub fn surface_elevated() -> Hsla {
        rgb(0x0B0B0F).into()
    }

    /// Subtle `#121218` hover/active surface lift.
    pub fn surface_hover() -> Hsla {
        rgb(0x121218).into()
    }

    /// Recessed `#0F0F15` surface for inputs/metric strips.
    pub fn surface_input() -> Hsla {
        rgb(0x0F0F15).into()
    }

    /// Crisp `1px` hairline divider `#1E1E26`.
    pub fn hairline() -> Hsla {
        rgb(0x1E1E26).into()
    }

    /// Primary text `#F4F4F5`.
    pub fn text_primary() -> Hsla {
        rgb(0xF4F4F5).into()
    }

    /// Secondary text `#A1A1AA`.
    pub fn text_secondary() -> Hsla {
        rgb(0xA1A1AA).into()
    }

    /// Muted text `#71717A`.
    pub fn text_muted() -> Hsla {
        rgb(0x71717A).into()
    }

    /// Primary vibrant orange accent `#F97316` for high-signal outliers (`>= 3.0x`)
    /// and active indicators.
    pub fn emerald() -> Hsla {
        rgb(0xF97316).into()
    }

    /// Translucent orange pill tint for outlier badges.
    pub fn emerald_subtle() -> Hsla {
        Hsla {
            a: 0.16,
            ..emerald()
        }
    }

    /// Secondary red accent `#EF4444` for extreme outliers (`>= 10.0x`), alerts, and secondary highlights.
    pub fn red() -> Hsla {
        rgb(0xEF4444).into()
    }

    /// Translucent red glass backdrop for extreme outlier badges over thumbnails.
    pub fn glass_red() -> Hsla {
        Hsla {
            a: 0.86,
            ..rgb(0x3B0A0A).into()
        }
    }

    /// Subtle red border for extreme outlier badges.
    pub fn red_border() -> Hsla {
        Hsla {
            a: 0.48,
            ..red()
        }
    }

    /// Translucent smoked-glass backdrop for badges floating over thumbnails.
    pub fn glass_overlay() -> Hsla {
        Hsla {
            a: 0.78,
            ..rgb(0x050507).into()
        }
    }

    /// Translucent dark-orange glass backdrop for high-signal outlier badges over thumbnails.
    pub fn glass_emerald() -> Hsla {
        Hsla {
            a: 0.86,
            ..rgb(0x331405).into()
        }
    }

    /// Subtle orange border for high-signal outlier badges.
    pub fn emerald_border() -> Hsla {
        Hsla {
            a: 0.44,
            ..emerald()
        }
    }

    /// Neutral hairline pill tint for standard (`< 3.0x`) scores.
    #[allow(dead_code)]
    pub fn neutral_badge_bg() -> Hsla {
        rgb(0x14141B).into()
    }

    // -----------------------------------------------------------------------
    // Layered Dark Frosted-Glass Tokens (used by Filters dialog & sidebar)
    // -----------------------------------------------------------------------

    /// Full-window translucent scrim behind floating glass dialogs.
    pub fn glass_scrim() -> Hsla {
        Hsla {
            a: 0.66,
            ..rgb(0x04050A).into()
        }
    }

    /// Subtle cool-tinted outer edge bloom / refraction aura.
    pub fn glass_aura() -> Hsla {
        Hsla {
            a: 0.08,
            ..rgb(0x9EC5FF).into()
        }
    }

    /// Translucent smoked-obsidian body for floating glass shells.
    pub fn glass_shell() -> Hsla {
        Hsla {
            a: 0.90,
            ..rgb(0x0C0E16).into()
        }
    }

    /// Deeper recessed inner glass well (nested cards inside glass panels).
    pub fn glass_well() -> Hsla {
        Hsla {
            a: 0.78,
            ..rgb(0x07080E).into()
        }
    }

    /// Subtle crisp white inner rim border for glass edges.
    pub fn glass_rim() -> Hsla {
        Hsla {
            a: 0.10,
            ..rgb(0xFFFFFF).into()
        }
    }

    /// Brighter specular white outer rim for the top/front edge of glass.
    pub fn glass_rim_strong() -> Hsla {
        Hsla {
            a: 0.18,
            ..rgb(0xFFFFFF).into()
        }
    }

    /// Thin top specular sheen line across floating glass panels.
    pub fn glass_specular() -> Hsla {
        Hsla {
            a: 0.24,
            ..rgb(0xDDEBFF).into()
        }
    }
}

/// Apply the pure AMOLED Black theme to GPUI Kit's global theme.
pub fn apply_amoled_theme(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.mode = ThemeMode::Dark;
        theme.radius = gpui_kit::px(10.0);
        theme.font_size = gpui_kit::px(16.0);
        theme.mono_font_family = "Cascadia Mono".into();

        let colors = &mut theme.colors;
        colors.background = palette::bg();
        colors.foreground = palette::text_primary();
        colors.border = palette::hairline();
        colors.input = palette::hairline();
        colors.ring = palette::emerald();
        colors.muted = palette::surface_hover();
        colors.muted_foreground = palette::text_secondary();
        colors.accent = palette::surface_hover();
        colors.accent_foreground = palette::text_primary();
        colors.secondary = palette::surface_input();
        colors.secondary_foreground = palette::text_primary();
        colors.primary = palette::emerald();
        colors.primary_foreground = palette::bg();
        colors.popover = rgb(0x09090B).into();
        colors.popover_foreground = palette::text_primary();
        colors.sidebar = palette::bg();
        colors.sidebar_foreground = palette::text_primary();
        colors.sidebar_border = palette::hairline();
        colors.sidebar_accent = palette::surface_hover();
        colors.sidebar_accent_foreground = palette::text_primary();
        colors.list = palette::bg();
        colors.list_hover = palette::surface_hover();
        colors.list_active = palette::surface_hover();
        colors.list_active_border = palette::hairline();
        colors.table = palette::bg();
        colors.table_head = palette::bg();
        colors.table_head_foreground = palette::text_muted();
        colors.table_hover = palette::surface_hover();
        colors.table_active = palette::surface_hover();
        colors.table_active_border = palette::hairline();
        colors.table_row_border = palette::hairline();
        colors.button = palette::surface_input();
        colors.button_hover = rgb(0x18181B).into();
        colors.button_active = rgb(0x1F1F23).into();
        colors.button_foreground = palette::text_primary();
        colors.button_primary = palette::emerald();
        colors.button_primary_hover = rgb(0xFB923C).into();
        colors.button_primary_active = rgb(0xEA580C).into();
        colors.button_primary_foreground = palette::bg();
        colors.success = palette::emerald();
        colors.success_foreground = palette::bg();
        colors.info = palette::text_secondary();
        colors.warning = palette::emerald();
        colors.danger = palette::red();
    });
}
