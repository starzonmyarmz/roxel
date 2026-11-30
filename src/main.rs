#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod camera;
mod capture;
mod clipboard;
mod crash_log;
mod gizmo;
mod icon;
mod lighting;
mod menu;
mod mesh;
mod mirror;
mod onboarding;
mod open_file;
mod picking;
mod plugins;
mod preview;
mod resample;
mod select;
mod shape_preview;
mod shot;
mod snapshot;
mod theme;
mod tools;
mod ui;
mod updater;

use bevy::prelude::Resource;
use std::ops::{Deref, DerefMut};

#[derive(Default, Resource)]
pub struct GridResource(pub roxel::grid::VoxelGrid);
impl Deref for GridResource {
    type Target = roxel::grid::VoxelGrid;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl DerefMut for GridResource {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_egui::EguiPlugin;
use bevy_panorbit_camera::PanOrbitCameraPlugin;
use std::collections::HashMap;

use crate::camera::{
    EMPTY_WORLD_RADIUS, FlybyState, PendingFrameView, PendingViewPreset, RecenterRequest,
    ViewportRect, apply_pending_view_preset_system, apply_recenter_system, default_camera_focus,
    flyby_system, frame_view_system, spawn_camera, update_viewport_rect, update_zoom_limits_system,
    zoom_click_system,
};
use crate::gizmo::{
    AxisGizmoGroup, GizmoDrag, GizmoHover, GizmoRect, configure_axis_gizmo,
    draw_gizmo_decorations_system, gizmo_drag_system, spawn_gizmo, sync_gizmo_camera,
    update_gizmo_hover, update_gizmo_viewport,
};
use crate::lighting::spawn_lights;
use crate::mesh::{PreviewHide, VoxelChunkMeshes, regenerate_mesh_system};
use crate::onboarding::{
    Onboarding, OnboardingAnchors, onboarding_autostart_system, onboarding_overlay_system,
};
use crate::preview::{brush_preview_system, spawn_brush_preview};
use crate::shape_preview::{shape_preview_system, spawn_shape_preview};
use crate::snapshot::{
    CapturedPreview, PngWrites, SavePreviewCapture, SnapshotInProgress, SnapshotRequest,
    SnapshotSession, poll_png_writes_system, start_snapshot_system,
};
use crate::theme::{
    Preferences, PreferencesWindow, Theme, install_fonts, load_preferences, refresh_theme_system,
    resolve_canvas_color, resolve_theme,
};
use crate::tools::{
    CurrentColor, MoveDragState, PointerState, RecentColors, ShapeOptions, ShapeState, ToolState,
    alt_eyedropper_system, move_drag_system, tool_input_system,
};
use crate::ui::{
    CommandPalette, CurrentProjectPath, DialogResult, DiscardConfirm, DocStatus, GuardedAction,
    PaletteChoice, PaletteSwitcher, Palettes, PendingDialog, PendingImport, RecentFiles,
    SavePreviewState, Toasts, UiVisible, UnsavedGuard, WorkingPalette, poll_dialogs_system,
    process_save_preview_system, toast_lifetime_system, ui_system,
};
use bevy_panorbit_camera::PanOrbitCamera;
use roxel::grid::{
    NewProject, VoxelGrid, large_scene_threshold_crossed, large_scene_warning_cleared,
};
use roxel::history::History;

fn main() {
    crash_log::install();
    let capture = crate::capture::from_env();
    let prefs = match &capture {
        Some(args) => {
            roxel::io::set_config_read_only();
            crate::capture::preferences(args)
        }
        None => load_preferences(),
    };
    let window_size = capture.as_ref().map_or(UVec2::new(1280, 800), |a| a.size);
    let theme = resolve_theme(prefs.theme);
    let initial_shape = ShapeOptions {
        primitive: prefs.last_shape,
    };
    let initial_canvas = {
        let [r, g, b] = resolve_canvas_color(&prefs, &theme);
        Color::srgb_u8(r, g, b)
    };
    let (palettes, palette_load_issue) = Palettes::with_user_loaded();
    let mut toasts = Toasts::default();
    if let Some(msg) = palette_load_issue {
        toasts.error(msg);
    }
    // A broken plugin's error toast would fail a scripted capture.
    let (plugins, plugin_errors) = match (&capture, crate::plugins::plugins_dir()) {
        (None, Some(dir)) => crate::plugins::Plugins::load_dir(&dir),
        _ => Default::default(),
    };
    for msg in plugin_errors {
        toasts.error(msg);
    }
    let mut app = App::new();
    app.insert_resource(prefs)
        .insert_resource(theme)
        .init_resource::<PreferencesWindow>()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Roxel".into(),
                resolution: (window_size.x, window_size.y).into(),
                focused: capture.is_none(),
                // macOS skips drawing a window hidden behind others, which
                // leaves an unfocused capture blank.
                window_level: if capture.is_some() {
                    bevy::window::WindowLevel::AlwaysOnTop
                } else {
                    bevy::window::WindowLevel::Normal
                },
                #[cfg(target_os = "macos")]
                titlebar_transparent: true,
                #[cfg(target_os = "macos")]
                titlebar_show_title: false,
                #[cfg(target_os = "macos")]
                fullsize_content_view: true,
                ..default()
            }),
            primary_cursor_options: Some(bevy::window::CursorOptions {
                hit_test: capture.is_none(),
                ..default()
            }),
            close_when_requested: false,
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .insert_resource(bevy_egui::EguiGlobalSettings {
            auto_create_primary_context: false,
            ..default()
        })
        .add_plugins(PanOrbitCameraPlugin)
        .insert_resource(ClearColor(initial_canvas))
        .insert_resource(bevy::light::GlobalAmbientLight {
            color: Color::WHITE,
            brightness: 350.0,
            ..default()
        })
        // Low-res directional shadow map: only the Export Shot light casts
        // shadows, and a coarse map (smoothed by Gaussian PCF) gives the soft,
        // diffuse cast shadow the shot look wants.
        .insert_resource(bevy::light::DirectionalLightShadowMap { size: 512 })
        .init_resource::<GridResource>()
        .init_resource::<crate::ui::ModalActive>()
        .init_resource::<History>()
        .init_resource::<ToolState>()
        .init_resource::<CurrentColor>()
        .init_resource::<crate::tools::ExtraColors>()
        .init_resource::<roxel::color_space::ColorEditBuffer>()
        .init_resource::<RecentColors>()
        .init_resource::<PointerState>()
        .init_resource::<crate::mirror::Mirror>()
        .insert_resource(initial_shape)
        .init_resource::<ShapeState>()
        .init_resource::<MoveDragState>()
        .init_resource::<crate::select::Selection>()
        .init_resource::<crate::select::SelectState>()
        .init_resource::<crate::select::SelectionVoxelCount>()
        .init_resource::<crate::clipboard::Clipboard>()
        .init_resource::<PreviewHide>()
        .init_resource::<PendingDialog>()
        .init_resource::<CurrentProjectPath>()
        .init_resource::<DocStatus>()
        .init_resource::<UnsavedGuard>()
        .insert_resource(RecentFiles::loaded())
        .init_resource::<PaletteChoice>()
        .init_resource::<WorkingPalette>()
        .init_resource::<DiscardConfirm>()
        .init_resource::<crate::ui::DeleteConfirm>()
        .init_resource::<PaletteSwitcher>()
        .init_resource::<crate::ui::PaletteRenameState>()
        .insert_resource(palettes)
        .init_resource::<crate::shot::ShotRequest>()
        .init_resource::<crate::shot::ShotSession>()
        .init_resource::<crate::shot::ShotPanel>()
        .init_resource::<SnapshotRequest>()
        .init_resource::<SnapshotSession>()
        .init_resource::<SnapshotInProgress>()
        .init_resource::<PngWrites>()
        .init_resource::<SavePreviewCapture>()
        .init_resource::<CapturedPreview>()
        .init_resource::<SavePreviewState>()
        .init_resource::<FlybyState>()
        .init_resource::<PendingViewPreset>()
        .init_resource::<PendingFrameView>()
        .init_resource::<GizmoRect>()
        .init_resource::<GizmoDrag>()
        .init_resource::<GizmoHover>()
        .init_resource::<ViewportRect>()
        .insert_resource(RecenterRequest {
            base_focus: Some(default_camera_focus()),
        })
        .init_resource::<NewProject>()
        .init_resource::<crate::plugins::ParamForms>()
        .init_resource::<crate::plugins::PluginPanels>()
        .init_resource::<PendingImport>()
        .insert_resource(toasts)
        .insert_resource(plugins)
        .init_resource::<crate::updater::UpdateCheck>()
        .init_resource::<CommandPalette>()
        .init_resource::<Onboarding>()
        .init_resource::<OnboardingAnchors>()
        .init_resource::<UiVisible>()
        .init_gizmo_group::<AxisGizmoGroup>()
        .init_gizmo_group::<OriginAxesGizmos>()
        .init_gizmo_group::<FloorDotsGizmos>()
        .init_gizmo_group::<crate::preview::PreviewGizmos>()
        .init_gizmo_group::<crate::select::SelectionGizmos>();

    app.init_resource::<crate::actions::ActionQueue>()
        .add_systems(
            Update,
            (
                crate::actions::shortcut_system.before(crate::actions::apply_actions_system),
                crate::actions::apply_actions_system
                    .before(resolve_unsaved_guard_system)
                    .before(apply_pending_view_preset_system)
                    .before(frame_view_system)
                    .before(regenerate_mesh_system),
                crate::plugins::refresh_plugin_panels_system
                    .after(crate::actions::apply_actions_system),
            ),
        );
    app.init_resource::<crate::menu::AboutWindow>();
    app.init_resource::<crate::ui::ShortcutsWindow>();
    #[cfg(target_os = "macos")]
    {
        use crate::menu::native;
        app.add_systems(
            Update,
            (
                native::install_menu_system,
                native::poll_menu_events_system
                    .after(native::install_menu_system)
                    .before(crate::actions::apply_actions_system),
                native::update_menu_enabled_system.after(native::install_menu_system),
                native::update_recent_menu_system.after(native::install_menu_system),
                native::update_plugins_menu_system.after(native::install_menu_system),
            ),
        );
    }

    app.add_systems(
        Startup,
        (
            setup_scene,
            configure_axis_gizmo,
            configure_origin_axes_gizmos,
            configure_floor_dots_gizmos,
            crate::preview::configure_preview_gizmos,
            crate::select::configure_selection_gizmos,
        ),
    )
    .add_systems(
        Update,
        (
            alt_eyedropper_system,
            tool_input_system.before(regenerate_mesh_system),
            move_drag_system.before(regenerate_mesh_system),
            regenerate_mesh_system,
            poll_dialogs_system.before(regenerate_mesh_system),
            sync_gizmo_camera,
            gizmo_drag_system,
            update_gizmo_hover,
            draw_gizmo_decorations_system,
            frame_view_system,
            brush_preview_system.before(regenerate_mesh_system),
            shape_preview_system.before(regenerate_mesh_system),
            crate::select::selection_render_system.before(regenerate_mesh_system),
            crate::select::selection_voxel_count_system.after(regenerate_mesh_system),
            start_snapshot_system
                .before(brush_preview_system)
                .before(shape_preview_system)
                .before(floor_dots_system)
                .before(draw_origin_system)
                .before(crate::select::selection_render_system),
            crate::shot::shot_system,
            apply_import_system,
            toast_lifetime_system,
            poll_png_writes_system,
            process_save_preview_system,
        ),
    )
    .add_systems(
        Update,
        (
            crate::select::selection_escape_system,
            crate::mirror::place_mirror_system
                .before(tool_input_system)
                .before(brush_preview_system)
                .before(shape_preview_system),
            crate::mirror::draw_mirror_planes_system,
            crate::select::move_selection_keys_system.before(regenerate_mesh_system),
            request_quit_on_close_system.before(resolve_unsaved_guard_system),
            resolve_unsaved_guard_system.before(apply_new_project_system),
            apply_new_project_system.before(regenerate_mesh_system),
            window_title_system,
        ),
    )
    .add_systems(
        Update,
        (
            crate::icon::set_window_icon,
            refresh_theme_system,
            crate::theme::apply_ui_scale_system,
            crate::camera::apply_camera_motion_system,
            crate::camera::gate_camera_input_system,
            zoom_click_system,
            apply_canvas_bg_system,
            floor_dots_system,
            draw_origin_system,
            perf_warn_system,
            apply_recenter_system,
            update_zoom_limits_system,
            flyby_system,
            apply_pending_view_preset_system,
            crate::updater::startup_check_system,
            crate::updater::poll_update_check_system,
            onboarding_autostart_system,
            crate::open_file::poll_open_files_system,
        ),
    )
    .add_systems(
        PreUpdate,
        font_setup
            .after(bevy_egui::EguiPreUpdateSet::InitContexts)
            .before(bevy_egui::EguiPreUpdateSet::BeginPass),
    )
    .add_systems(
        bevy_egui::EguiPrimaryContextPass,
        (
            ui_system,
            update_gizmo_viewport.after(ui_system),
            update_viewport_rect.after(ui_system),
            vignette_system.after(ui_system),
            onboarding_overlay_system.after(ui_system),
        ),
    );

    crate::ui::install_egui_shader(&mut app);

    let scene = capture.as_ref().map(|a| a.scene.clone());
    if let Some(args) = capture {
        app.insert_resource(crate::capture::Capture::new(args))
            .add_systems(
                Update,
                crate::capture::capture_system
                    .after(regenerate_mesh_system)
                    .after(frame_view_system)
                    .after(apply_recenter_system)
                    .after(apply_pending_view_preset_system)
                    .after(update_zoom_limits_system)
                    .after(poll_png_writes_system)
                    .after(crate::shot::shot_system),
            );
    }

    // Register the OS "open document" hook before the event loop starts so a
    // double-clicked `.rox` (delivered as an Apple Event on macOS) is captured.
    crate::open_file::install(scene);

    if let AppExit::Error(code) = app.run() {
        std::process::exit(code.get().into());
    }
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    spawn_camera(&mut commands);
    spawn_gizmo(&mut commands, &mut meshes, &mut materials);
    spawn_lights(&mut commands);
    spawn_brush_preview(&mut commands, &mut meshes, &mut materials);
    spawn_shape_preview(&mut commands, &mut meshes, &mut materials);

    // Shared chunk material — every chunk entity references this handle so we
    // don't allocate a material per chunk. The mesher spawns entities lazily
    // (as `dirty_chunks` produces new coords) and despawns when they empty.
    let mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        ..default()
    });
    commands.insert_resource(VoxelChunkMeshes {
        chunks: HashMap::new(),
        material: mat,
    });
}

#[derive(SystemParam)]
struct ProjectReset<'w> {
    new_project: ResMut<'w, NewProject>,
    recenter: ResMut<'w, RecenterRequest>,
    current_path: ResMut<'w, CurrentProjectPath>,
    doc: ResMut<'w, DocStatus>,
}

fn apply_new_project_system(
    mut commands: Commands,
    mut reset: ProjectReset,
    mut grid: ResMut<GridResource>,
    mut history: ResMut<History>,
    mut chunk_meshes: ResMut<VoxelChunkMeshes>,
    mut cameras: Query<&mut PanOrbitCamera>,
) {
    if !std::mem::take(&mut reset.new_project.apply) {
        return;
    }
    grid.clear();
    history.undo.clear();
    history.redo.clear();
    history.current = None;
    // Fresh, untitled, clean document.
    reset.current_path.0 = None;
    reset.doc.mark_saved(history.state_id());

    // Despawn every chunk entity that was spawned for this scene; the mesher
    // will recreate them as the user paints fresh voxels.
    for (_, (entity, _)) in chunk_meshes.chunks.drain() {
        commands.entity(entity).despawn();
    }

    for mut cam in cameras.iter_mut() {
        cam.target_focus = Vec3::ZERO;
        cam.target_radius = EMPTY_WORLD_RADIUS;
    }
    reset.recenter.base_focus = Some(Vec3::ZERO);
}

/// The window close button (and Alt+F4, and Close Window on macOS) asks to
/// quit instead of closing outright, so unsaved work gets a prompt.
/// `WindowPlugin::close_when_requested` is off for this. A close while a file
/// dialog is open is ignored, as a native modal would, rather than queued to
/// quit once the dialog is dismissed.
fn request_quit_on_close_system(
    mut closes: MessageReader<bevy::window::WindowCloseRequested>,
    mut guard: ResMut<UnsavedGuard>,
    pending: Res<PendingDialog>,
) {
    if closes.read().count() > 0 && !pending.is_active() {
        guard.request(GuardedAction::Quit);
    }
}

#[derive(SystemParam)]
struct GuardInputs<'w> {
    doc: Res<'w, DocStatus>,
    history: Res<'w, History>,
    save_preview: Res<'w, SavePreviewState>,
    prefs: Res<'w, Preferences>,
}

/// Run New / Open / Quit requests through the unsaved-changes guard.
fn resolve_unsaved_guard_system(
    mut guard: ResMut<UnsavedGuard>,
    inputs: GuardInputs,
    mut pending: ResMut<PendingDialog>,
    mut new_project: ResMut<NewProject>,
    mut exit: MessageWriter<AppExit>,
    png_writes: Res<crate::snapshot::PngWrites>,
    mut quitting: Local<bool>,
) {
    if *quitting && png_writes.is_empty() {
        exit.write(AppExit::Success);
    }
    let GuardInputs {
        doc,
        history,
        save_preview,
        prefs,
    } = inputs;
    let busy = pending.is_active();
    let saving = busy || save_preview.path.is_some();
    let Some(action) = guard.step(doc.is_modified(&history), busy, saving) else {
        return;
    };
    match action {
        GuardedAction::New => new_project.apply = true,
        GuardedAction::Open(None) => crate::ui::spawn_open(&mut pending, prefs.last_dir.clone()),
        GuardedAction::Open(Some(path)) => {
            if !pending.is_active() {
                pending.spawn(async move { Some(DialogResult::OpenProject(path)) });
            }
        }
        GuardedAction::Quit => *quitting = true,
    }
}

/// Reflect the open file name + unsaved-changes state in the OS window title.
/// macOS hides the titlebar text (`titlebar_show_title = false`), so the
/// in-app indicator lives in the inspector Status row; this still drives the
/// Win/Linux titlebar and the macOS window menu / Cmd-Tab label.
fn window_title_system(
    doc: Res<DocStatus>,
    history: Res<History>,
    current_path: Res<CurrentProjectPath>,
    mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    mut last: Local<Option<String>>,
) {
    let name = current_path
        .0
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("Untitled");
    let dot = if doc.is_modified(&history) {
        " •"
    } else {
        ""
    };
    let title = format!("Roxel — {name}{dot}");
    if last.as_deref() == Some(title.as_str()) {
        return;
    }
    if let Ok(mut window) = windows.single_mut() {
        window.title = title.clone();
        *last = Some(title);
    }
}

fn apply_import_system(mut pending: ResMut<PendingImport>) {
    // Open-world: imports just `grid.set` cells at their source coordinates.
    // No camera reframe — the user can press Cmd+0 to frame the imported
    // model. Consume the flag to signal we saw it.
    if pending.0 {
        pending.0 = false;
    }
}

fn apply_canvas_bg_system(
    prefs: Res<Preferences>,
    theme: Res<Theme>,
    mut clear: ResMut<ClearColor>,
) {
    let [r, g, b] = resolve_canvas_color(&prefs, &theme);
    let next = Color::srgb_u8(r, g, b);
    if clear.0 != next {
        clear.0 = next;
    }
}

/// Half-length of a floor dot's cross arms for a dot `distance` from the
/// camera: about a pixel on screen at any zoom, so the cross stays inside
/// the thick line's width and reads as a round dot, never a `+`.
fn floor_dot_tick(distance: f32) -> f32 {
    const WORLD_PER_PIXEL_AT_UNIT_DISTANCE: f32 = 0.001;
    const ARM_PIXELS: f32 = 1.0;
    distance.max(0.0) * WORLD_PER_PIXEL_AT_UNIT_DISTANCE * ARM_PIXELS
}

/// Quadratic-falloff alpha for a floor dot at integer-cell distance `d` from
/// camera focus, with window half-extent `half`. Returns 0 outside the window.
fn floor_dot_alpha(d_sq: f32, half_sq: f32, base: f32) -> f32 {
    if half_sq <= 0.0 || d_sq >= half_sq {
        return 0.0;
    }
    let t = 1.0 - d_sq / half_sq;
    base * t * t
}

/// Dedicated gizmo group for the floor dots. A thick `line_width` paired
/// with a near-zero tick length is what makes each intersection render as a
/// round dot — Bevy gizmos only expose line primitives, so this is how we
/// fake a point sprite without a custom mesh.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct FloorDotsGizmos;

fn configure_floor_dots_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<FloorDotsGizmos>();
    config.line.width = 3.0;
    config.line.perspective = false;
}

/// Draws a per-voxel dot grid on the y=0 plane. Each intersection is a small
/// `+` cross of two short, thick line segments. Alpha fades quadratically
/// from the camera focus outward so the rim dissolves into the canvas. Always
/// renders at voxel spacing (1) regardless of zoom — the per-dot fade is what
/// keeps far dots from cluttering the canvas, not an LOD spacing change.
fn floor_dots_system(
    prefs: Res<Preferences>,
    theme: Res<crate::theme::Theme>,
    snapshot_active: Res<crate::snapshot::SnapshotInProgress>,
    cameras: Query<&PanOrbitCamera>,
    mut gizmos: Gizmos<FloorDotsGizmos>,
) {
    if snapshot_active.0 || !prefs.show_floor_grid {
        return;
    }
    let Ok(cam) = cameras.single() else { return };
    let radius = cam.target_radius.max(0.001);
    let lift = 0.001;
    let cx = cam.focus.x.round() as i32;
    let cz = cam.focus.z.round() as i32;

    // Cross ticks compress visually when zoomed out (camera angle flattens
    // the y=0 plane) so two thick perpendicular segments overlap into a
    // darker blob. Attenuate base alpha as radius grows so far views feel as
    // light as close ones.
    let base_alpha_close = match theme.mode {
        crate::theme::ThemeMode::Dark => 0.08,
        crate::theme::ThemeMode::Light => 0.40,
    };
    let zoom_atten = (24.0 / radius).clamp(0.35, 1.0);
    let base_alpha = base_alpha_close * zoom_atten;

    let half = ((radius * 1.5) as i32).clamp(8, 96);
    let half_sq = (half as f32).powi(2);
    let (br, bg, bb) = match theme.mode {
        crate::theme::ThemeMode::Dark => (1.0, 1.0, 1.0),
        crate::theme::ThemeMode::Light => (0.0, 0.0, 0.0),
    };
    // Two perpendicular short, thick segments per intersection. Bevy gizmos
    // can't render real point sprites, so a tiny `+` cross + a fat
    // line_width is the closest approximation that reads as a dot from any
    // orbit angle (a single tick foreshortens into a hyphen).

    let lo_x = cx - half;
    let hi_x = cx + half;
    let lo_z = cz - half;
    let hi_z = cz + half;

    let mut x = lo_x;
    while x <= hi_x {
        let dx = (x - cx) as f32;
        let mut z = lo_z;
        while z <= hi_z {
            let dz = (z - cz) as f32;
            let alpha = floor_dot_alpha(dx * dx + dz * dz, half_sq, base_alpha);
            if alpha > 0.01 {
                let c = Color::srgba(br, bg, bb, alpha);
                let p = Vec3::new(x as f32, lift, z as f32);
                let tick = floor_dot_tick((radius * radius + dx * dx + dz * dz).sqrt());
                gizmos.line(p - Vec3::X * tick, p + Vec3::X * tick, c);
                gizmos.line(p - Vec3::Z * tick, p + Vec3::Z * tick, c);
            }
            z += 1;
        }
        x += 1;
    }
}

/// Triad-fade factor. Goes from 1.0 (no nearby voxels — empty scene
/// wayfinder) to 0.0 (~8 voxels packed around origin — triad would just clash
/// with the model).
fn triad_fade(near_count: usize) -> f32 {
    let t = near_count.min(8) as f32 / 8.0;
    (1.0 - t).clamp(0.0, 1.0)
}

/// Counts occupied cells in the fixed 4-cell cube around origin
/// (`x,z ∈ [-4,4]`, `y ∈ [0,4]`), capped at 8. Probes via bounded `grid.get`
/// lookups (≤405 cells) instead of `iter_occupied` — the latter walks the
/// whole scene and only short-circuits once 8 *near-origin* cells turn up, so
/// a large scene with nothing near (0,0,0) would scan every voxel every frame.
fn origin_near_count(grid: &VoxelGrid) -> usize {
    let mut near = 0usize;
    for x in -4..=4 {
        for y in 0..=4 {
            for z in -4..=4 {
                if grid.get(IVec3::new(x, y, z)).is_some() {
                    near += 1;
                    if near >= 8 {
                        return near;
                    }
                }
            }
        }
    }
    near
}

/// Dedicated gizmo group for the origin axis triad. Uses `depth_bias = -1.0`
/// so the lines win against the floor dots (both sit at y≈0) and read clearly
/// on top.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct OriginAxesGizmos;

fn configure_origin_axes_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<OriginAxesGizmos>();
    config.depth_bias = -1.0;
}

/// Small RGB axis triad at world origin. Fades out as voxels appear inside a
/// 4-cell cube around origin — it's a wayfinder for the empty-scene start,
/// not always-on chrome.
fn draw_origin_system(
    prefs: Res<Preferences>,
    snapshot_active: Res<crate::snapshot::SnapshotInProgress>,
    grid: Res<GridResource>,
    mut gizmos: Gizmos<OriginAxesGizmos>,
) {
    if snapshot_active.0 || !prefs.show_origin_axes {
        return;
    }
    let fade = triad_fade(origin_near_count(&grid));
    if fade < 0.05 {
        return;
    }
    let len = 1.0;
    gizmos.line(Vec3::ZERO, Vec3::X * len, theme::AXIS_X.with_alpha(fade));
    gizmos.line(Vec3::ZERO, Vec3::Y * len, theme::AXIS_Y.with_alpha(fade));
    gizmos.line(Vec3::ZERO, Vec3::Z * len, theme::AXIS_Z.with_alpha(fade));
}

/// Soft radial vignette painted over the 3D canvas. Fakes a fullscreen
/// gradient with a 5-vertex egui mesh (4 dark corners + transparent center)
/// so the canvas edges fall into shadow and the eye is drawn toward the
/// model. Drawn on the egui `Background` layer so it sits below every UI
/// surface but above the 3D pass. Gated on the same chrome toggle as the dot
/// grid (`show_floor_grid`) so users can kill all decorative chrome at once.
fn vignette_system(
    mut contexts: bevy_egui::EguiContexts,
    prefs: Res<Preferences>,
    theme: Res<Theme>,
    snapshot_active: Res<SnapshotInProgress>,
) {
    if snapshot_active.0 || !prefs.show_floor_grid {
        return;
    }
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let rect = crate::ui::canvas_rect(ctx);
    if rect.width() < 4.0 || rect.height() < 4.0 {
        return;
    }
    let corner_alpha = match theme.mode {
        crate::theme::ThemeMode::Dark => crate::ui::tokens::alpha::VIGNETTE_DARK,
        crate::theme::ThemeMode::Light => crate::ui::tokens::alpha::VIGNETTE_LIGHT,
    };
    let corner = bevy_egui::egui::Color32::from_black_alpha(corner_alpha);
    let center = bevy_egui::egui::Color32::TRANSPARENT;
    let layer = bevy_egui::egui::LayerId::new(
        bevy_egui::egui::Order::Background,
        bevy_egui::egui::Id::new("vignette"),
    );
    let painter = ctx.layer_painter(layer);

    let mut mesh = bevy_egui::egui::Mesh::default();
    mesh.colored_vertex(rect.center(), center);
    mesh.colored_vertex(rect.left_top(), corner);
    mesh.colored_vertex(rect.right_top(), corner);
    mesh.colored_vertex(rect.right_bottom(), corner);
    mesh.colored_vertex(rect.left_bottom(), corner);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    mesh.add_triangle(0, 3, 4);
    mesh.add_triangle(0, 4, 1);
    painter.add(bevy_egui::egui::Shape::mesh(mesh));
}

/// Per-frame perf-warning latch. Fires a one-shot toast the first time the
/// scene crosses either the cell-count or chunk-count threshold; clears the
/// latch once both counters fall below 80 % of their thresholds. Cheap to
/// run every frame — it's a couple of integer compares.
fn perf_warn_system(mut grid: ResMut<GridResource>, mut toasts: ResMut<Toasts>) {
    if !grid.is_changed() {
        return;
    }
    let cells = grid.total_count;
    let chunks = grid.chunks.len() as u32;
    if grid.warned_large {
        if large_scene_warning_cleared(cells, chunks) {
            grid.warned_large = false;
        }
    } else if large_scene_threshold_crossed(cells, chunks) {
        toasts.info("Large scene — performance may degrade.");
        grid.warned_large = true;
    }
}

fn font_setup(mut contexts: bevy_egui::EguiContexts, mut done: Local<bool>) {
    if *done {
        return;
    }
    if let Ok(ctx) = contexts.ctx_mut() {
        install_fonts(ctx);
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        *done = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_dot_alpha_peaks_at_center_and_zero_at_rim() {
        let half_sq = 32.0_f32.powi(2);
        let base = 0.22;
        assert!((floor_dot_alpha(0.0, half_sq, base) - base).abs() < 1e-6);
        assert!(floor_dot_alpha(half_sq, half_sq, base).abs() < 1e-6);
        assert!(floor_dot_alpha(half_sq + 1.0, half_sq, base).abs() < 1e-6);
    }

    #[test]
    fn floor_dot_tick_grows_with_distance_and_stays_sub_pixel() {
        assert!(floor_dot_tick(10.0) < floor_dot_tick(100.0));
        for d in [1.0_f32, 11.0, 32.0, 200.0] {
            let pixels = floor_dot_tick(d) / (d * 0.001);
            assert!(pixels <= 1.0, "arm is {pixels}px at distance {d}");
        }
    }

    #[test]
    fn floor_dot_alpha_decays_quadratically() {
        let half_sq = 100.0_f32;
        let base = 1.0;
        let near = floor_dot_alpha(25.0, half_sq, base);
        let far = floor_dot_alpha(75.0, half_sq, base);
        assert!(near > far);
        assert!(near > 0.0 && far > 0.0);
    }

    #[test]
    fn floor_dot_alpha_never_negative() {
        for d in 0..200 {
            let d = d as f32;
            let a = floor_dot_alpha(d * d, 50.0 * 50.0, 0.3);
            assert!(a >= 0.0, "alpha negative at d={d}: {a}");
        }
    }

    #[test]
    fn triad_fade_full_on_empty_scene() {
        assert!((triad_fade(0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn triad_fade_zero_when_packed() {
        assert!(triad_fade(8).abs() < 1e-6);
        assert!(triad_fade(99).abs() < 1e-6);
    }

    #[test]
    fn triad_fade_monotonically_decreases() {
        let mut prev = f32::INFINITY;
        for n in 0..=8 {
            let f = triad_fade(n);
            assert!(f <= prev + 1e-6, "non-monotone at n={n}");
            prev = f;
        }
    }

    #[test]
    fn origin_near_count_empty_is_zero() {
        assert_eq!(origin_near_count(&VoxelGrid::default()), 0);
    }

    #[test]
    fn origin_near_count_counts_only_inside_box() {
        let mut g = VoxelGrid::default();
        let c: roxel::grid::Color8 = [255, 0, 0, 255];
        // Inside the box (x,z ∈ [-4,4], y ∈ [0,4]).
        g.set(IVec3::new(0, 0, 0), Some(c));
        g.set(IVec3::new(-4, 4, 4), Some(c));
        g.set(IVec3::new(4, 0, -4), Some(c));
        // Outside on each axis — must not count.
        g.set(IVec3::new(5, 0, 0), Some(c));
        g.set(IVec3::new(0, 5, 0), Some(c));
        g.set(IVec3::new(0, 0, -5), Some(c));
        assert_eq!(origin_near_count(&g), 3);
    }

    #[test]
    fn origin_near_count_caps_at_eight() {
        let mut g = VoxelGrid::default();
        let c: roxel::grid::Color8 = [0, 255, 0, 255];
        // Fill more than 8 cells inside the box.
        let mut placed = 0;
        'fill: for x in -4..=4 {
            for z in -4..=4 {
                g.set(IVec3::new(x, 0, z), Some(c));
                placed += 1;
                if placed >= 12 {
                    break 'fill;
                }
            }
        }
        assert_eq!(origin_near_count(&g), 8);
    }

    #[test]
    fn origin_near_count_does_not_scan_distant_voxels() {
        // Far-away voxels (the perf-bug scenario) must leave the count at 0,
        // and we never touch them — bounded probe only reads the origin box.
        let mut g = VoxelGrid::default();
        let c: roxel::grid::Color8 = [0, 0, 255, 255];
        g.set(IVec3::new(500, 0, 500), Some(c));
        g.set(IVec3::new(-300, 10, 200), Some(c));
        assert_eq!(origin_near_count(&g), 0);
    }
}
