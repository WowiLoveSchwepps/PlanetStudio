//! Scène : acteurs (modèles posés/animés), caméra de plan, sérialisation du projet.

use crate::anim::{AmbTrack, CamTrack, Interp, Key, SunTrack, Track};
use forgelight::{Model, Transform};
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// Pas au plus pour suivre un trajet (voir [`track_distance`]).
const TREAD_STEPS: usize = 8192;

/// Distance parcourue (m) le long de son propre axe +z par une racine animée, de sa première clé
/// à l'image `frame` (négative en marche arrière, 0 avant la première clé). Le trajet est suivi
/// par demi-images, l'avant tournant avec lui ; une taille réduit d'autant la distance dans le
/// repère du modèle (celui où se mesure le défilement des chenilles).
pub fn track_distance(track: &Track, frame: f32) -> f32 {
    let (Some(first), Some(last)) = (track.keys.first(), track.keys.last()) else { return 0.0 };
    let (start, end) = (first.frame as f32, frame.clamp(first.frame as f32, last.frame as f32));
    if end <= start {
        return 0.0;
    }
    let n = (((end - start) * 2.0).ceil() as usize).clamp(1, TREAD_STEPS);
    let Some(mut prev) = track.sample(start) else { return 0.0 };
    let mut d = 0.0;
    for k in 1..=n {
        let Some(cur) = track.sample(start + (end - start) * k as f32 / n as f32) else { break };
        let ahead = prev.rotation.slerp(cur.rotation, 0.5) * Vec3::Z;
        d += (cur.translation - prev.translation).dot(ahead) / prev.scale.z.abs().max(1e-3);
        prev = cur;
    }
    d
}

/// Lien d'un acteur à un autre.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Attachment {
    /// les os de même nom suivent ceux du parent (tête, casque, armure...)
    BoneMerge { parent: u64 },
    /// l'acteur entier suit un os du parent (arme dans la main...)
    Bone { parent: u64, bone: String },
}

impl Attachment {
    pub fn parent(&self) -> u64 {
        match self {
            Attachment::BoneMerge { parent } | Attachment::Bone { parent, .. } => *parent,
        }
    }
}

/// Données animables d'un acteur (ce qui est annulable).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ActorAnim {
    pub root: Track,
    pub root_static: Transform,
    pub bones: Vec<Track>,
    /// tenue de l'arme (voir [`crate::loadout`]) : la pose des os sans clé. Vide, ou `None` pour un
    /// os : la pose du modèle. Pas des clés : la marche automatique reste libre de l'animer
    pub stance: Vec<Option<Transform>>,
}

#[derive(Clone)]
pub struct Actor {
    pub id: u64,
    pub name: String,
    pub asset: String,
    pub model: Arc<Model>,
    pub visible: bool,
    pub attachment: Option<Attachment>,
    pub anim: ActorAnim,
    pub camo: crate::camo::Camo,
    pub decal: crate::decal::Decal,
    /// pose évaluée (locale) à l'image courante
    pub pose: Vec<Transform>,
    pub root_pose: Transform,
    /// matrices monde évaluées
    pub world: Vec<Mat4>,
    pub root_world: Mat4,
    /// trajets de la racine déjà rejoués
    trails: crate::trail::Trails,
}

impl Actor {
    pub fn new(id: u64, asset: &str, model: Arc<Model>) -> Self {
        let n = model.skeleton.bones.len();
        let name = asset.rsplit_once('.').map(|(a, _)| a).unwrap_or(asset).to_string();
        Self {
            id,
            name,
            asset: asset.to_string(),
            pose: model.skeleton.rest_pose(),
            model,
            visible: true,
            attachment: None,
            camo: Default::default(),
            decal: Default::default(),
            anim: ActorAnim { root_static: Transform::IDENTITY, bones: vec![Track::default(); n], ..Default::default() },
            root_pose: Transform::IDENTITY,
            world: vec![Mat4::IDENTITY; n],
            root_world: Mat4::IDENTITY,
            trails: Default::default(),
        }
    }

    pub fn bone_index(&self, name: &str) -> Option<usize> {
        self.model.skeleton.bones.iter().position(|b| b.name.eq_ignore_ascii_case(name))
    }

    /// Un personnage (squelette de soldat), pas un véhicule ni un objet.
    pub fn is_soldier(&self) -> bool {
        self.bone_index("SPINELOWER").is_some()
    }

    /// Pose locale d'un os qui n'a pas de clé : la tenue de l'arme, sinon la pose du modèle.
    pub fn base_local(&self, bone: usize) -> Transform {
        self.anim.stance.get(bone).copied().flatten().unwrap_or(self.model.skeleton.bones[bone].rest_local)
    }

    /// Pose locale d'un os à une image : sa clé, sinon [`Self::base_local`].
    pub fn bone_local(&self, bone: usize, frame: f32) -> Transform {
        self.anim.bones.get(bone).and_then(|t| t.sample(frame)).unwrap_or_else(|| self.base_local(bone))
    }

    /// Évalue la pose locale à une image.
    pub fn evaluate_local(&mut self, frame: f32) {
        self.root_pose = self.anim.root.sample(frame).unwrap_or(self.anim.root_static);
        for i in 0..self.pose.len() {
            self.pose[i] = self.bone_local(i, frame);
        }
    }

    /// Distance parcourue par l'acteur le long de son axe +z à l'image `frame` (voir
    /// [`track_distance`]), qui fait défiler ses chenilles (`TankTread`) ; 0 sans chenilles.
    pub fn tread_distance(&self, frame: f32) -> f32 {
        if self.model.meshes.iter().any(|m| m.tread != 0.0) {
            track_distance(&self.anim.root, frame)
        } else {
            0.0
        }
    }

    /// Entre deux clés de la racine posées au sol : la racine suit le sol (voir [`ground_between_keys`]).
    pub fn follow_ground(&mut self, g: &crate::relief::Footing, frame: f32) {
        if let Some(y) = ground_between_keys(&self.anim.root, g, frame, &mut self.trails) {
            self.root_pose.translation.y = y;
        }
    }

    /// Marche automatique d'une clé de position à l'autre (voir [`crate::walk`]) : il regarde où
    /// il va et ses jambes suivent le cycle de marche ou de course. Sans relief, une clé compte
    /// comme posée si le trajet n'est pas plus raide qu'une forte pente (pas un vol).
    pub fn walk(&mut self, w: &crate::walk::Walking, ground: Option<&crate::relief::Footing>, frame: f32) {
        let keys = &self.anim.root.keys;
        let i = keys.partition_point(|k| (k.frame as f32) <= frame);
        if i == 0 || i >= keys.len() || !crate::walk::is_travel(&keys[i - 1], &keys[i]) {
            return;
        }
        let trail = self.trails.at(&self.anim.root, i, ground, |k| ground.is_none_or(|g| key_on_ground(g, k)));
        let grounded = trail.grounded;
        let Some(s) = crate::walk::stride(&self.anim.root, &self.anim.bones, frame, w.fps, &w.gaits, |_| grounded, trail.phases(w)) else { return };
        if ground.is_none() {
            let d = Vec3::from(keys[i].t) - Vec3::from(keys[i - 1].t);
            if d.y.abs() > 0.7 * Vec3::new(d.x, 0.0, d.z).length() {
                return;
            }
        }
        crate::walk::apply(&w.gaits, &s, &self.model.skeleton, &mut self.pose, &mut self.root_pose);
    }

    /// Tourne le personnage vers où il va (voir [`face_travel`]).
    pub fn face_travel(&mut self, frame: i32, turn: i32) {
        face_travel(&mut self.anim.root, frame, turn);
    }

    /// Écrit une transformation locale d'os comme clé à l'image donnée.
    pub fn key_bone(&mut self, bone: usize, frame: i32, tr: Transform, interp: Interp) {
        if bone < self.anim.bones.len() {
            self.pose[bone] = tr;
            self.anim.bones[bone].set_key(Key::new(frame, &tr, interp));
        }
    }

    /// Écrit la transformation racine (clé si la piste est animée ou si `force_key`).
    pub fn key_root(&mut self, frame: i32, tr: Transform, interp: Interp, force_key: bool) {
        self.root_pose = tr;
        if force_key || !self.anim.root.is_empty() {
            self.anim.root.set_key(Key::new(frame, &tr, interp));
        } else {
            self.anim.root_static = tr;
        }
    }

    pub fn bounds_world(&self) -> (Vec3, Vec3) {
        let (mn, mx) = (self.model.bounds_min, self.model.bounds_max);
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for i in 0..8 {
            let c = Vec3::new(
                if i & 1 == 0 { mn.x } else { mx.x },
                if i & 2 == 0 { mn.y } else { mx.y },
                if i & 4 == 0 { mn.z } else { mx.z },
            );
            let p = self.root_world.transform_point3(c);
            lo = lo.min(p);
            hi = hi.max(p);
        }
        (lo, hi)
    }

    /// Matrices de skinning à envoyer au GPU.
    pub fn skin_matrices(&self) -> Vec<Mat4> {
        if self.model.skeleton.bones.is_empty() {
            vec![self.root_world]
        } else {
            self.model.skeleton.skin_matrices(&self.world)
        }
    }
}

/// Écart maximal (m) entre une clé de la racine et le sol sous elle pour qu'elle compte comme
/// posée au sol (voir [`ground_between_keys`]).
const KEY_ON_GROUND: f32 = 0.3;

/// Hauteur de la racine à l'image `frame` quand elle est entre deux clés posées au sol : on
/// rejoue la marche depuis la clé d'avant, tous les 10 cm du chemin, en suivant le sol d'un pas
/// à l'autre (les marches d'un escalier une à une, les bosses) au lieu de la ligne droite d'une
/// clé à l'autre. `None` ailleurs (sur une clé, avant la première, après la dernière, ou si une
/// des deux clés est en l'air : un saut). Le début du trajet, déjà rejoué, se lit dans `trails`.
pub fn ground_between_keys(track: &Track, g: &crate::relief::Footing, frame: f32, trails: &mut crate::trail::Trails) -> Option<f32> {
    let keys = &track.keys;
    let i = keys.partition_point(|k| (k.frame as f32) <= frame);
    if i == 0 || i >= keys.len() || keys[i - 1].frame as f32 == frame {
        return None;
    }
    let trail = trails.at(track, i, Some(g), |k| key_on_ground(g, k));
    if !trail.grounded {
        return None;
    }
    let (a, seen) = (&keys[i - 1], &mut trail.heights);
    if seen.is_empty() {
        seen.push((Vec3::from(a.t), g.ground_y(a.t[0], a.t[2], a.t[1])?));
    }
    let known = ((frame - a.frame as f32) as usize).min(seen.len() - 1);
    let (mut f, mut at) = ((a.frame + known as i32) as f32, seen[known]);
    while f < frame {
        let next = (f + 1.0).min(frame);
        at = ground_step(track, g, (f, next), at, &mut |_, _| ())?;
        f = next;
        if f == (a.frame + seen.len() as i32) as f32 {
            seen.push(at);
        }
    }
    Some(at.1)
}

/// Une image de marche au plus, de `from` à `next` : `at` est la position de la racine et la
/// hauteur du sol au départ, celles de l'arrivée sont rendues.
fn ground_step(track: &Track, g: &crate::relief::Footing, (from, next): (f32, f32), at: (Vec3, f32), visit: &mut impl FnMut(f32, Vec3)) -> Option<(Vec3, f32)> {
    let (p, mut y) = at;
    let q = track.sample(next)?.translation;
    // pas de 10 cm au plus : une course rapide ne saute pas de marches
    let n = (Vec3::new(q.x - p.x, 0.0, q.z - p.z).length() / 0.1).ceil().max(1.0) as usize;
    for k in 1..=n {
        let f = if k == n { next } else { from + (next - from) * k as f32 / n as f32 };
        let r = if k == n { q } else { track.sample(f)?.translation };
        y = g.ground_y(r.x, r.z, y).unwrap_or(y);
        visit(f, Vec3::new(r.x, y, r.z));
    }
    Some((q, y))
}

/// Rejoue la marche de la clé `i - 1` vers la clé `i` jusqu'à l'image `until` (voir
/// [`ground_between_keys`]) : `visit` reçoit chaque pas (image, pieds), et la hauteur atteinte est
/// rendue. `None`, sans aucun pas, si l'une des deux clés est en l'air.
pub fn ground_along(track: &Track, g: &crate::relief::Footing, i: usize, until: f32, mut visit: impl FnMut(f32, Vec3)) -> Option<f32> {
    let (a, b) = (&track.keys[i - 1], &track.keys[i]);
    if !(key_on_ground(g, a) && key_on_ground(g, b)) {
        return None;
    }
    let mut at = (Vec3::from(a.t), g.ground_y(a.t[0], a.t[2], a.t[1])?);
    let mut f = a.frame as f32;
    visit(f, Vec3::new(a.t[0], at.1, a.t[2]));
    while f < until {
        let next = (f + 1.0).min(until);
        at = ground_step(track, g, (f, next), at, &mut visit)?;
        f = next;
    }
    Some(at.1)
}

/// Clé de la racine posée au sol (à moins de [`KEY_ON_GROUND`] du sol sous elle).
fn key_on_ground(g: &crate::relief::Footing, k: &Key) -> bool {
    g.ground_y(k.t[0], k.t[2], k.t[1]).is_some_and(|y| (y - k.t[1]).abs() < KEY_ON_GROUND)
}

/// Tourne le personnage vers où il va : la clé de la racine à `frame` (arrivée B) et la clé
/// d'avant (départ A) regardent de A vers B. S'il attendait immobile en A, il se tourne juste
/// avant de partir (en `turn` images) ; s'il arrivait d'ailleurs en A, il se tourne sur place en
/// A avant de repartir. Rien si A et B sont à moins de 30 cm.
pub fn face_travel(track: &mut Track, frame: i32, turn: i32) {
    let keys = &mut track.keys;
    let Ok(b) = keys.binary_search_by_key(&frame, |k| k.frame) else { return };
    if b == 0 {
        return;
    }
    let a = b - 1;
    let (pa, pb) = (Vec3::from(keys[a].t), Vec3::from(keys[b].t));
    let d = Vec3::new(pb.x - pa.x, 0.0, pb.z - pa.z);
    if d.length() < 0.3 {
        return;
    }
    // nouvelle orientation : la même, tournée autour de la verticale vers B
    let face = |r: [f32; 4]| {
        let q = Quat::from_array(r).normalize();
        let fwd = q * Vec3::Z;
        let turn = Quat::from_rotation_y(d.x.atan2(d.z) - fwd.x.atan2(fwd.z));
        (turn * q).normalize().to_array()
    };
    let old = keys[a];
    let new_a = face(old.r);
    keys[b].r = face(keys[b].r);
    // immobile juste avant A (il attendait, ou une clé de demi-tour déjà posée)
    let still_before = a > 0 && Vec3::from(keys[a - 1].t).distance(pa) < 0.05;
    if a == 0 || still_before {
        keys[a].r = new_a;
        // il attendait depuis longtemps : il garde son orientation jusqu'à `turn` images du départ
        if still_before && keys[a].frame - keys[a - 1].frame > turn {
            track.set_key(Key { frame: old.frame - turn, ..old });
        }
    } else if keys[b].frame - keys[a].frame > 2 * turn {
        // il arrivait d'ailleurs : arrivé en A, il se tourne sur place puis repart
        track.set_key(Key { frame: old.frame + turn, r: new_a, ..old });
    } else {
        keys[a].r = new_a;
    }
}

pub struct Scene {
    pub actors: Vec<Actor>,
    pub camera: CamTrack,
    /// soleil animé (sans clé : soleil fixe des réglages d'éclairage)
    pub sun: SunTrack,
    /// ambiance animée : rotation et intensité (sans clé : réglages fixes)
    pub ambiance: AmbTrack,
    pub next_id: u64,
    /// relief du décor : les pieds des personnages qui s'y tiennent s'y posent (IK des jambes,
    /// à l'affichage seulement, les clés ne changent pas)
    pub ground: Option<crate::relief::Footing>,
    /// marche automatique d'une clé de position à la suivante (à l'affichage seulement)
    pub walking: Option<crate::walk::Walking>,
    /// impacts posés sur le décor (toutes cartes confondues : chacun garde la sienne)
    pub impacts: Vec<crate::impacts::Impact>,
    /// tirs des armes (voir [`crate::gunfire`])
    pub gunfire: Vec<crate::gunfire::Burst>,
    /// animations de recul et de lancer, jouées au moment des coups (aucune : pas de geste)
    pub kicks: Option<crate::gunfire::Kicks>,
    /// trajectoires des grenades lancées, recalculées quand il le faut
    pub flights: crate::grenade::Flights,
    /// cadence des clés et plage de la timeline, copiées de l'application : annuler un
    /// changement de cadence rend les clés d'avant, il faut donc aussi rendre celle-ci
    pub timeline: Timeline,
    /// image des poses courantes (celle du dernier [`Scene::evaluate`])
    shown: f32,
}

/// Cadence de l'animation, et tout ce que la timeline compte en images.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timeline {
    pub fps: f32,
    pub start: i32,
    pub end: i32,
    /// entrée et sortie de l'export
    pub marks: Option<(i32, i32)>,
    pub markers: Vec<Marker>,
}

impl Timeline {
    /// La même timeline à la cadence `fps` : tout reste au même instant.
    pub fn at_rate(&self, fps: f32) -> Self {
        let ratio = fps as f64 / self.fps as f64;
        let f = |frame: i32| crate::anim::retime_frame(frame, ratio);
        let start = f(self.start);
        Self {
            fps,
            start,
            end: f(self.end).max(start + 1),
            marks: self.marks.map(|(a, b)| (f(a), f(b))),
            markers: self.markers.iter().map(|m| Marker { frame: f(m.frame), name: m.name.clone() }).collect(),
        }
    }
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            actors: Vec::new(),
            camera: CamTrack::default(),
            sun: SunTrack::default(),
            ambiance: AmbTrack::default(),
            next_id: 1,
            ground: None,
            walking: None,
            impacts: Vec::new(),
            gunfire: Vec::new(),
            kicks: None,
            flights: Default::default(),
            timeline: Timeline::default(),
            shown: f32::NAN,
        }
    }
}

impl Scene {
    pub fn actor(&self, id: u64) -> Option<&Actor> {
        self.actors.iter().find(|a| a.id == id)
    }
    pub fn actor_mut(&mut self, id: u64) -> Option<&mut Actor> {
        self.actors.iter_mut().find(|a| a.id == id)
    }
    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.actors.iter().position(|a| a.id == id)
    }

    pub fn add(&mut self, asset: &str, model: Arc<Model>) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let mut a = Actor::new(id, asset, model);
        // armures et casques : nom du jeu
        if let Some(n) = crate::skins::game_name(asset) {
            a.name = n;
        }
        a.name = self.unique_name(&a.name);
        self.actors.push(a);
        id
    }

    /// `base`, suivi d'un numéro si un acteur porte déjà ce nom.
    pub fn unique_name(&self, base: &str) -> String {
        let taken = |n: &str| self.actors.iter().any(|o| o.name == n);
        if !taken(base) {
            return base.to_string();
        }
        (2..).map(|n| format!("{base} ({n})")).find(|n| !taken(n)).unwrap()
    }

    /// Armes et outils que tient un personnage : ce qui est attaché à l'une de ses mains (`bone`, ou
    /// les deux), directement ou par une pièce fusionnée.
    pub fn held(&self, who: u64, bone: Option<&str>) -> Vec<u64> {
        let hand = |b: &str| match bone {
            Some(h) => b.eq_ignore_ascii_case(h),
            None => b.eq_ignore_ascii_case("R_WEAPON") || b.eq_ignore_ascii_case("L_WEAPON"),
        };
        self.actors
            .iter()
            .filter(|a| matches!(&a.attachment, Some(Attachment::Bone { parent, bone }) if hand(bone) && self.holder(*parent) == Some(who)))
            .filter(|a| crate::loadout::is_weapon_file(&a.asset))
            .map(|a| a.id)
            .collect()
    }

    /// Grenade qu'un personnage a en main droite.
    pub fn held_grenade(&self, who: u64) -> Option<u64> {
        self.held(who, Some("R_WEAPON")).into_iter().find(|&id| self.actor(id).is_some_and(|a| crate::loadout::is_grenade(&a.asset)))
    }

    /// Modèle que lance `b` : la grenade que le soldat a en main, sinon celle du lancer.
    pub fn grenade_thrown(&self, b: &crate::gunfire::Burst) -> Option<String> {
        let own = &b.throw.as_ref()?.grenade;
        Some(self.held_grenade(b.weapon).and_then(|id| self.actor(id)).map_or(own, |a| &a.asset).clone())
    }

    /// Cette grenade a-t-elle quitté la main qui la tient ? Elle y revient pour le lancer suivant.
    fn thrown_away(&self, a: &Actor, frame: f32) -> bool {
        if !self.gunfire.iter().any(|b| b.throw.is_some()) || !crate::loadout::is_grenade(&a.asset) {
            return false;
        }
        let Some(who) = self.holder(a.id).filter(|w| self.held_grenade(*w) == Some(a.id)) else { return false };
        let begun = || self.gunfire.iter().filter(|b| b.throw.is_some() && b.weapon == who && b.frame as f32 <= frame);
        let Some(last) = begun().max_by_key(|b| b.frame) else { return false };
        let taken = last.recoil > 0.0 && (frame - last.frame as f32) / self.fps() >= crate::grenade::GRAB;
        // (celle du premier lancer était déjà dans la main)
        last.leaves(self.fps()) <= frame || (!taken && begun().any(|b| b.frame < last.frame))
    }

    /// Images par seconde de la timeline.
    fn fps(&self) -> f32 {
        if self.timeline.fps > 0.0 { self.timeline.fps } else { 30.0 }
    }

    /// Met l'acteur `new` dans la main `bone` de `who`, à la place de ce qui s'y trouve ; les tirs de
    /// l'arme d'avant passent à la nouvelle si elle tire aussi (sinon ils partent avec elle). Rend ce
    /// qui a quitté la scène.
    pub fn put_in_hand(&mut self, new: u64, who: u64, bone: &str) -> Vec<u64> {
        let old = self.held(who, Some(bone));
        if self.actor(new).is_some_and(|a| crate::gunfire::Weapon::of(&a.asset).is_some()) {
            for b in self.gunfire.iter_mut().filter(|b| old.contains(&b.weapon)) {
                b.weapon = new;
            }
        }
        if let Some(a) = self.actor_mut(new) {
            a.attachment = Some(Attachment::Bone { parent: who, bone: bone.into() });
        }
        // (avec ce qui y serait accroché)
        let gone: Vec<u64> = old.iter().flat_map(|&o| std::iter::once(o).chain(self.descendants(o))).collect();
        for &id in &gone {
            self.remove(id);
        }
        gone
    }

    /// Les bras de `who` retombent s'il ne tient plus rien : sa tenue ne vaut qu'avec une arme.
    pub fn relax_empty_hands(&mut self, who: Option<u64>) {
        let Some(who) = who.filter(|w| self.held(*w, None).is_empty()) else { return };
        if let Some(a) = self.actor_mut(who) {
            a.anim.stance.clear();
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.actors.retain(|a| a.id != id);
        self.gunfire.retain(|b| b.weapon != id);
        self.camera.dismount(|bearer| bearer == id);
        for a in &mut self.actors {
            if a.attachment.as_ref().is_some_and(|t| t.parent() == id) {
                a.attachment = None;
            }
        }
    }

    /// Tous les acteurs attachés (directement ou non) à `id`, sans `id` lui-même.
    pub fn descendants(&self, id: u64) -> Vec<u64> {
        let mut out: Vec<u64> = Vec::new();
        let mut stack = vec![id];
        while let Some(p) = stack.pop() {
            for a in &self.actors {
                if a.id != id && !out.contains(&a.id) && a.attachment.as_ref().is_some_and(|t| t.parent() == p) {
                    out.push(a.id);
                    stack.push(a.id);
                }
            }
        }
        out
    }

    /// Acteurs à dessiner : visibles, et dont l'emplacement n'est pas couvert par une autre pièce
    /// visible du même personnage (comme dans le jeu, une cagoule intégrale `CoveredSlots
    /// CustomizationHead` masque la tête ; la tête revient si on masque le casque). Une grenade
    /// lancée n'est plus dans la main.
    pub fn drawn_actors(&self) -> impl Iterator<Item = &Actor> {
        let mut covered: Vec<(u64, &str)> = Vec::new();
        for a in self.actors.iter().filter(|a| a.visible && !a.model.covered_slots.is_empty()) {
            let root = self.merge_root(a.id);
            covered.extend(a.model.covered_slots.iter().map(|s| (root, s.as_str())));
        }
        let hidden: Vec<u64> = if covered.is_empty() {
            Vec::new()
        } else {
            self.actors
                .iter()
                .filter(|a| {
                    a.model.equip_slot.as_deref().is_some_and(|slot| {
                        let root = self.merge_root(a.id);
                        covered.iter().any(|(r, s)| *r == root && s.eq_ignore_ascii_case(slot))
                    })
                })
                .map(|a| a.id)
                .collect()
        };
        self.actors.iter().filter(move |a| a.visible && !hidden.contains(&a.id) && !self.thrown_away(a, self.shown))
    }

    /// Personnage auquel une pièce est fusionnée (en remontant les fusions) ; l'acteur lui-même sinon.
    pub fn merge_root(&self, id: u64) -> u64 {
        let mut cur = id;
        for _ in 0..self.actors.len() {
            match self.actor(cur).and_then(|a| a.attachment.as_ref()) {
                Some(Attachment::BoneMerge { parent }) if self.actor(*parent).is_some() && *parent != id => cur = *parent,
                _ => break,
            }
        }
        cur
    }

    /// L'acteur est `body`, ou une pièce ou une arme qu'il porte (en remontant les attaches).
    pub fn carried_by(&self, id: u64, body: u64) -> bool {
        let mut cur = id;
        for _ in 0..=self.actors.len() {
            if cur == body {
                return true;
            }
            match self.actor(cur).and_then(|a| a.attachment.as_ref()) {
                Some(at) => cur = at.parent(),
                None => break,
            }
        }
        false
    }

    /// Ordre d'évaluation : parents avant enfants attachés.
    fn order(&self) -> Vec<usize> {
        let mut order = Vec::new();
        let mut done = vec![false; self.actors.len()];
        for _ in 0..self.actors.len() + 1 {
            for (i, a) in self.actors.iter().enumerate() {
                if done[i] {
                    continue;
                }
                let ready = match &a.attachment {
                    None => true,
                    Some(t) => match self.index_of(t.parent()) {
                        Some(p) => done[p],
                        None => true,
                    },
                };
                if ready {
                    done[i] = true;
                    order.push(i);
                }
            }
        }
        // cycles éventuels : on les évalue quand même
        for (i, d) in done.iter().enumerate() {
            if !d {
                order.push(i);
            }
        }
        order
    }

    /// Évalue toutes les poses et matrices monde à une image.
    pub fn evaluate(&mut self, frame: f32) {
        self.evaluate_local(frame, None, true);
        self.update_world();
        self.shown = frame;
    }

    /// Vue de la caméra de prise à l'image `frame`, embarquée sur un personnage ou non.
    pub fn shot_view(&mut self, frame: f32) -> crate::camera::ViewParams {
        let track = std::mem::take(&mut self.camera);
        let view = crate::mount::track_view(&track, self, frame);
        self.camera = track;
        view
    }

    /// Poses locales à l'image `frame`, de toute la scène ou des seuls acteurs `only` (indices) ;
    /// sans `grounded`, les racines ne sont pas mises à la hauteur du sol.
    fn evaluate_local(&mut self, frame: f32, only: Option<&[usize]>, grounded: bool) {
        let kicks = self.kicks_at(frame);
        let throws = self.throws_at(frame);
        let ground = self.ground.as_ref();
        for (i, a) in self.actors.iter_mut().enumerate() {
            if only.is_some_and(|o| !o.contains(&i)) {
                continue;
            }
            a.evaluate_local(frame);
            if a.attachment.is_none() {
                if let Some(g) = ground.filter(|_| grounded) {
                    a.follow_ground(g, frame);
                }
                if let Some(w) = &self.walking {
                    a.walk(w, ground, frame);
                }
            }
            // (après la marche automatique, qui écrit tout le corps : on tire et on lance en marchant)
            for (_, k, name, t, w) in kicks.iter().filter(|x| x.0 == a.id) {
                let Some(clip) = k.clips.get(name) else { continue };
                crate::gunfire::Kicks::apply(clip, &a.model.skeleton, &mut a.pose, *t, *w);
            }
            if let Some((k, (_, _, g))) = self.kicks.as_ref().zip(throws.iter().find(|x| x.1 == a.id)) {
                k.throws.apply(g, &a.model.skeleton, &mut a.pose);
            }
        }
    }

    /// Celui qui tient une pièce ou une arme : le premier personnage en remontant ses attaches.
    pub fn holder(&self, id: u64) -> Option<u64> {
        let mut cur = id;
        for _ in 0..self.actors.len() {
            let a = self.actor(cur)?;
            if !matches!(a.attachment, Some(Attachment::BoneMerge { .. })) && a.bone_index("SPINELOWER").is_some() {
                return Some(cur);
            }
            cur = a.attachment.as_ref()?.parent();
        }
        None
    }

    /// Reculs en cours : tireur, animations, nom du clip, temps dans le clip, force.
    fn kicks_at(&self, frame: f32) -> Vec<(u64, crate::gunfire::Kicks, &'static str, f32, f32)> {
        let Some(k) = self.kicks.as_ref().filter(|_| !self.gunfire.is_empty()) else { return Vec::new() };
        let mut out: Vec<(i32, (u64, crate::gunfire::Kicks, &'static str, f32, f32))> = Vec::new();
        let longest = k.clips.values().map(|c| c.duration()).fold(0.0, f32::max) * k.fps.max(1.0);
        for b in &self.gunfire {
            // rafale à venir ou recul fini : inutile de chercher de quelle arme il s'agit
            if frame < b.frame as f32 || frame > b.last_frame(k.fps) + longest + 1.0 {
                continue;
            }
            let kick = || {
                let name = crate::gunfire::Weapon::of(&self.actor(b.weapon)?.asset)?.recoil?;
                let (t, w) = k.at(b, k.clips.get(name)?, frame)?;
                Some((self.holder(b.weapon)?, k.clone(), name, t, w))
            };
            let Some(kick) = kick() else { continue };
            // un seul recul par tireur : la dernière rafale partie (additionnés, ils le tordraient)
            match out.iter_mut().find(|(_, o)| o.0 == kick.0) {
                Some(o) if b.frame >= o.0 => *o = (b.frame, kick),
                Some(_) => {}
                None => out.push((b.frame, kick)),
            }
        }
        out.into_iter().map(|(_, kick)| kick).collect()
    }

    /// Lancers en cours, un par soldat (le dernier commencé) : image du départ, soldat, geste.
    fn throws_at(&self, frame: f32) -> Vec<(i32, u64, crate::grenade::Gesture)> {
        use crate::grenade::{Family, Gesture};
        let Some(k) = self.kicks.as_ref() else { return Vec::new() };
        let mut out: Vec<(i32, u64, Gesture)> = Vec::new();
        for b in self.gunfire.iter().filter(|b| b.throw.is_some() && b.recoil > 0.0 && b.frame as f32 <= frame) {
            let held = self.held(b.weapon, Some("R_WEAPON"));
            let held = held.first().and_then(|id| self.actor(*id)).map(|a| a.asset.as_str());
            let family = Family::of(held);
            let since = (frame - b.frame as f32) / k.fps.max(1.0);
            if since >= k.throws.duration(family) {
                continue;
            }
            let passes = held.is_some_and(|h| !crate::loadout::is_grenade(h));
            out.retain(|o| o.1 != b.weapon || o.0 > b.frame);
            if !out.iter().any(|o| o.1 == b.weapon) {
                out.push((b.frame, b.weapon, Gesture { family, since, passes }));
            }
        }
        out
    }

    /// Place d'un acteur dans le monde à l'image `frame`, sans toucher à la pose courante : seuls
    /// lui et ceux qui le portent sont évalués.
    pub fn world_at(&mut self, id: u64, frame: f32) -> Option<Mat4> {
        self.pose_at(id, frame, |a| a.root_world)
    }

    /// Ce que `read` lit d'un acteur dans sa pose de l'image `frame`, voir [`Self::world_at`].
    pub fn pose_at<T>(&mut self, id: u64, frame: f32, read: impl FnOnce(&Actor) -> T) -> Option<T> {
        self.pose_of(id, frame, true, read)
    }

    /// Comme [`Self::pose_at`] quand `read` ne lit que des angles au-dessus du bassin : le sol n'y
    /// change rien (il règle la hauteur du personnage et plie ses jambes), et le chercher est long
    /// dans un décor chargé.
    pub fn upper_angles_at<T>(&mut self, id: u64, frame: f32, read: impl FnOnce(&Actor) -> T) -> Option<T> {
        self.pose_of(id, frame, false, read)
    }

    fn pose_of<T>(&mut self, id: u64, frame: f32, grounded: bool, read: impl FnOnce(&Actor) -> T) -> Option<T> {
        let mut chain = vec![self.index_of(id)?];
        while let Some(p) = self.actors[*chain.last()?].attachment.as_ref().and_then(|t| self.index_of(t.parent())) {
            if chain.contains(&p) {
                break;
            }
            chain.push(p);
        }
        chain.reverse();
        let saved: Vec<_> = chain
            .iter()
            .map(|&i| {
                let a = &self.actors[i];
                (a.pose.clone(), a.root_pose, a.world.clone(), a.root_world)
            })
            .collect();
        self.evaluate_local(frame, Some(&chain), grounded);
        for &i in &chain {
            self.update_actor_world(i, grounded);
        }
        let out = read(&self.actors[*chain.last()?]);
        for (&i, (pose, root_pose, world, root_world)) in chain.iter().zip(saved) {
            let a = &mut self.actors[i];
            (a.pose, a.root_pose, a.world, a.root_world) = (pose, root_pose, world, root_world);
        }
        Some(out)
    }

    /// Comme [`Self::pose_at`], mais l'image affichée se lit telle quelle, retouches non posées en
    /// clé comprises.
    pub fn shown_at<T>(&mut self, id: u64, frame: f32, read: impl FnOnce(&Actor) -> T) -> Option<T> {
        if frame == self.shown {
            return self.actor(id).map(read);
        }
        self.pose_at(id, frame, read)
    }

    /// Matrices de skinning des acteurs à l'image `frame` (flou de mouvement : os au début de la
    /// pose), sans toucher à leur pose courante, retouches non posées en clé comprises.
    pub fn skins_at(&mut self, frame: f32) -> HashMap<u64, Vec<Mat4>> {
        let saved: Vec<_> = self.actors.iter().map(|a| (a.pose.clone(), a.root_pose, a.world.clone(), a.root_world)).collect();
        let shown = self.shown;
        self.evaluate(frame);
        self.shown = shown;
        let skins = self.actors.iter().map(|a| (a.id, a.skin_matrices())).collect();
        for (a, (pose, root_pose, world, root_world)) in self.actors.iter_mut().zip(saved) {
            (a.pose, a.root_pose, a.world, a.root_world) = (pose, root_pose, world, root_world);
        }
        skins
    }

    /// Recalcule les matrices monde à partir des poses locales courantes.
    pub fn update_world(&mut self) {
        for i in self.order() {
            self.update_actor_world(i, true);
        }
    }

    /// Matrices monde d'un acteur ; celles de l'acteur qui le porte doivent être à jour. `grounded` :
    /// ses pieds se posent sur le relief.
    fn update_actor_world(&mut self, i: usize, grounded: bool) {
        let attachment = self.actors[i].attachment.clone();
        let mut root = self.actors[i].root_pose.to_mat4();
        let mut merged: HashMap<u32, Mat4> = HashMap::new();
        match &attachment {
            Some(Attachment::Bone { parent, bone }) => {
                if let Some(p) = self.actor(*parent) {
                    let w = p.bone_index(bone).map(|b| p.world[b]).unwrap_or(p.root_world);
                    root = w * root;
                }
            }
            Some(Attachment::BoneMerge { parent }) => {
                if let Some(p) = self.actor(*parent) {
                    root = p.root_world * root;
                    // déformation de chaque os du parent (monde × liaison inverse) : un modèle
                    // dont le squelette a d'autres orientations de liaison (casquettes
                    // CommissarHat, Look005Upgrade…) suit le même mouvement que le parent
                    for (b, w) in p.model.skeleton.bones.iter().zip(&p.world) {
                        merged.insert(b.hash, *w * b.inverse_bind);
                    }
                }
            }
            None => {}
        }
        let a = &mut self.actors[i];
        a.root_world = root;
        if merged.is_empty() {
            let planted = match (&attachment, self.ground.as_ref().filter(|_| grounded)) {
                (None, Some(g)) => crate::foot_ik::plant(&a.model.skeleton, &a.pose, root, g),
                _ => None,
            };
            a.world = planted.unwrap_or_else(|| a.model.skeleton.world_matrices(&a.pose, root));
        } else {
            // fusion : os de même nom déformés comme ceux du parent, les autres suivent leur hiérarchie
            let sk = &a.model.skeleton;
            let mut world = vec![Mat4::IDENTITY; sk.bones.len()];
            for b in sk.eval_order() {
                let bone = &sk.bones[b];
                world[b] = if let Some(d) = merged.get(&bone.hash) {
                    *d * bone.bind_world
                } else {
                    let local = a.pose[b].to_mat4();
                    match bone.parent {
                        Some(p) => world[p] * local,
                        None => root * local,
                    }
                };
            }
            a.world = world;
        }
    }

    /// Déplace toutes les clés et tous les tirs pour une nouvelle cadence (`ratio` : nouvelle /
    /// ancienne) : la durée et la vitesse ne changent pas.
    pub fn retime(&mut self, ratio: f64) {
        use crate::anim::retime_keys;
        for a in &mut self.actors {
            retime_keys(&mut a.anim.root.keys, ratio);
            a.anim.bones.iter_mut().for_each(|t| retime_keys(&mut t.keys, ratio));
        }
        retime_keys(&mut self.camera.keys, ratio);
        retime_keys(&mut self.sun.keys, ratio);
        retime_keys(&mut self.ambiance.keys, ratio);
        for b in &mut self.gunfire {
            b.frame = crate::anim::retime_frame(b.frame, ratio);
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            actors: self.actors.clone(),
            camera: self.camera.clone(),
            sun: self.sun.clone(),
            ambiance: self.ambiance.clone(),
            impacts: self.impacts.clone(),
            gunfire: self.gunfire.clone(),
            timeline: self.timeline.clone(),
        }
    }

    /// Revient à l'état mémorisé : animation et liens des acteurs présents, et liste des
    /// acteurs elle-même (un acteur supprimé depuis revient, un acteur ajouté depuis s'en va).
    pub fn restore(&mut self, s: &Snapshot) {
        let mut cur = std::mem::take(&mut self.actors);
        self.actors = s
            .actors
            .iter()
            .map(|snap| match cur.iter().position(|a| a.id == snap.id) {
                Some(i) => {
                    let mut a = cur.swap_remove(i);
                    a.anim = snap.anim.clone();
                    a.attachment = snap.attachment.clone();
                    a
                }
                None => snap.clone(),
            })
            .collect();
        self.camera = s.camera.clone();
        self.sun = s.sun.clone();
        self.ambiance = s.ambiance.clone();
        self.impacts = s.impacts.clone();
        self.gunfire = s.gunfire.clone();
        self.timeline = s.timeline.clone();
    }

}

#[derive(Clone)]
pub struct Snapshot {
    /// copies complètes, pour pouvoir faire revenir un acteur supprimé
    actors: Vec<Actor>,
    camera: CamTrack,
    sun: SunTrack,
    ambiance: AmbTrack,
    impacts: Vec<crate::impacts::Impact>,
    gunfire: Vec<crate::gunfire::Burst>,
    timeline: Timeline,
}

impl PartialEq for Snapshot {
    /// Seul ce qui est annulable compte : liste des acteurs, animation, liens, caméra, éclairage,
    /// impacts, tirs.
    fn eq(&self, o: &Self) -> bool {
        self.actors.len() == o.actors.len()
            && self
                .actors
                .iter()
                .zip(&o.actors)
                .all(|(a, b)| a.id == b.id && a.anim == b.anim && a.attachment == b.attachment)
            && self.camera == o.camera
            && self.sun == o.sun
            && self.ambiance == o.ambiance
            && self.impacts == o.impacts
            && self.gunfire == o.gunfire
            && self.timeline == o.timeline
    }
}

/// Historique annuler / rétablir.
#[derive(Default)]
pub struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

impl History {
    pub fn push(&mut self, s: Snapshot) {
        if self.undo.last() != Some(&s) {
            self.undo.push(s);
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
    }
    /// Fond la dernière modification dans la précédente : un seul Ctrl+Z pour les deux.
    pub fn merge_last(&mut self) {
        self.undo.pop();
    }
    pub fn undo(&mut self, scene: &mut Scene) -> bool {
        if let Some(s) = self.undo.pop() {
            self.redo.push(scene.snapshot());
            scene.restore(&s);
            true
        } else {
            false
        }
    }
    pub fn redo(&mut self, scene: &mut Scene) -> bool {
        if let Some(s) = self.redo.pop() {
            self.undo.push(scene.snapshot());
            scene.restore(&s);
            true
        } else {
            false
        }
    }
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
    /// Nombre d'étapes à annuler.
    pub fn depth(&self) -> usize {
        self.undo.len()
    }
}

// ---------------------------------------------------------------- fichier projet

/// Marqueur de la timeline : une image repérée, avec un nom facultatif.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub frame: i32,
    #[serde(default)]
    pub name: String,
}


#[derive(Serialize, Deserialize)]
pub struct ProjectFile {
    pub format: String,
    pub fps: f32,
    pub start: i32,
    pub end: i32,
    pub actors: Vec<ActorFile>,
    pub camera: CamTrack,
    /// ambiance et éclairage (absents des anciens projets : éclairage studio)
    #[serde(default)]
    pub lighting: crate::environment::Lighting,
    /// clés du soleil (absentes des anciens projets : soleil fixe)
    #[serde(default)]
    pub sun: SunTrack,
    /// clés d'ambiance (absentes des anciens projets : ambiance fixe)
    #[serde(default)]
    pub ambiance_keys: AmbTrack,
    /// décor d'une carte (absent des anciens projets : pas de décor)
    #[serde(default)]
    pub decor: Option<crate::decor::DecorSettings>,
    /// rotation de la grille au sol (degrés ; absente des anciens projets : 0)
    #[serde(default)]
    pub grid_yaw: f32,
    /// origine de la grille au sol (absente des anciens projets : 0, 0, 0)
    #[serde(default)]
    pub grid_origin: [f32; 3],
    /// particules d'ambiance (absentes des anciens projets : « Auto », selon le continent)
    #[serde(default)]
    pub particles: crate::particles::Particles,
    /// post-traitement : étalonnage, profondeur de champ, netteté (absent des anciens projets : neutre)
    #[serde(default)]
    pub post: crate::post::PostFx,
    /// repères d'entrée et de sortie de l'export (absents des anciens projets : aucun)
    #[serde(default)]
    pub export_marks: Option<(i32, i32)>,
    /// marqueurs de la timeline (absents des anciens projets : aucun)
    #[serde(default)]
    pub markers: Vec<Marker>,
    /// caméra de travail à l'enregistrement (absente des anciens projets : la vue ne bouge pas)
    #[serde(default)]
    pub work_camera: Option<crate::camera::OrbitCamera>,
    /// impacts posés sur le décor (absents des anciens projets : aucun)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub impacts: Vec<crate::impacts::Impact>,
    /// tirs des armes (absents des anciens projets : aucun)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gunfire: Vec<crate::gunfire::Burst>,
}

#[derive(Serialize, Deserialize)]
pub struct ActorFile {
    pub id: u64,
    pub name: String,
    pub asset: String,
    pub visible: bool,
    pub attachment: Option<Attachment>,
    pub root: Track,
    pub root_static: Key,
    /// pistes par nom d'os
    pub bones: BTreeMap<String, Track>,
    /// tenue de l'arme par nom d'os (absente des anciens projets : la pose du modèle)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stance: BTreeMap<String, Key>,
    /// camouflage (absent des anciens projets : couleurs d'origine)
    #[serde(default)]
    pub camo: crate::camo::Camo,
    /// décalcomanie (absente des anciens projets : aucune)
    #[serde(default)]
    pub decal: crate::decal::Decal,
}

impl ActorFile {
    pub fn from_actor(a: &Actor) -> Self {
        let bones = a
            .model
            .skeleton
            .bones
            .iter()
            .zip(&a.anim.bones)
            .filter(|(_, t)| !t.is_empty())
            .map(|(b, t)| (b.name.clone(), t.clone()))
            .collect();
        let stance = a
            .model
            .skeleton
            .bones
            .iter()
            .zip(&a.anim.stance)
            .filter_map(|(b, t)| Some((b.name.clone(), Key::new(0, t.as_ref()?, Interp::Smooth))))
            .collect();
        Self {
            id: a.id,
            name: a.name.clone(),
            asset: a.asset.clone(),
            visible: a.visible,
            attachment: a.attachment.clone(),
            root: a.anim.root.clone(),
            root_static: Key::new(0, &a.anim.root_static, Interp::Smooth),
            bones,
            stance,
            camo: a.camo.clone(),
            decal: a.decal.clone(),
        }
    }

    pub fn apply_to(&self, a: &mut Actor) {
        a.id = self.id;
        a.name = self.name.clone();
        a.visible = self.visible;
        a.attachment = self.attachment.clone();
        a.camo = self.camo.clone();
        a.decal = self.decal.clone();
        a.anim.root = self.root.clone();
        a.anim.root_static = self.root_static.transform();
        for (name, t) in &self.bones {
            if let Some(i) = a.bone_index(name) {
                a.anim.bones[i] = t.clone();
            }
        }
        a.anim.stance = if self.stance.is_empty() { Vec::new() } else { vec![None; a.anim.bones.len()] };
        for (name, k) in &self.stance {
            if let Some(i) = a.bone_index(name) {
                a.anim.stance[i] = Some(k.transform());
            }
        }
    }
}

pub fn quat_from_euler_deg(e: Vec3) -> Quat {
    Quat::from_euler(glam::EulerRot::YXZ, e.y.to_radians(), e.x.to_radians(), e.z.to_radians())
}

pub fn euler_deg_from_quat(q: Quat) -> Vec3 {
    let (y, x, z) = q.to_euler(glam::EulerRot::YXZ);
    Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relief::{Footing, Relief};

    #[test]
    fn frame_rate_change_is_undone_exactly() {
        let mut scene = Scene::default();
        for frame in [0, 75] {
            scene.camera.set_key(crate::anim::CamKey { frame, eye: [0.0; 3], target: [0.0, 0.0, 1.0], fov_deg: 40.0, interp: Interp::Smooth, mount: None });
        }
        let marker = Marker { frame: 21, name: "a".into() };
        let before = Timeline { fps: 60.0, start: 0, end: 1251, marks: Some((3, 301)), markers: vec![marker] };
        scene.timeline = before.clone();
        let mut history = History::default();
        history.push(scene.snapshot());
        scene.retime(0.5);
        scene.timeline = before.at_rate(30.0);
        assert_eq!((scene.timeline.end, scene.camera.keys[1].frame), (626, 38));
        assert!(history.undo(&mut scene));
        assert_eq!((&scene.timeline, scene.camera.keys[1].frame), (&before, 75));
        assert!(history.redo(&mut scene));
        assert_eq!((scene.timeline.fps, scene.camera.keys[1].frame), (30.0, 38));
    }

    /// Un modèle dont ces os (m) descendent chacun du précédent.
    fn model(bones: &[(&str, f32)]) -> Arc<Model> {
        let bones = bones
            .iter()
            .enumerate()
            .map(|(i, (name, y))| {
                let bind = Mat4::from_translation(Vec3::Y * *y);
                let up = if i == 0 { *y } else { *y - bones[i - 1].1 };
                forgelight::skeleton::Bone {
                    name: name.to_string(),
                    hash: forgelight::hash::jenkins_upper(name),
                    parent: i.checked_sub(1),
                    inverse_bind: bind.inverse(),
                    bind_world: bind,
                    rest_local: Transform { translation: Vec3::Y * up, ..Transform::IDENTITY },
                }
            })
            .collect();
        Arc::new(Model { skeleton: forgelight::Skeleton { bones }, ..Default::default() })
    }

    /// Deux soldats armés, chacun d'un fusil qui tire une fois ; le second a aussi un sac sur le dos.
    fn armed() -> (Scene, [u64; 2], [u64; 2]) {
        let mut scene = Scene::default();
        let body = model(&[("SPINELOWER", 1.0), ("R_WEAPON", 1.4)]);
        let who = [0, 1].map(|_| scene.add("corps.adr", body.clone()));
        let guns = who.map(|w| {
            let g = scene.add("Weapon_TR_AssaultRifle001.adr", model(&[("ROOT", 0.0)]));
            scene.actor_mut(g).unwrap().attachment = Some(Attachment::Bone { parent: w, bone: "R_WEAPON".into() });
            g
        });
        let bag = scene.add("sac.adr", model(&[("ROOT", 0.0)]));
        scene.actor_mut(bag).unwrap().attachment = Some(Attachment::Bone { parent: who[1], bone: "SPINELOWER".into() });
        for (id, weapon) in guns.iter().enumerate() {
            scene.gunfire.push(crate::gunfire::Burst {
                id: id as u64,
                weapon: *weapon,
                frame: 0,
                shots: 1,
                rate: 600.0,
                target: [0.0; 3],
                normal: None,
                material: "METAL".into(),
                spread: 0.0,
                speed: 500.0,
                tracer: true,
                recoil: 1.0,
                seed: 0,
                throw: None,
            });
        }
        (scene, who, guns)
    }

    /// Une arme en remplace une autre dans la main visée, avec ses tirs ; un outil ne tire pas, et
    /// un seul retour en arrière rend l'arme, la tenue et les tirs.
    #[test]
    fn a_new_weapon_takes_the_place_of_the_old_one() {
        let (mut scene, who, guns) = armed();
        assert_eq!(scene.held(who[1], None), [guns[1]], "le sac n'est pas en main");
        assert!(scene.held(who[1], Some("L_WEAPON")).is_empty());
        let mut history = History::default();
        history.push(scene.snapshot());
        let pistol = scene.add("Weapon_TR_Pistol001.adr", model(&[("ROOT", 0.0)]));
        assert_eq!(scene.put_in_hand(pistol, who[1], "R_WEAPON"), [guns[1]]);
        assert_eq!((scene.held(who[0], None), scene.held(who[1], None)), (vec![guns[0]], vec![pistol]));
        assert_eq!(scene.gunfire.iter().map(|b| b.weapon).collect::<Vec<_>>(), [guns[0], pistol]);
        let kit = scene.add("Weapon_Common_HealTool.adr", model(&[("ROOT", 0.0)]));
        assert_eq!(scene.put_in_hand(kit, who[1], "R_WEAPON"), [pistol]);
        assert_eq!(scene.gunfire.iter().map(|b| b.weapon).collect::<Vec<_>>(), [guns[0]]);
        assert!(history.undo(&mut scene));
        assert_eq!((scene.held(who[1], None), scene.gunfire.len()), (vec![guns[1]], 2));
    }

    /// La tenue vaut pour les os sans clé, sort de la main l'arme qu'elle porte, s'annule et
    /// s'enregistre par nom d'os ; un projet sans tenue s'écrit comme avant.
    #[test]
    fn the_stance_is_the_pose_of_the_bones_without_keys() {
        let (mut scene, who, guns) = armed();
        let plain = serde_json::to_string(&ActorFile::from_actor(scene.actor(who[0]).unwrap())).unwrap();
        assert!(!plain.contains("stance"));
        let mut history = History::default();
        history.push(scene.snapshot());
        let up = Transform { translation: Vec3::Y * 0.6, ..Transform::IDENTITY };
        scene.actor_mut(who[0]).unwrap().anim.stance = vec![None, Some(up)];
        scene.evaluate(0.0);
        let height = |s: &Scene| s.actor(guns[0]).unwrap().root_world.w_axis.y;
        assert!((height(&scene) - 1.6).abs() < 1e-5, "{}", height(&scene));
        let saved = serde_json::to_string(&ActorFile::from_actor(scene.actor(who[0]).unwrap())).unwrap();
        // une clé passe avant la tenue
        scene.actor_mut(who[0]).unwrap().key_bone(1, 10, Transform::IDENTITY, Interp::Linear);
        scene.evaluate(10.0);
        assert!((height(&scene) - 1.0).abs() < 1e-5, "{}", height(&scene));
        assert!(history.undo(&mut scene));
        scene.evaluate(0.0);
        assert!((height(&scene) - 1.4).abs() < 1e-5, "{}", height(&scene));
        let a = scene.actor_mut(who[0]).unwrap();
        serde_json::from_str::<ActorFile>(&saved).unwrap().apply_to(a);
        assert_eq!(a.anim.stance, [None, Some(up)]);
        serde_json::from_str::<ActorFile>(&plain).unwrap().apply_to(a);
        assert!(a.anim.stance.is_empty());
    }

    /// La tenue part avec la dernière arme, pas avant.
    #[test]
    fn empty_hands_fall_back() {
        let (mut scene, who, guns) = armed();
        let up = vec![None, Some(Transform { translation: Vec3::Y * 0.6, ..Transform::IDENTITY })];
        for w in who {
            scene.actor_mut(w).unwrap().anim.stance = up.clone();
        }
        scene.relax_empty_hands(Some(who[0]));
        assert_eq!(scene.actor(who[0]).unwrap().anim.stance, up, "il tient encore son arme");
        scene.remove(guns[0]);
        scene.relax_empty_hands(Some(who[0]));
        assert!(scene.actor(who[0]).unwrap().anim.stance.is_empty());
        // détachée, l'arme reste dans la scène
        scene.actor_mut(guns[1]).unwrap().attachment = None;
        scene.relax_empty_hands(Some(who[1]));
        assert!(scene.actor(who[1]).unwrap().anim.stance.is_empty());
        scene.relax_empty_hands(None);
        scene.relax_empty_hands(Some(999));
    }

    /// Sol plat à y = 0 et escalier de 8 marches (25 cm × 40 cm) qui monte vers +x depuis x = 0,
    /// puis palier à 2 m.
    fn stairs() -> Footing {
        let slab = |x0: f32, x1: f32, y: f32| {
            let p = |x: f32, z: f32| Vec3::new(x, y, z);
            [[p(x0, -2.0), p(x1, -2.0), p(x0, 2.0)], [p(x1, -2.0), p(x1, 2.0), p(x0, 2.0)]]
        };
        let mut solids: Vec<[Vec3; 3]> = slab(-10.0, 0.0, 0.0).to_vec();
        for k in 0..8 {
            solids.extend(slab(k as f32 * 0.4, (k + 1) as f32 * 0.4, (k + 1) as f32 * 0.25));
        }
        solids.extend(slab(3.2, 10.0, 2.0));
        Footing { relief: Arc::new(Relief::new(Vec::new(), solids).unwrap()), ground: 0.0, max_slope: 35.0 }
    }

    fn key(frame: i32, t: [f32; 3], yaw_deg: f32) -> Key {
        let tr = Transform { translation: Vec3::from(t), rotation: Quat::from_rotation_y(yaw_deg.to_radians()), scale: Vec3::ONE };
        Key::new(frame, &tr, Interp::Smooth)
    }

    /// Chenilles : la distance compte en marche avant, se soustrait en marche arrière, suit
    /// l'avant dans un virage et se rapporte à la taille du modèle.
    #[test]
    fn track_distance_follows_the_heading() {
        let fwd = Track { keys: vec![key(0, [0.0, 0.0, 0.0], 0.0), key(30, [0.0, 0.0, 6.0], 0.0)] };
        assert!(track_distance(&fwd, -5.0).abs() < 1e-4);
        assert!((track_distance(&fwd, 30.0) - 6.0).abs() < 1e-3);
        assert!((track_distance(&fwd, 90.0) - 6.0).abs() < 1e-3, "après la dernière clé, il est arrêté");
        let mid = track_distance(&fwd, 15.0);
        assert!(mid > 0.5 && mid < 5.5, "{mid}");
        // tourné vers −z en avançant vers +z : il recule
        let back = Track { keys: vec![key(0, [0.0, 0.0, 0.0], 180.0), key(30, [0.0, 0.0, 6.0], 180.0)] };
        assert!((track_distance(&back, 30.0) + 6.0).abs() < 1e-3);
        // de côté : les chenilles ne bougent pas
        let side = Track { keys: vec![key(0, [0.0, 0.0, 0.0], 0.0), key(30, [6.0, 0.0, 0.0], 0.0)] };
        assert!(track_distance(&side, 30.0).abs() < 1e-3);
        // quart de cercle de rayon 10 m en tournant avec le trajet : un quart de la circonférence
        let r = 10.0f32;
        let arc = Track {
            keys: (0..=8)
                .map(|k| {
                    let a = std::f32::consts::FRAC_PI_2 * k as f32 / 8.0;
                    key(k * 10, [r - r * a.cos(), 0.0, r * a.sin()], a.to_degrees())
                })
                .collect(),
        };
        let quarter = std::f32::consts::FRAC_PI_2 * r;
        let d = track_distance(&arc, 80.0);
        assert!((d - quarter).abs() / quarter < 0.03, "{d} au lieu de {quarter}");
        // véhicule deux fois plus grand : la moitié dans le repère du modèle
        let mut big = fwd.clone();
        for k in &mut big.keys {
            k.s = [2.0; 3];
        }
        assert!((track_distance(&big, 30.0) - 3.0).abs() < 1e-3);
    }

    fn yaw(k: &Key) -> f32 {
        let f = Quat::from_array(k.r) * Vec3::Z;
        f.x.atan2(f.z).to_degrees()
    }

    /// De A (en bas) à B (sur le palier) : à chaque image la racine est sur une marche, jamais
    /// dans l'escalier ni au-dessus.
    #[test]
    fn walks_on_each_step_between_keys() {
        let g = stairs();
        let track = Track { keys: vec![key(0, [-3.0, 0.0, 0.0], 0.0), key(100, [6.0, 2.0, 0.0], 0.0)] };
        let mut trails = Default::default();
        for f in 1..100 {
            let p = track.sample(f as f32).unwrap().translation;
            let y = ground_between_keys(&track, &g, f as f32, &mut trails).unwrap();
            let step = if p.x < 0.0 { 0.0 } else if p.x >= 3.2 { 2.0 } else { ((p.x / 0.4).floor() + 1.0) * 0.25 };
            assert!((y - step).abs() < 1e-4, "image {f} : x {:.2}, y {y} au lieu de {step}", p.x);
        }
        // une clé en l'air (un saut) : trajectoire laissée telle quelle
        let jump = Track { keys: vec![key(0, [-3.0, 0.0, 0.0], 0.0), key(100, [-1.0, 1.5, 0.0], 0.0)] };
        assert_eq!(ground_between_keys(&jump, &g, 50.0, &mut trails), None);
    }

    /// Les trajets gardés en mémoire donnent exactement la pose du trajet rejoué en entier, dans
    /// n'importe quel ordre, et une clé, un sol ou une cadence qui change les fait oublier.
    #[test]
    fn remembered_walks_change_nothing() {
        use crate::walk::{Gait, Gaits, Walking};
        let cycle = |secs: f32| {
            let n = (secs * 30.0) as usize + 1;
            let path = (0..n).map(|i| (Quat::IDENTITY, Vec3::Z * 2.0 * i as f32 / (n - 1) as f32)).collect();
            let clip = crate::clips::DecodedClip { name: "test".into(), sample_rate: 30.0, bone_hashes: Vec::new(), bind: Vec::new(), frames: vec![Vec::new(); n], trajectory: Some(path) };
            Gait { clip: Arc::new(clip), stride: 2.0 }
        };
        let gaits = Arc::new(Gaits { walk: cycle(1.0), run: Some(cycle(0.5)) });
        let keys = vec![key(0, [-6.0, 0.0, 0.0], 0.0), key(100, [-3.0, 0.0, 0.5], 0.0), key(160, [6.0, 2.0, 0.0], 0.0), key(230, [3.5, 2.0, 1.0], 0.0)];
        let (mut track, mut g, mut fps) = (Track { keys }, stairs(), 30.0);
        let mut trails = crate::trail::Trails::default();
        for round in 0..5 {
            match round {
                1 => track.keys[2].t = [5.0, 2.0, 0.4],
                2 => g = stairs(),
                3 => g.ground = 0.1,
                4 => fps = 60.0,
                _ => {}
            }
            let w = Walking { gaits: gaits.clone(), fps };
            for n in 0..900 {
                // images dans le désordre, entières une fois sur quatre
                let f = ((n * 397) % 920) as f32 * 0.25;
                let i = track.keys.partition_point(|k| (k.frame as f32) <= f);
                let y = ground_between_keys(&track, &g, f, &mut trails);
                let whole = (i > 0 && i < track.keys.len() && track.keys[i - 1].frame as f32 != f).then(|| ground_along(&track, &g, i, f, |_, _| ())).flatten();
                assert_eq!(y.map(f32::to_bits), whole.map(f32::to_bits), "tour {round}, image {f}");
                if i == 0 || i >= track.keys.len() {
                    continue;
                }
                let trail = trails.at(&track, i, Some(&g), |k| key_on_ground(&g, k));
                assert_eq!(trail.grounded, key_on_ground(&g, &track.keys[i - 1]) && key_on_ground(&g, &track.keys[i]));
                let (kept, whole) = [trail.phases(&w), &mut Vec::new()].map(|seen| crate::walk::stride(&track, &[], f, fps, &w.gaits, |_| true, seen).unwrap()).into();
                assert_eq!([kept.phase, kept.speed, kept.heading, kept.run].map(f32::to_bits), [whole.phase, whole.speed, whole.heading, whole.run].map(f32::to_bits), "tour {round}, image {f}");
            }
        }
    }

    /// Il attendait en A en regardant ailleurs : A et B regardent vers B, il se tourne juste avant
    /// de partir ; ajuster B de nouveau n'empile pas de clés.
    #[test]
    fn faces_point_b() {
        let mut track = Track { keys: vec![key(0, [0.0, 0.0, 0.0], 57.5), key(121, [0.0, 0.0, 0.4], 57.5), key(284, [-14.7, 4.0, -0.7], 57.5)] };
        // l'attente : une clé à 0 et une à 121 au même endroit (à 40 cm près : il s'est déjà déplacé)
        track.keys[1].t = [0.0, 0.0, 0.0];
        face_travel(&mut track, 284, 10);
        let want = (-14.7f32).atan2(-0.7).to_degrees();
        let frames: Vec<i32> = track.keys.iter().map(|k| k.frame).collect();
        assert_eq!(frames, [0, 111, 121, 284]);
        assert!((yaw(&track.keys[1]) - 57.5).abs() < 0.01);
        assert!((yaw(&track.keys[2]) - want).abs() < 0.01 && (yaw(&track.keys[3]) - want).abs() < 0.01);
        track.keys[3].t = [-14.0, 4.0, -2.0];
        face_travel(&mut track, 284, 10);
        assert_eq!(track.keys.len(), 4);
        // arrivé d'ailleurs en B, il repart vers C : il se tourne sur place en B
        track.set_key(key(400, [-14.0, 4.0, 8.0], 0.0));
        face_travel(&mut track, 400, 10);
        let frames: Vec<i32> = track.keys.iter().map(|k| k.frame).collect();
        assert_eq!(frames, [0, 111, 121, 284, 294, 400]);
        assert!(yaw(&track.keys[4]).abs() < 0.01 && yaw(&track.keys[5]).abs() < 0.01);
    }
}
