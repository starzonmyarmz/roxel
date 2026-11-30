use bevy::prelude::*;
use bevy::winit::WINIT_WINDOWS;
use bevy_egui::egui;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::SystemTime;

use roxel::color_space::ColorSpace;
use roxel::shapes::ShapePrimitive;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Resource, Clone, Copy)]
pub struct Theme {
    pub bg: egui::Color32,
    pub panel: egui::Color32,
    pub surface: egui::Color32,
    pub surface_hover: egui::Color32,
    pub accent: egui::Color32,
    pub accent_dim: egui::Color32,
    /// Text and icons drawn on an `accent` fill (selected chips, primary
    /// buttons, the selected shape option). Holds WCAG AA (4.5:1) against
    /// `accent` in both modes.
    pub on_accent: egui::Color32,
    pub text: egui::Color32,
    /// Brighter than `text_dim`, dimmer than `text`. Used for chevrons and
    /// secondary glyphs that need to read clearly without competing with
    /// primary text. Dark mode needs the lift since `text_dim` sinks into
    /// the panel; light mode keeps it just below `text`.
    pub text_muted: egui::Color32,
    pub text_dim: egui::Color32,
    pub border: egui::Color32,
    pub faint: egui::Color32,
    /// Semantic status colors for toasts (and any future status chrome). Tuned
    /// per mode: dark uses lifted, slightly desaturated hues that read on the
    /// near-black panel; light uses deeper, more saturated hues so they hold
    /// contrast against white.
    pub success: egui::Color32,
    pub error: egui::Color32,
    pub info: egui::Color32,
    pub mode: ThemeMode,
}

impl Theme {
    pub const fn dark() -> Self {
        // Neutral greys for the panel surfaces so the voxel canvas (and the
        // brand-coloured tool accents) read against a quiet background. The
        // accent is the Roxel logo's warm orange-red (#E9603C in
        // `assets/icons/roxel.svg`), lifted slightly for dark backgrounds.
        // accent_dim is a deeper rust used for selection ranges.
        Self {
            bg: egui::Color32::from_rgb(0x14, 0x14, 0x16),
            panel: egui::Color32::from_rgb(0x1A, 0x1B, 0x1E),
            surface: egui::Color32::from_rgb(0x26, 0x27, 0x2B),
            surface_hover: egui::Color32::from_rgb(0x3A, 0x3B, 0x42),
            accent: egui::Color32::from_rgb(0xF4, 0x7A, 0x5C),
            accent_dim: egui::Color32::from_rgb(0x7A, 0x35, 0x25),
            on_accent: egui::Color32::from_rgb(0x14, 0x14, 0x16),
            text: egui::Color32::from_rgb(220, 225, 235),
            text_muted: egui::Color32::from_rgb(210, 216, 228),
            text_dim: egui::Color32::from_rgb(150, 158, 172),
            border: egui::Color32::from_rgb(0x2C, 0x2D, 0x32),
            faint: egui::Color32::from_rgb(0x1F, 0x20, 0x23),
            success: egui::Color32::from_rgb(0x4C, 0xAF, 0x66),
            error: egui::Color32::from_rgb(0xDC, 0x5A, 0x5A),
            info: egui::Color32::from_rgb(0x48, 0x82, 0xC8),
            mode: ThemeMode::Dark,
        }
    }
    pub const fn light() -> Self {
        // Light mode uses a deeper rust for legibility against the white panel
        // — same brand hue, lower lightness so contrast holds.
        Self {
            bg: egui::Color32::from_rgb(252, 252, 253),
            panel: egui::Color32::from_rgb(255, 255, 255),
            surface: egui::Color32::from_rgb(240, 242, 246),
            surface_hover: egui::Color32::from_rgb(228, 232, 240),
            accent: egui::Color32::from_rgb(0xC8, 0x48, 0x24),
            accent_dim: egui::Color32::from_rgb(0xF8, 0xD5, 0xC9),
            on_accent: egui::Color32::from_rgb(255, 255, 255),
            text: egui::Color32::from_rgb(32, 36, 44),
            text_muted: egui::Color32::from_rgb(80, 90, 105),
            text_dim: egui::Color32::from_rgb(98, 108, 122),
            border: egui::Color32::from_rgb(210, 215, 225),
            faint: egui::Color32::from_rgb(248, 249, 251),
            success: egui::Color32::from_rgb(0x2E, 0x8E, 0x4E),
            error: egui::Color32::from_rgb(0xC8, 0x40, 0x3A),
            info: egui::Color32::from_rgb(0x33, 0x6F, 0xC0),
            mode: ThemeMode::Light,
        }
    }

    /// Hovered fill for an accent button: the accent pulled toward `text`, so
    /// it brightens in Dark and deepens in Light.
    pub fn accent_hover(&self) -> egui::Color32 {
        mix(
            self.text,
            self.accent,
            crate::ui::tokens::alpha::ACCENT_HOVER,
        )
    }

    /// The raised selected segment of a segmented control: the panel in Light
    /// (white on a grey track), `surface_hover` in Dark, where the panel is
    /// darker than the track.
    pub fn segment_fill(&self) -> egui::Color32 {
        match self.mode {
            ThemeMode::Light => self.panel,
            ThemeMode::Dark => self.surface_hover,
        }
    }

    /// Neutral hover fill for transparent-resting buttons (tool rail, icon-only
    /// buttons, shape-picker options): a 3:1 blend of `bg` toward
    /// `surface_hover`. Single source so every transparent button hovers to the
    /// exact same grey instead of three hand-inlined copies drifting apart.
    pub fn hover_fill(&self) -> egui::Color32 {
        let blend = |a: u8, b: u8| (((a as u16) * 3 + b as u16) / 4) as u8;
        egui::Color32::from_rgb(
            blend(self.bg.r(), self.surface_hover.r()),
            blend(self.bg.g(), self.surface_hover.g()),
            blend(self.bg.b(), self.surface_hover.b()),
        )
    }
}

/// The opaque `Color32` for the first three bytes of a stored sRGB color
/// (`[u8; 3]` or a `Color8`, whose alpha is ignored).
pub fn rgb32(c: &[u8]) -> egui::Color32 {
    egui::Color32::from_rgb(c[0], c[1], c[2])
}

/// Opaque blend of `fg` over `bg` at `alpha` (0–255). Tints and washes use
/// this instead of a translucent fill, which greys out over dark panels.
pub fn mix(fg: egui::Color32, bg: egui::Color32, alpha: u8) -> egui::Color32 {
    let a = alpha as u16;
    let inv = 255 - a;
    let blend = |f: u8, b: u8| (((f as u16) * a + (b as u16) * inv + 127) / 255) as u8;
    egui::Color32::from_rgb(
        blend(fg.r(), bg.r()),
        blend(fg.g(), bg.g()),
        blend(fg.b(), bg.b()),
    )
}

/// X/Y/Z axis colors shared by every 3D overlay: orientation cube, origin
/// triad, mirror planes. `_DIM` marks the negative direction on the cube.
pub const AXIS_X: Color = Color::srgb(0.92, 0.30, 0.34);
pub const AXIS_X_DIM: Color = Color::srgb(0.55, 0.22, 0.24);
pub const AXIS_Y: Color = Color::srgb(0.40, 0.84, 0.42);
pub const AXIS_Y_DIM: Color = Color::srgb(0.25, 0.50, 0.27);
pub const AXIS_Z: Color = Color::srgb(0.36, 0.58, 1.00);
pub const AXIS_Z_DIM: Color = Color::srgb(0.22, 0.36, 0.62);

impl Default for Theme {
    fn default() -> Self {
        Theme::dark()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_panel_is_neutral_grey() {
        // R/G/B within 4/255 = effectively neutral. Hardcoding the exact hex
        // here would lock the palette; the property worth guarding is "no
        // chroma in the panel surface" so voxel hues stay true and the brand
        // accent reads against a neutral background.
        let p = Theme::dark().panel;
        let max = p.r().max(p.g()).max(p.b());
        let min = p.r().min(p.g()).min(p.b());
        assert!(
            max - min <= 4,
            "dark panel not neutral: r={} g={} b={}",
            p.r(),
            p.g(),
            p.b()
        );
    }

    #[test]
    fn dark_and_light_carry_correct_mode() {
        assert_eq!(Theme::dark().mode, ThemeMode::Dark);
        assert_eq!(Theme::light().mode, ThemeMode::Light);
    }

    #[test]
    fn text_muted_sits_between_text_and_text_dim() {
        // text_muted is the chevron + section-label color. It must read
        // brighter than text_dim (so chevrons stop sinking into the panel) and
        // dimmer than text (so it doesn't compete with primary copy). Use the
        // perceived-luminance proxy max(r,g,b) since channels stay near-grey.
        for t in [Theme::dark(), Theme::light()] {
            let lum = |c: egui::Color32| c.r().max(c.g()).max(c.b());
            match t.mode {
                ThemeMode::Dark => {
                    assert!(lum(t.text_muted) > lum(t.text_dim));
                    assert!(lum(t.text_muted) < lum(t.text));
                }
                ThemeMode::Light => {
                    // Light mode is inverted: dimmer = higher channel value.
                    assert!(lum(t.text_muted) < lum(t.text_dim));
                    assert!(lum(t.text_muted) > lum(t.text));
                }
            }
        }
    }

    #[test]
    fn accent_is_warm_coral_not_teal() {
        // Brand swap guardrail — the accent moved from teal (#4FCEC5 dark /
        // #1F8A82 light) to the logo's orange-red (#E9603C). If a future
        // edit accidentally reverts to teal-like hues (G > R), this test
        // catches it.
        for t in [Theme::dark(), Theme::light()] {
            let a = t.accent;
            assert!(
                a.r() > a.g() && a.r() > a.b(),
                "accent not warm-dominant: r={} g={} b={}",
                a.r(),
                a.g(),
                a.b()
            );
        }
    }

    #[test]
    fn status_colors_are_hue_dominant_in_both_modes() {
        // Toasts read their tint from these slots; guard that success stays
        // green-dominant, error red-dominant, and info blue-dominant so a future
        // palette edit can't accidentally swap a toast's meaning by hue.
        for t in [Theme::dark(), Theme::light()] {
            let s = t.success;
            assert!(
                s.g() > s.r() && s.g() > s.b(),
                "success not green-dominant: r={} g={} b={}",
                s.r(),
                s.g(),
                s.b()
            );
            let e = t.error;
            assert!(
                e.r() > e.g() && e.r() > e.b(),
                "error not red-dominant: r={} g={} b={}",
                e.r(),
                e.g(),
                e.b()
            );
            let i = t.info;
            assert!(
                i.b() > i.r() && i.b() > i.g(),
                "info not blue-dominant: r={} g={} b={}",
                i.r(),
                i.g(),
                i.b()
            );
        }
    }

    /// `--name: #RRGGBB;` hex variables in the CSS rule whose selector list
    /// ends with `selector {`.
    fn css_vars(selector: &str) -> std::collections::HashMap<String, egui::Color32> {
        let css = include_str!("../docs/theme/roxel.css");
        let start = css
            .find(&format!("{selector} {{"))
            .unwrap_or_else(|| panic!("no `{selector}` rule in roxel.css"));
        let body = &css[start..start + css[start..].find('}').unwrap()];
        body.lines()
            .filter_map(|l| {
                let (name, value) = l.trim().strip_prefix("--")?.split_once(':')?;
                let hex = value.trim().strip_suffix(';')?.strip_prefix('#')?;
                let rgb = u32::from_str_radix(hex, 16).ok()?;
                let [_, r, g, b] = rgb.to_be_bytes();
                Some((name.to_string(), egui::Color32::from_rgb(r, g, b)))
            })
            .collect()
    }

    fn css_pairs(t: &Theme) -> [(&'static str, egui::Color32); 12] {
        [
            ("bg", t.bg),
            ("fg", t.text),
            ("fg-muted", t.text_muted),
            ("fg-dim", t.text_dim),
            ("panel", t.panel),
            ("surface", t.surface),
            ("surface-hover", t.surface_hover),
            ("border", t.border),
            ("faint", t.faint),
            ("accent", t.accent),
            ("accent-dim", t.accent_dim),
            ("on-accent", t.on_accent),
        ]
    }

    #[test]
    fn docs_css_matches_theme() {
        for (selector, theme) in [(".ayu", Theme::dark()), ("html:not(.js)", Theme::light())] {
            let vars = css_vars(selector);
            for (name, color) in css_pairs(&theme) {
                assert_eq!(
                    vars.get(name),
                    Some(&color),
                    "roxel.css `{selector}` --{name}"
                );
            }
        }
    }

    #[test]
    fn mix_hits_endpoints_and_rounds() {
        let fg = egui::Color32::from_rgb(200, 100, 0);
        let bg = egui::Color32::from_rgb(0, 100, 200);
        assert_eq!(mix(fg, bg, 0), bg);
        assert_eq!(mix(fg, bg, 255), fg);
        assert_eq!(mix(fg, bg, 128), egui::Color32::from_rgb(100, 100, 100));
    }

    #[test]
    fn each_axis_color_leads_with_its_own_channel_and_dims_darker() {
        let rgb = |c: Color| {
            let s = c.to_srgba();
            [s.red, s.green, s.blue]
        };
        for (i, (full, dim)) in [
            (AXIS_X, AXIS_X_DIM),
            (AXIS_Y, AXIS_Y_DIM),
            (AXIS_Z, AXIS_Z_DIM),
        ]
        .into_iter()
        .enumerate()
        {
            let (f, d) = (rgb(full), rgb(dim));
            for j in 0..3 {
                if j != i {
                    assert!(f[i] > f[j], "axis {i} isn't led by its own channel");
                }
                assert!(d[j] <= f[j], "axis {i} dim is brighter than full");
            }
        }
    }

    #[test]
    fn hover_fill_lies_between_bg_and_surface_hover() {
        // 3:1 blend toward surface_hover — must sit strictly between the two
        // endpoints per channel so the hover reads as a lift off bg without
        // jumping all the way to the full surface_hover grey.
        for t in [Theme::dark(), Theme::light()] {
            let h = t.hover_fill();
            for (lo, mid, hi) in [
                (t.bg.r(), h.r(), t.surface_hover.r()),
                (t.bg.g(), h.g(), t.surface_hover.g()),
                (t.bg.b(), h.b(), t.surface_hover.b()),
            ] {
                let (min, max) = (lo.min(hi), lo.max(hi));
                assert!(
                    mid >= min && mid <= max,
                    "hover {mid} outside [{min},{max}]"
                );
            }
        }
    }

    fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
        fn lin(c: u8) -> f32 {
            let c = c as f32 / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        let lum =
            |c: egui::Color32| 0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b());
        let (la, lb) = (lum(a), lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn contrast_matches_wcag_reference() {
        let black = egui::Color32::BLACK;
        let white = egui::Color32::WHITE;
        assert!((contrast(black, white) - 21.0).abs() < 0.01);
        assert!((contrast(white, white) - 1.0).abs() < 0.01);
    }

    #[test]
    fn text_pairs_meet_wcag_aa() {
        for t in [Theme::dark(), Theme::light()] {
            for (name, fg, bg) in [
                ("on_accent/accent", t.on_accent, t.accent),
                ("on_accent/accent_hover", t.on_accent, t.accent_hover()),
                ("text/panel", t.text, t.panel),
                ("text_dim/panel", t.text_dim, t.panel),
                ("text_dim/surface", t.text_dim, t.surface),
                ("accent/panel", t.accent, t.panel),
            ] {
                let c = contrast(fg, bg);
                assert!(c >= 4.5, "{:?} {name} contrast {c:.2} < 4.5", t.mode);
            }
        }
    }

    #[test]
    fn default_theme_is_dark() {
        assert_eq!(Theme::default().mode, ThemeMode::Dark);
    }

    #[test]
    fn apply_egui_style_keeps_feathering() {
        let ctx = egui::Context::default();
        apply_egui_style(&ctx, &Theme::dark());
        ctx.tessellation_options(|to| assert!(to.feathering));
    }

    #[test]
    fn egui_shader_converts_straight_color_not_premultiplied() {
        let src = include_str!("ui/egui.wesl");
        assert!(src.contains("color_gamma.rgb / a"));
        assert!(src.contains("linear_from_gamma_rgb(straight) * a"));
    }

    #[test]
    fn every_interactive_state_has_the_same_stroke_width() {
        for theme in [Theme::dark(), Theme::light()] {
            let ctx = egui::Context::default();
            apply_egui_style(&ctx, &theme);
            let w = ctx.global_style().visuals.widgets.clone();
            let rest = w.inactive.bg_stroke.width;
            for state in [w.hovered, w.active, w.open] {
                assert_eq!(state.bg_stroke.width, rest);
            }
        }
    }

    #[test]
    fn preferences_defaults() {
        let p = Preferences::default();
        assert_eq!(p.theme, ThemePref::System);
        assert_eq!(p.canvas_bg, CanvasBgPref::MatchTheme);
        assert!(p.show_floor_grid);
        assert!(p.show_origin_axes);
    }

    #[test]
    fn resolve_canvas_match_theme_uses_neutral_dark_not_theme_bg() {
        // Important: must not pick up the bluish UI panel bg (#191A2E).
        // Voxel hues stay true when the canvas is near-neutral grey.
        let prefs = Preferences {
            canvas_bg: CanvasBgPref::MatchTheme,
            ..Default::default()
        };
        let dark = resolve_canvas_color(&prefs, &Theme::dark());
        assert_eq!(dark, [0x1C, 0x1C, 0x1E]);
        let light = resolve_canvas_color(&prefs, &Theme::light());
        assert_eq!(light, [0xF2, 0xF3, 0xF6]);
    }

    #[test]
    fn dark_canvas_is_near_neutral() {
        // R, G, B channels within 4/255 of each other = effectively neutral.
        let [r, g, b] = canvas_match_color(ThemeMode::Dark);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        assert!(max - min <= 4, "dark canvas not neutral: r={r} g={g} b={b}");
    }

    #[test]
    fn resolve_canvas_custom_returns_custom() {
        let prefs = Preferences {
            canvas_bg: CanvasBgPref::Custom([10, 20, 30]),
            ..Default::default()
        };
        assert_eq!(resolve_canvas_color(&prefs, &Theme::dark()), [10, 20, 30]);
    }

    #[test]
    fn preferences_loads_with_missing_new_fields() {
        // Old prefs file shape — only `theme` present. Serde defaults must fill
        // in the rest so we don't wipe a user's existing preferences.ron.
        let ron = "(theme: Dark)";
        let p: Preferences = ron::from_str(ron).expect("parse");
        assert_eq!(p.theme, ThemePref::Dark);
        assert_eq!(p.canvas_bg, CanvasBgPref::MatchTheme);
        assert!(p.show_floor_grid);
        assert!(p.show_origin_axes);
    }

    #[test]
    fn preferences_roundtrip_origin_axes_false() {
        // Explicit `show_origin_axes: false` must survive a save/load cycle so
        // turning the origin triad off persists across sessions.
        let prefs = Preferences {
            show_origin_axes: false,
            ..Default::default()
        };
        let ron = ron::ser::to_string(&prefs).expect("serialize");
        let parsed: Preferences = ron::from_str(&ron).expect("parse");
        assert!(!parsed.show_origin_axes);
    }

    #[test]
    fn preferences_loads_without_color_space() {
        // Older preferences.ron lacking `color_space` must still load with
        // the default (Hex).
        let ron =
            "(theme: Dark, canvas_bg: MatchTheme, show_floor_grid: true, show_origin_axes: true)";
        let p: Preferences = ron::from_str(ron).expect("parse");
        assert_eq!(p.color_space, ColorSpace::Hex);
    }

    #[test]
    fn preferences_roundtrip_color_space() {
        let prefs = Preferences {
            color_space: ColorSpace::Oklch,
            ..Default::default()
        };
        let s = ron::ser::to_string(&prefs).expect("serialize");
        let parsed: Preferences = ron::from_str(&s).expect("parse");
        assert_eq!(parsed.color_space, ColorSpace::Oklch);
    }

    #[test]
    fn preferences_loads_without_last_update_check() {
        // Older preferences.ron lacking `last_update_check` must still load with
        // None so the updater treats it as never-checked.
        let ron = "(theme: Dark, canvas_bg: MatchTheme, show_floor_grid: true, show_origin_axes: true, color_space: Hex)";
        let p: Preferences = ron::from_str(ron).expect("parse");
        assert!(p.last_update_check.is_none());
    }

    #[test]
    fn preferences_roundtrip_last_update_check() {
        let prefs = Preferences {
            last_update_check: Some(
                SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000),
            ),
            ..Default::default()
        };
        let s = ron::ser::to_string(&prefs).expect("serialize");
        let parsed: Preferences = ron::from_str(&s).expect("parse");
        assert_eq!(parsed.last_update_check, prefs.last_update_check);
    }

    #[test]
    fn preferences_loads_without_onboarding_seen_field() {
        // Older preferences.ron written before the onboarding tour landed
        // must still load with `onboarding_seen == false`, so the tour fires
        // on the user's next launch instead of being silently skipped.
        let ron = "(theme: Dark, canvas_bg: MatchTheme, show_floor_grid: true, show_origin_axes: true, color_space: Hex)";
        let p: Preferences = ron::from_str(ron).expect("parse");
        assert!(!p.onboarding_seen);
    }

    #[test]
    fn preferences_roundtrip_onboarding_seen_true() {
        let prefs = Preferences {
            onboarding_seen: true,
            ..Default::default()
        };
        let s = ron::ser::to_string(&prefs).expect("serialize");
        let parsed: Preferences = ron::from_str(&s).expect("parse");
        assert!(parsed.onboarding_seen);
    }

    #[test]
    fn preferences_loads_without_floating_ui_fields() {
        // preferences.ron written before show_floating_menu_bar landed must
        // still parse, falling back to the per-platform default.
        let ron = "(theme: Dark, canvas_bg: MatchTheme, show_floor_grid: true, show_origin_axes: true, color_space: Hex)";
        let p: Preferences = ron::from_str(ron).expect("parse");
        assert_eq!(p.show_floating_menu_bar, !cfg!(target_os = "macos"));
    }

    #[test]
    fn preferences_drops_removed_show_chip_and_label_fields() {
        // `show_status_chip` and `show_tool_labels` were retired when the
        // inspector and tool island committed to a single layout. Older
        // preferences.ron carrying them must still load (serde drops unknown
        // fields silently).
        let ron = "(theme: Dark, show_status_chip: false, show_tool_labels: true)";
        let p: Preferences = ron::from_str(ron).expect("parse");
        assert_eq!(p.theme, ThemePref::Dark);
    }

    #[test]
    fn preferences_roundtrip_floating_menu_bar_field() {
        let prefs = Preferences {
            show_floating_menu_bar: true,
            ..Default::default()
        };
        let s = ron::ser::to_string(&prefs).expect("serialize");
        let parsed: Preferences = ron::from_str(&s).expect("parse");
        assert!(parsed.show_floating_menu_bar);
    }

    #[test]
    fn preferences_loads_without_auto_update_check_field() {
        // preferences.ron written before the update opt-out landed must default
        // to checking on launch, preserving the prior always-on behavior.
        let ron = "(theme: Dark, canvas_bg: MatchTheme, show_floor_grid: true, show_origin_axes: true, color_space: Hex)";
        let p: Preferences = ron::from_str(ron).expect("parse");
        assert!(p.auto_update_check);
    }

    #[test]
    fn preferences_roundtrip_auto_update_check_false() {
        let prefs = Preferences {
            auto_update_check: false,
            ..Default::default()
        };
        let s = ron::ser::to_string(&prefs).expect("serialize");
        let parsed: Preferences = ron::from_str(&s).expect("parse");
        assert!(!parsed.auto_update_check);
    }

    #[test]
    fn preferences_loads_without_last_dir_field() {
        let ron = "(theme: Dark, canvas_bg: MatchTheme, show_floor_grid: true, show_origin_axes: true, color_space: Hex)";
        let p: Preferences = ron::from_str(ron).expect("parse");
        assert!(p.last_dir.is_none());
    }

    #[test]
    fn preferences_roundtrip_last_dir() {
        let prefs = Preferences {
            last_dir: Some(PathBuf::from("/tmp/voxels")),
            ..Default::default()
        };
        let s = ron::ser::to_string(&prefs).expect("serialize");
        let parsed: Preferences = ron::from_str(&s).expect("parse");
        assert_eq!(parsed.last_dir, Some(PathBuf::from("/tmp/voxels")));
    }

    #[test]
    fn preferences_loads_without_last_shape_field() {
        // Older preferences.ron must default the persisted shape to Rectangle.
        let ron = "(theme: Dark, canvas_bg: MatchTheme, show_floor_grid: true, show_origin_axes: true, color_space: Hex)";
        let p: Preferences = ron::from_str(ron).expect("parse");
        assert_eq!(p.last_shape, ShapePrimitive::Rectangle);
    }

    #[test]
    fn preferences_loads_without_ui_scale_field() {
        let ron = "(theme: Dark, canvas_bg: MatchTheme, show_floor_grid: true, show_origin_axes: true, color_space: Hex)";
        let p: Preferences = ron::from_str(ron).expect("parse");
        assert_eq!(p.ui_scale, 100);
        assert_eq!(p.ui_zoom(), 1.0);
    }

    #[test]
    fn reduce_motion_defaults_off_and_zeroes_durations() {
        let ron = "(theme: Dark, canvas_bg: MatchTheme, show_floor_grid: true, show_origin_axes: true, color_space: Hex)";
        let p: Preferences = ron::from_str(ron).expect("parse");
        assert!(!p.reduce_motion);
        assert_eq!(p.motion_secs(0.12), 0.12);
        let reduced = Preferences {
            reduce_motion: true,
            ..Default::default()
        };
        assert_eq!(reduced.motion_secs(0.12), 0.0);
    }

    #[test]
    fn apply_motion_style_zeroes_egui_animation_time() {
        let ctx = egui::Context::default();
        let mut prefs = Preferences {
            reduce_motion: true,
            ..Default::default()
        };
        apply_motion_style(&ctx, &prefs);
        assert_eq!(ctx.global_style().animation_time, 0.0);
        prefs.reduce_motion = false;
        apply_motion_style(&ctx, &prefs);
        assert_eq!(
            ctx.global_style().animation_time,
            egui::Style::default().animation_time
        );
    }

    #[test]
    fn ui_zoom_clamps_to_the_offered_range() {
        let at = |ui_scale| {
            Preferences {
                ui_scale,
                ..Default::default()
            }
            .ui_zoom()
        };
        assert_eq!(at(125), 1.25);
        assert_eq!(at(10), 0.8);
        assert_eq!(at(900), 1.5);
        assert!(UI_SCALES.contains(&default_ui_scale()));
    }

    #[test]
    fn preferences_roundtrip_last_shape() {
        let prefs = Preferences {
            last_shape: ShapePrimitive::Ellipse,
            ..Default::default()
        };
        let s = ron::ser::to_string(&prefs).expect("serialize");
        let parsed: Preferences = ron::from_str(&s).expect("parse");
        assert_eq!(parsed.last_shape, ShapePrimitive::Ellipse);
    }

    #[test]
    fn rgb32_is_opaque_and_ignores_stored_alpha() {
        assert_eq!(rgb32(&[10, 20, 30]), egui::Color32::from_rgb(10, 20, 30));
        assert_eq!(rgb32(&[10, 20, 30, 0]), egui::Color32::from_rgb(10, 20, 30));
    }

    #[test]
    fn canvas_bg_round_trips_through_its_custom_color() {
        for pref in [CanvasBgPref::MatchTheme, CanvasBgPref::Custom([1, 2, 3])] {
            assert_eq!(CanvasBgPref::from_custom(pref.custom()), pref);
        }
        assert_eq!(CanvasBgPref::MatchTheme.custom(), None);
    }

    #[test]
    fn preferences_loads_after_floor_fields_removed() {
        // Older preferences.ron carrying now-removed fields (`show_floor`,
        // `floor_color`, `show_walls`, `wall_color`) must still load. Serde
        // silently drops unknown fields.
        let ron = "(theme: Dark, show_floor: true, floor_color: MatchTheme, show_walls: true, wall_color: MatchTheme)";
        let p: Preferences = ron::from_str(ron).expect("parse");
        assert_eq!(p.theme, ThemePref::Dark);
        assert!(p.show_floor_grid);
    }

    #[test]
    fn preferences_loads_after_show_y_axis_field_removed() {
        // `show_y_axis` was dropped when the long Y-axis sky line was retired.
        // Older preferences.ron carrying the field must still load (serde
        // silently drops unknown struct fields).
        let ron = "(theme: Dark, show_floor_grid: true, show_y_axis: true, show_origin_axes: true)";
        let p: Preferences = ron::from_str(ron).expect("parse");
        assert_eq!(p.theme, ThemePref::Dark);
        assert!(p.show_floor_grid);
        assert!(p.show_origin_axes);
    }
}

#[derive(Resource, Clone, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub struct Preferences {
    pub theme: ThemePref,
    #[serde(default = "default_canvas_bg")]
    pub canvas_bg: CanvasBgPref,
    #[serde(default = "default_show_floor_grid")]
    pub show_floor_grid: bool,
    #[serde(default = "default_show_origin_axes")]
    pub show_origin_axes: bool,
    #[serde(default)]
    pub color_space: ColorSpace,
    #[serde(default)]
    pub last_update_check: Option<SystemTime>,
    #[serde(default = "default_onboarding_seen")]
    pub onboarding_seen: bool,
    #[serde(default = "default_show_floating_menu_bar")]
    pub show_floating_menu_bar: bool,
    /// When true, check GitHub Releases for a newer build on startup (rate
    /// limited). Opt-out toggle in the Preferences window.
    #[serde(default = "default_auto_update_check")]
    pub auto_update_check: bool,
    /// Directory the last file dialog landed in. Seeds the next Open/Save/
    /// Import/Export dialog so the user doesn't restart at the home folder.
    #[serde(default)]
    pub last_dir: Option<PathBuf>,
    /// Last shape primitive chosen for the Shape tool, restored on launch.
    #[serde(default)]
    pub last_shape: ShapePrimitive,
    /// Interface scale in percent, one of [`UI_SCALES`]. Applied as the egui
    /// context's scale factor; the 3D canvas is unaffected.
    #[serde(default = "default_ui_scale")]
    pub ui_scale: u16,
    /// Snap instead of animate: egui transitions, palette swatch reflow and
    /// camera easing (presets, Frame View, zoom).
    #[serde(default)]
    pub reduce_motion: bool,
}

/// UI scale choices offered in Preferences, in percent.
pub const UI_SCALES: [u16; 6] = [80, 90, 100, 110, 125, 150];

fn default_ui_scale() -> u16 {
    100
}

impl Preferences {
    /// egui points per logical window pixel for [`Preferences::ui_scale`],
    /// clamped to the offered range so a hand-edited preferences.ron can't
    /// make the UI unusable.
    pub fn ui_zoom(&self) -> f32 {
        let lo = UI_SCALES[0];
        let hi = UI_SCALES[UI_SCALES.len() - 1];
        f32::from(self.ui_scale.clamp(lo, hi)) / 100.0
    }

    /// `secs`, or zero when [`Preferences::reduce_motion`] is on.
    pub fn motion_secs(&self, secs: f32) -> f32 {
        if self.reduce_motion { 0.0 } else { secs }
    }
}

/// egui's widget transition time (collapsing, fades, toggles), zeroed by
/// reduced motion.
pub fn apply_motion_style(ctx: &egui::Context, prefs: &Preferences) {
    let secs = prefs.motion_secs(egui::Style::default().animation_time);
    if ctx.global_style().animation_time != secs {
        ctx.global_style_mut(|s| s.animation_time = secs);
    }
}

/// Apply [`Preferences::ui_zoom`] as the primary context's egui zoom factor.
pub fn apply_ui_scale_system(
    prefs: Res<Preferences>,
    mut contexts: Query<&mut bevy_egui::EguiContext, With<bevy_egui::PrimaryEguiContext>>,
) {
    let zoom = prefs.ui_zoom();
    for mut ctx in &mut contexts {
        let ctx = ctx.get_mut();
        if ctx.zoom_factor() != zoom {
            ctx.set_zoom_factor(zoom);
        }
    }
}

fn default_auto_update_check() -> bool {
    true
}

fn default_canvas_bg() -> CanvasBgPref {
    CanvasBgPref::MatchTheme
}
fn default_show_floor_grid() -> bool {
    true
}
fn default_show_origin_axes() -> bool {
    true
}
fn default_onboarding_seen() -> bool {
    false
}
fn default_show_floating_menu_bar() -> bool {
    !cfg!(target_os = "macos")
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemePref::default(),
            canvas_bg: default_canvas_bg(),
            show_floor_grid: default_show_floor_grid(),
            show_origin_axes: default_show_origin_axes(),
            color_space: ColorSpace::default(),
            last_update_check: None,
            onboarding_seen: default_onboarding_seen(),
            show_floating_menu_bar: default_show_floating_menu_bar(),
            auto_update_check: default_auto_update_check(),
            last_dir: None,
            last_shape: ShapePrimitive::default(),
            ui_scale: default_ui_scale(),
            reduce_motion: false,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
pub enum ThemePref {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum CanvasBgPref {
    MatchTheme,
    Custom([u8; 3]),
}

impl CanvasBgPref {
    pub fn custom(self) -> Option<[u8; 3]> {
        match self {
            Self::MatchTheme => None,
            Self::Custom(rgb) => Some(rgb),
        }
    }

    pub fn from_custom(custom: Option<[u8; 3]>) -> Self {
        custom.map_or(Self::MatchTheme, Self::Custom)
    }
}

/// Per-mode default canvas color used when `CanvasBgPref::MatchTheme` is set.
/// Dark canvas is deliberately neutral grey (not the bluish UI panel bg) so
/// voxel hues aren't tinted; light canvas mirrors the UI bg.
pub fn canvas_match_color(mode: ThemeMode) -> [u8; 3] {
    match mode {
        ThemeMode::Dark => [0x1C, 0x1C, 0x1E],
        ThemeMode::Light => [0xF2, 0xF3, 0xF6],
    }
}

/// Resolve canvas (3D viewport) background color from preferences + theme.
/// Returns sRGB 8-bit components for downstream `Color::srgb_u8` use.
pub fn resolve_canvas_color(prefs: &Preferences, theme: &Theme) -> [u8; 3] {
    match prefs.canvas_bg {
        CanvasBgPref::Custom(rgb) => rgb,
        CanvasBgPref::MatchTheme => canvas_match_color(theme.mode),
    }
}

#[derive(Resource, Default)]
pub struct PreferencesWindow {
    pub open: bool,
}

fn prefs_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("roxel").join("preferences.ron"))
}

pub fn load_preferences() -> Preferences {
    let Some(path) = prefs_path() else {
        return Preferences::default();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Preferences::default();
    };
    ron::from_str(&text).unwrap_or_default()
}

pub fn save_preferences(prefs: &Preferences) {
    if !roxel::io::config_writable() {
        return;
    }
    let Some(path) = prefs_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = ron::ser::to_string_pretty(prefs, ron::ser::PrettyConfig::default()) {
        let _ = roxel::io::atomic::write(&path, text);
    }
}

fn detect_system_theme() -> ThemeMode {
    let detected = WINIT_WINDOWS.with(|cell| {
        let w = cell.borrow();
        w.windows
            .values()
            .next()
            .and_then(|win| win.theme())
            .map(|t| match t {
                winit::window::Theme::Light => ThemeMode::Light,
                winit::window::Theme::Dark => ThemeMode::Dark,
            })
    });
    detected.unwrap_or(ThemeMode::Dark)
}

pub fn resolve_theme(pref: ThemePref) -> Theme {
    match pref {
        ThemePref::Light => Theme::light(),
        ThemePref::Dark => Theme::dark(),
        ThemePref::System => match detect_system_theme() {
            ThemeMode::Light => Theme::light(),
            ThemeMode::Dark => Theme::dark(),
        },
    }
}

/// Recomputes the [`Theme`] resource from [`Preferences`] each frame so that
/// `ThemePref::System` tracks live OS appearance changes. Cheap (struct copy).
pub fn refresh_theme_system(
    _marker: bevy::ecs::system::NonSendMarker,
    prefs: Res<Preferences>,
    mut theme: ResMut<Theme>,
) {
    *theme = resolve_theme(prefs.theme);
}

const GEIST_MEDIUM: &[u8] = include_bytes!("../assets/Geist-Medium.ttf");
const GEIST_SEMIBOLD: &[u8] = include_bytes!("../assets/Geist-SemiBold.ttf");
const GEIST_MONO_MEDIUM: &[u8] = include_bytes!("../assets/GeistMono-Medium.ttf");

pub const SEMIBOLD_FAMILY: &str = "GeistSemiBold";

/// Geist Medium (proportional), Geist SemiBold (`SEMIBOLD_FAMILY`) and Geist
/// Mono Medium (monospace), each ahead of egui's built-in fonts, which stay as
/// glyph fallbacks.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8], family: egui::FontFamily| {
        fonts.font_data.insert(
            name.to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(bytes)),
        );
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, name.to_owned());
    };
    add("GeistMedium", GEIST_MEDIUM, egui::FontFamily::Proportional);
    add(
        "GeistMonoMedium",
        GEIST_MONO_MEDIUM,
        egui::FontFamily::Monospace,
    );
    add(
        SEMIBOLD_FAMILY,
        GEIST_SEMIBOLD,
        egui::FontFamily::Name(SEMIBOLD_FAMILY.into()),
    );
    ctx.set_fonts(fonts);
}

pub fn apply_egui_style(ctx: &egui::Context, theme: &Theme) {
    use crate::ui::tokens::{font, gap, pad, radius, shadow, size, space, stroke, width};

    let mut visuals = match theme.mode {
        ThemeMode::Dark => egui::Visuals::dark(),
        ThemeMode::Light => egui::Visuals::light(),
    };

    visuals.override_text_color = Some(theme.text);
    visuals.panel_fill = theme.panel;
    visuals.window_fill = theme.panel;
    visuals.extreme_bg_color = theme.bg;
    visuals.faint_bg_color = theme.faint;

    let r_sm = egui::CornerRadius::same(radius::SM);

    visuals.widgets.noninteractive.bg_fill = theme.panel;
    visuals.widgets.noninteractive.weak_bg_fill = theme.panel;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(stroke::NORMAL, theme.border);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(stroke::NORMAL, theme.text_dim);
    visuals.widgets.noninteractive.corner_radius = r_sm;

    visuals.widgets.inactive.bg_fill = theme.surface;
    visuals.widgets.inactive.weak_bg_fill = theme.surface;
    // egui insets a button's content by its *state's* `bg_stroke` width, so
    // every interactive state keeps the same width or controls resize on hover.
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(stroke::NORMAL, theme.border);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(stroke::NORMAL, theme.text);
    visuals.widgets.inactive.corner_radius = r_sm;

    visuals.widgets.hovered.bg_fill = theme.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = theme.surface_hover;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(stroke::NORMAL, theme.border);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(stroke::NORMAL, theme.text);
    visuals.widgets.hovered.corner_radius = r_sm;

    visuals.widgets.active.bg_fill = theme.accent;
    visuals.widgets.active.weak_bg_fill = theme.accent;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(stroke::NORMAL, theme.accent);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(stroke::NORMAL, theme.on_accent);
    visuals.widgets.active.corner_radius = r_sm;

    visuals.widgets.open.bg_fill = theme.surface_hover;
    visuals.widgets.open.weak_bg_fill = theme.surface_hover;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(stroke::NORMAL, theme.border);
    visuals.widgets.open.fg_stroke = egui::Stroke::new(stroke::NORMAL, theme.text);
    visuals.widgets.open.corner_radius = r_sm;

    visuals.selection.bg_fill = theme.accent_dim;
    visuals.selection.stroke = egui::Stroke::new(stroke::NORMAL, theme.accent);
    visuals.hyperlink_color = theme.accent;
    visuals.window_corner_radius = egui::CornerRadius::same(radius::LG);
    visuals.menu_corner_radius = egui::CornerRadius::same(radius::MD);
    // Elevation language: shadows carry depth, no hairline border on floating
    // surfaces. Modals + popups sit at the highest tier; menus at mid.
    visuals.window_stroke = egui::Stroke::NONE;
    visuals.window_shadow = shadow::high();
    visuals.popup_shadow = shadow::mid();

    ctx.set_visuals(visuals);

    let mut style: egui::Style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = gap::DEFAULT;
    style.spacing.button_padding = pad::DEFAULT;
    style.spacing.menu_margin = egui::Margin::same(pad::MENU.x as i8);
    style.spacing.tooltip_width = width::TOOLTIP;
    style.spacing.window_margin = egui::Margin::same(space::MD as i8);
    style.spacing.slider_width = width::SLIDER;
    style.spacing.interact_size.y = size::ACTION_ROW_HEIGHT;
    style.interaction.selectable_labels = false;
    style.interaction.tooltip_delay = 0.3;
    style.interaction.show_tooltips_only_when_still = true;

    use egui::{FontFamily, FontId, TextStyle};
    let semibold = FontFamily::Name(SEMIBOLD_FAMILY.into());
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(font::HEADING, semibold.clone()),
    );
    style.text_styles.insert(
        TextStyle::Body,
        FontId::new(font::BODY, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(font::BODY, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(font::SMALL, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(font::BODY, FontFamily::Monospace),
    );
    ctx.set_global_style(style);
}
