use bevy::ecs::system::SystemParam;
use bevy::gizmos::config::{GizmoConfigGroup, GizmoConfigStore};
use bevy::prelude::*;
use bevy::reflect::Reflect;
use bevy::window::PrimaryWindow;
use bevy_egui::EguiContexts;
use bevy_panorbit_camera::PanOrbitCamera;

use crate::GridResource;
use crate::mesh::PreviewHide;
use crate::picking::{cursor_ray, pick};
use crate::theme::Theme;
use crate::tools::{
    CurrentColor, ExtraColors, PointerState, Tool, ToolState, color_pool, sample_color,
};
use crate::ui::tokens::alpha;
use roxel::grid::Color8;

/// Dedicated gizmo group for tool preview outlines (brush ghost, erase/paint
/// target highlight, shape silhouette). Uses `depth_bias = -1.0` so the outline
/// always reads on top of adjacent voxel geometry — without this, edges flush
/// against a neighboring voxel's face get z-occluded and the affordance
/// disappears.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct PreviewGizmos;

pub fn configure_preview_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<PreviewGizmos>();
    config.depth_bias = -1.0;
    config.line.width = 2.5;
    config.line.perspective = false;
}

/// Tool preview outline color. Theme-driven near-neutral with reduced
/// alpha — coral fights voxel colors, pure black/white over off-white text
/// is too saturated, and full-opacity text is still too loud on small
/// shapes. 0.55 alpha keeps the outline readable without dominating.
pub fn accent_outline_color(theme: &Theme) -> Color {
    let c = theme.text;
    Color::srgba(
        c.r() as f32 / 255.0,
        c.g() as f32 / 255.0,
        c.b() as f32 / 255.0,
        alpha::unit(alpha::PREVIEW_OUTLINE),
    )
}

#[derive(SystemParam)]
pub struct StrokeGates<'w> {
    pub pointer: Res<'w, PointerState>,
    pub shape: Res<'w, crate::tools::ShapeState>,
    pub theme: Res<'w, Theme>,
    pub snapshot: Res<'w, crate::snapshot::SnapshotInProgress>,
}

#[derive(SystemParam)]
pub struct BrushColors<'w> {
    pub color: Res<'w, CurrentColor>,
    pub extras: Res<'w, ExtraColors>,
}

#[derive(SystemParam)]
pub struct BrushPreviewInput<'w, 's> {
    pub keys: Res<'w, ButtonInput<KeyCode>>,
    pub mouse: Res<'w, ButtonInput<MouseButton>>,
    pub cameras: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<PanOrbitCamera>>,
    pub windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
}

#[derive(SystemParam)]
pub struct BrushPreviewWorld<'w, 's> {
    pub grid: Res<'w, GridResource>,
    pub tool: Res<'w, ToolState>,
    pub flyby: Res<'w, crate::camera::FlybyState>,
    pub mat_handle: Res<'w, BrushPreviewMaterial>,
    pub materials: ResMut<'w, Assets<StandardMaterial>>,
    pub hide: ResMut<'w, PreviewHide>,
    pub gizmo_view: crate::ui::GizmoView<'w>,
    pub mirror: Res<'w, crate::mirror::Mirror>,
    pub ghost_color: Local<'s, Option<Color8>>,
}

#[derive(Component)]
pub struct BrushPreview;

#[derive(Resource)]
pub struct BrushPreviewMaterial(pub Handle<StandardMaterial>);

pub fn spawn_brush_preview(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mesh = meshes.add(Mesh::from(Cuboid::new(1.0, 1.0, 1.0)));
    let mat = materials.add(StandardMaterial {
        base_color: Color::WHITE.with_alpha(alpha::unit(alpha::GHOST)),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(mat.clone()),
        Transform::default(),
        Visibility::Hidden,
        BrushPreview,
    ));
    commands.insert_resource(BrushPreviewMaterial(mat));
}

pub fn brush_preview_system(
    mut contexts: EguiContexts,
    input: BrushPreviewInput,
    mut world: BrushPreviewWorld,
    colors: BrushColors,
    gates: StrokeGates,
    mut q: Query<(&mut Transform, &mut Visibility), With<BrushPreview>>,
    mut gizmos: Gizmos<PreviewGizmos>,
) {
    let theme = *gates.theme;
    let BrushColors { color, extras } = colors;
    let Ok((mut tf, mut vis)) = q.single_mut() else {
        return;
    };

    let clear = |vis: &mut Visibility, hide: &mut PreviewHide| {
        *vis = Visibility::Hidden;
        hide.set(None);
        hide.set_recolor(None);
    };

    if world.flyby.active
        || crate::ui::egui_wants_pointer(&mut contexts)
        || world.gizmo_view.drag.active
        || world.gizmo_view.rect.contains_cursor(&input.windows)
        || input.keys.pressed(KeyCode::Space)
        || input.mouse.pressed(MouseButton::Right)
        || gates.pointer.stroking
        || gates.snapshot.0
    {
        clear(&mut vis, &mut world.hide);
        return;
    }

    let Some((origin, dir)) = cursor_ray(&input.cameras, &input.windows) else {
        clear(&mut vis, &mut world.hide);
        return;
    };
    let Some(hit) = pick(&world.grid, origin, dir) else {
        clear(&mut vis, &mut world.hide);
        return;
    };

    let show_brush_ghost = match world.tool.current {
        Tool::Brush => true,
        Tool::Shape => gates.shape.drag.is_idle(),
        _ => false,
    };
    if show_brush_ghost {
        world.hide.set(None);
        world.hide.set_recolor(None);
        let target = hit.cell + hit.normal;
        if !world.grid.in_bounds(target) {
            *vis = Visibility::Hidden;
            return;
        }
        let pool = color_pool(color.0, &extras.0);
        let c = sample_color(world.mirror.color_key(target), &pool);
        let pos = target.as_vec3() + Vec3::splat(0.5);
        *tf = Transform::from_translation(pos);
        *vis = Visibility::Visible;
        if *world.ghost_color != Some(c)
            && let Some(mut m) = world.materials.get_mut(&world.mat_handle.0)
        {
            *world.ghost_color = Some(c);
            m.base_color = Color::srgba(
                c[0] as f32 / 255.0,
                c[1] as f32 / 255.0,
                c[2] as f32 / 255.0,
                alpha::unit(alpha::GHOST),
            );
        }
        gizmos.cube(
            Transform::from_translation(pos).with_scale(Vec3::splat(1.01)),
            accent_outline_color(&theme),
        );
        for image in world.mirror.images(target).into_iter().skip(1) {
            if world.grid.in_bounds(image) {
                emit_outline(&mut gizmos, &theme, image);
            }
        }
        return;
    }
    let emit_target_outline = |gizmos: &mut Gizmos<PreviewGizmos>, cell: IVec3| {
        for image in world.mirror.images(cell) {
            if world.grid.get(image).is_some() {
                emit_outline(gizmos, &theme, image);
            }
        }
    };
    match world.tool.current {
        Tool::Erase => {
            *vis = Visibility::Hidden;
            world.hide.set_recolor(None);
            if hit.hit_voxel {
                world.hide.set(Some(hit.cell));
                emit_target_outline(&mut gizmos, hit.cell);
            } else {
                world.hide.set(None);
            }
        }
        Tool::Paint => {
            *vis = Visibility::Hidden;
            world.hide.set(None);
            if hit.hit_voxel {
                let pool = color_pool(color.0, &extras.0);
                let c = sample_color(world.mirror.color_key(hit.cell), &pool);
                world.hide.set_recolor(Some((hit.cell, c)));
                emit_target_outline(&mut gizmos, hit.cell);
            } else {
                world.hide.set_recolor(None);
            }
        }
        _ => {
            clear(&mut vis, &mut world.hide);
        }
    }
}

fn emit_outline(gizmos: &mut Gizmos<PreviewGizmos>, theme: &Theme, cell: IVec3) {
    let pos = cell.as_vec3() + Vec3::splat(0.5);
    gizmos.cube(
        Transform::from_translation(pos).with_scale(Vec3::splat(1.02)),
        accent_outline_color(theme),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn srgb_components(c: Color) -> (f32, f32, f32, f32) {
        let s = c.to_srgba();
        (s.red, s.green, s.blue, s.alpha)
    }

    fn assert_matches_text(theme: &Theme) {
        let (r, g, b, a) = srgb_components(accent_outline_color(theme));
        let er = theme.text.r() as f32 / 255.0;
        let eg = theme.text.g() as f32 / 255.0;
        let eb = theme.text.b() as f32 / 255.0;
        assert!((r - er).abs() < 1e-4);
        assert!((g - eg).abs() < 1e-4);
        assert!((b - eb).abs() < 1e-4);
        assert!(a < 1.0 && a > 0.3, "alpha {a} must be soft, not opaque");
    }

    #[test]
    fn dark_outline_matches_text() {
        assert_matches_text(&Theme::dark());
    }

    #[test]
    fn light_outline_matches_text() {
        assert_matches_text(&Theme::light());
    }
}
