//! The confirm/settings modals drawn at the tail of `ui_system`: Preferences,
//! the unsaved-changes confirm, and the discard-edits confirm. Pulled
//! out of `ui.rs` so the inspector module stays focused on panel layout. Each
//! is a free function over the resources it touches; `ui_system` calls them
//! when the corresponding modal is open.

use crate::shot::{GradientMode, ResPreset, ShotPanel, ShotParams};
use crate::theme::{
    CanvasBgPref, Preferences, PreferencesWindow, Theme, ThemePref, canvas_match_color,
    save_preferences,
};
use crate::ui::color_picker;
use crate::ui::dialogs::{self, ConfirmChoice, DialogResult, GuardedAction, PendingDialog};
use crate::ui::icons;
use crate::ui::palette::{
    self, DiscardConfirm, PaletteChoice, PaletteRenameState, Palettes, WorkingPalette,
};
use crate::ui::tokens::{font, icon, radius, space, swatch, width};
use crate::ui::widgets;
use bevy_egui::egui;
use roxel::io;
use roxel::script::{Param, ParamKind, ParamSpec};
use std::path::PathBuf;

const UI_SCALE_LABELS: [(u16, &str); 6] = [
    (80, "80%"),
    (90, "90%"),
    (100, "100%"),
    (110, "110%"),
    (125, "125%"),
    (150, "150%"),
];

/// Preferences modal: appearance, canvas, visibility, and color-format rows.
/// Persists `Preferences` only when a field actually changed this frame.
pub fn draw_preferences(
    ctx: &egui::Context,
    theme: &Theme,
    prefs: &mut Preferences,
    prefs_window: &mut PreferencesWindow,
) {
    let before = prefs.clone();
    let mut open_flag = true;
    widgets::modal_window(
        ctx,
        theme,
        "Preferences",
        width::MODAL_PREFS,
        &mut open_flag,
        |ui| {
            widgets::section(ui, theme, "Appearance", |ui| {
                widgets::prefs_row(ui, theme, "Theme", |ui| {
                    widgets::segmented(
                        ui,
                        theme,
                        &mut prefs.theme,
                        &[
                            (ThemePref::System, "System"),
                            (ThemePref::Light, "Light"),
                            (ThemePref::Dark, "Dark"),
                        ],
                    );
                });
                widgets::prefs_row(ui, theme, "UI Scale", |ui| {
                    widgets::segmented(ui, theme, &mut prefs.ui_scale, &UI_SCALE_LABELS);
                });
                widgets::prefs_row(ui, theme, "Motion", |ui| {
                    widgets::checkbox(ui, theme, &mut prefs.reduce_motion, "Reduce motion");
                });
            });

            let color_space = prefs.color_space;
            widgets::section(ui, theme, "Canvas", |ui| {
                widgets::prefs_row(ui, theme, "Background", |ui| {
                    let mut custom = matches!(prefs.canvas_bg, CanvasBgPref::Custom(_));
                    let options = [(false, "Match Theme"), (true, "Custom")];
                    if widgets::segmented_beside_swatch(ui, theme, &mut custom, &options) {
                        prefs.canvas_bg = if custom {
                            CanvasBgPref::Custom(canvas_match_color(theme.mode))
                        } else {
                            CanvasBgPref::MatchTheme
                        };
                    }
                    let mut shown = match prefs.canvas_bg {
                        CanvasBgPref::Custom(rgb) => rgb,
                        CanvasBgPref::MatchTheme => canvas_match_color(theme.mode),
                    };
                    ui.add_enabled_ui(custom, |ui| {
                        color_picker::space_color_swatch(
                            ui,
                            theme,
                            &mut shown,
                            color_space,
                            swatch::PREVIEW,
                            radius::XS,
                        );
                    });
                    if custom {
                        prefs.canvas_bg = CanvasBgPref::Custom(shown);
                    }
                });
            });

            // The floating-menu-bar toggle can't live in the menu it would hide.
            #[cfg(not(target_os = "macos"))]
            widgets::section(ui, theme, "Visibility", |ui| {
                widgets::prefs_row(ui, theme, "Menu Bar", |ui| {
                    widgets::checkbox(
                        ui,
                        theme,
                        &mut prefs.show_floating_menu_bar,
                        "Show floating menu bar",
                    );
                });
            });

            widgets::last_section(ui, theme, "Updates", |ui| {
                widgets::prefs_row(ui, theme, "Launch", |ui| {
                    widgets::checkbox(ui, theme, &mut prefs.auto_update_check, "Check for updates");
                });
            });
        },
    );
    let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if !open_flag || esc {
        prefs_window.open = false;
    }
    if *prefs != before {
        save_preferences(prefs);
    }
}

/// Heading and prompt for the unsaved-changes confirm.
fn unsaved_copy(action: &GuardedAction, doc_name: &str) -> (&'static str, String) {
    match action {
        GuardedAction::New => (
            "New Project",
            format!("Save changes to “{doc_name}” before starting a new project?"),
        ),
        GuardedAction::Open(_) => (
            "Open Project",
            format!("Save changes to “{doc_name}” before opening another project?"),
        ),
        GuardedAction::Quit => (
            "Quit Roxel",
            format!("Save changes to “{doc_name}” before quitting?"),
        ),
    }
}

/// Unsaved-changes confirm for New / Open / Quit. Enter picks Save, never the
/// destructive choice; Esc cancels. Returns `None` while still open.
pub fn draw_unsaved_confirm(
    ctx: &egui::Context,
    theme: &Theme,
    action: &GuardedAction,
    doc_name: &str,
) -> Option<ConfirmChoice> {
    let (heading, prompt) = unsaved_copy(action, doc_name);
    widgets::confirm_dialog(
        ctx,
        theme,
        heading,
        &prompt,
        &[
            ("Don’t Save", ConfirmChoice::Discard),
            ("Cancel", ConfirmChoice::Cancel),
            ("Save", ConfirmChoice::Save),
        ],
        ConfirmChoice::Save,
        ConfirmChoice::Cancel,
    )
}

/// What the discard-edits confirm asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DiscardChoice {
    SaveAsNew,
    Discard,
    Cancel,
}

/// Discard-edits confirm: switching away from a dirty built-in palette stages a
/// `target` index so the user can keep their scratch edits first. `target` is
/// the palette index they were switching to. Enter saves them as a new
/// palette; Esc keeps them and stays put.
#[allow(clippy::too_many_arguments)]
pub fn draw_discard(
    ctx: &egui::Context,
    theme: &Theme,
    target: usize,
    palettes: &mut Palettes,
    palette_choice: &mut PaletteChoice,
    working: &mut WorkingPalette,
    discard: &mut DiscardConfirm,
    palette_rename: &mut PaletteRenameState,
) {
    let name = palettes.0[palette_choice.0.min(palettes.0.len().saturating_sub(1))]
        .name
        .clone();
    let choice = widgets::confirm_dialog(
        ctx,
        theme,
        "Discard Edits?",
        &format!("“{name}” has unsaved swatches. Save them as a new palette, or discard?"),
        &[
            ("Cancel", DiscardChoice::Cancel),
            ("Discard", DiscardChoice::Discard),
            ("Save as New", DiscardChoice::SaveAsNew),
        ],
        DiscardChoice::SaveAsNew,
        DiscardChoice::Cancel,
    );
    match choice {
        Some(DiscardChoice::SaveAsNew) => {
            let i = palette::save_as_new(palettes, palette_choice, working);
            palette_rename.editing = Some(i);
            palette_rename.buf = palettes.0[i].name.clone();
            io::palettes::save(&palettes.0);
            discard.pending = None;
        }
        Some(DiscardChoice::Discard) => {
            working.clear();
            palette_choice.0 = target.min(palettes.0.len().saturating_sub(1));
            discard.pending = None;
        }
        Some(DiscardChoice::Cancel) => discard.pending = None,
        None => {}
    }
}

/// Confirm before deleting a user palette. Cancel is the default (Enter or
/// Esc); only a click on Delete deletes. Returns `Some(true)` to delete,
/// `Some(false)` to cancel, `None` while still open.
pub fn draw_delete_palette(ctx: &egui::Context, theme: &Theme, name: &str) -> Option<bool> {
    widgets::confirm_dialog(
        ctx,
        theme,
        "Delete Palette?",
        &format!("Delete “{name}”? This can’t be undone."),
        &[("Delete", true), ("Cancel", false)],
        false,
        false,
    )
}

/// About Roxel: version and copyright, with a Changelog link. Returns `true`
/// once dismissed (Close, Esc, Enter or the window's close button).
pub fn draw_about(ctx: &egui::Context, theme: &Theme) -> bool {
    let mut open = true;
    let mut close = false;
    widgets::modal_window(
        ctx,
        theme,
        "About Roxel",
        width::MODAL_ABOUT,
        &mut open,
        |ui| {
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = space::XS;
                ui.add(egui::Image::new(icons::app_icon()).fit_to_exact_size(icon::hero_square()));
                ui.add_space(space::SM);
                ui.label(
                    egui::RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION")))
                        .size(font::BODY)
                        .color(theme.text),
                );
                widgets::hint_label(ui, theme, crate::menu::COPYRIGHT);
            });
            ui.add_space(space::LG);
            widgets::dialog_footer(ui, |ui| {
                if widgets::dialog_button(ui, theme, "Close", true).clicked() {
                    close = true;
                }
                if widgets::dialog_button(ui, theme, "Changelog", false).clicked() {
                    crate::updater::open_url(crate::actions::CHANGELOG_URL);
                }
            });
        },
    );
    let keyed = ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter));
    close || keyed || !open
}

/// The form shown before a plugin command with params runs: one row per
/// param, then Cancel / Run. `values` are in the same order as `specs`.
/// Returns `Some(true)` to run, `Some(false)` to cancel, `None` while open.
/// Enter runs unless a number is being typed, so committing it doesn't run
/// the command.
pub fn draw_plugin_params(
    ctx: &egui::Context,
    theme: &Theme,
    title: &str,
    specs: &[ParamSpec],
    values: &mut [(String, Param)],
    color_space: roxel::color_space::ColorSpace,
) -> Option<bool> {
    let mut open = true;
    let mut chosen = None;
    widgets::modal_window(
        ctx,
        theme,
        title,
        width::MODAL_PLUGIN_PARAMS,
        &mut open,
        |ui| {
            for (spec, (_, value)) in specs.iter().zip(values.iter_mut()) {
                widgets::prefs_row(ui, theme, &spec.label, |ui| {
                    param_field(ui, theme, spec, value, color_space);
                });
            }
            ui.add_space(space::SM);
            widgets::dialog_footer(ui, |ui| {
                if widgets::dialog_button(ui, theme, "Run", true).clicked() {
                    chosen = Some(true);
                }
                if widgets::dialog_button(ui, theme, "Cancel", false).clicked() {
                    chosen = Some(false);
                }
            });
        },
    );
    if !open {
        return Some(false);
    }
    chosen.or_else(|| {
        let typing = ctx.egui_wants_keyboard_input();
        ctx.input(|i| {
            if i.key_pressed(egui::Key::Escape) {
                Some(false)
            } else if i.key_pressed(egui::Key::Enter) && !typing {
                Some(true)
            } else {
                None
            }
        })
    })
}

/// The field for one param, shared by the form and plugin panels.
pub fn param_field(
    ui: &mut egui::Ui,
    theme: &Theme,
    spec: &ParamSpec,
    value: &mut Param,
    color_space: roxel::color_space::ColorSpace,
) {
    match (&spec.kind, value) {
        (ParamKind::Number { min, max, .. }, Param::Number(n)) => match (min, max) {
            (Some(lo), Some(hi)) => {
                widgets::slider(ui, theme, n, *lo..=*hi, false, true);
            }
            _ => {
                let range = min.unwrap_or(f64::NEG_INFINITY)..=max.unwrap_or(f64::INFINITY);
                ui.add(egui::DragValue::new(n).speed(0.1).range(range));
            }
        },
        (ParamKind::Int { min, max, .. }, Param::Number(n)) => match (min, max) {
            (Some(lo), Some(hi)) => {
                widgets::slider(ui, theme, n, f64::from(*lo)..=f64::from(*hi), true, true);
            }
            _ => {
                let lo = min.map_or(f64::from(i32::MIN), f64::from);
                let hi = max.map_or(f64::from(i32::MAX), f64::from);
                ui.add(
                    egui::DragValue::new(n)
                        .speed(1.0)
                        .fixed_decimals(0)
                        .range(lo..=hi),
                );
                *n = n.round();
            }
        },
        (ParamKind::Bool { .. }, Param::Bool(b)) => {
            widgets::checkbox(ui, theme, b, "");
        }
        (ParamKind::Color { .. }, Param::Color(c)) => {
            let mut rgb = [c[0], c[1], c[2]];
            if color_picker::space_color_swatch(
                ui,
                theme,
                &mut rgb,
                color_space,
                swatch::PREVIEW,
                radius::XS,
            ) {
                c[..3].copy_from_slice(&rgb);
            }
        }
        (ParamKind::Choice { options, .. }, Param::Text(s)) => {
            let current = options.iter().position(|o| o == s).unwrap_or(0);
            if let Some(i) = widgets::select_dropdown(
                ui,
                theme,
                &format!("plugin_param_{}", spec.id),
                width::PREFS_DROPDOWN.min(ui.available_width()),
                &options[current],
                options,
                current,
            ) {
                *s = options[i].clone();
            }
        }
        // `resolve_params` gives every param a value of its own type.
        _ => {}
    }
}

/// A labeled slider that resets to `default` on double-click. Returns the
/// response so the caller can also test `.dragged()` (used to debounce the
/// expensive scene-knob re-render until the drag stops).
fn shot_slider(
    ui: &mut egui::Ui,
    theme: &Theme,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default: f32,
) -> egui::Response {
    let mut out = None;
    widgets::prefs_row(ui, theme, label, |ui| {
        let mut v = f64::from(*value);
        let range = f64::from(*range.start())..=f64::from(*range.end());
        let r = widgets::slider(ui, theme, &mut v, range, false, false);
        *value = v as f32;
        // The slider's own drag sense swallows `double_clicked()`, so detect the
        // double-click via the pointer while hovering the widget.
        if r.hovered()
            && ui.input(|i| {
                i.pointer
                    .button_double_clicked(egui::PointerButton::Primary)
            })
        {
            *value = default;
        }
        out = Some(r);
    });
    out.expect("prefs_row runs its closure")
}

/// Export-Shot tweak panel: a live, low-res preview (left) plus the
/// art-direction knobs that drive it (right). Post-only knobs (gradient,
/// background color, dither, vignette) recomposite the cached captures
/// instantly; the scene knobs (aspect, saturation, lift) trigger a GPU
/// re-render — debounced so dragging a slider re-renders after a short pause
/// (or on release), not every frame. "Export…" spawns the save dialog → full
/// [`ResPreset`]-resolution render.
pub fn draw_shot_panel(
    ctx: &egui::Context,
    theme: &Theme,
    panel: &mut ShotPanel,
    pending: &mut PendingDialog,
    last_dir: &Option<PathBuf>,
    color_space: roxel::color_space::ColorSpace,
) {
    let before = panel.params.clone();
    let defaults = ShotParams::default();
    let mut open_flag = true;
    let mut export_clicked = false;
    let mut reset_clicked = false;
    // True while a *scene* slider (saturation / lift) is being dragged — defers
    // the GPU re-render until the drag stops.
    let mut scene_dragging = false;

    widgets::modal_window(
        ctx,
        theme,
        "Export Shot",
        width::MODAL_SHOT,
        &mut open_flag,
        |ui| {
            ui.horizontal_top(|ui| {
                // ---------- Left: live preview ----------
                ui.vertical(|ui| {
                    ui.set_width(width::SHOT_PREVIEW);
                    ui.vertical_centered(|ui| {
                        if let Some(tex) = panel.preview_tex {
                            let (w, h) = panel.preview_dims;
                            let long = width::SHOT_PREVIEW;
                            let size = if w >= h {
                                egui::vec2(long, long * h as f32 / w.max(1) as f32)
                            } else {
                                egui::vec2(long * w as f32 / h.max(1) as f32, long)
                            };
                            ui.add(egui::Image::new(egui::load::SizedTexture::new(tex, size)));
                        } else {
                            ui.add_space(space::LG);
                            ui.spinner();
                            ui.add_space(space::LG);
                        }
                    });
                });

                ui.add_space(space::MD);

                // ---------- Right: knobs ----------
                ui.vertical(|ui| {
                    ui.set_width(width::SHOT_CONTROLS);
                    // Clip to this column so the section dividers (which span
                    // `clip_rect().x_range()`) don't bleed left across the preview.
                    ui.set_clip_rect(ui.max_rect());

                    widgets::section(ui, theme, "Format", |ui| {
                        widgets::prefs_row(ui, theme, "Aspect", |ui| {
                            let options = ResPreset::ALL.map(|p| (p, p.label()));
                            widgets::segmented(ui, theme, &mut panel.params.resolution, &options);
                        });
                    });

                    widgets::section(ui, theme, "Background", |ui| {
                        widgets::prefs_row(ui, theme, "Style", |ui| {
                            let options = GradientMode::ALL.map(|g| (g, g.label()));
                            widgets::segmented(ui, theme, &mut panel.params.gradient, &options);
                        });
                        // Always shown and enabled — Strength/Direction are no-ops for
                        // Solid (`gradient_color` ignores them), so leaving them live
                        // keeps the modal height constant (no jump) and avoids the
                        // washed-out disabled-chip look.
                        shot_slider(
                            ui,
                            theme,
                            "Strength",
                            &mut panel.params.gradient_strength,
                            0.0..=1.0,
                            defaults.gradient_strength,
                        );
                        widgets::prefs_row(ui, theme, "Direction", |ui| {
                            widgets::segmented(
                                ui,
                                theme,
                                &mut panel.params.gradient_flip,
                                &[(false, "Light to Dark"), (true, "Dark to Light")],
                            );
                        });
                        widgets::prefs_row(ui, theme, "Color", |ui| {
                            let mut custom = panel.params.bg_override.is_some();
                            let options = [(false, "Auto"), (true, "Custom")];
                            if widgets::segmented_beside_swatch(ui, theme, &mut custom, &options) {
                                panel.params.bg_override = custom.then(|| panel.auto_bg());
                            }
                            let mut shown =
                                panel.params.bg_override.unwrap_or_else(|| panel.auto_bg());
                            ui.add_enabled_ui(custom, |ui| {
                                color_picker::space_color_swatch(
                                    ui,
                                    theme,
                                    &mut shown,
                                    color_space,
                                    swatch::PREVIEW,
                                    radius::XS,
                                );
                            });
                            if custom {
                                panel.params.bg_override = Some(shown);
                            }
                        });
                        shot_slider(
                            ui,
                            theme,
                            "Grain",
                            &mut panel.params.dither,
                            0.0..=24.0,
                            defaults.dither,
                        );
                    });

                    widgets::last_section(ui, theme, "Look", |ui| {
                        scene_dragging |= shot_slider(
                            ui,
                            theme,
                            "Saturation",
                            &mut panel.params.saturation,
                            0.0..=1.5,
                            defaults.saturation,
                        )
                        .dragged();
                        shot_slider(
                            ui,
                            theme,
                            "Vignette",
                            &mut panel.params.vignette,
                            0.0..=1.0,
                            defaults.vignette,
                        );
                        scene_dragging |= shot_slider(
                            ui,
                            theme,
                            "Lift",
                            &mut panel.params.lift,
                            0.0..=8.0,
                            defaults.lift,
                        )
                        .dragged();
                    });

                    ui.add_space(space::SM);
                    widgets::dialog_footer(ui, |ui| {
                        if widgets::dialog_button(ui, theme, "Export…", true).clicked() {
                            export_clicked = true;
                        }
                        if widgets::dialog_button(ui, theme, "Reset", false).clicked() {
                            reset_clicked = true;
                        }
                    });
                });
            });
        },
    );

    if reset_clicked {
        panel.params = defaults;
    }

    // Debounce window for the expensive scene re-render: fires after the drag
    // pauses this long, or immediately on release.
    const SCENE_DEBOUNCE: f64 = 0.1;
    let now = ctx.input(|i| i.time);

    // Route knob changes: scene knobs → GPU re-render (debounced while a slider
    // is dragged), everything else → instant CPU recomposite.
    if panel.params != before {
        if panel.params.scene_differs(&before) {
            if scene_dragging {
                panel.defer_scene_render(now);
            } else {
                panel.note_change(true);
            }
        } else {
            panel.note_change(false);
        }
    }
    if scene_dragging {
        // Mid-drag: fire once the value has been still for the debounce window.
        // Request a repaint so the timer still elapses during a motionless hold.
        if panel.scene_due(now, SCENE_DEBOUNCE) {
            panel.flush_scene_render();
        } else if panel.has_pending_scene() {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(SCENE_DEBOUNCE));
        }
    } else {
        // Released (or never dragging) → fire any deferred render now.
        panel.flush_scene_render();
    }

    let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if export_clicked {
        let start_dir = last_dir.clone();
        pending.spawn(async move {
            dialogs::new_dialog(&start_dir)
                .add_filter("PNG image", &["png"])
                .set_file_name("roxel-shot.png")
                .save_file()
                .await
                .map(|f| DialogResult::ExportShot(f.path().to_path_buf()))
        });
        panel.open = false;
    } else if !open_flag || esc {
        panel.open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_scale_chips_cover_every_offered_scale() {
        let scales: Vec<u16> = UI_SCALE_LABELS.iter().map(|(s, _)| *s).collect();
        assert_eq!(scales, crate::theme::UI_SCALES);
        for (scale, label) in UI_SCALE_LABELS {
            assert_eq!(label, format!("{scale}%"));
        }
    }

    #[test]
    fn unsaved_copy_names_the_action_and_document() {
        let (h, p) = unsaved_copy(&GuardedAction::Quit, "castle.rox");
        assert_eq!(h, "Quit Roxel");
        assert_eq!(p, "Save changes to “castle.rox” before quitting?");
        let (h, _) = unsaved_copy(&GuardedAction::Open(Some("/x.rox".into())), "Untitled");
        assert_eq!(h, "Open Project");
        let (h, p) = unsaved_copy(&GuardedAction::New, "Untitled");
        assert_eq!(h, "New Project");
        assert!(p.contains("“Untitled”"));
    }
}
