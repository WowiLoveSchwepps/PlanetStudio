//! Pieds posés sur le relief : IK des jambes appliquée à l'affichage (et aux exports), sans
//! toucher aux clés de l'animation.
//!
//! La racine du personnage est sur le sol à sa verticale ; sur une pente, le sol sous chaque
//! pied est plus haut ou plus bas. Chaque cheville garde sa hauteur au-dessus du sol (le pas
//! de l'animation), le bassin descend de ce qui manque au pied le plus bas, l'autre genou se
//! plie, et le pied s'incline comme le terrain (de moins en moins quand il se lève).

use crate::dance::{Poser, Rig};
use crate::relief::Footing;
use forgelight::{Skeleton, Transform};
use glam::{Mat4, Quat, Vec3};

/// Écart maximal entre la racine et le sol sous elle (m) : au-delà, le personnage n'est pas
/// posé sur le terrain (sur un toit, une passerelle, en l'air) et ses pieds restent tels quels.
const ROOT_TOLERANCE: f32 = 0.3;
/// Descente et montée maximales du bassin (m) : au bord d'une falaise, le personnage ne
/// s'accroupit pas jusqu'en bas.
const PELVIS_DOWN: f32 = 0.45;
const PELVIS_UP: f32 = 0.2;
/// Remontée maximale d'un pied par rapport au bassin (m), genou plié.
const LIFT_MAX: f32 = 0.6;
/// Inclinaison maximale du pied (degrés).
const FOOT_TILT_MAX: f32 = 45.0;
/// Hauteur de pied levé (au-dessus de sa hauteur de repos) où il ne suit plus la pente (m).
const FOOT_LIFTED: f32 = 0.15;
/// En dessous (m), rien à corriger.
const EPS: f32 = 1e-3;

/// Matrices « monde » du squelette avec les pieds posés sur le relief, ou `None` s'il n'y a
/// rien à changer (squelette non humain, personnage pas sur le terrain, sol plat sous les pieds).
pub fn plant(sk: &Skeleton, pose: &[Transform], root: Mat4, ground: &Footing) -> Option<Vec<Mat4>> {
    let rig = Rig::find(sk)?;
    let (scale, rot, root_pos) = root.to_scale_rotation_translation();
    let g0 = ground.ground_y(root_pos.x, root_pos.z, root_pos.y)?;
    if (root_pos.y - g0).abs() > ROOT_TOLERANCE || scale.y.abs() < 1e-4 {
        return None;
    }
    let mut p = Poser { sk, pose: pose.to_vec(), world: sk.world_matrices(pose, Mat4::IDENTITY) };
    // une hauteur du monde, en déplacement dans le repère du personnage
    let up = |d: f32| rot.inverse() * Vec3::new(0.0, d / scale.y, 0.0);

    struct Leg {
        ankle: Vec3,
        rot: Quat,
        pole: Vec3,
        /// remontée voulue de la cheville (m, monde)
        rise: f32,
        /// inclinaison voulue du pied (repère du personnage)
        tilt: Quat,
    }
    let mut legs = Vec::with_capacity(2);
    for s in 0..2 {
        let (hip, knee, ankle) = (rig.hip[s], rig.knee[s], rig.ankle[s]);
        let a = p.pos(ankle);
        let aw = root.transform_point3(a);
        // sol sous la cheville : jusqu'à une marche au-dessus des pieds (escalier)
        let s = ground.surface(aw.x, aw.z, root_pos.y)?;
        let g = s.height;
        // genou : garde son plan de flexion ; jambe tendue (pose en T) : vers l'avant (+z)
        let (h, k) = (p.pos(hip), p.pos(knee));
        let pole = (k - (h + a) * 0.5 + Vec3::Z * 0.02).normalize_or(Vec3::Z);
        // pied levé (au-dessus de sa hauteur de repos) : il suit de moins en moins la pente
        let rest = sk.bones[ankle].bind_world.w_axis.y;
        let planted = 1.0 - ((a.y - rest) * scale.y / FOOT_LIFTED).clamp(0.0, 1.0);
        let n = (rot.inverse() * s.normal).normalize();
        let full = Quat::from_rotation_arc(Vec3::Y, n);
        let (axis, angle) = full.to_axis_angle();
        let tilt = Quat::from_axis_angle(axis, angle.min(FOOT_TILT_MAX.to_radians()) * planted);
        let (_, r, _) = p.world[ankle].to_scale_rotation_translation();
        legs.push(Leg { ankle: a, rot: r.normalize(), pole, rise: g - root_pos.y, tilt });
    }
    let pelvis = legs.iter().map(|l| l.rise).fold(f32::MAX, f32::min).clamp(-PELVIS_DOWN, PELVIS_UP);
    let tilted = legs.iter().any(|l| l.tilt.angle_between(Quat::IDENTITY) > 0.01);
    if pelvis.abs() < EPS && legs.iter().all(|l| l.rise.abs() < EPS) && !tilted {
        return None;
    }
    p.translate(rig.cog, up(pelvis));
    for (s, leg) in legs.iter().enumerate() {
        let rise = pelvis + (leg.rise - pelvis).min(LIFT_MAX);
        let target = leg.ankle + up(rise);
        if target.distance(p.pos(rig.ankle[s])) > EPS {
            p.two_bone(rig.hip[s], rig.knee[s], rig.ankle[s], target, leg.pole);
        }
        // pied : son orientation d'avant l'IK, inclinée comme le terrain
        let ankle = rig.ankle[s];
        let want = (leg.tilt * leg.rot).normalize();
        p.pose[ankle].rotation = (p.parent_rot(ankle).inverse() * want).normalize();
        p.refresh();
    }
    Some(p.world.iter().map(|w| root * *w).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relief::Relief;
    use forgelight::skeleton::Bone;
    use std::sync::Arc;

    /// Squelette humain minimal : il regarde vers +z, sa gauche est +x, chevilles à 8 cm.
    fn skeleton() -> Skeleton {
        let spec: &[(&str, Option<usize>, [f32; 3])] = &[
            ("WORLDROOT", None, [0.0, 0.0, 0.0]),
            ("COG", Some(0), [0.0, 1.0, 0.0]),
            ("SPINELOWER", Some(1), [0.0, 0.15, 0.0]),
            ("L_SHOULDER", Some(2), [0.2, 0.4, 0.0]),
            ("L_ELBOW", Some(3), [0.3, 0.0, 0.0]),
            ("L_WRIST", Some(4), [0.25, 0.0, 0.0]),
            ("R_SHOULDER", Some(2), [-0.2, 0.4, 0.0]),
            ("R_ELBOW", Some(6), [-0.3, 0.0, 0.0]),
            ("R_WRIST", Some(7), [-0.25, 0.0, 0.0]),
            ("L_HIP", Some(1), [0.1, -0.05, 0.0]),
            ("L_KNEE", Some(9), [0.0, -0.45, 0.03]),
            ("L_ANKLE", Some(10), [0.0, -0.42, -0.03]),
            ("R_HIP", Some(1), [-0.1, -0.05, 0.0]),
            ("R_KNEE", Some(12), [0.0, -0.45, 0.03]),
            ("R_ANKLE", Some(13), [0.0, -0.42, -0.03]),
        ];
        let mut bones: Vec<Bone> = Vec::new();
        for (name, parent, t) in spec {
            let rest_local = Transform { translation: Vec3::from(*t), ..Transform::IDENTITY };
            let bind_world = parent.map_or(Mat4::IDENTITY, |p| bones[p].bind_world) * rest_local.to_mat4();
            bones.push(Bone { name: name.to_string(), hash: 0, parent: *parent, inverse_bind: bind_world.inverse(), bind_world, rest_local });
        }
        Skeleton { bones }
    }

    /// Terrain y = a·x + b·z, en triangles de 2 m autour de l'origine.
    fn slope(a: f32, b: f32) -> Footing {
        let f = |x: f32, z: f32| Vec3::new(x, a * x + b * z, z);
        let mut tris = Vec::new();
        for i in -5..5 {
            for j in -5..5 {
                let (x, z) = (i as f32 * 2.0, j as f32 * 2.0);
                tris.extend([f(x, z), f(x + 2.0, z), f(x, z + 2.0), f(x + 2.0, z), f(x + 2.0, z + 2.0), f(x, z + 2.0)]);
            }
        }
        let n = tris.len() as u32;
        let relief = Relief::new(vec![(2.0, vec![(tris, (0..n).collect())])], Vec::new()).unwrap();
        Footing { relief: Arc::new(relief), ground: 0.0, max_slope: 35.0 }
    }

    fn bone(sk: &Skeleton, name: &str) -> usize {
        sk.bones.iter().position(|b| b.name == name).unwrap()
    }

    #[test]
    fn flat_ground_changes_nothing() {
        let sk = skeleton();
        assert!(plant(&sk, &sk.rest_pose(), Mat4::IDENTITY, &slope(0.0, 0.0)).is_none());
    }

    /// En travers d'une pente (le sol monte vers sa gauche) : chaque cheville à 8 cm au-dessus
    /// du sol sous elle, pieds inclinés comme le terrain, longueur des jambes conservée.
    #[test]
    fn feet_follow_a_side_slope() {
        let sk = skeleton();
        let ground = slope(0.5, 0.0);
        let w = plant(&sk, &sk.rest_pose(), Mat4::IDENTITY, &ground).unwrap();
        let pos = |n: &str| w[bone(&sk, n)].w_axis.truncate();
        for side in ["L", "R"] {
            let a = pos(&format!("{side}_ANKLE"));
            let g = ground.ground_y(a.x, a.z, 0.0).unwrap();
            assert!((a.y - g - 0.08).abs() < 0.01, "{side} : cheville {a}, sol {g}");
            let (h, k) = (pos(&format!("{side}_HIP")), pos(&format!("{side}_KNEE")));
            assert!((h.distance(k) - Vec3::new(0.0, -0.45, 0.03).length()).abs() < 1e-3);
            assert!((k.distance(a) - Vec3::new(0.0, -0.42, -0.03).length()).abs() < 1e-3);
            // le haut du pied suit la normale du terrain
            let up = w[bone(&sk, &format!("{side}_ANKLE"))].transform_vector3(Vec3::Y).normalize();
            assert!(up.angle_between(Vec3::new(-0.5, 1.0, 0.0).normalize()) < 0.02, "{side} : {up}");
        }
        // le bassin est descendu, le genou du pied haut (gauche) plié vers l'avant
        assert!(pos("COG").y < 1.0 - 0.04);
        assert!(pos("L_KNEE").z > 0.03);
    }

    /// Personnage hors du terrain (sur un toit) : pieds inchangés.
    #[test]
    fn off_ground_is_left_alone() {
        let sk = skeleton();
        let root = Mat4::from_translation(Vec3::new(0.0, 3.0, 0.0));
        assert!(plant(&sk, &sk.rest_pose(), root, &slope(0.5, 0.0)).is_none());
    }
}
