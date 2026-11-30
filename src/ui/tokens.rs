//! Design tokens — every spacing, padding, font, radius, and icon size in the
//! UI resolves to a value here. Scales are 4-px grid, all even, no fonts
//! below 12 pt.
//!
//! Pick by semantic name, not raw value. If a new use site doesn't fit any
//! existing token, add a token rather than inlining a number.

use bevy_egui::egui::Vec2;
use bevy_egui::egui::epaint::Shadow;

/// Font sizes (proportional + monospace). `BODY` doubles as the mono size so
/// hex strings and stat values match adjacent body text.
pub mod font {
    /// Inspector section labels — title-cased, SemiBold family.
    pub const SECTION: f32 = 12.0;
    pub const SMALL: f32 = 12.0;
    pub const BODY: f32 = 14.0;
    pub const HEADING: f32 = 16.0;
}

/// Corner radii. `u8` to feed `egui::CornerRadius::same(...)` directly.
///
/// Nesting rule: a child's radius should equal `parent - inner_padding`. The
/// floating pill uses `PILL = 18` with `pad::DEFAULT.x = 12`, so children
/// nested inside the pill use `INSIDE_PILL = MD = 8` instead of `SM = 6` to
/// avoid the "punch hole" look where sub-corners read as stamped out.
pub mod radius {
    pub const XXS: u8 = 2; // half-size switcher preview swatches
    pub const XS: u8 = 4; // small inner bits (swatch corners)
    pub const SM: u8 = 6; // standalone buttons, command palette rows
    pub const MD: u8 = 8; // menus, popups, hero swatch, INSIDE_PILL
    pub const LG: u8 = 12; // modal windows
    pub const PILL: u8 = 18; // floating pill menu, tool island
    /// Radius for children nested directly inside a floating pill surface.
    /// Pinned to `MD` so a tool button corner reads concentric with its pill
    /// parent instead of carving a smaller square out of it.
    pub const INSIDE_PILL: u8 = MD;
}

/// Elevation tiers. Pick by intent, not by raw blur/offset. Larger tier =
/// surface further off the canvas.
///
/// - `mid` — floating pill menu, tool island, dropdown popups
/// - `high` — modal windows, command palette, toast stack
pub mod shadow {
    use super::Shadow;
    use bevy_egui::egui::Color32;

    pub fn mid() -> Shadow {
        Shadow {
            offset: [0, 4],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(60),
        }
    }
    pub fn high() -> Shadow {
        Shadow {
            offset: [0, 12],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(120),
        }
    }
}

/// Scalar gaps for `ui.add_space(...)`. Even values; `XS`/`SM`/`MD`/`LG` sit
/// on the 4-px grid, `XXS`/`SX` are reserved for tight in-section breaks.
pub mod space {
    pub const XXS: f32 = 2.0; // micro-break between adjacent rows (visibility checkboxes, tool rail)
    pub const XS: f32 = 4.0;
    pub const SX: f32 = 6.0; // between XS and SM — palette toolbar header gap, action-button cluster
    pub const SM: f32 = 8.0;
    /// Wider-than-`SM` separator used between footer command groups
    /// ("navigate", "run", "close") in the command palette.
    pub const FOOTER_GROUP: f32 = 10.0;
    pub const MD: f32 = 12.0;
    /// Left text inset for field-like controls (select dropdown trigger, palette
    /// switcher group headers). Off the 4-px grid by intent, like `FOOTER_GROUP`.
    pub const FIELD_PAD_X: f32 = 10.0;
    pub const LG: f32 = 16.0;
    /// Margin between canvas edge and a floating UI element (pill menu, tool
    /// island, toasts).
    pub const FLOAT_GAP: f32 = 16.0;
    pub const POPOVER_TOP: f32 = 60.0; // search popovers' offset below the window top
    pub const PANEL_INSET: f32 = 12.0; // inspector content inset from the panel edges
}

/// `item_spacing` Vec2s. Used inside `ui.scope` blocks that need to override
/// the global `style.spacing.item_spacing`.
pub mod gap {
    use super::Vec2;
    pub const NONE: Vec2 = Vec2::new(0.0, 0.0);
    pub const TIGHT: Vec2 = Vec2::new(4.0, 4.0); // swatch grid
    pub const DEFAULT: Vec2 = Vec2::new(8.0, 8.0); // matches global default
}

/// `button_padding` Vec2s. `DEFAULT` matches the global style; the others are
/// scoped overrides for buttons that need a different inner padding.
pub mod pad {
    use super::Vec2;
    pub const NONE: Vec2 = Vec2::new(0.0, 0.0); // icon-only buttons
    pub const SEGMENT: Vec2 = Vec2::new(12.0, 4.0); // segmented control segment
    pub const MENU: Vec2 = Vec2::new(8.0, 8.0); // popover menu items (… palette actions)
    pub const DEFAULT: Vec2 = Vec2::new(12.0, 8.0); // global default
    pub const DIALOG: Vec2 = Vec2::new(12.0, 4.0); // modal action buttons: chip height, body text
    pub const MODAL: Vec2 = Vec2::new(20.0, 16.0); // modal window / new-project inner margin
    pub const SEARCH: Vec2 = Vec2::new(14.0, 12.0); // command palette + switcher search frame
    pub const TOAST: Vec2 = Vec2::new(14.0, 10.0); // toast card inner margin
    pub const COACHMARK: Vec2 = Vec2::new(16.0, 12.0); // onboarding card body
}

/// Icon `fit_to_exact_size` values. Square — width == height. 4-px grid.
pub mod icon {
    use super::Vec2;
    pub const XS: f32 = 12.0; // command-palette footer key-chips
    pub const SM: f32 = 14.0; // wide-action icon
    pub const MD: f32 = 16.0; // top-bar, dialog icons
    pub const LG: f32 = 20.0; // left tool rail
    pub const HERO: f32 = 64.0; // onboarding coachmark hero

    pub const fn xs_square() -> Vec2 {
        Vec2::new(XS, XS)
    }
    pub const fn sm_square() -> Vec2 {
        Vec2::new(SM, SM)
    }
    pub const fn md_square() -> Vec2 {
        Vec2::new(MD, MD)
    }
    pub const fn lg_square() -> Vec2 {
        Vec2::new(LG, LG)
    }
    pub const fn hero_square() -> Vec2 {
        Vec2::new(HERO, HERO)
    }
}

/// Swatch sizes for the inspector. 4-px grid.
pub mod swatch {
    use super::Vec2;
    pub const RECENT: Vec2 = Vec2::new(24.0, 24.0);
    pub const PALETTE: Vec2 = Vec2::new(24.0, 24.0);
    pub const PREVIEW: Vec2 = Vec2::new(24.0, 24.0); // standalone editable color swatches (canvas/shot bg)
    pub const PREVIEW_SM: Vec2 = Vec2::new(12.0, 12.0); // switcher row preview swatches — square
    pub const TOOL: Vec2 = Vec2::new(28.0, 28.0); // shape picker option cell
    pub const WELL: Vec2 = Vec2::new(32.0, 32.0); // inspector foreground colour well
}

/// Stroke widths. Hairline borders, accent rings, etc.
pub mod stroke {
    pub const HAIR: f32 = 0.5; // panel edges, swatch outlines, dividers
    pub const NORMAL: f32 = 1.0; // widget borders inside egui Visuals
    pub const ACCENT: f32 = 2.0; // selected swatch ring
}

/// Fixed widget sizes (Vec2 or scalar). 4-px grid, even.
pub mod size {
    use super::Vec2;
    pub const RULE_HEIGHT: f32 = 20.0; // vertical_rule
    pub const TOOL_BUTTON: Vec2 = Vec2::new(40.0, 40.0); // tool_button square
    pub const ICON_BUTTON: Vec2 = Vec2::new(28.0, 26.0); // icon_only_button min
    pub const ACTION_ROW_HEIGHT: f32 = 26.0; // default interact height, select_dropdown rows
    pub const DROPDOWN_HEIGHT: f32 = 28.0; // select_dropdown trigger
    pub const PREFS_LABEL: Vec2 = Vec2::new(88.0, 20.0);
    pub const CHECKBOX: f32 = 16.0; // checkbox square
    pub const SLIDER_RAIL: f32 = 4.0; // slider track thickness
    pub const SLIDER_KNOB: f32 = 16.0; // slider knob diameter
    pub const CMD_PALETTE_ROW: f32 = 30.0;
    pub const CMD_PALETTE_HEADER_ROW: f32 = 24.0; // palette switcher group header
    pub const COLOR_AREA: f32 = 220.0; // picker saturation/brightness square
    pub const PICKER_HANDLE: f32 = 12.0; // picker S×V handle diameter
    pub const COACHMARK_CLOSE: f32 = 28.0; // onboarding close button diameter
    pub const PAGE_DOT: f32 = 6.0; // onboarding pagination dot diameter
}

/// Container widths. Modals, panels, menus.
pub mod width {
    #[cfg_attr(target_os = "macos", allow(dead_code))] // native muda menu on mac
    pub const TOP_BAR_MENU: f32 = 180.0; // Import / Export submenus
    pub const SIDE_PANEL: f32 = 244.0; // left inspector
    pub const SIDE_PANEL_MAX: f32 = 468.0; // left inspector drag-resize ceiling
    pub const MODAL_PREFS: f32 = 468.0;
    pub const PREFS_DROPDOWN: f32 = 200.0;
    /// Three-button confirm modals (unsaved changes, discard palette edits),
    /// wide enough for all three actions on one row.
    pub const MODAL_CONFIRM: f32 = 304.0;
    pub const MODAL_ABOUT: f32 = 280.0;
    pub const MODAL_PLUGIN_PARAMS: f32 = 320.0;
    pub const MODAL_SHORTCUTS: f32 = 400.0;
    /// Export-Shot tweak panel — the preview sits left, the knob column right,
    /// so the modal stays short enough to fit the app window.
    pub const MODAL_SHOT: f32 = 720.0;
    /// Long edge of the live shot preview (left half of `MODAL_SHOT`).
    pub const SHOT_PREVIEW: f32 = 400.0;
    /// Width of the art-direction knob column (right half of `MODAL_SHOT`).
    pub const SHOT_CONTROLS: f32 = 300.0;
    pub const COMMAND_PALETTE: f32 = 520.0;
    pub const CATEGORY_CHIP: f32 = 56.0; // command palette category column
    pub const TOOLTIP: f32 = 240.0;
    pub const SLIDER: f32 = 160.0;
    pub const SLIDER_VALUE: f32 = 48.0; // slider readout column
    pub const FIELD_MIN: f32 = 40.0; // narrowest text field (picker channels)
    pub const RENAME_FIELD_MIN: f32 = 60.0;
    pub const TOAST: f32 = 360.0;
    pub const COACHMARK: f32 = 256.0;
}

/// Animation durations (seconds). Not on the px grid — these are time, not space.
pub mod motion {
    /// Swatch slide when reordering the palette by drag. Short enough to feel
    /// responsive, long enough that the reflow reads as motion not a jump.
    pub const SWATCH_REFLOW: f32 = 0.12;
}

/// Opacity (0–255) for overlays, washes and preview geometry. Not on the px
/// grid. 3D overlays take the 0–1 form via `unit`.
pub mod alpha {
    pub const SHEEN: u8 = 14; // white highlight over the onboarding hero band
    pub const VIGNETTE_LIGHT: u8 = 14;
    pub const VIGNETTE_DARK: u8 = 28;
    pub const STATUS_TINT: u8 = 36; // toast status color blended into the panel
    pub const ACCENT_WASH: u8 = 46; // selected tool fill: accent blended into the panel
    pub const ACCENT_HOVER: u8 = 36; // hovered accent button: text blended into the accent
    pub const OVERLAY_BUTTON: u8 = 56; // dark disc behind a button on an image
    pub const OVERLAY_BUTTON_HOVER: u8 = 96;
    pub const DRAG_SHADOW: u8 = 70; // drop shadow under a dragged swatch
    pub const SCRIM: u8 = 96; // full-window dim behind a modal
    pub const GHOST: u8 = 115; // brush and shape preview voxels
    pub const PREVIEW_OUTLINE: u8 = 140; // tool preview outline (theme text)
    pub const MIRROR_PLANE: u8 = 153;

    pub fn unit(a: u8) -> f32 {
        a as f32 / 255.0
    }
}

/// Container heights / max-heights.
pub mod height {
    pub const COMMAND_PALETTE_MAX: f32 = 318.0;
    pub const MODAL_SHORTCUTS_MAX: f32 = 480.0;
    /// Reserved vertical space at the top of the macOS window for the
    /// transparent titlebar + traffic-light buttons when
    /// `fullsize_content_view` is enabled.
    pub const MAC_TITLEBAR_GUTTER: f32 = 28.0;
    /// Hero illustration band at the top of the onboarding coachmark card.
    pub const COACHMARK_HERO: f32 = 140.0;
    pub const COACHMARK_BODY_EST: f32 = 140.0; // card body height used to place it before layout
    pub const HUE_BAR: f32 = 16.0;
    pub const SECTION_HEADER: f32 = super::font::SECTION + super::space::SX;
}

#[cfg(test)]
mod tests {
    // Token invariants compare `const` values, so each `assert!` folds to a
    // compile-time constant — exactly what these guard tests exist to lock.
    #![allow(clippy::assertions_on_constants)]
    use super::*;

    #[test]
    fn all_fonts_at_least_12() {
        assert!(font::SECTION >= 12.0);
        assert!(font::SMALL >= 12.0);
        assert!(font::BODY >= 12.0);
        assert!(font::HEADING >= 12.0);
    }

    #[test]
    fn shadow_tiers_strictly_increase_in_depth() {
        let mid = shadow::mid();
        let high = shadow::high();
        assert!(mid.blur < high.blur);
        assert!(mid.offset[1] < high.offset[1]);
        // Alpha increases with depth so the further surface reads as more lifted.
        assert!(mid.color.a() < high.color.a());
    }

    #[test]
    fn inside_pill_radius_aligns_with_pill_padding() {
        // PILL outer (18) minus pad::DEFAULT.x (12) = 6, but rounding to the
        // token grid lands on MD (8) so children read concentric rather than
        // pinched. The invariant we lock is "INSIDE_PILL >= SM" — never smaller
        // than the standalone button radius.
        assert!(radius::INSIDE_PILL >= radius::SM);
        assert!(radius::INSIDE_PILL < radius::PILL);
    }

    #[test]
    fn all_radii_even() {
        for r in [
            radius::XXS,
            radius::XS,
            radius::SM,
            radius::MD,
            radius::LG,
            radius::PILL,
        ] {
            assert_eq!(r % 2, 0, "radius {r} is odd");
        }
    }

    #[test]
    fn fonts_even() {
        for v in [font::SECTION, font::SMALL, font::BODY, font::HEADING] {
            assert_eq!(v as u32 % 2, 0, "font {v} is odd");
        }
    }

    #[test]
    fn radii_strictly_increasing() {
        assert!(radius::XS < radius::SM);
        assert!(radius::SM < radius::MD);
        assert!(radius::MD < radius::LG);
        assert!(radius::LG < radius::PILL);
    }

    #[test]
    fn space_scalars_strictly_increasing() {
        assert!(space::XXS < space::XS);
        assert!(space::XS < space::SX);
        assert!(space::SX < space::SM);
        assert!(space::SM < space::FOOTER_GROUP);
        assert!(space::FOOTER_GROUP < space::MD);
        assert!(space::MD < space::LG);
        assert!(space::LG <= space::FLOAT_GAP);
    }

    macro_rules! named {
        ($($t:expr),* $(,)?) => { [$((stringify!($t), $t as f32)),*] };
    }

    fn layout_scalars() -> Vec<(&'static str, f32)> {
        let vecs = [
            ("gap::TIGHT", gap::TIGHT),
            ("gap::DEFAULT", gap::DEFAULT),
            ("pad::SEGMENT", pad::SEGMENT),
            ("pad::MENU", pad::MENU),
            ("pad::DEFAULT", pad::DEFAULT),
            ("pad::DIALOG", pad::DIALOG),
            ("pad::MODAL", pad::MODAL),
            ("pad::SEARCH", pad::SEARCH),
            ("pad::TOAST", pad::TOAST),
            ("pad::COACHMARK", pad::COACHMARK),
            ("swatch::RECENT", swatch::RECENT),
            ("swatch::WELL", swatch::WELL),
            ("swatch::PALETTE", swatch::PALETTE),
            ("swatch::PREVIEW", swatch::PREVIEW),
            ("swatch::PREVIEW_SM", swatch::PREVIEW_SM),
            ("swatch::TOOL", swatch::TOOL),
            ("size::TOOL_BUTTON", size::TOOL_BUTTON),
            ("size::ICON_BUTTON", size::ICON_BUTTON),
            ("size::PREFS_LABEL", size::PREFS_LABEL),
        ];
        let mut out: Vec<(&'static str, f32)> = named![
            space::XXS,
            space::XS,
            space::SX,
            space::SM,
            space::FOOTER_GROUP,
            space::MD,
            space::FIELD_PAD_X,
            space::LG,
            space::FLOAT_GAP,
            space::POPOVER_TOP,
            space::PANEL_INSET,
            icon::XS,
            icon::SM,
            icon::MD,
            icon::LG,
            icon::HERO,
            size::RULE_HEIGHT,
            size::ACTION_ROW_HEIGHT,
            size::DROPDOWN_HEIGHT,
            size::CMD_PALETTE_ROW,
            size::CMD_PALETTE_HEADER_ROW,
            size::COLOR_AREA,
            size::PICKER_HANDLE,
            size::COACHMARK_CLOSE,
            size::PAGE_DOT,
            size::CHECKBOX,
            size::SLIDER_RAIL,
            size::SLIDER_KNOB,
            width::TOP_BAR_MENU,
            width::SIDE_PANEL,
            width::SIDE_PANEL_MAX,
            width::MODAL_PREFS,
            width::PREFS_DROPDOWN,
            width::MODAL_CONFIRM,
            width::MODAL_ABOUT,
            width::MODAL_PLUGIN_PARAMS,
            width::MODAL_SHORTCUTS,
            width::MODAL_SHOT,
            width::SHOT_PREVIEW,
            width::SHOT_CONTROLS,
            width::COMMAND_PALETTE,
            width::CATEGORY_CHIP,
            width::TOOLTIP,
            width::SLIDER,
            width::SLIDER_VALUE,
            width::FIELD_MIN,
            width::RENAME_FIELD_MIN,
            width::TOAST,
            width::COACHMARK,
            height::COMMAND_PALETTE_MAX,
            height::MODAL_SHORTCUTS_MAX,
            height::MAC_TITLEBAR_GUTTER,
            height::COACHMARK_HERO,
            height::COACHMARK_BODY_EST,
            height::HUE_BAR,
            height::SECTION_HEADER,
        ]
        .to_vec();
        for (name, v) in vecs {
            out.push((name, v.x));
            out.push((name, v.y));
        }
        out
    }

    /// Layout tokens off the 4-px grid. Each is tuned by eye; adding one
    /// here should be a deliberate choice, not a way to silence the test.
    const OFF_GRID: &[&str] = &[
        "space::XXS",
        "space::SX",
        "space::FOOTER_GROUP",
        "space::FIELD_PAD_X",
        "icon::SM",
        "pad::SEARCH",
        "pad::TOAST",
        "size::ICON_BUTTON",
        "size::ACTION_ROW_HEIGHT",
        "size::CMD_PALETTE_ROW",
        "size::PAGE_DOT",
        "height::COMMAND_PALETTE_MAX",
        "height::SECTION_HEADER",
    ];

    #[test]
    fn layout_tokens_sit_on_the_4px_grid() {
        for (name, v) in layout_scalars() {
            assert_eq!(v.fract(), 0.0, "{name} = {v} is fractional");
            assert_eq!(v as u32 % 2, 0, "{name} = {v} is odd");
            if !OFF_GRID.contains(&name) {
                assert_eq!(v as u32 % 4, 0, "{name} = {v} is off the 4-px grid");
            }
        }
    }

    #[test]
    fn off_grid_list_has_no_stale_entries() {
        let scalars = layout_scalars();
        for name in OFF_GRID {
            assert!(
                scalars
                    .iter()
                    .any(|(n, v)| n == name && !(*v as u32).is_multiple_of(4)),
                "{name} is on the grid now; drop it from OFF_GRID"
            );
        }
    }

    #[test]
    fn strokes_strictly_increase() {
        assert!(stroke::HAIR > 0.0);
        assert!(stroke::HAIR < stroke::NORMAL);
        assert!(stroke::NORMAL < stroke::ACCENT);
    }

    #[test]
    fn hover_and_dark_alphas_are_stronger() {
        assert!(alpha::OVERLAY_BUTTON < alpha::OVERLAY_BUTTON_HOVER);
        assert!(alpha::VIGNETTE_LIGHT < alpha::VIGNETTE_DARK);
        assert_eq!(alpha::unit(255), 1.0);
        assert_eq!(alpha::unit(0), 0.0);
    }
}
