use crate::grid::{Color8, VoxelGrid};
use glam::IVec3;
use std::collections::HashSet;

/// A quarter turn about the vertical (Y) axis, as seen from above.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Clockwise,
    Counterclockwise,
}

/// A one-shot, in-place transform of the cells inside a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    Rotate(Turn),
    /// Reverses the box along one axis (0 = X, 1 = Y, 2 = Z).
    Flip(usize),
}

/// `transform` applied to the inclusive cell box `min..=max`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoxTransform {
    pub transform: Transform,
    pub min: IVec3,
    pub max: IVec3,
}

impl BoxTransform {
    pub fn new(transform: Transform, a: IVec3, b: IVec3) -> Self {
        Self {
            transform,
            min: a.min(b),
            max: a.max(b),
        }
    }

    fn extents(&self) -> IVec3 {
        self.max - self.min + 1
    }

    /// The box the transformed cells occupy.
    pub fn bounds(&self) -> (IVec3, IVec3) {
        let old = self.extents();
        let new = match self.transform {
            Transform::Rotate(_) => IVec3::new(old.z, old.y, old.x),
            Transform::Flip(_) => old,
        };
        let min = self.min + (old - new) / 2;
        (min, min + new - 1)
    }

    pub fn apply(&self, p: IVec3) -> IVec3 {
        let l = p - self.min;
        let e = self.extents();
        let local = match self.transform {
            Transform::Rotate(Turn::Clockwise) => IVec3::new(e.z - 1 - l.z, l.y, l.x),
            Transform::Rotate(Turn::Counterclockwise) => IVec3::new(l.z, l.y, e.x - 1 - l.x),
            Transform::Flip(axis) => {
                let mut l = l;
                l[axis] = e[axis] - 1 - l[axis];
                l
            }
        };
        self.bounds().0 + local
    }
}

/// The writes (clears, then sets) that carry the voxels at `sources` to their
/// transformed cells. `None` when a voxel would land below the floor or on an
/// occupied cell outside `sources`.
pub fn plan(
    grid: &VoxelGrid,
    sources: impl IntoIterator<Item = IVec3>,
    t: &BoxTransform,
) -> Option<Vec<(IVec3, Option<Color8>)>> {
    let moved: Vec<(IVec3, Color8)> = sources
        .into_iter()
        .filter_map(|p| grid.get(p).map(|c| (p, c)))
        .collect();
    let from: HashSet<IVec3> = moved.iter().map(|(p, _)| *p).collect();
    let mut writes: Vec<(IVec3, Option<Color8>)> = moved.iter().map(|(p, _)| (*p, None)).collect();
    for &(p, c) in &moved {
        let q = t.apply(p);
        if q.y < 0 || (!from.contains(&q) && grid.get(q).is_some()) {
            return None;
        }
        writes.push((q, Some(c)));
    }
    Some(writes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Color8 = [255, 0, 0, 255];
    const BLUE: Color8 = [0, 0, 255, 255];

    fn cw(a: IVec3, b: IVec3) -> BoxTransform {
        BoxTransform::new(Transform::Rotate(Turn::Clockwise), a, b)
    }

    fn ccw(a: IVec3, b: IVec3) -> BoxTransform {
        BoxTransform::new(Transform::Rotate(Turn::Counterclockwise), a, b)
    }

    #[test]
    fn clockwise_turns_back_toward_right_seen_from_above() {
        // Top view: +X is right and -Z is up on screen, so clockwise carries
        // the back edge (min Z) to the right edge (max X).
        let t = cw(IVec3::ZERO, IVec3::new(2, 0, 2));
        assert_eq!(t.apply(IVec3::new(1, 0, 0)), IVec3::new(2, 0, 1));
        assert_eq!(t.apply(IVec3::new(2, 0, 1)), IVec3::new(1, 0, 2));
        assert_eq!(t.apply(IVec3::new(1, 0, 1)), IVec3::new(1, 0, 1));
    }

    #[test]
    fn rotation_keeps_height() {
        let t = cw(IVec3::new(0, 3, 0), IVec3::new(4, 7, 1));
        let (min, max) = t.bounds();
        assert_eq!((min.y, max.y), (3, 7));
        assert_eq!(t.apply(IVec3::new(0, 5, 0)).y, 5);
    }

    #[test]
    fn rotation_swaps_width_and_depth_about_the_center() {
        let t = cw(IVec3::new(0, 0, 0), IVec3::new(4, 0, 0));
        assert_eq!(t.bounds(), (IVec3::new(2, 0, -2), IVec3::new(2, 0, 2)));
    }

    #[test]
    fn rotated_cells_fill_the_rotated_box() {
        for max in [
            IVec3::new(3, 1, 0),
            IVec3::new(2, 0, 5),
            IVec3::new(4, 2, 4),
        ] {
            for t in [cw(IVec3::ZERO, max), ccw(IVec3::ZERO, max)] {
                let (lo, hi) = t.bounds();
                let mut seen = HashSet::new();
                for x in 0..=max.x {
                    for y in 0..=max.y {
                        for z in 0..=max.z {
                            let q = t.apply(IVec3::new(x, y, z));
                            assert!(q.cmpge(lo).all() && q.cmple(hi).all(), "{q} outside");
                            assert!(seen.insert(q), "{q} hit twice");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn opposite_turns_and_four_turns_return_home() {
        for (min, max) in [
            (IVec3::new(0, 0, 0), IVec3::new(3, 0, 0)),
            (IVec3::new(-5, 2, 7), IVec3::new(-1, 4, 8)),
            (IVec3::new(1, 0, 1), IVec3::new(4, 0, 4)),
        ] {
            let p = min;
            let a = cw(min, max);
            let (bmin, bmax) = a.bounds();
            let back = ccw(bmin, bmax);
            assert_eq!(back.bounds(), (min, max));
            assert_eq!(back.apply(a.apply(p)), p);

            let (mut lo, mut hi, mut q) = (min, max, p);
            for _ in 0..4 {
                let t = cw(lo, hi);
                q = t.apply(q);
                (lo, hi) = t.bounds();
            }
            assert_eq!((lo, hi, q), (min, max, p));
        }
    }

    #[test]
    fn flip_reverses_one_axis_in_place() {
        let t = BoxTransform::new(Transform::Flip(0), IVec3::new(2, 0, 0), IVec3::new(5, 3, 1));
        assert_eq!(t.bounds(), (IVec3::new(2, 0, 0), IVec3::new(5, 3, 1)));
        assert_eq!(t.apply(IVec3::new(2, 1, 1)), IVec3::new(5, 1, 1));
        assert_eq!(t.apply(IVec3::new(4, 1, 0)), IVec3::new(3, 1, 0));
        let y = BoxTransform::new(Transform::Flip(1), IVec3::new(0, 1, 0), IVec3::new(0, 4, 0));
        assert_eq!(y.apply(IVec3::new(0, 1, 0)), IVec3::new(0, 4, 0));
    }

    #[test]
    fn plan_moves_voxels_and_clears_what_they_left() {
        let mut grid = VoxelGrid::default();
        grid.set(IVec3::new(0, 0, 0), Some(RED));
        grid.set(IVec3::new(1, 0, 0), Some(BLUE));
        let t = BoxTransform::new(Transform::Flip(0), IVec3::ZERO, IVec3::new(2, 0, 0));
        let writes = plan(&grid, (0..=2).map(|x| IVec3::new(x, 0, 0)), &t).unwrap();
        for (p, c) in writes {
            grid.set(p, c);
        }
        assert_eq!(grid.get(IVec3::new(0, 0, 0)), None);
        assert_eq!(grid.get(IVec3::new(1, 0, 0)), Some(BLUE));
        assert_eq!(grid.get(IVec3::new(2, 0, 0)), Some(RED));
    }

    #[test]
    fn plan_refuses_to_land_below_the_floor() {
        let mut grid = VoxelGrid::default();
        grid.set(IVec3::new(0, 3, 0), Some(RED));
        let t = BoxTransform::new(
            Transform::Flip(1),
            IVec3::new(0, -2, 0),
            IVec3::new(0, 3, 0),
        );
        assert!(plan(&grid, [IVec3::new(0, 3, 0)], &t).is_none());
    }

    #[test]
    fn plan_refuses_to_overwrite_voxels_outside_the_sources() {
        let mut grid = VoxelGrid::default();
        grid.set(IVec3::new(0, 0, 0), Some(RED));
        grid.set(IVec3::new(2, 0, 0), Some(BLUE));
        let t = BoxTransform::new(Transform::Flip(0), IVec3::ZERO, IVec3::new(2, 0, 0));
        assert!(plan(&grid, [IVec3::new(0, 0, 0)], &t).is_none());
        assert!(plan(&grid, [IVec3::new(0, 0, 0), IVec3::new(2, 0, 0)], &t).is_some());
    }
}
