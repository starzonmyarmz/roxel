# Roxel design

The visual and interaction rules for Roxel's UI. Consistency is the top priority: a new surface should look like it was always there. When this file and the code disagree, fix one of them in the same change.

The code is the source of truth for values:

- **`src/ui/tokens.rs`** — every size: spacing, padding, radius, font size, icon size, stroke, shadow, fixed widths/heights, motion.
- **`src/theme.rs`** — every color (`Theme`), fonts (`install_fonts`), and the global egui style (`apply_egui_style`).
- **`src/ui/widgets.rs`** — the shared components.

This file says how to use them. Implementation notes (draw order, scheduling, which module owns what) live in `src/ui/CLAUDE.md`.

## Principles

1. **The model is the hero.** Chrome is quiet and neutral so voxel colors read true. No tinted canvas, no saturated panels, no decoration.
2. **One accent.** The brand coral marks *the* active or primary thing — selected tool, primary button, checked checkbox, focus. Never use it for decoration or for two competing things in one view. Choices (segmented controls) and sliders are neutral, so a settings dialog shows little or no coral.
3. **Tokens, not numbers.** No inline size or color literal in UI code. If no token fits, add one with a semantic name.
4. **Helpers, not hand-rolling.** Reach for `widgets.rs` first. The second time you hand-build something, promote it.
5. **Icons, not glyphs.** Buttons show Lucide icons only — never Unicode symbols or emoji.
6. **Both themes, always.** Every change is checked in Light and Dark.

## Color

All UI color comes from `Theme` fields. They swap with the mode, so never hard-code a hex value in UI code.

| Token | Role | Dark | Light |
| --- | --- | --- | --- |
| `bg` | Deepest ground; text-field wells | `#141416` | `#FCFCFD` |
| `panel` | Inspector, floating surfaces, modals | `#1A1B1E` | `#FFFFFF` |
| `faint` | Subtle row/zebra fill | `#1F2023` | `#F8F9FB` |
| `surface` | Resting fill of filled controls | `#26272B` | `#F0F2F6` |
| `surface_hover` | Hovered / open control | `#3A3B42` | `#E4E8F0` |
| `border` | Hairline dividers, input borders | `#2C2D32` | `#D2D7E1` |
| `text` | Primary text and icons | `#DCE1EB` | `#20242C` |
| `text_muted` | Section titles, chevrons, secondary glyphs | `#D2D8E4` | `#505A69` |
| `text_dim` | Hints, captions, disabled-ish labels | `#969EAC` | `#626C7A` |
| `accent` | The one highlight (brand coral) | `#F47A5C` | `#C84824` |
| `accent_dim` | Text selection, accent washes | `#7A3525` | `#F8D5C9` |
| `on_accent` | Text/icons on an `accent` fill (WCAG AA) | `#141416` | `#FFFFFF` |
| `success` / `error` / `info` | Status: toasts, plugin errors | `#4CAF66` / `#DC5A5A` / `#4882C8` | `#2E8E4E` / `#C8403A` / `#336FC0` |

The accent is the logo's `#E9603C` (`assets/icons/roxel.svg`): lifted for dark backgrounds, deepened for light ones.

**Derived colors** come from `Theme`, never a new literal:

- `Theme::hover_fill()` — the one hover fill for transparent-resting buttons (tool rail, icon buttons, shape options).
- `Theme::accent_hover()` — hovered primary button: the accent blended toward `text` by `alpha::ACCENT_HOVER`.
- `theme::mix(fg, bg, alpha)` — the opaque blend for tints and washes. A translucent fill turns grey over dark panels, so blend instead: the selected-tool wash is `mix(accent, panel, alpha::ACCENT_WASH)`, toast cards `mix(status, panel, alpha::STATUS_TINT)`.

**Opacity** is a token too: `tokens::alpha` (0–255; `alpha::unit` for Bevy's 0–1). Pick by intent: `SCRIM`, `ACCENT_WASH`, `ACCENT_HOVER`, `DRAG_SHADOW`, `OVERLAY_BUTTON`(`_HOVER`), `SHEEN`, `VIGNETTE_*`, `GHOST`, `PREVIEW_OUTLINE`, `MIRROR_PLANE`.

**Status colors** are for status only. Don't use `error` red for a destructive button's resting state; a destructive action is confirmed through `confirm_dialog` instead.

### Canvas and 3D colors

The viewport doesn't use the UI palette:

- **Canvas background** (`theme::canvas_match_color`): near-neutral grey — Dark `#1C1C1E`, Light `#F2F3F6` — so it doesn't tint voxels. Users can override it in Preferences.
- **Voxel colors are exact.** Stored as sRGB `u8`; the main and snapshot cameras use `Tonemapping::None`. Never add a tonemap, grade or desaturation to the editor view or plain PNG export.
- **Tool previews**: outlines are `theme.text` at `alpha::PREVIEW_OUTLINE` (`preview::accent_outline_color`), drawn with depth bias. Ghost voxels (brush and shape alike) are the voxel color at `alpha::GHOST`.
- **Axes are X red, Y green, Z blue**, from `theme::AXIS_X`/`_Y`/`_Z` everywhere: orientation gizmo, origin triad, mirror planes. `AXIS_*_DIM` marks negative directions on the gizmo.
- **Overlays** (scrim, vignette, drag shadow) are black at an `alpha` token. Marching ants are pure black/white for contrast on any voxel color.

### Docs site

`docs/theme/roxel.css` mirrors `Theme` as CSS custom properties, value for value in both modes. `theme::tests::docs_css_matches_theme` fails when they drift, so a `Theme` color change means a CSS change in the same commit. Docs-only colors (sidebar, overlays) derive from those variables.

## Typography

| Use | Token | Family |
| --- | --- | --- |
| Captions, hints, key chips | `font::SMALL` (12) | Geist Medium |
| Body, buttons, list rows | `font::BODY` (14) | Geist Medium |
| Readouts: hex, coordinates, counts | `font::BODY` (14) | Geist Mono Medium |
| Inspector section titles | `font::SECTION` (12) | Geist SemiBold, `text_muted` |
| Modal headings | `font::HEADING` (16) | Geist SemiBold |

- **One family, Geist.** Geist Medium is the proportional face, Geist SemiBold the only "bold", Geist Mono Medium the monospace. All three are embedded (`assets/`, OFL in `assets/Geist-OFL.txt`), so every platform renders the same. The docs site uses the same family.
- Geist Mono lacks ⌘⌥⇧: draw modifiers as icons via `KeySeg`, never as text.
- **No size below 12.** A token test enforces it.
- For emphasis, switch to `FontFamily::Name(SEMIBOLD_FAMILY)`. Don't use `.strong()` — it fakes bold with an extra stroke.
- Use the egui text styles (`Body`, `Button`, `Small`, `Monospace`, `Heading`) that `apply_egui_style` maps to these tokens before building a `FontId` by hand.

### Copy

- **Title Case** for section titles, menu items, button labels, modal titles: "Export Shot", "Color Format". `widgets::section_header_text` title-cases section titles for you. No ALL CAPS, no letter-spacing.
- A label that opens a dialog or needs more input ends in an ellipsis character `…` (not three dots): "Open…", "Export Shot…".
- Sentence case for hints, toasts and confirm prompts. Say what happened and what to do; no "Error:" prefix (the toast color says it).
- Shortcuts render through `Chord::display(platform)`: ⇧⌘S on macOS, Ctrl+Shift+S elsewhere.

## Spacing and layout

**Every layout value is even and sits on the 4-px grid.** `tokens::tests::layout_tokens_sit_on_the_4px_grid` enforces it for every spacing, padding, icon, swatch and size token. The tuned exceptions (`space::XXS` 2, `SX` 6, `pad::SEARCH` 14, `size::ACTION_ROW_HEIGHT` 26, …) are named in its `OFF_GRID` list. Adding to that list is a deliberate design choice, and a companion test fails if an entry is back on the grid. Font sizes and radii follow their own even scales.

| Kind | Module | Use for |
| --- | --- | --- |
| Scalar gaps | `space` | `ui.add_space(...)`: `XS` 4, `SM` 8, `MD` 12, `LG` 16 |
| Item spacing | `gap` | `item_spacing` overrides: `TIGHT` 4×4 (swatch grids), `DEFAULT` 8×8 |
| Button padding | `pad` | `button_padding` overrides by control: `SEGMENT` (segmented controls), `DIALOG`, `MENU`, `MODAL`, `SEARCH`, `TOAST`… |
| Fixed sizes | `size`, `width`, `height` | Controls and containers with a fixed dimension |

Layout landmarks:

- **Inspector**: left panel, `width::SIDE_PANEL` (244) default, resizable to `SIDE_PANEL_MAX`. Content inset `space::PANEL_INSET`. Sections are flat: SemiBold title → content → full-width hairline divider. No cards, no collapsing. Order is what you reach for: Color (a `swatch::WELL` color well beside its readout, recent colors under it), Palette, then contextual sections; document facts (File, Size, Voxels, Zoom) sit in a footer pinned to the panel bottom.
- **Floating surfaces** (tool island right-center, menu pill top-center on Win/Linux, toasts bottom-center) sit `space::FLOAT_GAP` (16) in from the canvas edge.
- **Modals** are centered, framed by `widgets::modal_frame`, with a fixed `width::MODAL_*` per modal. Search popovers sit `space::POPOVER_TOP` below the window top.
- **macOS** reserves `height::MAC_TITLEBAR_GUTTER` at the top of the inspector for the traffic lights.

### Radius

Radii are `u8`, even, and strictly increasing: `XXS` 2 → `XS` 4 (swatches) → `SM` 6 (buttons, rows) → `MD` 8 (menus, popups) → `LG` 12 (modals) → `PILL` 18 (floating pill, tool island).

**Nesting rule:** a child's radius is the parent's radius minus the padding between them, rounded to a token. Children directly inside a pill use `radius::INSIDE_PILL` (= `MD`) so corners read concentric.

### Elevation

Two shadow tiers (`tokens::shadow`), picked by intent:

- `mid` — floating pill, tool island, dropdowns and popups.
- `high` — modals, command palette, toasts.

**Floating surfaces have no border.** The shadow carries depth (`window_stroke = NONE`). Hairlines are for dividers inside a surface (`widgets::hline_at`, `section`), at `stroke::HAIR`.

### Strokes

`stroke::HAIR` (0.5) for dividers, panel edges, swatch outlines; `NORMAL` (1) for widget borders; `ACCENT` (2) for the selected swatch ring and picker handles. Snap hairlines to the pixel grid (`painter.round_to_pixel_center`) so they stay crisp on Retina.

## Iconography

- **Lucide** SVGs in `assets/icons/`, embedded through one function each in `src/ui/icons.rs`. To add one, drop the SVG in and add the function — never fall back to text.
- Sizes are `icon::XS` 12 (key chips) · `SM` 14 (inline actions) · `MD` 16 (menus, dialogs) · `LG` 20 (tool rail) · `HERO` 64 (onboarding). Use the `*_square()` helpers.
- Icons tint with the text color of their state: `text` at rest, `accent` when selected, `on_accent` on an accent fill.
- **Plugin toolbar icons** are a separate curated set in `assets/icons/plugin/`. That list is part of the plugin API (`IconName` in `docs/src/roxel.d.ts`); adding one is an API change.
- Icon-only buttons need a tooltip that names the action and its shortcut.

## Components

Use these instead of raw egui:

| Need | Helper |
| --- | --- |
| Inspector section | `section`, or `section_header_action` + `section_divider` for a header action |
| Labeled settings row | `prefs_row` |
| Modal / confirm | `modal_window` (centered title, close button), `confirm_dialog` (one accent button answers Enter, Esc cancels) |
| Modal button row | `dialog_footer` |
| Last section of a modal | `last_section` (no closing divider) |
| Scrolling list in a modal | `modal_scroll` (scrollbar and fades in the margin, dividers inset) |
| Checkbox | `checkbox` |
| Slider | `slider` |
| Pick one of a few options | `segmented` (not radio buttons or toggle chips); `color_picker::auto_or_custom_color` for an "Auto / Custom" color |
| Tool rail button | `tool_button` / `rail_button` |
| Icon button | `icon_only_button` |
| Dropdown | `select_dropdown` |
| Text button in a dialog | `dialog_button` (primary = accent) |
| Color swatch | `swatch_cell` / `swatch_cell_at` + `color_tooltip`, editable via `space_color_swatch` |
| Divider | `section`, `hline_at`, `vertical_rule` |
| Shortcut chips | `KeySeg`, `chord_segs`, `paint_key_segs`, `key_row` |
| Readouts | `stat_row`, `hint_label` |
| Search list popover | `search_popover::show` |
| Notification | `Toasts::success` / `error` / `info` |

Never call `egui::Window::new` or paint a raw line for a divider.

### States

| State | Filled control | Transparent control (rail, icon button) |
| --- | --- | --- |
| Rest | `surface` | transparent, `text` icon |
| Hover | `surface_hover` | `Theme::hover_fill()` |
| Pressed / primary | `accent` fill, `on_accent` text | — |
| Selected | raised `Theme::segment_fill` segment, hairline border, `text` (segmented control) | opaque accent wash, `accent` icon; doesn't change on hover |
| Disabled | egui's dimmed rendering; keep the control visible and in place | same |

Layout must not shift between states: no size change on hover or selection, and controls that are sometimes no-ops stay rendered rather than appearing and disappearing. egui insets a button's content by its state's stroke width, so every state of a control uses the same stroke width (`apply_egui_style` and `filled_button` do).

Hovered accent buttons use `Theme::accent_hover()`. Unselected segments read `text_dim` and brighten to `text` on hover. Sliders are neutral: `text_dim` fill, `segment_fill` knob.

Every color swatch has a hairline `border` outline so colors near the panel color stay visible.

Never use stock `ui.checkbox`, `ui.radio` or `egui::Slider`: they don't follow these states.

### Colors in the UI

Every color shown in the UI (swatch tooltips, readouts, pickers) is formatted through the user's chosen `ColorSpace` (`ColorSpace::format`, `space_color_picker_rgb`). Never show a raw hex string or use `egui::color_edit_button_srgb`.

## Motion

- Keep it short and functional: motion shows where something went (palette reorder `motion::SWATCH_REFLOW` = 0.12 s), never decoration. Hover is instant.
- Durations are `motion` tokens. Pass every animation duration through `Preferences::motion_secs` so **Reduce Motion** zeroes it.

## Accessibility

- Text pairs hold WCAG AA (4.5:1) in both modes, `on_accent` on `accent` included; `theme::tests::text_pairs_meet_wcag_aa` checks them. Add any new text/background pairing to that test.
- Respect `Preferences.ui_scale` and `reduce_motion`; never size things in physical pixels.
- New commands go in the `Action` table, so they're searchable in the command palette and their shortcuts appear in the shortcuts sheet without extra wiring.

## Adding UI: checklist

- [ ] Every size is a `tokens.rs` token; every color is a `Theme` field or derived from one.
- [ ] Built from `widgets.rs` helpers; repeated code promoted.
- [ ] Icons from `icons.rs`, with a tooltip on icon-only buttons.
- [ ] Copy is Title Case with `…` where it should be; one accent per view.
- [ ] Checked in Light and Dark, at 100% and a larger UI scale, with Reduce Motion on.
- [ ] Docs CSS updated if a `Theme` color changed; screenshots refreshed if the change shows in them.
