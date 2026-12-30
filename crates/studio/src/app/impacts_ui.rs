//! Interface des impacts (voir `crate::impacts`) : on les pose d'un clic droit sur le décor, on
//! les retire de la même façon ou tous d'un coup depuis le menu Décor. Le menu dit d'abord de
//! quelle matière est la surface, et propose les impacts que le jeu y laisse.

use super::StudioApp;
use crate::impacts::{self, Catalog, Group, Impact, Last, Marks};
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
    /// impact sous le clic, le plus petit ; pas son rang, qu'une annulation changerait menu ouvert
    hit: Option<Impact>,
    /// objet du décor touché (`.adr`), `None` pour le terrain
    pub(super) object: Option<String>,
    /// matière de la surface (nom de la table du jeu), et d'où on la tient
    material: String,
    source: String,
    /// impacts que le jeu laisse sur cette matière (`None` : table illisible)
    marks: Option<Marks>,
}

/// D'où vient la matière d'une surface, pour la bulle d'aide : l'objet et ce que le jeu en dit.
fn source(hit: &crate::relief::Hit) -> String {
    let known = hit.material.as_deref().filter(|m| !m.eq_ignore_ascii_case("DEFAULT"));
    match (&hit.object, known) {
        (Some(o), m) => {
            let name = o.strip_suffix(".adr").unwrap_or(o);
            match m {
                Some(m) => trf!("{name}\nMatière donnée par le jeu : {m}", "{name}\nMaterial given by the game: {m}"),
                None => trf!("{name}\nLe jeu ne précise pas sa matière et le traite comme du métal", "{name}\nThe game does not state its material and treats it as metal"),
            }
        }
        (None, Some(m)) => trf!("Terrain\nMatière donnée par le jeu : {m}", "Terrain\nMaterial given by the game: {m}"),
        (None, None) => tr!(
            "Terrain\nMatière inconnue ici (trop loin, ou non précisée par le jeu) : celle, habituelle, de cette carte",
            "Terrain\nMaterial unknown here (too far, or not stated by the game): the usual one of this map"
        )
        .into(),
    }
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
        let surface = footing.ray_surface(o, d, 3000.0).ok_or_else(|| tr!("Pas de surface du décor sous le curseur", "No scenery surface under the cursor").to_string())?;
        let pos = surface.point + origin;
        let cat = &self.impact_catalog;
        let hit = self
            .scene
            .impacts
            .iter()
            .rev()
            .filter(|i| i.zone.eq_ignore_ascii_case(&zone))
            .filter_map(|i| cat.get(&i.def).filter(|def| i.covers(def, pos)).map(|def| (i, def.scale)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i.clone());
        let material = crate::gunfire::surface_material(&surface, &zone);
        // (déjà en mémoire : lue avec le décor)
        let defs = self.game.as_ref().map(|g| crate::fx::definitions(g)).filter(|d| !d.is_empty());
        let marks = defs.map(|defs| cat.marks(|row| defs.impact(row, &material).decals));
        Ok(ImpactSpot { pos, normal: surface.normal, shot: d, zone, hit, source: source(&surface), object: surface.object, material, marks })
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
        if let Some((k, hit)) = spot.hit.as_ref().and_then(|h| Some((self.scene.impacts.iter().position(|i| i == h)?, h))) {
            let name = hit.def.clone();
            let shown = self.impact_catalog.get(&name).map_or(name, impacts::label);
            if ui.button(trf!("✖ Retirer cet impact ({shown})", "✖ Remove this impact ({shown})")).clicked() {
                remove = Some(k);
            }
        }
        ui.horizontal(|ui| {
            ui.label(tr!("Surface :", "Surface:")).on_hover_text(&spot.source);
            ui.strong(crate::gunfire::material_label(&spot.material)).on_hover_text(&spot.source);
        });
        if let Some(marks) = &spot.marks {
            if marks.0.is_empty() {
                ui.label(egui::RichText::new(tr!("Le jeu ne laisse pas d'impact sur cette matière", "The game leaves no impact on this material")).small().weak());
            }
            egui::Grid::new("impact_marks").num_columns(2).show(ui, |ui| {
                for (cause, names) in marks.rows() {
                    ui.label(trf!("💥 {}", "💥 {}", cause.label()));
                    ui.horizontal(|ui| {
                        for d in names.iter().filter_map(|n| self.impact_catalog.get(n)) {
                            if ui.button(impacts::size(d)).on_hover_text(format!("{}\n{}", impacts::label(d), d.name)).clicked() {
                                place = Some(d.name.clone());
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        }
        let mut same = false;
        let again = self.impact_last.as_ref().and_then(|l| match &spot.marks {
            Some(m) => self.impact_catalog.again(l, m),
            None => self.impact_catalog.get(&l.name),
        });
        if let Some(d) = again {
            if ui.button(trf!("💥 Encore : {}", "💥 Again: {}", impacts::label(d))).on_hover_text(&d.name).clicked() {
                place = Some(d.name.clone());
                same = true;
            }
        }
        ui.label(egui::RichText::new(tr!("Tous les impacts, quelle que soit la surface :", "All impacts, whatever the surface:")).small().weak());
        // la zone d'un `Area` garde la taille de l'image précédente : sans hauteur minimale, la
        // liste dépliée resterait coincée à la hauteur des seuls titres. Sur un petit écran, elle se
        // contente de la place que laisse le haut du menu
        let height = (ui.ctx().screen_rect().height() - ui.min_rect().height() - 40.0).clamp(120.0, 320.0);
        egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).show(ui, |ui| {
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
            if !same {
                self.impact_last = Some(Last { cause: spot.marks.as_ref().and_then(|m| m.cause(&def.name)), name: def.name });
            }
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
