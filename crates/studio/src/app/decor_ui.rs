//! Interface du décor : choix d'une carte et d'un point sur sa vue d'ensemble, chargement
//! des objets autour de ce point.

use super::StudioApp;
use crate::decor::{DecorData, DecorSettings, ZONES};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use forgelight::zone::Overview;
use forgelight::GameData;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

/// Jeux ouverts et choix entre leurs cartes : quand il change, un même nom de modèle ou de texture
/// peut désigner un autre fichier.
#[derive(Clone, PartialEq)]
struct Source {
    game: PathBuf,
    recent: Option<PathBuf>,
    old_map: bool,
}

/// Carte et jeux dont elle vient.
type MapKey = (String, Source);

impl Source {
    fn new(game: &GameData, old_map: bool) -> Self {
        Self { game: game.root.clone(), recent: game.recent().map(|r| r.root.clone()), old_map }
    }
}

pub(super) struct DecorState {
    /// décor affiché (ou en cours de chargement)
    pub applied: Option<DecorSettings>,
    /// réglages en cours d'édition dans la fenêtre
    pub draft: DecorSettings,
    /// hauteur du sol estimée au chargement
    pub ground_auto: bool,
    pub request: u64,
    pub loading: bool,
    pub open: bool,
    /// vue d'ensemble de la carte du brouillon : (carte, texture, repère)
    overview: Option<(MapKey, egui::TextureHandle, Overview)>,
    overview_error: Option<(MapKey, String)>,
    /// grossissement de la vue d'ensemble (1 = carte entière)
    zoom: f32,
    /// centre de la vue d'ensemble (UV) quand l'utilisateur l'a déplacée ; `None` = centrée
    /// sur le lieu
    view: Option<[f32; 2]>,
    pub info: String,
    /// au prochain décor chargé, régler le soleil d'après son ciel (chargement depuis la fenêtre,
    /// pas à l'ouverture d'un projet qui a déjà son soleil)
    pub sun_on_load: bool,
    /// effet de particules dont les textures ont déjà été demandées (pas de nouvel essai à
    /// chaque image si l'une manque)
    particles_prepared: Option<crate::particles::Kind>,
    /// flore du sol du décor affiché, posée autour des caméras
    pub flora: Option<crate::decor::GroundFlora>,
    /// relief du terrain affiché, pour poser les personnages au sol
    pub relief: Option<std::sync::Arc<crate::relief::Relief>>,
    /// Biolabs du décor affiché que le clic droit peut enneiger (centre du dôme, jeu)
    biolabs: Vec<[f32; 2]>,
    /// jeux du dernier décor demandé, puis modèles et textures que les décors en ont chargés
    source: Option<Source>,
    assets: HashSet<String>,
    textures: HashSet<String>,
}

impl Default for DecorState {
    fn default() -> Self {
        Self {
            applied: None,
            draft: DecorSettings::default(),
            ground_auto: true,
            request: 0,
            loading: false,
            open: false,
            overview: None,
            overview_error: None,
            zoom: 1.0,
            view: None,
            info: String::new(),
            sun_on_load: false,
            particles_prepared: None,
            flora: None,
            relief: None,
            biolabs: Vec::new(),
            source: None,
            assets: HashSet::new(),
            textures: HashSet::new(),
        }
    }
}

/// Ce qu'un réglage du ciel fait relire.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SkyReload {
    No,
    /// le ciel et son ambiance, sans toucher au soleil
    Probe,
    /// aussi le soleil et l'intensité de l'ambiance, s'ils suivent l'heure
    All,
}

impl StudioApp {
    /// Lance le chargement d'un décor (remplace le précédent à son arrivée).
    pub(super) fn request_decor(&mut self, settings: DecorSettings) {
        let Some(game) = self.game.clone() else {
            self.status = tr!("Ouvrez d'abord le dossier du jeu", "Open the game folder first").into();
            return;
        };
        let source = Source::new(&game, settings.old_map);
        if self.decor.source.as_ref().is_some_and(|s| *s != source) {
            self.forget_decor();
        }
        self.decor.source = Some(source);
        self.decor.request += 1;
        self.decor.loading = true;
        self.decor.applied = Some(settings.clone());
        self.status = trf!("Chargement du décor de {}…", "Loading the {} scenery…", settings.zone);
        self.loader.load_decor(game, settings, self.decor.request, self.renderer.texture_names());
    }

    /// Retire le décor avec ses modèles et ses textures, sauf ceux que la scène utilise.
    fn forget_decor(&mut self) {
        self.clear_decor();
        let assets: Vec<String> = std::mem::take(&mut self.decor.assets).into_iter().filter(|a| !self.models.contains_key(a)).collect();
        let textures: Vec<String> = std::mem::take(&mut self.decor.textures).into_iter().collect();
        self.renderer.forget_decor(&assets, &textures);
        // (leurs textures peuvent être celles d'un effet du décor)
        self.decor.particles_prepared = None;
    }

    /// Un autre jeu vient d'être ouvert : relit le décor affiché s'il venait du précédent.
    pub(super) fn reload_decor_from(&mut self, game: &GameData) {
        let Some(s) = self.decor.applied.clone() else { return };
        if self.decor.source.as_ref().is_some_and(|o| *o != Source::new(game, s.old_map)) {
            self.request_decor(s);
        }
    }

    pub(super) fn clear_decor(&mut self) {
        self.decor.request += 1;
        self.decor.loading = false;
        self.decor.applied = None;
        self.decor.info.clear();
        self.decor.flora = None;
        self.decor.relief = None;
        self.decor.biolabs.clear();
        self.renderer.clear_decor();
        self.force_render = true;
    }

    pub(super) fn on_decor_loaded(&mut self, request: u64, result: Result<DecorData, String>) {
        if request != self.decor.request {
            return; // remplacé entre-temps
        }
        self.decor.loading = false;
        match result {
            Ok(mut data) => {
                crate::decor::upload(&mut self.renderer, &data);
                self.decor.assets.extend(data.models.iter().map(|m| m.0.clone()));
                self.decor.textures.extend(data.textures.iter().map(|t| t.0.clone()));
                self.decor.flora = data.ground_flora.take();
                self.decor.relief = data.relief.take();
                self.decor.biolabs = std::mem::take(&mut data.biolabs);
                if std::mem::take(&mut self.decor.sun_on_load) && data.settings.sun_follows {
                    if let Some(sun) = data.sky.as_ref().and_then(|k| k.sun.clone()) {
                        self.apply_sky_sun(&sun);
                    }
                }
                let s = &data.settings;
                self.decor.info = trf!(
                    "{} objets, {} modèles, {} textures ; sol à {:.1} m",
                    "{} objects, {} models, {} textures; ground at {:.1} m",
                    data.instances.len(),
                    data.models.len(),
                    data.textures.len(),
                    s.ground.unwrap_or(0.0)
                );
                if !data.failed.is_empty() {
                    self.decor.info += &trf!(" ; {} acteurs illisibles", "; {} unreadable actors", data.failed.len());
                }
                self.status = trf!("Décor de {} chargé : {}", "{} scenery loaded: {}", s.zone, self.decor.info);
                // la hauteur estimée devient celle du brouillon (pour l'ajuster)
                if self.decor.draft.zone == s.zone && self.decor.draft.center == s.center {
                    self.decor.draft.ground = s.ground;
                }
                self.decor.applied = Some(data.settings);
            }
            Err(e) => {
                self.decor.applied = None;
                self.status = trf!("Impossible de charger le décor : {e}", "Could not load the scenery: {e}");
            }
        }
    }

    /// Partie « Biolab » du menu du clic droit, si l'objet cliqué (au point `at`, x, z du jeu) est
    /// une pièce de l'un d'eux ; rend vrai quand le menu doit se fermer.
    pub(super) fn biolab_menu(&mut self, ui: &mut egui::Ui, object: Option<&str>, at: [f32; 2]) -> bool {
        if !object.is_some_and(crate::decor::is_biolab_part) {
            return false;
        }
        let Some(biolab) = crate::decor::biolab_at(&self.decor.biolabs, at[0], at[1]) else { return false };
        let Some(mut s) = self.decor.applied.clone() else { return false };
        ui.separator();
        let mut snowy = crate::decor::biolab_at(&s.auraximas, biolab[0], biolab[1]).is_some();
        let clicked = ui
            .checkbox(&mut snowy, tr!("❄ Biolab enneigé (Auraximas)", "❄ Snowy Biolab (Auraximas)"))
            .on_hover_text(tr!(
                "La décoration de fin d'année du jeu : dôme aux nervures en or, neige sur le sol, les arbres et les \
                 rochers. Ce Biolab seulement ; enregistré avec le projet.",
                "The game's end-of-year decoration: gold-ribbed dome, snow on the ground, trees and rocks. This Biolab \
                 only; saved with the project."
            ))
            .changed();
        if clicked {
            s.auraximas.retain(|b| crate::decor::biolab_at(&[*b], biolab[0], biolab[1]).is_none());
            if snowy {
                s.auraximas.push(biolab);
            }
            self.decor.draft.auraximas = s.auraximas.clone();
            self.request_decor(s);
        }
        clicked
    }

    /// Pose la flore du sol autour de ces caméras (positions du studio) quand elles se sont
    /// éloignées de celle qui est affichée. La vue de travail compte toujours : elle reste à
    /// l'écran pendant les exports, et la flore ne fait pas ainsi l'aller-retour à chaque image.
    pub(super) fn follow_flora(&mut self, shot_eye: Option<glam::Vec3>) {
        let eyes: Vec<glam::Vec3> = std::iter::once(self.work_view().eye).chain(shot_eye).collect();
        let (Some(flora), Some(game)) = (self.decor.flora.as_mut(), self.game.as_ref()) else { return };
        if let Some(instances) = flora.update(game, &eyes) {
            self.renderer.set_flora(&instances);
        }
    }

    pub(super) fn decor_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button(tr!("🗺 Choisir une carte et un lieu…", "🗺 Choose a map and a place…")).clicked() {
            if let Some(a) = &self.decor.applied {
                self.decor.draft = a.clone();
                self.decor.ground_auto = false;
            }
            self.decor.open = true;
            ui.close_menu();
        }
        let mut visible = self.renderer.decor_visible;
        if ui.add_enabled(self.decor.applied.is_some(), egui::Checkbox::new(&mut visible, tr!("Afficher le décor", "Show scenery"))).changed() {
            self.renderer.decor_visible = visible;
            if let Some(a) = &mut self.decor.applied {
                a.visible = visible;
            }
            self.force_render = true;
        }
        self.sky_controls(ui);
        self.particles_controls(ui);
        ui.separator();
        self.impacts_decor_menu(ui);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(tr!("Ombres du décor sur", "Scenery shadows over"));
            ui.add(crate::calc::drag(&mut self.renderer.decor_shadow_range).range(10.0..=400.0).speed(1.0).suffix(" m"))
                .on_hover_text(
                    tr!("Demi-côté de la zone où les ombres du décor sont précises, autour des personnages. \
                     Plus grand : zone plus large mais ombres moins fines. Au-delà, des ombres plus floues continuent jusqu'à 1,5 km.", "Half-width of the area where the scenery's shadows are precise, around the characters. Larger: wider area but coarser shadows. Beyond it, softer shadows go on up to 1.5 km."),
                );
        });
        if ui.add_enabled(self.decor.applied.is_some(), egui::Button::new(tr!("Retirer le décor", "Remove scenery"))).clicked() {
            self.clear_decor();
            ui.close_menu();
        }
    }

    /// Met le ciel de la carte à une heure, le soleil (ou la lune) et l'ambiance suivant le jeu.
    pub(super) fn set_sky_hour(&mut self, hour: f32) {
        let Some(a) = &self.decor.applied else { return };
        let mut s = a.clone();
        (s.sky, s.sky_hour, s.sun_follows) = (true, hour.rem_euclid(24.0), true);
        self.apply_sky_settings(s, SkyReload::All);
    }

    /// Ciel de la carte : affiché ou non, heure (dôme, et soleil s'il la suit), brouillard.
    /// S'applique tout de suite.
    fn sky_controls(&mut self, ui: &mut egui::Ui) {
        let Some(a) = &self.decor.applied else {
            ui.add_enabled(false, egui::Checkbox::new(&mut true, tr!("Ciel de la carte", "Map sky")));
            return;
        };
        let mut s = a.clone();
        // `probe` : la brume change, l'ambiance du ciel est recalculée
        let (mut reload, mut fog_changed, mut probe) = (false, false, false);
        let mult = |v: f64, _: std::ops::RangeInclusive<usize>| format!("{v:.2}×");
        let released = |r: &egui::Response| r.drag_stopped() || (r.changed() && !r.dragged());
        ui.horizontal(|ui| {
            reload |= ui
                .checkbox(&mut s.sky, tr!("Ciel de la carte", "Map sky"))
                .on_hover_text(tr!("Dôme du ciel peint par le jeu pour ce continent, derrière le décor", "Sky dome painted by the game for this continent, behind the scenery"))
                .changed();
            let h = ui.add_enabled(
                s.sky,
                egui::Slider::new(&mut s.sky_hour, 0.0..=24.0)
                    .step_by(0.5)
                    .custom_formatter(|v, _| format!("{}h{:02}", v as u32, ((v.fract()) * 60.0).round() as u32))
                    .text(tr!("heure", "hour")),
            );
            // le ciel est relu (fichier, texture) à la fin du glisser seulement
            reload |= h.drag_stopped() || (h.changed() && !h.dragged());
        });
        ui.add_enabled_ui(s.sky, |ui| {
            reload |= ui
                .checkbox(&mut s.sun_follows, tr!("Le soleil suit l'heure", "The sun follows the hour"))
                .on_hover_text(
                    tr!(
                        "Direction, couleur et force du soleil (la lune la nuit) et lumière ambiante \
                         prises dans le ciel du jeu à cette heure. Décochez pour régler le soleil à la main.",
                        "Sun direction, color and strength (the moon at night) and ambient light \
                         taken from the game's sky at this hour. Uncheck to set the sun by hand."
                    ),
                )
                .changed();
            ui.horizontal(|ui| {
                reload |= ui
                    .checkbox(&mut s.sky_light, tr!("Lumière ambiante du ciel", "Ambient light from the sky"))
                    .on_hover_text(
                        tr!(
                            "La lumière d'ambiance et les reflets viennent du ciel de la carte à cette heure \
                             (dôme, relief lointain, brume), à la place de l'ambiance choisie dans \
                             « Éclairage ». Son intensité se règle toujours là-bas.",
                            "Ambient light and reflections come from the map sky at this hour \
                             (dome, distant terrain, haze), replacing the ambiance chosen in \
                             “Lighting”. Its intensity is still set there."
                        ),
                    )
                    .changed();
            });
            ui.horizontal(|ui| {
                probe |= ui
                    .checkbox(&mut s.fog, tr!("Brouillard", "Fog"))
                    .on_hover_text(
                        tr!(
                            "Brouillard du jeu : plus dense près du sol et au loin ; le décor lointain se \
                             fond dans le ciel là où s'arrête le terrain",
                            "The game's fog: denser near the ground and in the distance; far scenery \
                             fades into the sky where the terrain ends"
                        ),
                    )
                    .changed();
                let r = ui.add_enabled(
                    s.fog,
                    egui::Slider::new(&mut s.fog_density, 0.0..=4.0).text(tr!("densité", "density")).custom_formatter(mult),
                );
                fog_changed |= r.changed();
                probe |= released(&r);
            });
            ui.collapsing(tr!("Nuages, brume et sol", "Clouds, haze and ground"), |ui| {
                let mut slider = |v: &mut f32, max: f32, text: &str, hint: &str| {
                    let r = ui.add(egui::Slider::new(v, 0.0..=max).text(text).custom_formatter(mult)).on_hover_text(hint);
                    fog_changed |= r.changed();
                    released(&r)
                };
                slider(&mut s.cumulus, 8.0, tr!("cumulus", "cumulus"), tr!("Nuages en boules (1× : ceux du jeu)", "Puffy clouds (1×: the game's own)"));
                slider(&mut s.stratus, 8.0, tr!("stratus", "stratus"), tr!("Voile de nuages hauts (1× : celui du jeu)", "High cloud veil (1×: the game's own)"));
                slider(&mut s.clouds_light, 4.0, tr!("clarté des nuages", "cloud brightness"), tr!("Couleur des nuages multipliée (1× : celle du jeu)", "Cloud color multiplied (1×: the game's own)"));
                slider(&mut s.ground_saturation, 2.0, tr!("couleurs du sol", "ground colors"), tr!("Saturation du terrain (0 : gris, 1× : celle du jeu)", "Terrain saturation (0: gray, 1×: the game's own)"));
                // (relue par la sonde : appliquée à la fin du glisser)
                probe |= slider(&mut s.fog_sky, 1.0, tr!("brume dans la lumière", "haze in the light"), tr!("Part de la brume dans la lumière du ciel et dans la couleur du brouillard (1× : comme le jeu)", "Share of the haze in the sky light and in the fog color (1×: as in the game)"));
            });
            ui.horizontal(|ui| {
                fog_changed |= ui
                    .checkbox(&mut s.sun_rays, tr!("Rayons du soleil", "Sun rays"))
                    .on_hover_text(
                        tr!(
                            "Brouillard ombré : la brume éclairée par le soleil est coupée par l'ombre des \
                             arbres, des bâtiments et des personnages (surtout face au soleil). Seulement dans la \
                             zone des ombres du décor. Avec le brouillard, 1× est le rendu du jeu ; \
                             au-delà, l'air s'éclaire davantage.",
                            "Shadowed fog: sunlit haze is cut by the shadows of trees, buildings \
                             and characters (mostly when facing the sun). Only within the \
                             scenery's shadow area. With fog on, 1× is the game's look; above that, \
                             the air glows more."
                        ),
                    )
                    .changed();
                fog_changed |= ui
                    .add_enabled(
                        s.sun_rays,
                        egui::Slider::new(&mut s.sun_rays_strength, 0.0..=4.0)
                            .text(tr!("force", "strength"))
                            .custom_formatter(|v, _| format!("{v:.2}×")),
                    )
                    .changed();
            });
        });
        if s.zone.eq_ignore_ascii_case("Indar") {
            ui.horizontal(|ui| {
                let look = ui.button(tr!("Ambiance d'Indar personnelle", "Personal Indar look")).on_hover_text(tr!(
                    "Réglages faits dans PlanetSideLocal : image plus claire et plus chaude, brume plus dense, \
                     gros cumulus, sol plus coloré. Change aussi l'exposition et la température du \
                     post-traitement.",
                    "Settings made in PlanetSideLocal: brighter and warmer picture, denser haze, \
                     big cumulus clouds, more colorful ground. Also changes the post-processing \
                     exposure and temperature."
                ));
                let game = ui
                    .button(tr!("Comme le jeu", "As in the game"))
                    .on_hover_text(tr!("Revient au ciel, au brouillard et au rendu des tons du jeu", "Back to the game's sky, fog and tone mapping"));
                if look.clicked() || game.clicked() {
                    let base = crate::post::PostFx::game();
                    let fx = &mut self.post_fx;
                    (fx.game_grading, fx.exposure, fx.temperature, fx.vignette) =
                        (true, base.exposure, base.temperature, base.vignette);
                    if look.clicked() {
                        s.set_indar_look();
                        fx.exposure += crate::decor::indar_look::EXPOSURE;
                        fx.temperature = crate::decor::indar_look::TEMPERATURE;
                    } else {
                        s.set_game_look();
                    }
                    self.renderer.post_settings.fx = self.post_fx;
                    reload = true;
                }
            });
        }
        ui.horizontal(|ui| {
            fog_changed |= ui
                .checkbox(&mut s.lamps, tr!("Lampes du décor", "Scenery lamps"))
                .on_hover_text(
                    tr!(
                        "Lampes, néons et projecteurs placés par le jeu sur la carte : ils éclairent le sol, \
                         les bâtiments et les personnages autour d'eux (surtout visibles la nuit). Les plus \
                         proches de la caméra seulement (128), sans ombre.",
                        "Lamps, neons and floodlights placed by the game on the map: they light the ground, \
                         buildings and characters around them (mostly visible at night). Only the ones \
                         closest to the camera (128), without shadows."
                    ),
                )
                .changed();
            fog_changed |= ui
                .add_enabled(
                    s.lamps,
                    egui::Slider::new(&mut s.lamps_strength, 0.0..=4.0).text(tr!("force", "strength")).custom_formatter(|v, _| format!("{v:.2}×")),
                )
                .changed();
        });
        fog_changed |= ui
            .checkbox(&mut s.effects, tr!("Effets du décor", "Scenery effects"))
            .on_hover_text(tr!(
                "Effets animés que le jeu accroche à ses objets : fumées, vapeurs, geysers, spores, étincelles, \
                 faisceaux, hologrammes, balises, et leurs lumières. Ils suivent la timeline : lancez la \
                 lecture pour les voir bouger ; l'export vidéo montre exactement les mêmes.",
                "Animated effects the game attaches to its objects: smoke, steam, geysers, spores, sparks, \
                 beams, holograms, beacons, and their lights. They follow the timeline: start playback to \
                 see them move; the video export shows exactly the same ones."
            ))
            .changed();
        if !reload && !probe && !fog_changed && Some(&s) == self.decor.applied.as_ref() {
            return;
        }
        let reload = if reload { SkyReload::All } else if probe { SkyReload::Probe } else { SkyReload::No };
        self.apply_sky_settings(s, reload);
    }

    /// Applique des réglages du ciel.
    fn apply_sky_settings(&mut self, s: crate::decor::DecorSettings, reload: SkyReload) {
        // le brouillon suit (rechargement depuis la fenêtre)
        let d = &mut self.decor.draft;
        (d.sky, d.sky_hour, d.sun_follows, d.fog, d.fog_density) = (s.sky, s.sky_hour, s.sun_follows, s.fog, s.fog_density);
        (d.sun_rays, d.sun_rays_strength) = (s.sun_rays, s.sun_rays_strength);
        (d.lamps, d.lamps_strength, d.effects) = (s.lamps, s.lamps_strength, s.effects);
        (d.sky_light, d.fog_sky, d.ground_saturation) = (s.sky_light, s.fog_sky, s.ground_saturation);
        (d.cumulus, d.stratus, d.clouds_light) = (s.cumulus, s.stratus, s.clouds_light);
        self.decor.applied = Some(s.clone());
        self.renderer.set_fog_settings(&s);
        self.force_render = true;
        if reload == SkyReload::No {
            return;
        }
        let sky = match (&self.game, s.sky) {
            (Some(game), true) => crate::decor::load_sky(game, &s),
            _ => None,
        };
        if let Some(k) = &sky {
            self.status = trf!("Ciel : {}", "Sky: {}", k.file);
        }
        self.renderer.set_sky(sky.as_ref());
        // (une brume changée ne touche ni au soleil ni à l'ambiance réglés à la main)
        if s.sun_follows && reload == SkyReload::All {
            if let Some(sun) = sky.as_ref().and_then(|k| k.sun.as_ref()) {
                self.apply_sky_sun(sun);
            }
        }
    }

    /// Continent dont « Auto » prend les particules : celui du décor affiché.
    fn particles_zone(&self) -> Option<&str> {
        self.decor.applied.as_ref().filter(|_| self.renderer.decor_visible).map(|a| a.zone.as_str())
    }

    /// Transmet l'effet de particules au rendu, en chargeant ses textures au besoin.
    pub(super) fn sync_particles(&mut self) {
        let kind = self.particles.kind.resolve(self.particles_zone());
        if kind.is_some() && self.decor.particles_prepared != kind {
            if let Some(game) = self.game.clone() {
                crate::particles::prepare(&mut self.renderer, &game, kind);
                self.decor.particles_prepared = kind;
            }
        }
        self.renderer.set_particles(kind, &self.particles);
    }

    /// Particules d'ambiance : effet (automatique selon le continent), densité, vent, taille.
    /// Elles suivent le temps de la timeline : lancez la lecture pour les voir bouger.
    fn particles_controls(&mut self, ui: &mut egui::Ui) {
        use crate::particles::Kind;
        ui.separator();
        let before = self.particles.clone();
        let p = &mut self.particles;
        let auto = Kind::Auto.resolve(self.decor.applied.as_ref().map(|a| a.zone.as_str()));
        let label = |k: Kind| match (k, auto) {
            (Kind::Auto, Some(a)) => trf!("Auto : {}", "Auto: {}", a.label()),
            (Kind::Auto, None) => tr!("Auto (rien sur ce continent)", "Auto (nothing on this continent)").to_string(),
            _ => k.label().to_string(),
        };
        ui.horizontal(|ui| {
            ui.label(tr!("Particules", "Particles"));
            egui::ComboBox::from_id_salt("particules").selected_text(label(p.kind)).width(230.0).show_ui(ui, |ui| {
                for k in Kind::ALL {
                    ui.selectable_value(&mut p.kind, k, label(k));
                }
            });
        })
        .response
        .on_hover_text(
            tr!(
                "Effets du jeu : feuilles qui tombent sur Hossin, vent de sable sur Indar, neige sur Esamir. \
                 « Auto » prend celui du continent du décor. Elles suivent la timeline : lancez la lecture \
                 pour les voir bouger ; l'export vidéo montre exactement les mêmes.",
                "Game effects: falling leaves on Hossin, sandstorm on Indar, snow on Esamir. \
                 “Auto” uses the one of the scenery's continent. They follow the timeline: start playback \
                 to see them move; the video export shows exactly the same ones."
            ),
        );
        let active = p.kind.resolve(self.decor.applied.as_ref().map(|a| a.zone.as_str())).is_some();
        ui.add_enabled_ui(active, |ui| {
            ui.add(egui::Slider::new(&mut p.density, 0.0..=4.0).text(tr!("densité", "density")).custom_formatter(|v, _| format!("{v:.2}×")));
            ui.add(egui::Slider::new(&mut p.size, 0.25..=4.0).logarithmic(true).text(tr!("taille", "size")).custom_formatter(|v, _| format!("{v:.2}×")));
        });
        // (le vent fait aussi balancer les plantes du décor : réglable même sans particules)
        ui.add(egui::Slider::new(&mut p.wind, 0.0..=4.0).text(tr!("vent", "wind")).custom_formatter(|v, _| format!("{v:.2}×")))
            .on_hover_text(tr!(
                "Force du vent, pour les particules et le balancement des plantes du décor (1× : celle de la carte ; 0 : air calme, les flocons tombent droit et les plantes ne bougent pas)",
                "Wind strength, for the particles and the swaying of the scenery's plants (1×: the map's own; 0: still air, flakes fall straight and plants stay still)"
            ));
        ui.add(egui::Slider::new(&mut p.wind_dir, 0.0..=360.0).step_by(5.0).text(tr!("direction du vent", "wind direction")).suffix("°"))
            .on_hover_text(tr!("Direction vers laquelle souffle le vent, dans le plan du sol (0° : +X, 90° : +Z)", "Direction the wind blows toward, in the ground plane (0°: +X, 90°: +Z)"));
        if self.particles != before {
            self.force_render = true;
        }
    }

    /// Place l'altitude `ground` du jeu sur la grille, en direct, si le décor affiché est chargé au
    /// lieu du brouillon (sinon le réglage attend « Charger le décor »).
    /// De quoi poser les personnages sur le relief du décor affiché, si c'est demandé.
    pub(super) fn footing(&self) -> Option<crate::relief::Footing> {
        let g = &self.config.ground;
        if !g.follow || !self.renderer.decor_visible || self.decor.loading {
            return None;
        }
        Some(crate::relief::Footing {
            relief: self.decor.relief.clone()?,
            ground: self.decor.applied.as_ref()?.ground.unwrap_or(0.0),
            max_slope: g.max_slope,
        })
    }

    /// Marche automatique d'une clé de position à l'autre, si elle est demandée et que les
    /// cycles de l'allure choisie sont chargés (ils se décodent ici au premier besoin).
    pub(super) fn walking(&mut self) -> Option<crate::walk::Walking> {
        let style = &self.config.ground.walk_style;
        if !self.config.ground.walk {
            return None;
        }
        if self.gaits.as_ref().is_none_or(|(s, _)| s != style) {
            let net = self.walk_net.clone()?;
            let gaits = crate::walk::Gaits::load(&net, style).map(std::sync::Arc::new);
            if gaits.is_none() {
                self.status = trf!("Pas de cycle de marche pour l'allure {style}", "No walk cycle for the {style} stance");
            }
            self.gaits = Some((style.clone(), gaits));
        }
        let gaits = self.gaits.as_ref()?.1.clone()?;
        Some(crate::walk::Walking { gaits, fps: self.fps })
    }

    fn lift_decor(&mut self, ground: f32) {
        if self.decor.loading {
            return;
        }
        let d = &self.decor.draft;
        let Some(a) = self.decor.applied.as_mut().filter(|a| a.zone == d.zone && a.center == d.center) else { return };
        a.ground = Some(ground);
        self.renderer.set_decor_ground(ground);
        let at = tr!("sol à ", "ground at ");
        self.decor.info = match self.decor.info.rsplit_once(at) {
            Some((head, tail)) => {
                let rest = tail.find(" m").map_or("", |i| &tail[i + 2..]);
                format!("{head}{at}{ground:.2} m{rest}")
            }
            None => self.decor.info.clone(),
        };
        self.force_render = true;
    }

    /// Règle le soleil et l'ambiance d'après le ciel du jeu (clé à l'image courante s'ils sont animés).
    pub(super) fn apply_sky_sun(&mut self, sun: &crate::sky::Sun) {
        self.set_sun(sun.state());
        let mut amb = self.amb_at(self.frame);
        // (le ciel de la carte est déjà sombre la nuit)
        amb.intensity = if self.renderer.sky_light { 1.0 } else { sun.ambient() };
        self.set_amb(amb);
        self.editing = false;
    }

    fn ensure_overview(&mut self, ctx: &egui::Context) {
        let Some(game) = &self.game else { return };
        let (zone, old_map) = (self.decor.draft.zone.clone(), self.decor.draft.old_map);
        let key: MapKey = (zone.clone(), Source::new(game, old_map));
        if self.decor.overview.as_ref().is_some_and(|o| o.0 == key)
            || self.decor.overview_error.as_ref().is_some_and(|e| e.0 == key)
        {
            return;
        }
        match crate::decor::build_overview(game, &zone, old_map) {
            Ok(img) => {
                let size = [img.overview.size as usize; 2];
                let tex = ctx.load_texture(
                    format!("carte_{zone}"),
                    egui::ColorImage::from_rgba_unmultiplied(size, &img.rgba),
                    egui::TextureOptions::LINEAR,
                );
                self.decor.overview = Some((key, tex, img.overview));
                self.decor.overview_error = None;
            }
            Err(e) => self.decor.overview_error = Some((key, format!("{e:#}"))),
        }
    }

    pub(super) fn decor_window(&mut self, ctx: &egui::Context) {
        if !self.decor.open {
            return;
        }
        if self.game.is_none() {
            self.decor.open = false;
            self.status = tr!("Ouvrez d'abord le dossier du jeu", "Open the game folder first").into();
            return;
        }
        self.ensure_overview(ctx);
        let mut open = true;
        let mut load = false;
        egui::Window::new(tr!("🗺 Décor d'une carte", "🗺 Map scenery")).id(egui::Id::new("decor_window")).open(&mut open).resizable(false).show(ctx, |ui| {
            ui.label(
                egui::RichText::new(
                    tr!("Bâtiments, props, rochers et végétation placés par le jeu. Cliquez sur la carte pour \
                     choisir le lieu : il devient l'origine de la scène (là où sont les personnages).", "Buildings, props, rocks and vegetation placed by the game. Click the map to choose the place: it becomes the origin of the scene (where the characters are)."),
                )
                .small()
                .weak(),
            );
            ui.horizontal(|ui| {
                ui.label(tr!("Carte", "Map"));
                let label = ZONES.iter().find(|z| z.0 == self.decor.draft.zone).map_or("?", |z| crate::decor::zone_label(z.1));
                egui::ComboBox::from_id_salt("decor_zone").selected_text(label).show_ui(ui, |ui| {
                    for (k, l) in ZONES.iter().filter(|z| self.game.as_ref().is_some_and(|g| crate::decor::has_zone(g, z.0))) {
                        if ui.selectable_label(self.decor.draft.zone == *k, crate::decor::zone_label(l)).clicked() && self.decor.draft.zone != *k {
                            self.decor.draft.zone = k.to_string();
                            self.decor.draft.center = [0.0, 0.0];
                            self.decor.draft.auraximas.clear();
                            self.decor.ground_auto = true;
                            self.decor.zoom = 1.0;
                            self.decor.view = None;
                        }
                    }
                });
                ui.label("Zoom");
                ui.add(egui::Slider::new(&mut self.decor.zoom, 1.0..=16.0).logarithmic(true).suffix("×"));
            });
            if self.game.as_ref().is_some_and(|g| g.has_both_versions()) {
                ui.checkbox(&mut self.decor.draft.old_map, tr!("Carte de 2019", "2019 map")).on_hover_text(tr!(
                    "Le terrain et les bâtiments de l'ancien jeu, à la place de ceux du jeu actuel",
                    "Terrain and buildings of the old game, instead of the current game's"
                ));
            }
            self.overview_widget(ui);
            ui.horizontal(|ui| {
                ui.label(tr!("Lieu (x, z du jeu)", "Place (game x, z)"));
                let a = ui.add(crate::calc::drag(&mut self.decor.draft.center[0]).speed(1.0).suffix(" m"));
                let b = ui.add(crate::calc::drag(&mut self.decor.draft.center[1]).speed(1.0).suffix(" m"));
                if a.changed() || b.changed() {
                    self.decor.ground_auto = true;
                    self.decor.view = None;
                }
            });
            ui.horizontal(|ui| {
                ui.label(tr!("Rayon", "Radius"));
                ui.add(egui::Slider::new(&mut self.decor.draft.radius, 30.0..=6000.0).suffix(" m").logarithmic(true))
                    .on_hover_text(
                        tr!(
                            "Les objets plus loin que ce rayon ne sont pas chargés. Au-delà de 1 km, \
                             le chargement est plus long et prend plus de mémoire",
                            "Objects farther than this radius are not loaded. Beyond 1 km, \
                             loading takes longer and uses more memory"
                        ),
                    );
                ui.checkbox(&mut self.decor.draft.flora, tr!("Végétation", "Vegetation"));
                ui.checkbox(&mut self.decor.draft.terrain, "Terrain").on_hover_text(
                    tr!(
                        "Relief et sol du jeu : détaillé (un point tous les 2 m) dans le rayon, jusqu'à 1 km, \
                         plus grossier (8 m) au-delà jusqu'à l'horizon, à 2,5 km (ou le rayon + 1 km)",
                        "The game's terrain: detailed (a point every 2 m) within the radius, up to 1 km, \
                         coarser (8 m) beyond that up to the horizon, at 2.5 km (or the radius + 1 km)"
                    ),
                );
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.decor.ground_auto, tr!("Hauteur du sol automatique", "Automatic ground height"))
                    .on_hover_text(
                        tr!(
                            "La hauteur du terrain au lieu choisi (ou, sans terrain, celle estimée d'après les objets \
                             posés autour) est ramenée à la grille, y = 0. Décochez pour la régler à la main, \
                             par exemple pour placer les personnages sur un toit ou un pad. Sur le décor \
                             déjà chargé à ce lieu, le réglage s'applique tout de suite.",
                            "The terrain height at the chosen place (or, without terrain, the one estimated from the \
                             objects around) is brought to the grid, y = 0. Uncheck to set it by hand, \
                             for example to put characters on a roof or a pad. On scenery already loaded \
                             at this place, the setting applies right away."
                        ),
                    );
                let mut g = self.decor.draft.ground.unwrap_or(0.0);
                let r = ui
                    .add_enabled(!self.decor.ground_auto, crate::calc::drag(&mut g).speed(0.05).fixed_decimals(2).suffix(" m"))
                    .on_hover_text(tr!("Altitude du jeu placée sur la grille (y = 0) ; glisser ou taper une valeur", "Game altitude placed on the grid (y = 0); drag or type a value"));
                if r.changed() {
                    self.decor.draft.ground = Some(g);
                    self.lift_decor(g);
                }
            });
            ui.horizontal(|ui| {
                let g = &mut self.config.ground;
                ui.checkbox(&mut g.follow, tr!("Personnages posés sur le sol", "Characters stand on the ground"))
                    .on_hover_text(tr!(
                        "Glissé à la souris, un personnage se pose sur le sol : le terrain, et aussi les \
                         sols, escaliers et toits des bâtiments, les passerelles, les rochers (pas la \
                         végétation). Sa marche suit le sol (animation avec déplacement) et monte les \
                         marches ; un mur, une rambarde ou un meuble l'arrête, comme une pente plus forte \
                         que le maximum. Sur une pente, chaque pied se pose sur le sol sous lui : le \
                         bassin descend et la jambe du pied le plus haut se plie.",
                        "Dragged with the mouse, a character stands on the ground: the terrain, and also \
                         building floors, stairs and roofs, walkways, rocks (not vegetation). Its walk \
                         follows the ground (animation with root motion) and climbs steps; a wall, a \
                         railing or furniture stops it, as does a slope steeper than the maximum. On a \
                         slope, each foot rests on the ground under it: the pelvis lowers and the leg of \
                         the higher foot bends."
                    ));
                ui.add_enabled(g.follow, egui::Slider::new(&mut g.max_slope, 5.0..=80.0).suffix("°").fixed_decimals(0))
                    .on_hover_text(tr!("Pente maximale où un personnage peut se tenir", "Steepest slope a character can stand on"));
            });
            ui.horizontal(|ui| {
                let g = &mut self.config.ground;
                ui.checkbox(&mut g.walk, tr!("Marche automatique", "Automatic walk"))
                    .on_hover_text(tr!(
                        "Quand un personnage va d'une position (clé) à une autre éloignée d'au moins \
                         30 cm, il regarde où il va et marche, ou court s'il va vite (plus de 3 m/s), \
                         au rythme du chemin parcouru : ses pieds ne glissent pas. Calculé à \
                         l'affichage, sans écrire de clés : déplacer l'arrivée change la marche. Une \
                         animation déjà posée sur ses os entre les deux positions garde la main.",
                        "When a character goes from one position (key) to another at least 30 cm away, \
                         it faces where it goes and walks, or runs when fast (over 3 m/s), at the pace \
                         of the distance covered: its feet do not slide. Computed for display, without \
                         writing keys: moving the destination changes the walk. An animation already \
                         set on its bones between the two positions takes precedence."
                    ));
                let label = |s: &str| {
                    crate::walk::STYLES.iter().find(|(id, ..)| *id == s).map_or(s.to_string(), |(_, fr, en)| tr!(*fr, *en).to_string())
                };
                ui.add_enabled_ui(g.walk, |ui| {
                    egui::ComboBox::from_id_salt("walk_style").selected_text(label(&g.walk_style)).show_ui(ui, |ui| {
                        for (id, ..) in crate::walk::STYLES {
                            ui.selectable_value(&mut g.walk_style, id.to_string(), label(id));
                        }
                    })
                    .response
                    .on_hover_text(tr!("Allure : l'arme ou l'outil que tient le soldat en marchant", "Stance: the weapon or tool the soldier holds while walking"));
                });
            });
            ui.checkbox(&mut self.config.ground.limit_speed, tr!("Limiter la vitesse des personnages", "Limit the characters' speed")).on_hover_text(tr!(
                "Un personnage déplacé trop loin pour la durée (plus de 6,5 m/s, le sprint du jeu) arrive \
                 plus tard : sa clé d'arrivée est repoussée, et ses clés suivantes d'autant. Sans cette \
                 option, le tracé passe au rouge et propose la durée qu'il faudrait.",
                "A character moved too far for the time available (over 6.5 m/s, the game's sprint) arrives \
                 later: its arrival key is delayed, and its later keys by the same amount. Without this \
                 option, the path turns red and suggests the time it would take."
            ));
            ui.separator();
            ui.horizontal(|ui| {
                let busy = self.decor.loading;
                if ui.add_enabled(!busy, egui::Button::new(tr!("Charger le décor", "Load scenery"))).clicked() {
                    load = true;
                }
                if busy {
                    ui.add(egui::Spinner::new());
                    let total = self.loader.decor_total.load(Ordering::Relaxed).max(1);
                    let p = self.loader.decor_progress.load(Ordering::Relaxed);
                    ui.add(egui::ProgressBar::new(p as f32 / total as f32).desired_width(160.0).show_percentage());
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
                }
                if ui.add_enabled(self.decor.applied.is_some(), egui::Button::new(tr!("Retirer", "Remove"))).clicked() {
                    self.clear_decor();
                }
            });
            if !self.decor.info.is_empty() {
                ui.label(egui::RichText::new(&self.decor.info).small());
            }
        });
        if load {
            let mut s = self.decor.draft.clone();
            if self.decor.ground_auto {
                s.ground = None;
            }
            s.visible = true;
            self.renderer.decor_visible = true;
            self.decor.sun_on_load = true;
            self.request_decor(s);
        }
        self.decor.open = open;
    }

    /// Vue d'ensemble cliquable : le clic choisit le lieu, le glisser déplace la vue, la molette
    /// zoome (autour du pointeur).
    fn overview_widget(&mut self, ui: &mut egui::Ui) {
        if let Some(((z, _), e)) = &self.decor.overview_error {
            ui.colored_label(Color32::from_rgb(255, 120, 100), format!("{z} : {e}"));
        }
        let Some((_, tex, ov)) = &self.decor.overview else { return };
        let side = 520.0;
        // click_and_drag : le glisser sur la carte est pris par elle, pas par la fenêtre
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
        let d = &mut self.decor.draft;
        // fenêtre visible de la carte (UV) : centrée sur le lieu, ou là où l'utilisateur l'a
        // déplacée, et bornée à la carte
        let zoom = self.decor.zoom.max(1.0);
        let half = 0.5 / zoom;
        let [cu, cv] = self.decor.view.unwrap_or_else(|| ov.to_uv(d.center[0], d.center[1]));
        let mut cu = cu.clamp(half, 1.0 - half);
        let mut cv = cv.clamp(half, 1.0 - half);
        if resp.dragged() {
            let delta = resp.drag_delta();
            cu = (cu - delta.x / rect.width() * 2.0 * half).clamp(half, 1.0 - half);
            cv = (cv - delta.y / rect.height() * 2.0 * half).clamp(half, 1.0 - half);
            self.decor.view = Some([cu, cv]);
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                let new_zoom = (zoom * (1.0 + scroll * 0.004)).clamp(1.0, 16.0);
                // garder sous le pointeur le même point de la carte
                if let Some(pos) = resp.hover_pos() {
                    let pu = cu - half + (pos.x - rect.min.x) / rect.width() * 2.0 * half;
                    let pv = cv - half + (pos.y - rect.min.y) / rect.height() * 2.0 * half;
                    let k = zoom / new_zoom;
                    let nh = 0.5 / new_zoom;
                    cu = (pu - (pu - cu) * k).clamp(nh, 1.0 - nh);
                    cv = (pv - (pv - cv) * k).clamp(nh, 1.0 - nh);
                    self.decor.view = Some([cu, cv]);
                }
                self.decor.zoom = new_zoom;
            }
        }
        let half = 0.5 / self.decor.zoom.max(1.0);
        let (cu, cv) = (cu.clamp(half, 1.0 - half), cv.clamp(half, 1.0 - half));
        let uv =Rect::from_min_max(Pos2::new(cu - half, cv - half), Pos2::new(cu + half, cv + half));
        let p = ui.painter_at(rect);
        p.image(tex.id(), rect, uv, Color32::WHITE);
        let to_screen = |u: f32, v: f32| {
            Pos2::new(
                rect.min.x + (u - uv.min.x) / uv.width() * rect.width(),
                rect.min.y + (v - uv.min.y) / uv.height() * rect.height(),
            )
        };
        let to_uv = |pos: Pos2| {
            (
                uv.min.x + (pos.x - rect.min.x) / rect.width() * uv.width(),
                uv.min.y + (pos.y - rect.min.y) / rect.height() * uv.height(),
            )
        };
        if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.clicked()) {
            let (u, v) = to_uv(pos);
            let [x, z] = ov.to_world(u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
            d.center = [x.round(), z.round()];
            self.decor.ground_auto = true;
            // la vue reste où elle est (pas de saut vers le nouveau lieu)
            self.decor.view = Some([cu, cv]);
        }
        if resp.hovered() && !resp.dragged() {
            if let Some(pos) = resp.hover_pos() {
                let (u, v) = to_uv(pos);
                let [x, z] = ov.to_world(u, v);
                resp.clone().on_hover_text_at_pointer(format!("x {x:.0}, z {z:.0}"));
            }
        }
        // lieu et rayon
        let [u, v] = ov.to_uv(d.center[0], d.center[1]);
        let c = to_screen(u, v);
        let r_px = d.radius / ov.extent / uv.width() * rect.width();
        p.circle_stroke(c, r_px, Stroke::new(1.5f32, Color32::from_rgb(80, 220, 255)));
        p.line_segment([c - Vec2::X * 6.0, c + Vec2::X * 6.0], Stroke::new(2.0f32, Color32::WHITE));
        p.line_segment([c - Vec2::Y * 6.0, c + Vec2::Y * 6.0], Stroke::new(2.0f32, Color32::WHITE));
        // décor chargé
        if let Some(a) = self.decor.applied.as_ref().filter(|a| a.zone == d.zone && a.center != d.center) {
            let [u, v] = ov.to_uv(a.center[0], a.center[1]);
            let r_px = a.radius / ov.extent / uv.width() * rect.width();
            p.circle_stroke(to_screen(u, v), r_px, Stroke::new(1.0f32, Color32::from_rgba_unmultiplied(255, 255, 255, 120)));
        }
    }
}
