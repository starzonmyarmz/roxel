use bevy::prelude::*;

use crate::GridResource;
use roxel::history::History;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorAxis {
    X,
    Y,
    Z,
}

impl MirrorAxis {
    pub const ALL: [MirrorAxis; 3] = [MirrorAxis::X, MirrorAxis::Y, MirrorAxis::Z];

    pub fn index(self) -> usize {
        match self {
            MirrorAxis::X => 0,
            MirrorAxis::Y => 1,
            MirrorAxis::Z => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            MirrorAxis::X => "X",
            MirrorAxis::Y => "Y",
            MirrorAxis::Z => "Z",
        }
    }
}

/// Cell box the planes go through while the scene is empty, centered on the
/// origin in X/Z and standing on the floor.
const EMPTY_BOUNDS: (IVec3, IVec3) = (IVec3::new(-4, 0, -4), IVec3::new(3, 7, 3));

/// Live symmetry: which axes are on, and where each plane sits. A plane is
/// stored as `min + max` of the model's cell bounds on its axis, so the
/// reflection of cell `c` is `sum - c` and stays integer for odd and even
/// widths alike.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mirror {
    pub axes: [bool; 3],
    sums: [Option<i32>; 3],
    bounds: Option<(IVec3, IVec3)>,
}

impl Mirror {
    pub fn is_on(&self, axis: MirrorAxis) -> bool {
        self.axes[axis.index()]
    }

    pub fn any(&self) -> bool {
        self.axes.contains(&true)
    }

    pub fn toggle(&mut self, axis: MirrorAxis) {
        let i = axis.index();
        self.axes[i] = !self.axes[i];
        self.place(self.bounds);
    }

    /// Put the enabled planes through the center of `bounds`, the model's
    /// occupied cell box (`None` when the scene is empty).
    pub fn place(&mut self, bounds: Option<(IVec3, IVec3)>) {
        self.bounds = bounds;
        let (lo, hi) = bounds.unwrap_or(EMPTY_BOUNDS);
        for i in 0..3 {
            self.sums[i] = self.axes[i].then(|| lo[i] + hi[i]);
        }
    }

    /// `cell` followed by each distinct reflection of it across the enabled
    /// planes: up to 8 cells with all three axes on.
    pub fn images(&self, cell: IVec3) -> Vec<IVec3> {
        let mut out = vec![cell];
        for (axis, sum) in self.sums.iter().enumerate() {
            let Some(sum) = *sum else { continue };
            for i in 0..out.len() {
                let mut q = out[i];
                q[axis] = sum - q[axis];
                if !out.contains(&q) {
                    out.push(q);
                }
            }
        }
        out
    }

    /// The cell whose position picks the color for `cell` and all its
    /// images, so a multi-color pool paints mirror twins alike.
    pub fn color_key(&self, cell: IVec3) -> IVec3 {
        self.images(cell)
            .into_iter()
            .min_by_key(|p| p.to_array())
            .unwrap_or(cell)
    }

    /// The four corners of each enabled plane, in world units, spanning the
    /// model's box plus one cell on each side.
    pub fn plane_quads(&self) -> Vec<(MirrorAxis, [Vec3; 4])> {
        let (lo, hi) = self.bounds.unwrap_or(EMPTY_BOUNDS);
        let lo = lo.as_vec3() - Vec3::ONE;
        let hi = (hi + IVec3::ONE).as_vec3() + Vec3::ONE;
        MirrorAxis::ALL
            .into_iter()
            .filter_map(|axis| {
                let i = axis.index();
                let sum = self.sums[i]?;
                let (u, v) = roxel::shapes::other_axes(i);
                let corner = |a: f32, b: f32| {
                    let mut p = Vec3::ZERO;
                    p[i] = (sum + 1) as f32 * 0.5;
                    p[u] = a;
                    p[v] = b;
                    p
                };
                Some((
                    axis,
                    [
                        corner(lo[u], lo[v]),
                        corner(hi[u], lo[v]),
                        corner(hi[u], hi[v]),
                        corner(lo[u], hi[v]),
                    ],
                ))
            })
            .collect()
    }
}

/// Re-center the planes on the model between strokes, also while mirror is
/// off so turning an axis on starts from the current model. While a stroke is
/// open they stay where it started, so the stroke's own voxels don't drag the
/// center around mid-drag.
pub fn place_mirror_system(
    mut mirror: ResMut<Mirror>,
    mut grid: ResMut<GridResource>,
    history: Res<History>,
) {
    if history.is_open() {
        return;
    }
    let bounds = grid.bypass_change_detection().bounding_box_cached();
    let mut next = *mirror;
    next.place(bounds);
    mirror.set_if_neq(next);
}

pub fn draw_mirror_planes_system(
    mirror: Res<Mirror>,
    snapshot: Res<crate::snapshot::SnapshotInProgress>,
    flyby: Res<crate::camera::FlybyState>,
    mut gizmos: Gizmos,
) {
    if snapshot.0 || flyby.active {
        return;
    }
    for (axis, [a, b, c, d]) in mirror.plane_quads() {
        let color = match axis {
            MirrorAxis::X => Color::srgba(1.0, 0.3, 0.3, 0.6),
            MirrorAxis::Y => Color::srgba(0.3, 1.0, 0.3, 0.6),
            MirrorAxis::Z => Color::srgba(0.3, 0.3, 1.0, 0.6),
        };
        gizmos.linestrip([a, b, c, d, a], color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mirror(axes: [bool; 3], bounds: Option<(IVec3, IVec3)>) -> Mirror {
        let mut m = Mirror { axes, ..default() };
        m.place(bounds);
        m
    }

    #[test]
    fn off_returns_only_the_cell() {
        let m = mirror([false; 3], Some((IVec3::ZERO, IVec3::splat(4))));
        assert_eq!(m.images(IVec3::new(1, 2, 3)), vec![IVec3::new(1, 2, 3)]);
    }

    #[test]
    fn odd_width_reflects_through_the_middle_cell() {
        let m = mirror(
            [true, false, false],
            Some((IVec3::ZERO, IVec3::new(4, 0, 0))),
        );
        assert_eq!(
            m.images(IVec3::new(1, 0, 0)),
            vec![IVec3::new(1, 0, 0), IVec3::new(3, 0, 0)]
        );
        assert_eq!(m.images(IVec3::new(2, 0, 0)), vec![IVec3::new(2, 0, 0)]);
    }

    #[test]
    fn even_width_reflects_between_cells() {
        let m = mirror(
            [true, false, false],
            Some((IVec3::ZERO, IVec3::new(3, 0, 0))),
        );
        assert_eq!(
            m.images(IVec3::new(1, 0, 0)),
            vec![IVec3::new(1, 0, 0), IVec3::new(2, 0, 0)]
        );
    }

    #[test]
    fn color_key_is_shared_by_every_image() {
        let m = mirror([true, false, true], Some((IVec3::ZERO, IVec3::splat(4))));
        let cell = IVec3::new(3, 1, 0);
        let key = m.color_key(cell);
        for image in m.images(cell) {
            assert_eq!(m.color_key(image), key);
        }
        assert_eq!(key, IVec3::new(1, 1, 0));
    }

    #[test]
    fn three_axes_give_eight_distinct_images() {
        let m = mirror([true; 3], Some((IVec3::ZERO, IVec3::splat(9))));
        let images = m.images(IVec3::new(1, 2, 3));
        assert_eq!(images.len(), 8);
        assert!(images.contains(&IVec3::new(8, 7, 6)));
        assert!(images.contains(&IVec3::new(8, 2, 3)));
    }

    #[test]
    fn empty_scene_mirrors_across_the_origin_planes() {
        let m = mirror([true, false, true], None);
        let images = m.images(IVec3::new(0, 0, 2));
        assert_eq!(
            images,
            vec![
                IVec3::new(0, 0, 2),
                IVec3::new(-1, 0, 2),
                IVec3::new(0, 0, -3),
                IVec3::new(-1, 0, -3),
            ]
        );
    }

    #[test]
    fn toggle_places_the_new_plane_on_the_last_bounds() {
        let mut m = mirror([false; 3], Some((IVec3::ZERO, IVec3::new(6, 0, 0))));
        m.toggle(MirrorAxis::X);
        assert!(m.is_on(MirrorAxis::X));
        assert_eq!(
            m.images(IVec3::ZERO),
            vec![IVec3::ZERO, IVec3::new(6, 0, 0)]
        );
        m.toggle(MirrorAxis::X);
        assert!(!m.any());
        assert_eq!(m.images(IVec3::ZERO), vec![IVec3::ZERO]);
    }

    #[test]
    fn plane_quad_sits_on_the_model_center() {
        let m = mirror(
            [true, false, false],
            Some((IVec3::ZERO, IVec3::new(3, 1, 1))),
        );
        let quads = m.plane_quads();
        assert_eq!(quads.len(), 1);
        let (axis, corners) = quads[0];
        assert_eq!(axis, MirrorAxis::X);
        assert!(corners.iter().all(|c| c.x == 2.0));
        assert_eq!(corners[0], Vec3::new(2.0, -1.0, -1.0));
        assert_eq!(corners[2], Vec3::new(2.0, 3.0, 3.0));
    }
}
