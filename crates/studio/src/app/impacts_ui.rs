//! Interface des impacts (voir `crate::impacts`) : on les pose d'un clic droit sur le décor, on
//! les retire de la même façon ou tous d'un coup depuis le menu Décor.

use super::StudioApp;
use crate::impacts::{self, Catalog, Group, Impact};
use eframe::egui::{self, Color32};
use forgelight::GameData;
use glam::{Mat4, Vec2, Vec3};

/// Surface du décor sous un clic droit : où poser un impact, et celui qui s'y trouve déjà.
#[derive(Clone, Debug)]
pub(super) struct ImpactSpot {
    /// point touché (repère du jeu) et normale de la surface
    pub(super) pos: Vec3,
    normal: Vec3,
    /// direction du clic (axe des traces de chenilles)
    shot: Vec3,
    zone: String,
    /// impact (indice dans la scène) sous le clic : le plus petit
    hit: Option<usize>,
}

impl StudioApp {
    /// Table des impacts et leur planche, à l'ouverture du jeu.
    pub(super) fn load_impacts(&mut self, gd: &GameData) {
        self.impact_catalog = Catalog::load(gd);
        if let Some([c, n, g]) = impacts::load_sheet(gd, &self.impact_catalog) {
            self.renderer.set_impact_sheet([&c, &n, &g]);
        } else {
            self.impact_catalog = Catalog::default();
        }
    }

    /// Carte du décor affiché et origine du studio dans le repère du jeu.
    pub(super) fn decor_origin(&self) -> Option<(String, Vec3)> {
        let a = self.decor.applied.as_ref().filter(|_| self.renderer.decor_visible && !self.decor.loading)?;
        Some((a.zone.clone(), Vec3::new(a.center[0], a.ground.unwrap_or(0.0), a.center[1])))
    }

    /// Envoie au rendu les impacts de la carte affichée (s'ils ont changé).
    pub(super) fn sync_impacts(&mut self) {
        let drawn = match self.decor.applied.as_ref() {
            Some(a) if !self.scene.impacts.is_empty() => impacts::drawn(&self.scene.impacts, &a.zone, &self.impact_catalog),
            _ => Vec::new(),
        };
        if drawn != self.renderer.impacts {
            self.renderer.impacts = drawn;
            self.force_render = true;
        }
    }

    /// Surface du décor sous le curseur, pour un impact.
    pub(super) fn impact_spot(&self, vp: &Mat4, mouse: Vec2, size: Vec2) -> Result<ImpactSpot, String> {
        if self.impact_catalog.defs.is_empty() {
            return Err(tr!("Pas de table d'impacts dans ce jeu", "No impact table in this game").into());
        }
        let (zone, origin) = self.decor_origin().ok_or_else(|| tr!("Chargez un décor pour y poser des impacts", "Load scenery to add impacts to it").to_string())?;
        let relief = self.decor.relief.clone().ok_or_else(|| tr!("Décor sans relief", "Scenery without relief").to_string())?;
        let footing = crate::relief::Footing { relief, ground: origin.y, max_slope: 90.0 };
        let (o, d) = crate::camera::ray(vp, mouse, size);
        let (p, normal) = footing.ray_surface(o, d, 3000.0).ok_or_else(|| tr!("Pas de surface du décor sous le curseur", "No scenery surface under the cursor").to_string())?;
        let pos = p + origin;
        let cat = &self.impact_catalog;
        let hit = self
            .scene
            .impacts
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, i)| i.zone.eq_ignore_ascii_case(&zone))
            .filter_map(|(k, i)| cat.get(&i.def).filter(|def| i.covers(def, pos)).map(|def| (k, def.scale)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k);
        Ok(ImpactSpot { pos, normal, shot: d, zone, hit })
    }

    /// Partie « impacts » du menu du clic droit ; rend vrai quand le menu doit se fermer.
    pub(super) fn impact_menu(&mut self, ui: &mut egui::Ui, spot: &Result<ImpactSpot, String>) -> bool {
        ui.separator();
        let spot = match spot {
            Ok(s) => s,
            Err(why) => {
                ui.add_enabled(false, egui::Button::new(tr!("💥 Poser un impact", "💥 Add an impact")));
                ui.label(egui::RichText::new(why).small().color(Color32::from_rgb(230, 150, 90)));
                return false;
            }
        };
        ui.set_min_width(250.0);
        let mut place: Option<String> = None;
        let mut remove = None;
        // avant la longue liste, qui le pousserait hors de l'écran
        if let Some(k) = spot.hit {
            let name = self.scene.impacts[k].def.clone();
            let shown = self.impact_catalog.get(&name).map_or(name, impacts::label);
            if ui.button(trf!("✖ Retirer cet impact ({shown})", "✖ Remove this impact ({shown})")).clicked() {
                remove = Some(k);
            }
        }
        if let Some(last) = self.impact_last.as_ref().and_then(|n| self.impact_catalog.get(n)) {
            if ui.button(trf!("💥 Encore : {}", "💥 Again: {}", impacts::label(last))).on_hover_text(&last.name).clicked() {
                place = Some(last.name.clone());
            }
        }
        // la zone d'un `Area` garde la taille de l'image précédente : sans hauteur minimale, la
        // liste dépliée resterait coincée à la hauteur des seuls titres
        egui::ScrollArea::vertical().max_height(320.0).min_scrolled_height(320.0).show(ui, |ui| {
            for g in Group::ALL {
                let defs = self.impact_catalog.group(g);
                if defs.is_empty() {
                    continue;
                }
                egui::CollapsingHeader::new(trf!("💥 {}", "💥 {}", g.label())).id_salt(("impact_group", g as u8)).show(ui, |ui| {
                    for d in defs {
                        if ui.selectable_label(false, impacts::label(d)).on_hover_text(&d.name).clicked() {
                            place = Some(d.name.clone());
                        }
                    }
                });
            }
        });
        if let Some(def) = place.and_then(|n| self.impact_catalog.get(&n).cloned()) {
            self.history.push(self.scene.snapshot());
            self.impact_seed = self.impact_seed.wrapping_add(1);
            let seed = self.impact_seed ^ (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64));
            self.scene.impacts.push(Impact::new(&def, &spot.zone, spot.pos, spot.normal, spot.shot, seed));
            self.status = trf!("Impact posé : {} (Ctrl+Z pour l'annuler)", "Impact added: {} (Ctrl+Z to undo)", impacts::label(&def));
            self.impact_last = Some(def.name);
            return true;
        }
        if let Some(k) = remove {
            self.history.push(self.scene.snapshot());
            self.scene.impacts.remove(k);
            self.status = tr!("Impact retiré", "Impact removed").into();
            return true;
        }
        false
    }

    /// Ligne « impacts » du menu Décor : nombre et retrait de ceux de la carte affichée.
    pub(super) fn impacts_decor_menu(&mut self, ui: &mut egui::Ui) {
        let zone = self.decor.applied.as_ref().map(|a| a.zone.clone());
        let n = zone.as_ref().map_or(0, |z| self.scene.impacts.iter().filter(|i| i.zone.eq_ignore_ascii_case(z)).count());
        ui.horizontal(|ui| {
            ui.label(trf!("💥 Impacts sur cette carte : {n}", "💥 Impacts on this map: {n}")).on_hover_text(tr!(
                "Impacts de balles, brûlures d'explosion, entailles de couteau et traces de chenilles du \
                 jeu : clic droit sur une surface du décor pour en poser un, ou pour retirer celui qui s'y \
                 trouve. Ils restent collés au décor et s'enregistrent avec le projet.",
                "The game's bullet holes, explosion scorches, knife cuts and tread marks: right click a \
                 scenery surface to add one, or to remove the one already there. They stay stuck to the \
                 scenery and are saved with the project."
            ));
            if ui.add_enabled(n > 0, egui::Button::new(tr!("Tout retirer", "Remove all"))).clicked() {
                if let Some(z) = zone {
                    self.history.push(self.scene.snapshot());
                    self.scene.impacts.retain(|i| !i.zone.eq_ignore_ascii_case(&z));
                    self.status = trf!("{n} impact(s) retiré(s)", "{n} impact(s) removed");
                }
            }
        });
    }
}
