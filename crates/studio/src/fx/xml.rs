//! Effets de particules du jeu (`ParticleEntity`, fichiers `.xml` des archives), accrochés aux
//! objets de la carte par la liste d'effets de leur `.adr` (`EFX_…`, `PFX_…`, `Env_…`).
//!
//! Chaque `SpriteEmitter` joué par une `<Instance>` devient un émetteur GPU : la position d'une
//! particule ne dépend que de son numéro, de l'objet et du temps (naissance dans la forme de
//! l'émetteur, vitesse, accélération, traînée, orbite, rotation de l'émetteur), sans état à
//! garder. Les contrôleurs du jeu lus : `LifetimeRange`, `Shape` (`Box`, `Sphere`, `Circle`,
//! `Cylinder`, `Line`), `PositionFromShape`, `VelocityFromShape`, `RandomVelocity`,
//! `ApplyConstantAcceleration`, `ApplyDrag`, `AngleRange` / `ConstantAngle`, `SpinRange`,
//! `SizeRange` / `ConstantSize`, `ScaleCurve`, `ColorRange` / `ConstantColor`, `ColorCurve`,
//! `RandomFrame` / `ConstantFrame` / `FrameSequence`, `Orbit` ; et du matériau `ColorTexture`,
//! `BumpTexture`, `FrameCount`, `Brightness`, `LitMode`, `Scattering`, `Scaler`, `ScaleStart`,
//! `ScaleEnd`, `OffsetCurve` (déplacement sur la vie), `FaceCamera="lollipop"` (sprite tourné
//! selon sa vitesse).
//!
//! Les traînées (`StreakEmitter`, shader `streakParticle`) sont des sprites étirés le long de leur
//! vitesse à l'écran : longueur × max(1, 2 · Δt · `Elasticity` · vitesse / taille). Les faisceaux
//! (`BeamEmitter`, shader `beamParticle`) sont des rubans de `Segments` morceaux qui suivent le
//! chemin de la particule depuis sa naissance (`Length` : part de la vie), avec `MaskTexture`,
//! `Scroll`, `Tiling` et `HideFlatness` ; ils brillent d'eux-mêmes, ou reçoivent le soleil et le
//! ciel quand leur `LitMode` vaut 1 (fumée des explosions, traînées des avions).
//!
//! Comme les shaders du jeu (désassemblés) : sprites et traînées s'effacent contre le décor sur
//! demi-taille × `Softness` (1 par défaut) ; `DepthBias` avance le sprite vers la caméra de
//! demi-taille × DepthBias ; `BlackPoint` passe du fondu de l'alpha à une érosion (seuil sur
//! l'alpha de la texture qui monte quand la particule s'éteint) ; `HideFlatness` efface aussi
//! les sprites à orientation fixe vus par la tranche.

use glam::{Quat, Vec3};
use roxmltree::Node;

/// Paramètres d'un émetteur pour le shader (`EmU` de `fx.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct EmitterU {
    /// vie min, max (s), images de la bande, particules en vie
    pub life: [f32; 4],
    /// forme (0 boîte, 1 sphère, 2 cercle, 3 cylindre, 4 ligne), rayon, rayon intérieur,
    /// pas réguliers (0 : tirage au hasard ; négatif : sur le pourtour seulement)
    pub shape: [f32; 4],
    /// boîte : min, max ; ligne : début, fin ; cylindre : hauteur dans `smax.x` ; w de `smin` :
    /// décalage le long de la direction de lancement (`PositionFromShape Offset`)
    pub smin: [f32; 4],
    pub smax: [f32; 4],
    /// position de l'émetteur dans le repère de l'objet ; w : échelle de l'instance
    pub pos: [f32; 4],
    /// lignes de la rotation de l'émetteur (Z → `Direction`) ; w : échelle par axe
    pub rot0: [f32; 4],
    pub rot1: [f32; 4],
    pub rot2: [f32; 4],
    /// vitesse : biais (xyz), vitesse min
    pub vel: [f32; 4],
    /// vitesse max, 1 si direction au hasard (`RandomVelocity`), traînée, 1 si la direction vient
    /// de la forme
    pub vel2: [f32; 4],
    /// accélération constante (xyz)
    pub acc: [f32; 4],
    /// angle min, max (rad), rotation min, max (rad/s)
    pub spin: [f32; 4],
    /// taille min, max (m), courbe de taille : début, milieu
    pub size: [f32; 4],
    /// courbe de taille : fin, domaine min, max ; w : 1 si rotation dans les deux sens
    pub size2: [f32; 4],
    pub col_min: [f32; 4],
    pub col_max: [f32; 4],
    /// courbes de couleur (2 au plus) : début, milieu, fin, domaine (min, max, active)
    pub c0s: [f32; 4],
    pub c0m: [f32; 4],
    pub c0e: [f32; 4],
    pub c0d: [f32; 4],
    pub c1s: [f32; 4],
    pub c1m: [f32; 4],
    pub c1e: [f32; 4],
    pub c1d: [f32; 4],
    /// orbite : rayon min, max (m), fréquence min, max (rad/s)
    pub orbit: [f32; 4],
    /// axe de l'orbite (repère de l'émetteur) ; w : 1 si active
    pub orbit_axis: [f32; 4],
    /// rotation de toute l'instance (`Spin`) : axe (repère de l'émetteur) ; w : vitesse (rad/s)
    pub inst_spin: [f32; 4],
    /// direction vers laquelle le sprite est tourné (repère de l'émetteur) ; w : 1 face caméra
    pub facing: [f32; 4],
    /// image : x mode (0 constante, 1 au hasard, 2 séquence), y image constante, z, w : séquence
    /// début, fin (images sur la vie)
    pub frame: [f32; 4],
    /// x `Brightness`, y `LitMode`, z `Scattering`, w : 1 si `BumpTexture` porte forme et lumière
    pub light: [f32; 4],
    /// grossissement avec la distance : `Scaler`, `ScaleStart`, `ScaleEnd` ; w : distance d'affichage
    pub grow: [f32; 4],
    /// x : 0 sprite, 1 traînée, 2 faisceau ; y `Elasticity` ; z `Segments` ; w `Length`
    pub kind: [f32; 4],
    /// faisceau : `Scroll`, `Tiling`, `HideFlatness` ; w : 1 si sprite « lollipop »
    pub beam: [f32; 4],
    /// `OffsetCurve` (repère de l'émetteur) : début, milieu, fin ; w de `off_s` : 1 si active
    pub off_s: [f32; 4],
    pub off_m: [f32; 4],
    pub off_e: [f32; 4],
    /// `.fxd` : cône de lancement autour de Z (angle de base, part au hasard, rad), colonnes de
    /// la grille d'images (0 : bande), 1 si le cône s'applique
    pub fx2: [f32; 4],
    /// `.fxd`, salves d'un déclencheur `BRTD` : intervalle min, max (s), durée d'une salve (s),
    /// 1 si actif
    pub fx3: [f32; 4],
    /// `.fxd` : x décalage de la distorsion de chaleur (fraction de l'écran ; 0 : aucune),
    /// y 1 pour une particule-maillage
    pub fx4: [f32; 4],
    /// `.fxd`, forces (repère de l'émetteur) : part au hasard de l'accélération (± par axe) ;
    /// w vitesse maximale (0 : aucune)
    pub f_acc_r: [f32; 4],
    /// attracteur : centre, force (m/s²) ; rayon, atténuation au centre et au bord, 1 si actif
    pub f_attr: [f32; 4],
    pub f_attr2: [f32; 4],
    /// tourbillon : centre, rayon ; axe, 1 si actif ; vitesse tangentielle, aspiration (m/s),
    /// atténuation au centre et au bord de l'axe
    pub f_vort: [f32; 4],
    pub f_vort2: [f32; 4],
    pub f_vort3: [f32; 4],
    /// rotation autour d'un centre : vitesse (rad/s, 1 si active) ; part au hasard ; centre
    pub f_ang: [f32; 4],
    pub f_ang_r: [f32; 4],
    pub f_ang_c: [f32; 4],
    /// turbulence : axe épargné, 1 si active ; amplitude (base, hasard, m/s), fréquence (base,
    /// hasard, Hz)
    pub f_turb: [f32; 4],
    pub f_turb2: [f32; 4],
    /// collision : plan (normale, décalage) ou sphère (centre, rayon) ; x 1 plan, 2 sphère, y rebond
    pub f_col: [f32; 4],
    pub f_col2: [f32; 4],
    /// vent (210) : vent des particules de la carte (monde, m/s, rempli par le chargeur),
    /// w : couplage (/s ; la vitesse tend vers le vent)
    pub f_wind: [f32; 4],
    /// accélération dans le repère du monde (205, 206 en mode monde)
    pub f_wacc: [f32; 4],
    /// agitation par axe (204) : amplitude (m/s) xyz, w 1 si active ; sa part au hasard ;
    /// fréquence (Hz) xyz ; sa part au hasard
    pub f_wob: [f32; 4],
    pub f_wob2: [f32; 4],
    pub f_wob3: [f32; 4],
    pub f_wob4: [f32; 4],
    /// rotation xyz des particules-maillages (201) : angle min (w 1 si active), max, vitesse
    /// min, max (rad, rad/s)
    pub f_rot: [f32; 4],
    pub f_rot2: [f32; 4],
    pub f_rot3: [f32; 4],
    pub f_rot4: [f32; 4],
    /// sprite : rapport largeur / hauteur (début, milieu, fin de la vie)
    pub sp_asp: [f32; 4],
    /// sprite : décalage dans son plan, en demi-tailles (x début, milieu, fin, w 1 si actif)
    pub sp_ox: [f32; 4],
    /// (y début, milieu, fin, w : avancée vers la caméra, en demi-tailles)
    pub sp_oy: [f32; 4],
    /// x : fondu contre le décor (m, 0 : aucun), y : images par seconde (0 : aucune),
    /// z : traînée quadratique (200), w : part de l'axe épargné par la turbulence (211)
    pub f_misc: [f32; 4],
    /// particules `.xml` (shaders `SpriteParticle` / `streakParticle` du jeu, désassemblés) :
    /// x `Softness` (fondu contre le décor sur demi-taille × Softness ; 1 par défaut),
    /// y `DepthBias` (sprite avancé vers la caméra de demi-taille × DepthBias), z `BlackPoint`
    /// (fondu par érosion de l'alpha), w 1 pour une particule `.xml`
    pub xml: [f32; 4],
    /// ruban d'un `.fxd` (shader `TrailParticleEmitter` du jeu) : x variante (bit 0 fondu contre
    /// le décor, 1 fondu près de la caméra, 2 fondu entre deux images, 3 éclairé), y, z : fondu
    /// près de la caméra, de transparent à opaque (m), w `Scattering` (éclairé : enveloppe de la
    /// lumière du soleil ; sinon part de la couleur prise telle quelle plutôt que divisée par le
    /// point blanc)
    pub trail: [f32; 4],
    /// effet joué une seule fois (tir) : x part de la vie sur laquelle naissent les particules
    /// (`TimeDistribution`), y 1 si l'émetteur émet sans arrêt pendant la durée de l'effet
    /// (`Continuous` ; 2 : débit d'un `.fxd`, seulement si l'effet reste sur place plus longtemps
    /// que ne vit une particule, sinon toutes d'un coup), z durée de l'effet (`EndTime`, s ; 0 :
    /// tant qu'on le joue), w 1 si ses particules restent où elles sont nées
    /// (`ParticleCoordinates="World"`)
    pub once: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct Emitter {
    pub color_tex: String,
    pub bump_tex: Option<String>,
    /// faisceau : `MaskTexture`
    pub mask_tex: Option<String>,
    /// sommets par particule (6 ; faisceau : 6 par segment)
    pub verts: u32,
    /// particules en vie par objet
    pub count: u32,
    /// distance d'affichage (m)
    pub visible: f32,
    /// particule-maillage (`.fxd`, module 102) : `.dme`, puis triangles déroulés (position, u,
    /// normale, v) remplis par le chargeur
    pub mesh: Option<String>,
    pub mesh_verts: Vec<[f32; 8]>,
    pub u: EmitterU,
}

fn floats(s: &str) -> Vec<f32> {
    s.split(',').filter_map(|v| v.trim().parse().ok()).collect()
}
fn v3(s: Option<&str>) -> Vec3 {
    match floats(s.unwrap_or_default())[..] {
        [x, y, z, ..] => Vec3::new(x, y, z),
        _ => Vec3::ZERO,
    }
}
fn v4(s: Option<&str>) -> [f32; 4] {
    match floats(s.unwrap_or_default())[..] {
        [x, y, z, w, ..] => [x, y, z, w],
        [x, y, z] => [x, y, z, 1.0],
        _ => [1.0; 4],
    }
}
fn f(n: Node, a: &str, d: f32) -> f32 {
    n.attribute(a).and_then(|v| v.trim().parse().ok()).unwrap_or(d)
}
fn child<'a>(n: Node<'a, 'a>, tag: &str) -> Option<Node<'a, 'a>> {
    n.children().find(|c| c.has_tag_name(tag))
}
fn range(n: Option<Node>, tag: &str) -> Option<(f32, f32)> {
    let c = child(n?, tag)?;
    Some((f(c, "Min", 0.0), f(c, "Max", 0.0)))
}

/// Rotation qui amène +Z sur `dir`.
fn z_to(dir: Vec3) -> Quat {
    let d = dir.normalize_or(Vec3::Z);
    Quat::from_rotation_arc(Vec3::Z, d)
}

/// Lit un fichier d'effet : un émetteur par `<Instance>` qui joue un `SpriteEmitter`, un
/// `StreakEmitter` ou un `BeamEmitter`.
pub fn parse(xml: &str) -> Vec<Emitter> {
    let Ok(doc) = roxmltree::Document::parse(xml) else { return Vec::new() };
    let root = doc.root_element();
    let mut out = Vec::new();
    for inst in root.children().filter(|c| c.has_tag_name("Instance")) {
        if inst.attribute("Active").is_some_and(|a| a.eq_ignore_ascii_case("false")) {
            continue;
        }
        let Some(name) = inst.attribute("Emitter") else { continue };
        let Some(em) = root.children().find(|c| ["SpriteEmitter", "StreakEmitter", "BeamEmitter"].iter().any(|t| c.has_tag_name(*t)) && c.attribute("Name") == Some(name)) else { continue };
        if let Some(mut e) = emitter(em, inst) {
            let yes = |n: Node, a: &str| n.attribute(a).is_some_and(|v| v.eq_ignore_ascii_case("true"));
            e.u.once = [
                f(em, "TimeDistribution", 0.0).clamp(0.0, 1.0),
                if yes(em, "Continuous") { 1.0 } else { 0.0 },
                if yes(root, "Continuous") { 0.0 } else { f(root, "EndTime", 0.0).max(0.0) },
                if inst.attribute("ParticleCoordinates").is_some_and(|v| v.eq_ignore_ascii_case("world")) { 1.0 } else { 0.0 },
            ];
            out.push(e);
        }
    }
    out
}

fn emitter(em: Node, inst: Node) -> Option<Emitter> {
    let mut u = EmitterU::default();
    let kind = match em.tag_name().name() {
        "StreakEmitter" => 1,
        "BeamEmitter" => 2,
        _ => 0,
    };
    // matériau
    let mat = child(em, "Material")?;
    let param = |name: &str| mat.children().find(|p| p.has_tag_name("Parameter") && p.attribute("Name") == Some(name));
    let color_tex = param("ColorTexture")?.attribute("File")?.to_string();
    let bump_tex = param("BumpTexture").and_then(|p| p.attribute("File")).map(str::to_string);
    let pv = |name: &str, d: f32| param(name).map_or(d, |p| f(p, "Value", d));
    let frames = pv("FrameCount", 1.0).max(1.0);
    // traînées : shader non éclairé ; faisceaux : l'un ou l'autre des deux shaders du jeu
    let lit = match kind {
        0 => pv("LitMode", 1.0),
        1 => 0.0,
        _ => pv("LitMode", 0.0),
    };
    // la `BumpTexture` porte forme et lumière (`_cbt`) pour les particules non éclairées
    // (`Tech_Strip.dds` a la même disposition sans le suffixe : toute `BumpTexture` d'une particule
    // non éclairée qui n'est pas une carte de normales `_n`)
    let cbt = kind == 0
        && bump_tex.as_deref().is_some_and(|b| {
            let b = b.to_ascii_lowercase();
            b.contains("_cbt") || (lit < 0.5 && !b.trim_end_matches(".dds").ends_with("_n"))
        });
    let mask_tex = param("MaskTexture").and_then(|p| p.attribute("File")).map(str::to_string);
    let segments = f(em, "Segments", 8.0).round().clamp(1.0, 64.0);
    u.kind = [kind as f32, pv("Elasticity", 0.0), segments, f(em, "Length", 1.0).clamp(0.0, 1.0)];
    let lollipop = em.attribute("FaceCamera").is_some_and(|v| v.eq_ignore_ascii_case("lollipop"));
    u.beam = [pv("Scroll", 0.0), pv("Tiling", 1.0), pv("HideFlatness", 0.0), if lollipop { 1.0 } else { 0.0 }];
    u.xml = [pv("Softness", 1.0).max(0.0), pv("DepthBias", 0.0), pv("BlackPoint", 0.0).max(0.0), 1.0];
    u.light = [pv("Brightness", 8.0), lit, pv("Scattering", 1.0), if cbt { 1.0 } else { 0.0 }];
    let visible = f(inst, "VisibleDistance", 90.0).max(1.0);
    u.grow = [pv("Scaler", 1.0), pv("ScaleStart", 0.0), pv("ScaleEnd", 1.0), visible];

    let count = em.attribute("Count").and_then(|c| c.parse::<u32>().ok()).unwrap_or(1).clamp(1, 4000);
    let (l0, l1) = range(Some(em), "LifetimeRange").unwrap_or((1.0, 1.0));
    u.life = [l0.max(0.01), l1.max(l0).max(0.01), frames, count as f32];

    // forme
    if let Some(s) = child(em, "Shape") {
        let ty = s.attribute("Type").unwrap_or("Box").to_ascii_lowercase();
        let steps = if s.attribute("RegularSpacing").is_some_and(|v| v.eq_ignore_ascii_case("true")) { f(s, "SpacingSteps", 0.0) } else { 0.0 };
        let perim = s.attribute("Perimeter").is_some_and(|v| v.eq_ignore_ascii_case("true"));
        let r = f(s, "Radius", 0.0);
        let ri = if perim { r } else { f(s, "InnerRadius", 0.0) };
        // angle de lancement depuis l'axe de l'émetteur (0 : le long de Z, 90 : vers l'extérieur)
        u.smax[3] = f(s, "LaunchAngle", 0.0).to_radians();
        match ty.as_str() {
            "sphere" => u.shape = [1.0, r, ri, 0.0],
            "circle" => u.shape = [2.0, r, ri, steps],
            "cylinder" => {
                u.shape = [3.0, r, ri, steps];
                u.smax[0] = f(s, "Height", 0.0);
            }
            "line" => {
                u.shape = [4.0, 0.0, 0.0, steps];
                let (a, b) = (v3(s.attribute("Start")), v3(s.attribute("End")));
                u.smin = [a.x, a.y, a.z, 0.0];
                u.smax = [b.x, b.y, b.z, 0.0];
            }
            _ => {
                let (a, b) = (v3(s.attribute("Min")), v3(s.attribute("Max")));
                u.shape = [0.0, 0.0, 0.0, 0.0];
                u.smin = [a.x, a.y, a.z, 0.0];
                u.smax = [b.x, b.y, b.z, 0.0];
            }
        }
    }

    // contrôleurs
    let mut size = (1.0f32, 1.0f32);
    let mut col = ([1.0f32; 4], [1.0f32; 4]);
    let mut curves = 0;
    u.size[2] = 1.0;
    u.size[3] = 1.0;
    u.size2 = [1.0, 0.0, 1.0, 0.0];
    for c in em.children().filter(|c| c.has_tag_name("Controller")) {
        match c.attribute("Type").unwrap_or("") {
            "PositionFromShape" => u.smin[3] = f(c, "Offset", 0.0),
            "VelocityFromShape" | "RandomVelocity" => {
                let b = v3(c.attribute("Bias"));
                let (s0, s1) = range(Some(c), "SpeedRange").unwrap_or((0.0, 0.0));
                u.vel = [b.x, b.y, b.z, s0];
                u.vel2[0] = s1;
                if c.attribute("Type") == Some("RandomVelocity") {
                    u.vel2[1] = 1.0;
                } else {
                    u.vel2[3] = 1.0;
                }
            }
            "ApplyConstantAcceleration" => {
                let a = v3(c.attribute("Acceleration"));
                u.acc = [a.x, a.y, a.z, 0.0];
            }
            "ApplyDrag" => u.vel2[2] = f(c, "Drag", 0.0).max(0.0),
            "AngleRange" => {
                u.spin[0] = f(c, "Min", 0.0).to_radians();
                u.spin[1] = f(c, "Max", 0.0).to_radians();
            }
            "ConstantAngle" => {
                u.spin[0] = f(c, "Angle", 0.0).to_radians();
                u.spin[1] = u.spin[0];
            }
            "SpinRange" => {
                u.spin[2] = f(c, "Min", 0.0).to_radians();
                u.spin[3] = f(c, "Max", 0.0).to_radians();
                u.size2[3] = if c.attribute("Bipolar").is_some_and(|v| v.eq_ignore_ascii_case("true")) { 1.0 } else { 0.0 };
            }
            "SizeRange" => size = (f(c, "Min", 1.0), f(c, "Max", 1.0)),
            "ConstantSize" => size = (f(c, "Size", 1.0), f(c, "Size", 1.0)),
            "ScaleCurve" => {
                if let Some(cv) = child(c, "Curve") {
                    u.size[2] = f(cv, "Start", 1.0);
                    u.size[3] = f(cv, "Mid", 1.0);
                    u.size2[0] = f(cv, "End", 1.0);
                }
                let (d0, d1) = range(Some(c), "Domain").unwrap_or((0.0, 1.0));
                u.size2[1] = d0;
                u.size2[2] = d1;
            }
            "ColorRange" => col = (v4(c.attribute("Min")), v4(c.attribute("Max"))),
            "ConstantColor" => {
                let k = v4(c.attribute("Color"));
                col = (k, k);
            }
            "ColorCurve" if curves < 2 => {
                if let Some(cv) = child(c, "Curve") {
                    let (s, m, e) = (v4(cv.attribute("Start")), v4(cv.attribute("Mid")), v4(cv.attribute("End")));
                    let (d0, d1) = range(Some(c), "Domain").unwrap_or((0.0, 1.0));
                    let d = [d0, d1.max(d0 + 1e-3), 1.0, 0.0];
                    if curves == 0 {
                        (u.c0s, u.c0m, u.c0e, u.c0d) = (s, m, e, d);
                    } else {
                        (u.c1s, u.c1m, u.c1e, u.c1d) = (s, m, e, d);
                    }
                    curves += 1;
                }
            }
            "OffsetCurve" => {
                if c.attribute("Active").is_some_and(|a| a.eq_ignore_ascii_case("false")) {
                    continue;
                }
                if let Some(cv) = child(c, "Curve") {
                    let (a, m, e) = (v3(cv.attribute("Start")), v3(cv.attribute("Mid")), v3(cv.attribute("End")));
                    u.off_s = [a.x, a.y, a.z, 1.0];
                    u.off_m = [m.x, m.y, m.z, 0.0];
                    u.off_e = [e.x, e.y, e.z, 0.0];
                }
            }
            "RandomFrame" => u.frame[0] = 1.0,
            "ConstantFrame" => {
                u.frame[0] = 0.0;
                u.frame[1] = f(c, "Frame", 0.0);
            }
            "FrameSequence" => {
                u.frame[0] = 2.0;
                if let Some(s) = child(c, "Sequence") {
                    u.frame[2] = f(s, "Start", 0.0);
                    u.frame[3] = f(s, "End", frames);
                }
            }
            "Orbit" => {
                if c.attribute("Active").is_some_and(|a| a.eq_ignore_ascii_case("false")) {
                    continue;
                }
                let (r0, r1) = range(Some(c), "Radius").unwrap_or((0.0, 0.0));
                let (q0, q1) = range(Some(c), "Frequency").unwrap_or((0.0, 0.0));
                u.orbit = [r0, r1, q0.to_radians(), q1.to_radians()];
                let a = v3(c.attribute("Axis")).normalize_or(Vec3::Z);
                u.orbit_axis = [a.x, a.y, a.z, 1.0];
            }
            _ => {}
        }
    }
    u.size[0] = size.0;
    u.size[1] = size.1;
    u.col_min = col.0;
    u.col_max = col.1;

    // instance : position, direction (Z de l'émetteur), échelle, rotation continue
    let p = v3(inst.attribute("Position"));
    let sc = v3(inst.attribute("Scale"));
    let sc = if sc == Vec3::ZERO { Vec3::ONE } else { sc };
    let dir = inst.attribute("Direction").map_or(Vec3::Z, |d| v3(Some(d)));
    let m = glam::Mat3::from_quat(z_to(dir));
    // L'échelle est dans le repère de l'effet (de l'objet), après la rotation : les ascenseurs
    // (`Direction` 0,1,0, `Scale` 1,3,1) étirent leurs traînées le long du tube, sur toute sa
    // hauteur (`OffsetCurve` 4,6 m × 3 ≈ 15 m), pas en travers.
    // (lignes de échelle × rotation)
    u.rot0 = [m.x_axis.x * sc.x, m.y_axis.x * sc.x, m.z_axis.x * sc.x, sc.x];
    u.rot1 = [m.x_axis.y * sc.y, m.y_axis.y * sc.y, m.z_axis.y * sc.y, sc.y];
    u.rot2 = [m.x_axis.z * sc.z, m.y_axis.z * sc.z, m.z_axis.z * sc.z, sc.z];
    u.pos = [p.x, p.y, p.z, sc.max_element()];
    let spin = v4(inst.attribute("Spin"));
    u.inst_spin = [spin[0], spin[1], spin[2], if inst.attribute("Spin").is_some() { spin[3].to_radians() } else { 0.0 }];
    // orientation des sprites
    let face = !em.attribute("FaceCamera").is_some_and(|v| v.eq_ignore_ascii_case("false"));
    let fd = em.attribute("FacingDirection").map_or(Vec3::Z, |d| v3(Some(d))).normalize_or(Vec3::Z);
    u.facing = [fd.x, fd.y, fd.z, if face { 1.0 } else { 0.0 }];
    let verts = if kind == 2 { 6 * segments as u32 } else { 6 };
    Some(Emitter { color_tex, bump_tex, mask_tex, verts, count, visible, mesh: None, mesh_verts: Vec::new(), u })
}

/// Fichier `.xml` deviné d'un effet d'acteur, quand les définitions du jeu ([`super::defs`])
/// ne le connaissent pas : le nom sans son préfixe d'outil. Les bulbes des marais d'Hossin
/// (`EFX_PlantBulbs_N`) jouent `Hossen_BulbPlant_N.xml`.
pub fn effect_file(effect: &str) -> String {
    let lower = effect.to_ascii_lowercase();
    if let Some(n) = lower.strip_prefix("efx_plantbulbs_") {
        return format!("Hossen_BulbPlant_{n}.xml");
    }
    let mut s = effect;
    for p in ["EFX_", "PFX_", "Env_", "efx_", "pfx_", "env_"] {
        if let Some(r) = s.strip_prefix(p) {
            s = r;
            break;
        }
    }
    format!("{s}.xml")
}

#[cfg(test)]
mod tests {
    // `Softness`, `DepthBias`, `BlackPoint` lus du matériau ; valeurs du jeu par défaut sinon
    #[test]
    fn soft_params() {
        let xml = |params: &str| format!(
            r#"<ParticleEntity><SpriteEmitter Name="A" Count="4"><Material Name="SpriteParticle"><Parameter Name="ColorTexture" File="a.dds" />{params}</Material></SpriteEmitter><Instance Emitter="A" Position="0, 0, 0" /></ParticleEntity>"#
        );
        let e = super::parse(&xml(r#"<Parameter Name="Softness" Value="0.8" /><Parameter Name="DepthBias" Value="-2" /><Parameter Name="BlackPoint" Value="1.1" />"#));
        assert_eq!(e[0].u.xml, [0.8, -2.0, 1.1, 1.0]);
        let d = super::parse(&xml(""));
        assert_eq!(d[0].u.xml, [1.0, 0.0, 0.0, 1.0]);
    }

    // salve d'un tir : naissances, durée de l'effet et repère des particules
    #[test]
    fn once_params() {
        let xml = r#"<ParticleEntity Continuous="false" EndTime="0.1"><SpriteEmitter Name="A" Count="3" Continuous="false" TimeDistribution="0.5"><Material Name="SpriteParticle"><Parameter Name="ColorTexture" File="a.dds" /></Material></SpriteEmitter><SpriteEmitter Name="B" Count="3" Continuous="true"><Material Name="SpriteParticle"><Parameter Name="ColorTexture" File="a.dds" /></Material></SpriteEmitter><Instance Emitter="A" ParticleCoordinates="World" /><Instance Emitter="B" ParticleCoordinates="Emitter" /></ParticleEntity>"#;
        let e = super::parse(xml);
        assert_eq!(e[0].u.once, [0.5, 0.0, 0.1, 1.0]);
        assert_eq!(e[1].u.once, [0.0, 1.0, 0.1, 0.0]);
    }
}
