//! Rayons contre la forme exacte d'un acteur, dans sa pose courante : ce que touchent une balle, une
//! grenade ou la souris.

use crate::scene::Actor;
use glam::Vec3;

/// Distance où le rayon (o, d) traverse un triangle, et sa normale (non orientée).
fn ray_triangle(o: Vec3, d: Vec3, [a, b, c]: [Vec3; 3]) -> Option<(f32, Vec3)> {
    let (e1, e2) = (b - a, c - a);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = o - a;
    let u = s.dot(p) / det;
    let q = s.cross(e1);
    let v = d.dot(q) / det;
    if u < 0.0 || v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) / det;
    (t > 1e-3).then(|| (t, e1.cross(e2)))
}

/// Triangles d'un acteur dans sa pose courante.
pub fn posed_triangles(a: &Actor) -> Vec<[Vec3; 3]> {
    let skin = a.skin_matrices();
    let mut out = Vec::new();
    for m in &a.model.meshes {
        let pts: Vec<Vec3> = m
            .vertices
            .iter()
            .map(|v| {
                let p = Vec3::from(v.position);
                if skin.len() == 1 {
                    return skin[0].transform_point3(p);
                }
                let mut out = Vec3::ZERO;
                for (j, w) in v.joints.iter().zip(v.weights) {
                    if w > 0.0 {
                        out += skin.get(*j as usize).copied().unwrap_or(a.root_world).transform_point3(p) * w;
                    }
                }
                out
            })
            .collect();
        for t in m.indices.chunks_exact(3) {
            if let (Some(&x), Some(&y), Some(&z)) = (pts.get(t[0] as usize), pts.get(t[1] as usize), pts.get(t[2] as usize)) {
                out.push([x, y, z]);
            }
        }
    }
    out
}

/// Premier de ces triangles que touche le rayon : sa distance et sa normale (non orientée).
pub fn first_hit(triangles: &[[Vec3; 3]], o: Vec3, d: Vec3) -> Option<(f32, Vec3)> {
    triangles.iter().filter_map(|t| ray_triangle(o, d, *t)).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Boîte qui contient ces triangles.
pub fn bounds(triangles: &[[Vec3; 3]]) -> (Vec3, Vec3) {
    triangles.iter().flatten().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_hits_triangle() {
        let t = [Vec3::new(-1.0, -1.0, 5.0), Vec3::new(1.0, -1.0, 5.0), Vec3::new(0.0, 1.0, 5.0)];
        let (d, n) = ray_triangle(Vec3::ZERO, Vec3::Z, t).unwrap();
        assert!((d - 5.0).abs() < 1e-5 && n.normalize().z.abs() > 0.999);
        assert!(ray_triangle(Vec3::new(2.0, 0.0, 0.0), Vec3::Z, t).is_none());
        // derrière le tireur
        assert!(ray_triangle(Vec3::ZERO, Vec3::NEG_Z, t).is_none());
    }
}
