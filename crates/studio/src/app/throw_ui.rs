//! Interface des lancers de grenades (voir `crate::grenade`) : « Lancer ici » au clic droit dans la
//! vue, réglages d'un lancer dans l'inspecteur du soldat, et trajectoire tracée dans la vue.

use super::gunfire_ui::Aim;
use super::StudioApp;
use crate::grenade::{self, Kind, Throw, Trigger};
use crate::gunfire::{self, Burst};
use crate::loadout;
use crate::render::{DrawItem, Lines};
use crate::skins;
use eframe::egui::{self, Color32, RichText};
use glam::Vec3;

/// Distance (m) d'un lancer droit devant soi.
const AHEAD: f32 = 12.0;
/// Attente (s) d'un choc ou de l'arrêt au sol, avant que le vol soit calculé.
const USUAL_FLIGHT: f32 = 3.0;
/// Temps (s) laissé à la fin d'un lancer ajouté, pour que ses fumées se voient.
const AFTER: f32 = 2.0;

const WARN: Color32 = Color32::from_rgb(230, 150, 90);

fn trigger_label(t: Trigger) -> &'static str {
    match t {
        Trigger::Fuse => tr!("à la fin de la mèche", "when the fuse ends"),
        Trigger::Contact => tr!("au premier choc", "on first contact"),
        Trigger::Rest => tr!("une fois posée", "once at rest"),
    }
}

/// Nom d'une grenade dans le jeu.
fn grenade_label(asset: &str) -> String {
    let known = loadout::items().iter().find(|i| i.asset.eq_ignore_ascii_case(asset)).map(|i| i.label());
    known.unwrap_or_else(|| asset.rsplit_once('.').map_or(asset, |a| a.0).to_string())
}

impl StudioApp {
    /// Décor où tombent les balles et les grenades.
    pub(super) fn place(&self) -> Option<gunfire::Place> {
        let (zone, origin) = self.decor_origin()?;
        Some(gunfire::Place { zone, origin, relief: self.decor.relief.clone() })
    }

    /// Le soldat qui peut lancer une grenade : cet acteur, ou celui qui le porte. Un MAX n'a pas de
    /// main libre.
    pub(super) fn thrower(&self, id: u64) -> Option<u64> {
        let who = self.scene.holder(id)?;
        let a = self.scene.actor(who)?;
        (a.bone_index("R_WRIST").is_some() && skins::soldier_kind(&a.asset).is_none_or(|k| k.2 != "Max")).then_some(who)
    }

    /// Grenade que ce soldat lance : comme la dernière fois, sinon celle de sa faction.
    fn usual_grenade(&self, who: u64) -> String {
        let last = self.scene.gunfire.iter().rev().filter(|b| b.weapon == who).find_map(|b| b.throw.as_ref());
        last.map(|t| t.grenade.clone()).unwrap_or_else(|| {
            let faction = self.scene.actor(who).and_then(|a| skins::soldier_kind(&a.asset)).map_or("", |k| k.0);
            grenade::standard(faction)
        })
    }

    /// Ajoute un lancer à l'image courante, vers `aim`.
    fn throw(&mut self, who: u64, aim: Aim) {
        let Some(a) = self.scene.actor(who) else { return };
        let (frame, name) = (self.cur_frame(), a.name.clone());
        let id = self.scene.gunfire.iter().map(|b| b.id + 1).max().unwrap_or(1);
        let throw = Throw::new(&self.usual_grenade(who));
        self.history.push(self.scene.snapshot());
        self.scene.gunfire.push(Burst {
            id,
            weapon: who,
            frame,
            shots: 1,
            rate: 60.0,
            target: aim.point.to_array(),
            normal: aim.normal.map(|n| n.to_array()),
            material: aim.material,
            spread: 0.0,
            speed: 0.0,
            tracer: false,
            recoil: 1.0,
            seed: (id as u32).wrapping_mul(0x9e37_79b9) ^ frame as u32,
            throw: Some(throw),
        });
        self.gun.stretched.retain(|s| s.0 != id);
        self.stretch_for(id);
        self.gun.sel = Some(id);
        self.force_render = true;
        self.status = trf!("{name} lance une grenade à l'image {frame} (Ctrl+Z pour l'annuler)", "{name} throws a grenade at frame {frame} (Ctrl+Z to undo)");
    }

    /// Entrées « lancer » du menu du clic droit : le soldat sélectionné vers le point cliqué.
    pub(super) fn throw_menu(&mut self, ui: &mut egui::Ui, ray: (Vec3, Vec3)) -> bool {
        let Some(who) = self.sel_actor.and_then(|id| self.thrower(id)) else { return false };
        let name = self.scene.actor(who).map(|a| a.name.clone()).unwrap_or_default();
        let here = ui.button(tr!("💣 Lancer une grenade ici", "💣 Throw a grenade here")).on_hover_text(trf!(
            "{name} commence son geste à l'image courante ; la grenade tombe sur ce point, puis rebondit",
            "{name} starts the throw on the current frame; the grenade lands on this point, then bounces"
        ));
        let turn = ui.button(tr!("💣 Se tourner et lancer ici", "💣 Turn and throw here"));
        if !here.clicked() && !turn.clicked() {
            return false;
        }
        let aim = self.aim_past(ray.0, ray.1, &grenade::own(&self.scene, who));
        self.throw(who, aim);
        if turn.clicked() {
            self.turn_last_shot();
        }
        true
    }

    /// Partie « grenades » de l'inspecteur d'un soldat.
    pub(super) fn throw_ui(&mut self, ui: &mut egui::Ui, who: u64) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr!("Grenades", "Grenades")).strong());
            if ui
                .button(tr!("💣 Lancer", "💣 Throw"))
                .on_hover_text(trf!(
                    "Lance une grenade droit devant à l'image courante : geste, vol, rebonds, explosion et bruits du jeu.\n\
                     Pour viser un point précis : clic droit dans la vue > Lancer une grenade ici.",
                    "Throws a grenade straight ahead on the current frame: the game's gesture, explosion and sounds, with flight and bounces.\n\
                     To aim at a given point: right click in the view > Throw a grenade here."
                ))
                .clicked()
            {
                let m = self.scene.actor(who).map(|a| a.root_world).unwrap_or_default();
                let eyes = m.w_axis.truncate() + Vec3::Y * 1.7;
                let ahead = m.transform_vector3(Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
                let own = grenade::own(&self.scene, who);
                let aim = self.aim_past(eyes, ahead * AHEAD - Vec3::Y * 1.7, &own);
                // au bord d'un toit ou en haut d'une pente, cette ligne file au loin : au pied, là-dessous
                let near = aim.normal.is_some() && aim.point.distance(eyes) < AHEAD + 0.5;
                let aim = if near { aim } else { self.aim_past(eyes + ahead * AHEAD, Vec3::NEG_Y, &own) };
                self.throw(who, aim);
            }
        });
        let mut list: Vec<(u64, i32)> = self.scene.gunfire.iter().filter(|b| b.weapon == who && b.throw.is_some()).map(|b| (b.id, b.frame)).collect();
        list.sort_by_key(|b| b.1);
        if list.is_empty() {
            return;
        }
        let mut go = None;
        ui.horizontal_wrapped(|ui| {
            for (id, frame) in &list {
                if ui.selectable_label(self.gun.sel == Some(*id), trf!("image {frame}", "frame {frame}")).clicked() {
                    go = Some((*id, *frame));
                }
            }
        });
        if let Some((id, frame)) = go {
            self.gun.sel = Some(id);
            self.playing = false;
            self.set_frame(frame as f32);
        }
        let Some(old) = self.scene.gunfire.iter().find(|b| Some(b.id) == self.gun.sel && b.weapon == who).cloned() else { return };
        let mut b = old.clone();
        let Some(throw) = b.throw.as_mut() else { return };
        let held = self.scene.held_grenade(who).and_then(|id| self.scene.actor(id)).map(|a| a.asset.clone());
        let kind = Kind::of(held.as_ref().unwrap_or(&throw.grenade));
        egui::Grid::new(("throw", b.id)).num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            ui.label(tr!("Image", "Frame"));
            // (raccourcir la timeline ne déplace pas ses clés)
            ui.add(crate::calc::drag(&mut b.frame).range(self.start..=self.end).clamp_existing_to_range(false));
            ui.end_row();
            ui.label(tr!("Grenade", "Grenade"));
            if let Some(held) = &held {
                ui.label(grenade_label(held)).on_hover_text(tr!(
                    "Celle qu'il a en main. Mains vides ou avec une arme, il en prend une à sa ceinture, à choisir ici.",
                    "The one in their hand. With empty hands or a weapon, they take one from their belt, to choose here."
                ));
            } else {
                // (les noms longs ne doivent pas élargir le panneau)
                let name = grenade_label(&throw.grenade);
                let list = egui::ComboBox::from_id_salt(("grenade", b.id)).selected_text(&name).width(190.0).truncate();
                let list = list.show_ui(ui, |ui| {
                    for i in loadout::items().iter().filter(|i| i.kind == loadout::Kind::Grenade) {
                        let chosen = throw.grenade.eq_ignore_ascii_case(&i.asset);
                        if ui.selectable_label(chosen, i.label()).clicked() && !chosen {
                            // la mèche et le reste sont ceux de la nouvelle
                            *throw = Throw { loft: throw.loft, bounce: throw.bounce, ..Throw::new(&i.asset) };
                        }
                    }
                });
                list.response.on_hover_text(name);
            }
            ui.end_row();
            ui.label(tr!("Cloche", "Loft"));
            ui.add(egui::Slider::new(&mut throw.loft, 1.0..=80.0).max_decimals(0).suffix("°")).on_hover_text(tr!(
                "Angle du départ au-dessus de la ligne droite. La vitesse s'y adapte pour tomber sur le point visé.",
                "Launch angle above the straight line. The speed adapts so as to land on the aimed point."
            ));
            ui.end_row();
            ui.label(tr!("Rebond", "Bounce"));
            let mut pct = throw.bounce * 100.0;
            ui.add_enabled(!kind.sticky, egui::Slider::new(&mut pct, 0.0..=90.0).max_decimals(0).suffix(" %")).on_hover_text(tr!(
                "Vitesse rendue par un sol dur ; la neige, le sable ou l'herbe en rendent moins",
                "Speed given back by hard ground; snow, sand or grass give back less"
            ));
            throw.bounce = pct / 100.0;
            ui.end_row();
            if kind.blast != grenade::Blast::Nothing {
                ui.label(tr!("Part", "Goes off"));
                let mut trigger = throw.trigger(&kind);
                egui::ComboBox::from_id_salt(("trigger", b.id)).selected_text(trigger_label(trigger)).width(190.0).show_ui(ui, |ui| {
                    for t in [Trigger::Fuse, Trigger::Contact, Trigger::Rest] {
                        ui.selectable_value(&mut trigger, t, trigger_label(t));
                    }
                });
                if trigger != throw.trigger(&kind) {
                    throw.trigger = Some(trigger).filter(|t| *t != kind.trigger);
                }
                ui.end_row();
                if trigger == Trigger::Fuse {
                    let mut fuse = throw.fuse(&kind);
                    ui.label(tr!("Mèche", "Fuse"));
                    let r = ui.add(crate::calc::drag(&mut fuse).range(0.0..=30.0).speed(0.05).max_decimals(2).suffix(" s"));
                    if r.on_hover_text(tr!("Depuis qu'elle a quitté la main", "Since it left the hand")).changed() {
                        throw.fuse = Some(fuse);
                    }
                    ui.end_row();
                }
                if kind.stays > 0.0 {
                    let mut stays = throw.stays(&kind);
                    ui.label(tr!("Durée", "Lasts"));
                    if ui.add(crate::calc::drag(&mut stays).range(0.1..=120.0).speed(0.1).max_decimals(1).suffix(" s")).changed() {
                        throw.stays = Some(stays);
                    }
                    ui.end_row();
                }
            }
        });
        let mut gesture = b.recoil > 0.0;
        ui.checkbox(&mut gesture, tr!("Geste du lancer", "Throwing gesture")).on_hover_text(tr!(
            "Décoché : la grenade part de sa main à l'image du lancer, sans l'animation (pour l'animer vous-même)",
            "Unchecked: the grenade leaves their hand on the throw's frame, without the animation (to animate it yourself)"
        ));
        b.recoil = if gesture { 1.0 } else { 0.0 };
        if let Some(t) = self.scene.flights.get(b.id) {
            let end = t.end_frame(self.fps).round();
            let text = if t.kind.blast == grenade::Blast::Nothing {
                trf!("Lancée à {:.0} m/s", "Thrown at {:.0} m/s", t.speed)
            } else {
                trf!("Lancée à {:.0} m/s, part à l'image {end}", "Thrown at {:.0} m/s, goes off at frame {end}", t.speed)
            };
            ui.label(RichText::new(text).small().weak());
            // (changée pour une plus longue, ou déplacée)
            let last = t.last_frame(self.fps).ceil() as i32;
            if last > self.end && t.kind.blast != grenade::Blast::Nothing {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(trf!("Son effet va jusqu'à l'image {last}, après la fin de la timeline.", "Its effect goes on until frame {last}, past the end of the timeline.")).small().color(WARN));
                    if ui.small_button(tr!("Allonger la timeline", "Extend the timeline")).clicked() {
                        self.end = last + (AFTER * self.fps).ceil() as i32;
                    }
                });
            }
            if t.speed > t.kind.speed + 0.5 {
                let most = t.kind.speed;
                ui.label(
                    RichText::new(trf!("C'est plus loin qu'un soldat ne lance dans le jeu ({most:.0} m/s au plus).", "That is farther than a soldier throws in the game ({most:.0} m/s at most)."))
                        .small()
                        .color(WARN),
                );
            }
        } else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(tr!("Lecture des effets…", "Reading effects…")).small().weak());
            });
        }
        let (mut turn, mut delete) = (false, false);
        ui.horizontal_wrapped(|ui| {
            turn = ui
                .button(tr!("Tourner vers la cible", "Turn to target"))
                .on_hover_text(tr!("Tourne le soldat vers le point visé à l'image du lancer", "Turns the soldier toward the aimed point on the throw's frame"))
                .clicked();
            delete = ui.button(tr!("🗑 Supprimer ce lancer", "🗑 Delete this throw")).clicked();
        });
        if b != old {
            self.begin_edit();
            if let Some(s) = self.scene.gunfire.iter_mut().find(|s| s.id == b.id) {
                *s = b.clone();
            }
            self.force_render = true;
            // (un nuage dure bien plus longtemps qu'une explosion ; les réglages glissés, eux, passent par
            // des valeurs que l'on ne garde pas)
            let sort = |b: &Burst| b.throw.as_ref().map(|t| (t.grenade.clone(), t.trigger));
            if sort(&b) != sort(&old) {
                self.stretch_for(b.id);
            }
        }
        if turn {
            self.turn_to_target(&b);
        }
        if delete {
            self.delete_burst(b.id);
        }
    }

    /// Allonge la timeline si ce lancer finit après elle : son explosion ne se verrait pas.
    fn stretch_for(&mut self, id: u64) {
        let Some(b) = self.scene.gunfire.iter().find(|b| b.id == id) else { return };
        // (un vol déjà calculé serait celui d'avant le changement)
        let end = (self.expected_end(b) + AFTER * self.fps).ceil() as i32;
        if end > self.end {
            match self.gun.stretched.iter_mut().find(|s| s.0 == id && s.2 == self.end) {
                Some(s) => s.2 = end,
                None => self.gun.stretched.push((id, self.end, end)),
            }
            self.end = end;
        }
    }

    /// Après une annulation ou un rétablissement : la timeline qu'un lancer avait allongée revient à sa
    /// longueur quand il s'en va, et la reprend quand il revient. `had` : les tirs d'avant.
    pub(super) fn unstretch(&mut self, had: &[u64]) {
        for &(id, short, long) in &self.gun.stretched {
            let there = self.scene.gunfire.iter().any(|b| b.id == id);
            match (had.contains(&id), there) {
                (true, false) if self.end == long => self.end = short,
                (false, true) if self.end == short => self.end = long,
                _ => {}
            }
        }
    }

    /// Dernière image d'un tir ou d'un lancer dans la timeline.
    pub(super) fn burst_end(&self, b: &Burst) -> f32 {
        match self.scene.flights.get(b.id).filter(|_| b.throw.is_some()) {
            Some(t) => t.last_frame(self.fps),
            None => self.expected_end(b),
        }
    }

    /// La même, estimée sans son vol.
    fn expected_end(&self, b: &Burst) -> f32 {
        let Some(throw) = &b.throw else { return b.last_frame(self.fps) };
        let kind = Kind::of(&self.scene.grenade_thrown(b).unwrap_or_default());
        let wait = if throw.trigger(&kind) == Trigger::Fuse { throw.fuse(&kind) } else { USUAL_FLIGHT };
        b.leaves(self.fps) + (wait + throw.stays(&kind)) * self.fps
    }

    /// Ce que dit la timeline d'un tir ou d'un lancer survolé.
    pub(super) fn burst_tip(&self, b: &Burst) -> String {
        let who = self.burst_label(b);
        match self.scene.grenade_thrown(b) {
            Some(g) => trf!("{who} lance : {}", "{who} throws: {}", grenade_label(&g)),
            None => trf!("{who} : {} coup(s)", "{who}: {} shot(s)", b.shots),
        }
    }

    /// Grenades en vol à l'image `frame`.
    pub(super) fn flying(&mut self, frame: f32) -> Vec<DrawItem> {
        let place = self.place();
        gunfire::flying(&mut self.scene, &self.gun.arsenal, frame, self.fps, place.as_ref())
    }

    /// Trajectoire du lancer choisi, tracée dans la vue de travail.
    pub(super) fn throw_path(&self, l: &mut Lines, eye: Vec3) {
        let Some(id) = self.gun.sel else { return };
        let Some(b) = self.scene.gunfire.iter().find(|b| b.id == id && b.throw.is_some()) else { return };
        if self.sel_actor.and_then(|a| self.thrower(a)) != Some(b.weapon) {
            return;
        }
        let Some(t) = self.scene.flights.get(id) else { return };
        // tirets clairs et sombres en alternance : l'un des deux ressort toujours, du sable en plein
        // soleil à la tôle dans l'ombre
        let light = |a: f32| [1.0, 0.45, 0.3, a];
        let dark = |a: f32| [0.12, 0.0, 0.0, a];
        for w in t.flight.steps.windows(2) {
            let color: &dyn Fn(f32) -> [f32; 4] = if (w[0].t * 30.0) as i32 % 2 == 0 { &light } else { &dark };
            l.line(w[0].p, w[1].p, color(0.95), false);
            l.line(w[0].p, w[1].p, color(0.25), true);
        }
        let mut ring = |p: Vec3, axis: Vec3, size: f32| {
            let r = eye.distance(p) * size;
            l.circle(p, axis, r, light(1.0));
            l.circle(p, axis, r * 1.15, dark(0.9));
        };
        for k in &t.flight.bounces {
            ring(k.p, Vec3::Y, 0.007);
        }
        let end = t.flight.at(t.flight.end).0;
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            ring(end, axis, 0.015);
        }
    }
}
