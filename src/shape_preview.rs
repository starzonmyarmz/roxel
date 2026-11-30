use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParam;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use std::collections::HashSet;

use crate::mesh::srgb_to_linear;
use crate::preview::{PreviewGizmos, accent_outline_color};
use crate::theme::Theme;
use crate::tools::{
    CurrentColor, ExtraColors, ShapeOptions, ShapeState, Tool, ToolState, color_pool, sample_color,
};
use crate::ui::tokens::alpha;
use roxel::grid::Color8;
use roxel::shapes::{ShapePrimitive, compute_shape_cells};

#[derive(Component)]
pub struct ShapePreview;

#[derive(Resource)]
pub struct ShapePreviewHandles {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
}

pub fn spawn_shape_preview(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mesh = meshes.add(empty_mesh());
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE.with_alpha(alpha::unit(alpha::GHOST)),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        Transform::default(),
        Visibility::Hidden,
        ShapePreview,
    ));
    commands.insert_resource(ShapePreviewHandles { mesh, material });
}

fn empty_mesh() -> Mesh {
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, Vec::<[f32; 3]>::new());
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, Vec::<[f32; 3]>::new());
    m.insert_indices(Indices::U32(vec![]));
    m
}

#[derive(SystemParam)]
pub struct ShapePreviewInputs<'w> {
    tool: Res<'w, ToolState>,
    options: Res<'w, ShapeOptions>,
    state: Res<'w, ShapeState>,
    color: Res<'w, CurrentColor>,
    extras: Res<'w, ExtraColors>,
    handles: Res<'w, ShapePreviewHandles>,
    flyby: Res<'w, crate::camera::FlybyState>,
    theme: Res<'w, Theme>,
    snapshot: Res<'w, crate::snapshot::SnapshotInProgress>,
    mirror: Res<'w, crate::mirror::Mirror>,
}

#[derive(SystemParam)]
pub struct ShapePreviewAssets<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
}

#[derive(PartialEq)]
struct PreviewKey {
    primitive: ShapePrimitive,
    c1: IVec3,
    c2: IVec3,
    axis: usize,
    thickness: i32,
    normal_sign: i32,
    pool: Vec<Color8>,
    mirror: crate::mirror::Mirror,
}

#[derive(Default)]
pub struct PreviewCache {
    key: Option<PreviewKey>,
    segments: Vec<(Vec3, Vec3)>,
}

pub fn shape_preview_system(
    inputs: ShapePreviewInputs,
    mut assets: ShapePreviewAssets,
    mut q: Query<&mut Visibility, With<ShapePreview>>,
    mut gizmos: Gizmos<PreviewGizmos>,
    mut cache: Local<PreviewCache>,
) {
    let Ok(mut vis) = q.single_mut() else { return };

    if inputs.flyby.active
        || inputs.snapshot.0
        || inputs.tool.current != Tool::Shape
        || inputs.state.drag.is_idle()
    {
        *vis = Visibility::Hidden;
        return;
    }

    let (Some(anchor), Some(c1), Some(c2)) = (
        inputs.state.drag.anchor,
        inputs.state.drag.corner1,
        inputs.state.drag.corner2,
    ) else {
        *vis = Visibility::Hidden;
        return;
    };

    let pool = color_pool(inputs.color.0, &inputs.extras.0);
    let key = PreviewKey {
        primitive: inputs.options.primitive,
        c1,
        c2,
        axis: anchor.axis,
        thickness: inputs.state.drag.thickness,
        normal_sign: inputs.state.drag.normal_sign,
        pool,
        mirror: *inputs.mirror,
    };
    if cache.key.as_ref() != Some(&key) {
        let Some(mut mesh) = assets.meshes.get_mut(&inputs.handles.mesh) else {
            *vis = Visibility::Hidden;
            return;
        };
        let shape = compute_shape_cells(
            key.primitive,
            c1,
            c2,
            key.axis,
            key.thickness,
            key.normal_sign,
        );
        let cells = mirrored_cells(&shape, &key.mirror);
        let multi = key.pool.len() > 1;
        let (positions, normals, indices) = build_cubes_mesh(&cells);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        if multi {
            mesh.insert_attribute(
                Mesh::ATTRIBUTE_COLOR,
                build_cube_vertex_colors(&cells, &key.pool, &key.mirror),
            );
        } else {
            mesh.remove_attribute(Mesh::ATTRIBUTE_COLOR.id);
        }
        mesh.insert_indices(Indices::U32(indices));

        if let Some(mut m) = assets.materials.get_mut(&inputs.handles.material) {
            if multi {
                // White base lets vertex colors show through unmodified.
                m.base_color = Color::WHITE.with_alpha(alpha::unit(alpha::GHOST));
            } else {
                let c = inputs.color.0;
                m.base_color = Color::srgba(
                    c[0] as f32 / 255.0,
                    c[1] as f32 / 255.0,
                    c[2] as f32 / 255.0,
                    alpha::unit(alpha::GHOST),
                );
            }
        }

        cache.segments = silhouette_segments(&cells);
        cache.key = Some(key);
    }

    let color = accent_outline_color(&inputs.theme);
    for &(a, b) in &cache.segments {
        gizmos.line(a, b, color);
    }

    *vis = Visibility::Visible;
}

/// `cells` plus their mirror images, each once.
fn mirrored_cells(cells: &[IVec3], mirror: &crate::mirror::Mirror) -> Vec<IVec3> {
    if !mirror.any() {
        return cells.to_vec();
    }
    let mut seen = HashSet::new();
    cells
        .iter()
        .flat_map(|&c| mirror.images(c))
        .filter(|&c| c.y >= 0 && seen.insert(c))
        .collect()
}

fn silhouette_segments(cells: &[IVec3]) -> Vec<(Vec3, Vec3)> {
    const OFFSETS: [(usize, f32, IVec3); 6] = [
        (0, 1.0, IVec3::X),
        (0, 0.0, IVec3::NEG_X),
        (1, 1.0, IVec3::Y),
        (1, 0.0, IVec3::NEG_Y),
        (2, 1.0, IVec3::Z),
        (2, 0.0, IVec3::NEG_Z),
    ];
    const UV: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let set: HashSet<IVec3> = cells.iter().copied().collect();
    let mut out = Vec::new();
    for &cell in cells {
        let p = cell.as_vec3();
        for &(axis, face_coord, normal) in &OFFSETS {
            if set.contains(&(cell + normal)) {
                continue;
            }
            let u_axis = (axis + 1) % 3;
            let v_axis = (axis + 2) % 3;
            let corners = UV.map(|uv| {
                let mut a = [0.0f32; 3];
                a[axis] = face_coord;
                a[u_axis] = uv[0];
                a[v_axis] = uv[1];
                p + Vec3::from_array(a)
            });
            let mut u_unit = IVec3::ZERO;
            u_unit[u_axis] = 1;
            let mut v_unit = IVec3::ZERO;
            v_unit[v_axis] = 1;
            let edges: [(usize, usize, IVec3); 4] = [
                (0, 1, -v_unit),
                (1, 2, u_unit),
                (2, 3, v_unit),
                (3, 0, -u_unit),
            ];
            for (a, b, tangent) in edges {
                let neighbor = cell + tangent;
                let neighbor_face_exposed =
                    set.contains(&neighbor) && !set.contains(&(neighbor + normal));
                if neighbor_face_exposed {
                    continue;
                }
                out.push((corners[a], corners[b]));
            }
        }
    }
    out
}

/// Per-vertex RGBA colors matching [`build_cubes_mesh`]'s vertices, sampled
/// deterministically from `pool` so the dithered preview matches what
/// `shape_commit` will write. Linear-space — Bevy expects linear vertex
/// colors (sRGB tonemapped at the final blit, see mesh::srgb_to_linear).
pub(crate) fn build_cube_vertex_colors(
    cells: &[IVec3],
    pool: &[roxel::grid::Color8],
    mirror: &crate::mirror::Mirror,
) -> Vec<[f32; 4]> {
    exposed_faces(cells)
        .into_iter()
        .flat_map(|(c, _)| {
            let s = sample_color(mirror.color_key(c), pool);
            let lin = [
                srgb_to_linear(s[0] as f32 / 255.0),
                srgb_to_linear(s[1] as f32 / 255.0),
                srgb_to_linear(s[2] as f32 / 255.0),
                1.0,
            ];
            [lin; 4]
        })
        .collect()
}

/// Each face of `cells` not shared with another cell, as (cell, index into
/// `FACES`). Shared faces are coplanar pairs inside the ghost that would
/// z-fight and stack translucency.
fn exposed_faces(cells: &[IVec3]) -> Vec<(IVec3, usize)> {
    let set: HashSet<IVec3> = cells.iter().copied().collect();
    cells
        .iter()
        .flat_map(|&c| (0..FACES.len()).map(move |f| (c, f)))
        .filter(|&(c, f)| {
            let n = FACES[f].0;
            !set.contains(&(c + IVec3::new(n[0] as i32, n[1] as i32, n[2] as i32)))
        })
        .collect()
}

pub(crate) fn build_cubes_mesh(cells: &[IVec3]) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>) {
    let faces = exposed_faces(cells);
    let mut pos = Vec::with_capacity(faces.len() * 4);
    let mut nor = Vec::with_capacity(faces.len() * 4);
    let mut idx = Vec::with_capacity(faces.len() * 6);
    for (c, f) in faces {
        let (n, corners) = &FACES[f];
        let base = c.as_vec3();
        let start = pos.len() as u32;
        for corner in corners {
            pos.push((base + Vec3::from_array(*corner)).to_array());
            nor.push(*n);
        }
        idx.extend([start, start + 2, start + 1, start, start + 3, start + 2]);
    }
    (pos, nor, idx)
}

const FACES: [([f32; 3], [[f32; 3]; 4]); 6] = [
    (
        [1.0, 0.0, 0.0],
        [
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 0.0],
        ],
    ),
    (
        [-1.0, 0.0, 0.0],
        [
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 1.0],
            [0.0, 0.0, 1.0],
        ],
    ),
    (
        [0.0, 1.0, 0.0],
        [
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ],
    ),
    (
        [0.0, -1.0, 0.0],
        [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
        ],
    ),
    (
        [0.0, 0.0, 1.0],
        [
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0],
            [1.0, 0.0, 1.0],
        ],
    ),
    (
        [0.0, 0.0, -1.0],
        [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silhouette_segments_outline_every_edge_of_a_lone_cube() {
        assert_eq!(silhouette_segments(&[IVec3::ZERO]).len(), 24);
    }

    #[test]
    fn mirrored_cells_add_each_reflection_once() {
        let mut mirror = crate::mirror::Mirror::default();
        mirror.toggle(crate::mirror::MirrorAxis::X);
        mirror.place(Some((IVec3::ZERO, IVec3::new(4, 0, 0))));
        let cells = [
            IVec3::new(1, 0, 0),
            IVec3::new(2, 0, 0),
            IVec3::new(3, 0, 0),
        ];
        let out = mirrored_cells(&cells, &mirror);
        assert_eq!(out.len(), 3);
        let out = mirrored_cells(&[IVec3::ZERO], &mirror);
        assert_eq!(out, vec![IVec3::ZERO, IVec3::new(4, 0, 0)]);
    }

    fn block(n: i32) -> Vec<IVec3> {
        (0..n)
            .flat_map(|x| (0..n).flat_map(move |y| (0..n).map(move |z| IVec3::new(x, y, z))))
            .collect()
    }

    #[test]
    fn silhouette_segments_of_a_block_trace_only_its_outer_edges() {
        let segments = silhouette_segments(&block(2));
        assert_eq!(segments.len(), 48, "12 edges × 2 units × 2 faces each");
        let on_rim = |v: f32| v == 0.0 || v == 2.0;
        for &(a, b) in &segments {
            for p in [a, b] {
                let rim = [p.x, p.y, p.z].into_iter().filter(|&v| on_rim(v)).count();
                assert!(rim >= 2, "segment {a:?}–{b:?} isn't on a block edge");
            }
        }
    }

    #[test]
    fn build_cubes_mesh_winds_front_faces_counter_clockwise() {
        let (pos, nor, idx) = build_cubes_mesh(&[IVec3::ZERO]);
        for tri in idx.chunks(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| Vec3::from_array(pos[i as usize]));
            let n = Vec3::from_array(nor[tri[0] as usize]);
            assert!(
                (b - a).cross(c - a).dot(n) > 0.0,
                "triangle {tri:?} faces inward"
            );
        }
    }

    #[test]
    fn build_cubes_mesh_skips_faces_shared_between_cells() {
        let (pos, _, idx) = build_cubes_mesh(&[IVec3::ZERO, IVec3::X]);
        assert_eq!(pos.len(), 10 * 4);
        assert_eq!(idx.len(), 10 * 6);
        let on_seam = |q: &[[f32; 3]]| q.iter().all(|p| p[0] == 1.0);
        assert!(!pos.chunks(4).any(on_seam));
        let colors = build_cube_vertex_colors(
            &[IVec3::ZERO, IVec3::X],
            &[[255, 0, 0, 255]],
            &crate::mirror::Mirror::default(),
        );
        assert_eq!(colors.len(), pos.len());
    }

    #[test]
    fn build_cubes_mesh_emits_six_quads_per_cell_at_its_offset() {
        let cells = [IVec3::new(0, 0, 0), IVec3::new(3, 1, -2)];
        let (pos, nor, idx) = build_cubes_mesh(&cells);
        assert_eq!(pos.len(), 48);
        assert_eq!(nor.len(), 48);
        assert_eq!(idx.len(), 72);
        assert!(idx.iter().all(|&i| (i as usize) < pos.len()));
        for (n, cell) in cells.iter().enumerate() {
            let lo = cell.as_vec3();
            for p in &pos[n * 24..(n + 1) * 24] {
                let v = Vec3::from_array(*p);
                assert!(v.cmpge(lo).all() && v.cmple(lo + Vec3::ONE).all());
            }
        }
        for n in &nor {
            assert_eq!(Vec3::from_array(*n).length(), 1.0);
        }
    }

    #[test]
    fn build_cubes_mesh_normals_point_away_from_the_cell_center() {
        let (pos, nor, _) = build_cubes_mesh(&[IVec3::ZERO]);
        let center = Vec3::splat(0.5);
        for (p, n) in pos.iter().zip(&nor) {
            let out = Vec3::from_array(*p) - center;
            assert!(out.dot(Vec3::from_array(*n)) > 0.0);
        }
    }

    #[test]
    fn cube_vertex_colors_match_what_the_commit_samples() {
        let cells = block(3);
        let pool: Vec<Color8> = vec![[255, 0, 0, 255], [0, 128, 255, 255], [10, 200, 30, 255]];
        let colors = build_cube_vertex_colors(&cells, &pool, &crate::mirror::Mirror::default());
        let faces = exposed_faces(&cells);
        assert_eq!(colors.len(), faces.len() * 4);
        for (quad, &(cell, _)) in colors.chunks(4).zip(&faces) {
            let s = sample_color(cell, &pool);
            let expected = [
                srgb_to_linear(s[0] as f32 / 255.0),
                srgb_to_linear(s[1] as f32 / 255.0),
                srgb_to_linear(s[2] as f32 / 255.0),
                1.0,
            ];
            assert!(quad.iter().all(|c| *c == expected));
        }
    }

    #[test]
    fn silhouette_segments_skip_the_seam_between_coplanar_faces() {
        let segments = silhouette_segments(&[IVec3::ZERO, IVec3::X]);
        assert_eq!(segments.len(), 32);
        let seam = |&(a, b): &(Vec3, Vec3)| a.x == 1.0 && b.x == 1.0;
        assert!(!segments.iter().any(seam));
    }
}
