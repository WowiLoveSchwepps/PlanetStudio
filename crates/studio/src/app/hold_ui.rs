//! Clic droit sur un personnage : ce qu'il tient, et les armes et outils du jeu à lui mettre en
//! main (voir `crate::loadout`).
//!
//! Le modèle choisi se charge en arrière-plan ; l'arme d'avant ne part qu'à son arrivée (un
//! chargement raté ne désarme personne) et le tout ne fait qu'une étape d'annulation.

use super::{menu_dismissed, PendingAdd, StudioApp};
use crate::hits::{first_hit, posed_triangles};
use crate::loadout::{self, Kind};
use crate::skins;
use eframe::egui::{self, Color32, Pos2, RichText};
use forgelight::morpheme::Network;
use forgelight::Model;
use glam::{Mat4, Vec2, Vec3};
use std::sync::Arc;

/// Écart au curseur (pixels) où un personnage est encore visé : au loin, il est fin.
const NEAR_MISS: f32 = 5.0;

/// État du menu dans l'application.
#[derive(Default)]
pub(super) struct HoldState {
    menu: Option<HoldMenu>,
    search: String,
    all_factions: bool,
    /// dernier choix entre « en joue » et « arme baissée », pour un personnage aux mains vides
    lowered: bool,
}

#[derive(Clone)]
struct HoldMenu {
    /// coin du menu (écran)
    pos: Pos2,
    who: u64,
    /// rayon du clic dans la vue, pour y tirer (rien depuis la liste des acteurs)
    ray: Option<(Vec3, Vec3)>,
    /// l'arme est baissée ; `None` : il la tient sans la tenue du jeu (la main ouverte)
    lowered: Option<bool>,
    /// pas encore affiché
    fresh: bool,
}

impl HoldState {
    /// La scène change : son personnage n'est plus là, ou ne tient plus la même chose.
    pub(super) fn close(&mut self) {
        self.menu = None;
    }
}

/// Arme en cours de chargement et la main où la mettre.
pub(super) struct Hold {
    who: u64,
    bone: &'static str,
}

/// Ce que le menu a demandé.
enum Ask {
    Take(String, &'static str),
    Drop(u64),
    Lower(bool),
}

impl StudioApp {
    /// Personnage visible sous le curseur, à la forme exacte de sa pose (sa boîte, bien plus large,
    /// prendrait les clics sur le sol autour de lui).
    pub(super) fn character_at(&self, vp: &Mat4, mouse: Vec2, size: Vec2) -> Option<u64> {
        // caméra embarquée : son porteur est autour d'elle
        let bearer = if self.shot_view { self.mount_bearer() } else { None };
        let posed: Vec<_> = self
            .scene
            .drawn_actors()
            .filter(|a| !bearer.is_some_and(|b| self.scene.carried_by(a.id, b)))
            .map(|a| {
                let tris = posed_triangles(a);
                let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
                for p in tris.iter().flatten() {
                    (lo, hi) = (lo.min(*p), hi.max(*p));
                }
                (a.id, tris, lo, hi)
            })
            .collect();
        let decor = self.decor_origin().zip(self.decor.relief.clone()).map(|((_, origin), relief)| crate::relief::Footing { relief, ground: origin.y, max_slope: 90.0 });
        let under = |m: Vec2| {
            let (o, d) = crate::camera::ray(vp, m, size);
            let d = d.normalize_or(Vec3::Z);
            let hits = posed.iter().filter(|(_, _, lo, hi)| super::ray_aabb(o, d, *lo, *hi).is_some());
            let (t, id) = hits.filter_map(|(id, tris, ..)| Some((first_hit(tris, o, d)?.0, *id))).min_by(|a, b| a.0.total_cmp(&b.0))?;
            // derrière un mur (mais pas des pieds un peu enfoncés dans le sol)
            let wall = decor.as_ref().and_then(|f| f.ray_surface(o, d, 3000.0)).is_some_and(|h| h.point.distance(o) < t - 0.1);
            (!wall).then_some(id)
        };
        let around = (0..8).map(|k| Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * NEAR_MISS);
        let hit = std::iter::once(Vec2::ZERO).chain(around).find_map(|off| under(mouse + off))?;
        self.holder_of(hit)
    }

    /// Le personnage qu'est ou que suit un acteur, s'il a des mains pour tenir une arme.
    pub(super) fn holder_of(&self, id: u64) -> Option<u64> {
        let who = self.scene.holder(id)?;
        self.scene.actor(who)?.bone_index("R_WEAPON").map(|_| who)
    }

    pub(super) fn open_hold_menu(&mut self, who: u64, pos: Pos2, ray: Option<(Vec3, Vec3)>) {
        let empty = self.scene.held(who, None).is_empty();
        let lowered = self.holds_lowered(who).or(empty.then_some(self.hold.lowered));
        self.hold.search.clear();
        self.hold.menu = Some(HoldMenu { pos, who, ray, lowered, fresh: true });
    }

    /// L'arme de ce personnage est-elle baissée ? `None` s'il n'est pas dans la tenue de cette arme.
    fn holds_lowered(&mut self, who: u64) -> Option<bool> {
        let stance = self.held_gun(who).and_then(|g| loadout::stance_of(&g))?;
        if self.scene.actor(who)?.anim.stance.is_empty() {
            return None;
        }
        let net = self.soldier_net()?;
        let a = self.scene.actor(who)?;
        let off = |aim: bool| -> Option<f32> {
            let pose = stance.pose(&net, &a.model.skeleton, aim)?;
            Some(pose.iter().zip(&a.anim.stance).filter_map(|(p, q)| Some(p.as_ref()?.rotation.angle_between(q.as_ref()?.rotation))).sum())
        };
        Some(off(false)? < off(true)?)
    }

    /// Ce qu'il a en main droite.
    fn held_gun(&self, who: u64) -> Option<String> {
        self.scene.held(who, Some("R_WEAPON")).first().and_then(|id| Some(self.scene.actor(*id)?.asset.clone()))
    }

    /// Animations des soldats, lues tout de suite si elles ne l'étaient pas encore.
    pub(super) fn soldier_net(&mut self) -> Option<Arc<Network>> {
        if self.walk_net.is_none() {
            match self.game.as_ref()?.load_network(crate::walk::NETWORK) {
                Ok(net) => {
                    self.walk_net = Some(Arc::new(net));
                    self.gaits = None;
                }
                Err(e) => eprintln!("{} : {e:#}", crate::walk::NETWORK),
            }
        }
        self.walk_net.clone()
    }

    /// Menu du clic droit sur un personnage.
    pub(super) fn hold_menu_ui(&mut self, ctx: &egui::Context) {
        let Some(menu) = self.hold.menu.clone() else { return };
        let Some(a) = self.scene.actor(menu.who) else {
            self.hold.menu = None;
            return;
        };
        let (name, kind) = (a.name.clone(), skins::soldier_kind(&a.asset));
        self.hold.menu.as_mut().unwrap().fresh = false;
        let mut ask = None;
        let mut done = false;
        let area = egui::Area::new(egui::Id::new("hold_menu")).order(egui::Order::Foreground).fixed_pos(menu.pos).show(ctx, |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.set_width(320.0);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                ui.strong(&name);
                self.held_rows(ui, &menu, kind.is_some_and(|k| k.2 == "Max"), &mut ask);
                if let Some(ray) = menu.ray {
                    // (il ne se tire pas dessus)
                    let shooter = self.sel_actor.and_then(|id| self.scene.holder(self.gun_of(id).map_or(id, |g| g.0)));
                    if shooter != Some(menu.who) {
                        done |= self.gunfire_menu(ui, ray);
                    }
                }
                ui.separator();
                self.weapon_list(ui, &menu, kind, &mut ask);
            });
        });
        let close = menu_dismissed(ctx, area.response.rect, menu.fresh);
        // la pose se règle sans quitter le menu
        if done || close || matches!(ask, Some(Ask::Take(..) | Ask::Drop(_))) {
            self.hold.menu = None;
        }
        match ask {
            Some(Ask::Take(asset, bone)) => {
                self.hold.lowered = menu.lowered.unwrap_or(self.hold.lowered);
                self.take(menu.who, &asset, bone);
            }
            Some(Ask::Drop(weapon)) => self.drop_weapon(menu.who, weapon),
            Some(Ask::Lower(lowered)) => {
                self.hold.lowered = lowered;
                if let Some(m) = &mut self.hold.menu {
                    m.lowered = Some(lowered);
                }
                self.lower(menu.who, lowered);
            }
            None => {}
        }
    }

    /// Ce que le personnage tient, à retirer ou à baisser.
    fn held_rows(&self, ui: &mut egui::Ui, menu: &HoldMenu, max: bool, ask: &mut Option<Ask>) {
        let held = self.scene.held(menu.who, None);
        if held.is_empty() {
            ui.label(RichText::new(tr!("Mains vides", "Empty hands")).weak());
        }
        for &id in &held {
            let Some(w) = self.scene.actor(id) else { continue };
            ui.horizontal(|ui| {
                if ui.small_button("✖").on_hover_text(tr!("Retirer de sa main", "Remove from their hand")).clicked() {
                    *ask = Some(Ask::Drop(id));
                }
                ui.label(trf!("Tient : {}", "Holds: {}", weapon_label(&w.asset).unwrap_or_else(|| w.name.clone())));
            });
        }
        let stance = self.held_gun(menu.who).and_then(|g| loadout::stance_of(&g));
        // (sans arme, le choix vaut pour la prochaine)
        if max || (stance.is_none() && !held.is_empty()) {
            return;
        }
        if stance.is_some_and(|s| !s.has_rest()) {
            // une seule tenue : à lui donner s'il ne l'a pas
            if menu.lowered.is_none() && ui.button(tr!("Prendre la pose", "Hold it properly")).clicked() {
                *ask = Some(Ask::Lower(false));
            }
            return;
        }
        ui.horizontal(|ui| {
            for (lowered, label) in [(false, tr!("En joue", "Aiming")), (true, tr!("Arme baissée", "Weapon lowered"))] {
                if ui.selectable_label(menu.lowered == Some(lowered), label).clicked() && menu.lowered != Some(lowered) {
                    *ask = Some(Ask::Lower(lowered));
                }
            }
        });
    }

    /// Armes et outils à lui mettre en main.
    fn weapon_list(&mut self, ui: &mut egui::Ui, menu: &HoldMenu, kind: Option<(&'static str, &'static str, &'static str)>, ask: &mut Option<Ask>) {
        let items = loadout::items();
        if items.is_empty() {
            ui.label(RichText::new(tr!("Ouvrez d'abord le dossier du jeu", "Open the game folder first")).small().color(Color32::from_rgb(230, 150, 90)));
            return;
        }
        ui.horizontal(|ui| {
            ui.label("🔍");
            let field = egui::TextEdit::singleline(&mut self.hold.search).desired_width(f32::INFINITY);
            let r = ui.add(field.hint_text(tr!("rechercher (ex : decimator, couteau, soin)", "search (e.g. decimator, knife, heal)")));
            if menu.fresh {
                r.request_focus();
            }
        });
        let max = kind.is_some_and(|k| k.2 == "Max");
        let faction = kind.map(|k| k.0);
        if let Some(f) = faction {
            ui.checkbox(&mut self.hold.all_factions, tr!("Toutes les factions", "All factions"))
                .on_hover_text(trf!("Décoché : les armes {f} et les armes communes", "Unchecked: {f} weapons and common weapons"));
        }
        let query = loadout::fold(self.hold.search.trim());
        let found: Vec<&loadout::Item> = items.iter().filter(|i| i.kind.is_max() == max && i.matches(&query)).collect();
        let shown: Vec<&loadout::Item> =
            found.iter().copied().filter(|i| self.hold.all_factions || faction.is_none_or(|f| i.suits(f))).collect();
        let held: Vec<String> = self.scene.held(menu.who, None).iter().filter_map(|id| Some(self.scene.actor(*id)?.asset.to_ascii_lowercase())).collect();
        let tex = self.renderer.preview_tex;
        // même raison que la liste des impacts : hauteur fixe, bornée par la place qui reste
        let height = (ui.ctx().screen_rect().height() - ui.min_rect().height() - 40.0).clamp(120.0, 360.0);
        egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).auto_shrink(false).show(ui, |ui| {
            if shown.is_empty() {
                ui.label(RichText::new(tr!("Rien ne correspond", "Nothing matches")).weak());
                if !found.is_empty() {
                    ui.label(RichText::new(trf!("({} dans les autres factions)", "({} in the other factions)", found.len())).small().weak());
                }
            }
            for k in Kind::ALL {
                let of: Vec<&loadout::Item> = shown.iter().copied().filter(|i| i.kind == k).collect();
                if of.is_empty() {
                    continue;
                }
                // une recherche montre ce qu'elle trouve, sans déplier les groupes de la liste entière
                egui::CollapsingHeader::new(format!("{} ({})", k.label(), of.len()))
                    .id_salt(("hold_kind", k as u8, query.is_empty()))
                    .default_open(!query.is_empty())
                    .show(ui, |ui| {
                        for i in of {
                            let r = ui.selectable_label(held.contains(&i.asset.to_ascii_lowercase()), i.label());
                            if self.asset_preview.attach(r, &i.asset, tex).clicked() {
                                *ask = Some(Ask::Take(i.asset.clone(), k.hand()));
                            }
                        }
                    });
            }
        });
    }

    /// Met une arme ou un outil dans la main d'un personnage, dès que son modèle est chargé.
    fn take(&mut self, who: u64, asset: &str, bone: &'static str) {
        // un nouveau choix remplace celui qui se charge encore pour cette main
        self.pending.retain(|_, p| !p.hold.as_ref().is_some_and(|h| h.who == who && h.bone == bone));
        self.request_model(asset, PendingAdd { hold: Some(Hold { who, bone }), ..Default::default() });
    }

    /// Le modèle est arrivé : il prend la place de ce qui était dans cette main.
    pub(super) fn finish_hold(&mut self, h: Hold, asset: &str, model: Arc<Model>) {
        // parti pendant le chargement
        let Some((name, visible)) = self.scene.actor(h.who).map(|a| (a.name.clone(), a.visible)) else { return };
        self.history.push(self.scene.snapshot());
        let shots = self.scene.gunfire.len();
        let old = self.scene.held(h.who, Some(h.bone));
        let look = old.first().and_then(|id| self.scene.actor(*id)).map(|o| (o.camo.clone(), o.decal.clone()));
        self.refit_bursts(&old, asset);
        let id = self.scene.add(asset, model);
        let gone = self.scene.put_in_hand(id, h.who, h.bone);
        let label = loadout::items().iter().find(|i| i.asset.eq_ignore_ascii_case(asset)).map(|i| i.short());
        let label = label.unwrap_or_else(|| asset.to_string());
        let unique = self.scene.unique_name(&label);
        if let Some(a) = self.scene.actor_mut(id) {
            a.name = unique;
            a.visible = visible;
            if let Some((camo, decal)) = look {
                (a.camo, a.decal) = (camo, decal);
            }
        }
        self.forget_gone(&gone, id);
        let posed = self.apply_stance(h.who, self.hold.lowered);
        self.scene.evaluate(self.frame);
        self.force_render = true;
        let keyed = self.scene.actor(h.who).is_some_and(|a| a.anim.bones.iter().any(|t| !t.is_empty()));
        self.status = trf!("{name} tient : {label}", "{name} holds: {label}");
        if keyed && posed {
            self.status += tr!(" (les os qui ont des clés gardent leur pose)", " (bones with keys keep their pose)");
        }
        let lost = shots - self.scene.gunfire.len();
        if lost > 0 {
            self.status += &trf!(" ; {lost} tir(s) de l'arme d'avant retiré(s)", "; {lost} shot(s) of the previous weapon removed");
        }
    }

    /// Libère ce qui a quitté la scène ; la sélection passe à `instead`.
    fn forget_gone(&mut self, gone: &[u64], instead: u64) {
        for &d in gone {
            self.renderer.forget_actor(d);
            self.expanded_groups.remove(&d);
        }
        if self.sel_actor.is_some_and(|s| gone.contains(&s)) {
            self.sel_actor = Some(instead);
            self.sel_bone = None;
        }
        self.gun.sel = self.gun.sel.filter(|s| self.scene.gunfire.iter().any(|b| b.id == *s));
    }

    /// Vide une main ; les bras retombent quand il ne tient plus rien.
    fn drop_weapon(&mut self, who: u64, weapon: u64) {
        let gone: Vec<u64> = std::iter::once(weapon).chain(self.scene.descendants(weapon)).collect();
        let shots = self.scene.gunfire.len();
        self.history.push(self.scene.snapshot());
        for &id in &gone {
            self.scene.remove(id);
        }
        self.forget_gone(&gone, who);
        self.scene.relax_empty_hands(Some(who));
        self.scene.evaluate(self.frame);
        self.force_render = true;
        self.status = tr!("Arme retirée (Ctrl+Z pour annuler)", "Weapon removed (Ctrl+Z to undo)").into();
        let lost = shots - self.scene.gunfire.len();
        if lost > 0 {
            self.status += &trf!(", avec ses {lost} tir(s)", ", with its {lost} shot(s)");
        }
    }

    /// Baisse ou relève l'arme qu'il tient.
    fn lower(&mut self, who: u64, lowered: bool) {
        if self.held_gun(who).is_none() {
            return;
        }
        self.history.push(self.scene.snapshot());
        self.apply_stance(who, lowered);
        self.scene.evaluate(self.frame);
        self.force_render = true;
    }

    /// Donne au personnage la tenue de ce qu'il a en main (voir [`loadout::hold`]).
    fn apply_stance(&mut self, who: u64, lowered: bool) -> bool {
        self.soldier_net().is_some_and(|net| loadout::hold(&mut self.scene, who, &net, lowered))
    }
}

/// Nom d'une arme ou d'un outil du jeu.
fn weapon_label(asset: &str) -> Option<String> {
    loadout::items().iter().find(|i| i.asset.eq_ignore_ascii_case(asset)).map(|i| i.label())
}
