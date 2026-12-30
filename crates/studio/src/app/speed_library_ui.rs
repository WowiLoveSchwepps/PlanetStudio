//! Courbes de vitesse enregistrées, sous le graphique de la caméra prédéfinie : les retrouver,
//! les enregistrer sous un nom, les partager par fichier.

use super::{projects_dir, truncate, StudioApp};
use crate::shots::{Move, ShotSettings, Speed};
use crate::speed_library::{self as library, Saved};
use eframe::egui::{self, RichText};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// `Documents/PlanetStudio/curves`
fn curves_dir() -> PathBuf {
    projects_dir().join("curves")
}

#[derive(Default)]
pub(super) struct SpeedLibrary {
    saved: Vec<Saved>,
    /// dernière lecture du dossier
    read_at: Option<Instant>,
    /// nom écrit pour enregistrer la courbe
    name: String,
}

impl SpeedLibrary {
    fn refresh(&mut self) {
        self.saved = library::list(&curves_dir());
        self.read_at = Some(Instant::now());
    }
}

impl ShotSettings {
    fn use_saved(&mut self, saved: &Saved) {
        self.speed = Speed::Custom;
        self.speed_curve = saved.curve.clone();
    }
}

/// Ligne « Mes courbes · Partager · Importer ». Renvoie le fichier choisi à importer ; `status` :
/// message de la barre d'état.
pub(super) fn speed_library_ui(ui: &mut egui::Ui, s: &mut ShotSettings, lib: &mut SpeedLibrary, status: &mut String) -> Option<PathBuf> {
    if lib.read_at.is_none() {
        lib.refresh();
    }
    let curve = s.curve();
    // la courbe montrée est-elle enregistrée telle quelle ?
    let current = lib.saved.iter().find(|c| c.curve == curve).map(|c| c.name.clone());
    let mut import = None;
    ui.horizontal(|ui| {
        let title = current.as_ref().map_or(tr!("💾 Mes courbes", "💾 My curves").to_string(), |n| format!("💾 {}", truncate(n, 18)));
        ui.menu_button(title, |ui| {
            // un fichier a pu être ajouté ou renommé dans le dossier entre-temps
            if lib.read_at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
                lib.refresh();
            }
            ui.set_min_width(260.0);
            if lib.saved.is_empty() {
                ui.label(RichText::new(tr!("Aucune courbe enregistrée", "No saved curves yet")).weak());
            }
            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                for c in &lib.saved {
                    if ui.selectable_label(current.as_ref() == Some(&c.name), &c.name).clicked() {
                        s.use_saved(c);
                        lib.name = c.name.clone();
                        ui.close_menu();
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                let field = ui.add(egui::TextEdit::singleline(&mut lib.name).desired_width(150.0).hint_text(tr!("nom de la courbe", "curve name")));
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let name = library::clean(&lib.name);
                let taken = name.as_ref().is_some_and(|n| lib.saved.iter().any(|c| c.name.to_lowercase() == n.to_lowercase()));
                let button = egui::Button::new(if taken { tr!("Remplacer", "Replace") } else { tr!("Enregistrer", "Save") });
                let hint = if taken { tr!("La courbe de ce nom est remplacée par celle du graphique", "The curve with this name is replaced by the one in the graph") } else { tr!("Garde la courbe du graphique sous ce nom", "Keeps the curve in the graph under this name") };
                let clicked = ui.add_enabled(name.is_some(), button).on_hover_text(hint).clicked();
                if let Some(name) = name.filter(|_| clicked || enter) {
                    *status = match library::save(&curves_dir(), &name, &curve) {
                        Ok(()) => trf!("Courbe de vitesse enregistrée : {name}", "Speed curve saved: {name}"),
                        Err(e) => trf!("Courbe non enregistrée : {e:#}", "Curve not saved: {e:#}"),
                    };
                    lib.refresh();
                    ui.close_menu();
                }
            });
            ui.separator();
            if ui
                .button(tr!("📂 Dossier des courbes", "📂 Curves folder"))
                .on_hover_text(tr!("Ouvre Documents/PlanetStudio/curves dans l'Explorateur, pour renommer ou supprimer des courbes", "Opens Documents/PlanetStudio/curves in Explorer, to rename or delete curves"))
                .clicked()
            {
                let dir = curves_dir();
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                ui.close_menu();
            }
        })
        .response
        .on_hover_text(tr!("Retrouver une courbe, ou enregistrer celle du graphique sous un nom", "Pick a saved curve, or save the one in the graph under a name"));
        if ui
            .add_enabled(current.is_some(), egui::Button::new(tr!("📤 Partager", "📤 Share")))
            .on_hover_text(tr!("Montre le fichier de cette courbe dans l'Explorateur, prêt à envoyer", "Shows this curve's file in Explorer, ready to send"))
            .on_disabled_hover_text(tr!("Enregistrez d'abord la courbe sous un nom, dans « Mes courbes »", "First save the curve under a name, in “My curves”"))
            .clicked()
        {
            if let Some(name) = &current {
                library::reveal(&library::path(&curves_dir(), name));
                *status = trf!(
                    "Envoyez « {name}.{} » : il s'ouvre avec 📥 Importer, ou en le glissant sur la fenêtre de PlanetStudio",
                    "Send “{name}.{}”: open it with 📥 Import, or by dropping it on the PlanetStudio window",
                    library::EXT
                );
            }
        }
        if ui
            .button(tr!("📥 Importer…", "📥 Import…"))
            .on_hover_text(tr!("Ouvre une courbe reçue (.pscurve). On peut aussi la glisser sur la fenêtre.", "Opens a curve someone sent you (.pscurve). You can also drop it on the window."))
            .clicked()
        {
            import = rfd::FileDialog::new()
                .set_title(tr!("Courbe de vitesse à importer", "Speed curve to import"))
                .add_filter(tr!("Courbe de vitesse", "Speed curve"), &[library::EXT])
                .pick_file();
        }
    });
    import
}

impl StudioApp {
    /// Ajoute une courbe reçue à « Mes courbes » et la montre dans la caméra prédéfinie.
    pub(super) fn import_speed_curve(&mut self, file: &Path) {
        let saved = match library::import(file, &curves_dir()) {
            Ok(saved) => saved,
            Err(e) => {
                self.status = trf!("Impossible d'importer {} : {e:#}", "Could not import {}: {e:#}", file.display());
                return;
            }
        };
        let s = &mut self.config.shots;
        s.use_saved(&saved);
        // un plan fixe n'a pas de vitesse : le graphique resterait caché
        s.choice.get_or_insert(Move::Orbit360);
        self.config.save();
        self.speed_library.refresh();
        if !self.shots_open {
            self.shots_open = true;
            self.shots_start = self.cur_frame();
        }
        self.status = trf!("Courbe de vitesse importée : {}", "Speed curve imported: {}", saved.name);
        self.speed_library.name = saved.name;
    }
}
