//! Polygon queries and operations on closed 2D point loops.

use glam::DVec2;

/// Tolerance below which lengths and cross products are treated as zero.
const EPSILON: f64 = 1e-12;

/// Signed area via the shoelace formula; positive for counter-clockwise winding.
pub fn signed_area(polygon: &[DVec2]) -> f64 {
    let count = polygon.len();
    let twice: f64 = (0..count)
        .map(|idx| polygon[idx].perp_dot(polygon[(idx + 1) % count]))
        .sum();
    twice / 2.0
}

/// Absolute area of the polygon.
pub fn area(polygon: &[DVec2]) -> f64 {
    signed_area(polygon).abs()
}

/// Length of edge `idx`, from point `idx` to the next point.
///
/// # Panics
///
/// Panics if `idx` is out of range.
pub fn edge_len(polygon: &[DVec2], idx: usize) -> f64 {
    polygon[(idx + 1) % polygon.len()].distance(polygon[idx])
}

/// Outward unit normal of edge `idx` for a counter-clockwise polygon.
///
/// Returns [`DVec2::ZERO`] for a degenerate (zero-length) edge.
///
/// # Panics
///
/// Panics if `idx` is out of range.
pub fn edge_normal(polygon: &[DVec2], idx: usize) -> DVec2 {
    let direction = polygon[(idx + 1) % polygon.len()] - polygon[idx];
    let normal = DVec2::new(direction.y, -direction.x);
    normal.try_normalize().unwrap_or(DVec2::ZERO)
}

fn segments_cross(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let side = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
    let (d1, d2, d3, d4) = (side(c, d, a), side(c, d, b), side(a, b, c), side(a, b, d));
    (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0) && d1 != 0.0 && d2 != 0.0 && d3 != 0.0 && d4 != 0.0
}

/// Whether no two non-adjacent edges cross.
pub fn is_simple(polygon: &[DVec2]) -> bool {
    let count = polygon.len();
    for first in 0..count {
        for second in first + 2..count {
            if first == 0 && second == count - 1 {
                continue;
            }
            let (a, b) = (polygon[first], polygon[(first + 1) % count]);
            let (c, d) = (polygon[second], polygon[(second + 1) % count]);
            if segments_cross(a, b, c, d) {
                return false;
            }
        }
    }
    true
}

/// Moves every edge inward by `distance` (negative moves outward), mitering the corners.
///
/// Expects counter-clockwise winding. Returns `None` when an edge collapses or flips, or the result stops being
/// a simple polygon; that is the first event of a straight skeleton.
pub fn inset(polygon: &[DVec2], distance: f64) -> Option<Vec<DVec2>> {
    let count = polygon.len();
    let mut moved = Vec::with_capacity(count);
    for idx in 0..count {
        let before = edge_normal(polygon, (idx + count - 1) % count);
        let after = edge_normal(polygon, idx);
        let sharpness = 1.0 + before.dot(after);
        if sharpness < 0.05 {
            return None; // spike of nearly 180 degrees
        }
        moved.push(polygon[idx] - (before + after) / sharpness * distance);
    }
    for idx in 0..count {
        let next = (idx + 1) % count;
        let original = polygon[next] - polygon[idx];
        let shifted = moved[next] - moved[idx];
        if original.dot(shifted) <= 1e-6 {
            return None;
        }
    }
    (signed_area(&moved) > 1e-6 && is_simple(&moved)).then_some(moved)
}

/// Largest inset that still succeeds, found by bisection; roughly half the footprint's narrowest width.
pub fn max_inset(polygon: &[DVec2]) -> f64 {
    let (min, max) = polygon
        .iter()
        .fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(min, max), point| {
            (min.min(*point), max.max(*point))
        });
    let size = max - min;
    let (mut low, mut high) = (0.0, 0.5 * size.min_element() + 0.01);
    for _ in 0..40 {
        let middle = f64::midpoint(low, high);
        if inset(polygon, middle).is_some() {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

/// Area centroid; falls back to the vertex average for a degenerate polygon.
pub fn centroid(polygon: &[DVec2]) -> DVec2 {
    let signed = signed_area(polygon);
    let count = polygon.len();
    if signed.abs() < 1e-9 {
        return polygon.iter().copied().sum::<DVec2>() / count as f64;
    }
    let mut sum = DVec2::ZERO;
    for idx in 0..count {
        let (a, b) = (polygon[idx], polygon[(idx + 1) % count]);
        sum += (a + b) * a.perp_dot(b);
    }
    sum / (6.0 * signed)
}

/// Even-odd point-in-polygon test.
pub fn contains(polygon: &[DVec2], point: DVec2) -> bool {
    let count = polygon.len();
    let mut inside = false;
    for idx in 0..count {
        let (a, b) = (polygon[idx], polygon[(idx + 1) % count]);
        if (a.y > point.y) != (b.y > point.y) && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

/// Ear-clipping triangulation of a simple polygon of either winding; returns triangles as index triples.
///
/// Collinear leftovers are closed with a fan, so degenerate input still yields a covering triangle list.
pub fn triangulate(polygon: &[DVec2]) -> Vec<[usize; 3]> {
    let count = polygon.len();
    let mut remaining: Vec<usize> = (0..count).collect();
    let orientation = if signed_area(polygon) > 0.0 { 1.0 } else { -1.0 };
    let turn = |a: DVec2, b: DVec2, c: DVec2| (b - a).perp_dot(c - a) * orientation;
    let strictly_inside = |a: DVec2, b: DVec2, c: DVec2, q: DVec2| {
        turn(a, b, q) > EPSILON && turn(b, c, q) > EPSILON && turn(c, a, q) > EPSILON
    };

    let mut triangles = Vec::with_capacity(count.saturating_sub(2));
    while remaining.len() > 3 {
        let len = remaining.len();
        let ear = (0..len).find(|&pos| {
            let (ia, ib, ic) = (
                remaining[(pos + len - 1) % len],
                remaining[pos],
                remaining[(pos + 1) % len],
            );
            let (a, b, c) = (polygon[ia], polygon[ib], polygon[ic]);
            turn(a, b, c) > EPSILON
                && !remaining
                    .iter()
                    .any(|&other| other != ia && other != ib && other != ic && strictly_inside(a, b, c, polygon[other]))
        });
        let Some(pos) = ear else { break };
        triangles.push([
            remaining[(pos + len - 1) % len],
            remaining[pos],
            remaining[(pos + 1) % len],
        ]);
        remaining.remove(pos);
    }
    for pair in remaining.windows(2).skip(1) {
        triangles.push([remaining[0], pair[0], pair[1]]);
    }
    triangles
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn rectangle(width: f64, depth: f64) -> Vec<DVec2> {
        vec![
            DVec2::ZERO,
            DVec2::new(width, 0.0),
            DVec2::new(width, depth),
            DVec2::new(0.0, depth),
        ]
    }

    fn l_shape() -> Vec<DVec2> {
        [
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 8.0),
            (8.0, 8.0),
            (8.0, 20.0),
            (0.0, 20.0),
        ]
        .map(|(x, y)| DVec2::new(x, y))
        .to_vec()
    }

    #[test]
    fn rectangle_has_expected_area_and_normals() {
        let rect = rectangle(20.0, 10.0);
        assert!((signed_area(&rect) - 200.0).abs() < 1e-9);
        assert!((edge_len(&rect, 0) - 20.0).abs() < 1e-9);
        assert_eq!(edge_normal(&rect, 0), DVec2::new(0.0, -1.0));
        assert_eq!(edge_normal(&rect, 1), DVec2::new(1.0, 0.0));
    }

    #[test]
    fn max_inset_is_half_the_narrow_side() {
        assert!((max_inset(&rectangle(20.0, 10.0)) - 5.0).abs() < 1e-3);
        assert!((max_inset(&l_shape()) - 4.0).abs() < 0.05);
    }

    #[test]
    fn inset_shrinks_and_fails_past_the_limit() {
        let rect = rectangle(20.0, 10.0);
        let smaller = inset(&rect, 1.0).expect("inset within limits");
        assert!((area(&smaller) - 18.0 * 8.0).abs() < 1e-6);
        assert!(inset(&rect, 6.0).is_none());
    }

    #[test]
    fn triangulation_covers_the_polygon_area() {
        for polygon in [rectangle(5.0, 3.0), l_shape()] {
            let triangles = triangulate(&polygon);
            assert_eq!(triangles.len(), polygon.len() - 2);
            let total: f64 = triangles
                .iter()
                .map(|&[a, b, c]| area(&[polygon[a], polygon[b], polygon[c]]))
                .sum();
            assert!((total - area(&polygon)).abs() < 1e-9);
        }
    }

    #[test]
    fn containment_and_centroid() {
        let rect = rectangle(4.0, 2.0);
        assert!(contains(&rect, DVec2::new(1.0, 1.0)));
        assert!(!contains(&rect, DVec2::new(5.0, 1.0)));
        assert!((centroid(&rect) - DVec2::new(2.0, 1.0)).length() < 1e-9);
    }

    proptest! {
        #[test]
        fn rectangle_triangulation_is_exact(width in 0.5f64..50.0, depth in 0.5f64..50.0) {
            let rect = rectangle(width, depth);
            let total: f64 = triangulate(&rect).iter().map(|&[a, b, c]| area(&[rect[a], rect[b], rect[c]])).sum();
            prop_assert!((total - width * depth).abs() < 1e-6);
        }

        #[test]
        fn inset_reduces_area_by_perimeter_times_distance(width in 4.0f64..40.0, depth in 4.0f64..40.0, d in 0.01f64..1.5) {
            let rect = rectangle(width, depth);
            let smaller = inset(&rect, d).expect("small inset always succeeds");
            let expected = (width - 2.0 * d) * (depth - 2.0 * d);
            prop_assert!((area(&smaller) - expected).abs() < 1e-6);
        }
    }
}
