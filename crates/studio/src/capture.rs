//! Mode capture sans fenêtre : rend des modèles dans un PNG (tests, vignettes).
//!
//! planet-studio --capture <dossier_jeu> <sortie.png> <asset> [asset fusionné...] [--pose OS=rx,ry,rz ...] [--yaw degrés]
//!   [--zoom facteur] [--aim mètres] [--light x,y,z] [--no-relief] [--no-emissive]
//!   [--quality apercu|equilibre|final] [--msaa 1|2|4|8] [--fxaa] [--no-specular-aa]
//!   [--look neutre|cinema] [--exposure IL] [--tonemap aucun|doux|aces|agx] [--contrast f] [--saturation f]
//!   [--temperature -1..1] [--vignette 0..1] [--grain 0..1] [--lens-dirt 0..1] [--lens-curve 0..1] [--sun-flare 0..1] [--flare-zoom f] [--sharpen 0..1] [--dof auto|mètres]
//!   [--dof-blur %] [--texture-sharpness 0..1] [--no-bicubic]
//!   [--flora-quality basse|haute] [--water-quality basse|haute] [--terrain-quality basse|moyenne|haute|ultra]
//!   [--shadow-quality off|low|medium|high|ultra]
//!   [--brightness facteur] [--supersample 1..4] [--bloom force] [--no-bloom] [--ao force]
//!   [--ao-size part-de-la-hauteur] [--no-ao]
//!   [--no-shadows] [--ground-shadow 0..1]
//!   [--sun azimut,hauteur] [--sun-color r,v,b] [--sun-int facteur] [--sun-preset studio|midi|matin|coucher|nuit]
//!   [--sun-key IMAGE:préréglage|azimut,hauteur[,r,v,b[,intensité]] ...] (soleil animé, interpolation lissée)
//!   [--background r,v,b] [--amb-key IMAGE:intensité[,rotation[,r,v,b]] ...] (ambiance et fond animés)
//!   [--ambiance studio|indar|indar-savane|amerish|esamir|nexus|dome|exterieur] [--ambiance-rot degrés] [--ambiance-int facteur]
//!   [--camo aucun|defaut|TEXTURE] [--camo-scale répétitions] [--camo-int 0..1]
//!   [--camo-rot degrés] [--camo-opacity 0..1] [--camo-gradient ombre,ton moyen,haute lumière (9 nombres RVB)]
//!   [--decal aucune|defaut|TEXTURE] [--decal-opacity 0..1]
//!   [--tread MÈTRES] (chenilles des véhicules : distance parcourue ajoutée à celle des clés)
//!   [--decor ZONE:X,Z[,RAYON]] [--no-flora] [--no-terrain] [--decor-ground HAUTEUR] [--decor-shadow MÈTRES]
//!   [--decor-shadow-far MÈTRES] (portée des ombres lointaines du décor, 0 : sans)
//!   [--impact NOM:X,Z | NOM:X,Y,Z,DX,DY,DZ ...] (impact du jeu posé sur le décor, repère du studio :
//!   lâché à la verticale du point, ou là où le rayon depuis X,Y,Z vers DX,DY,DZ touche une surface ;
//!   NOM `auto` : le trou de balle que le jeu laisse sur la matière touchée)
//!   [--fire X,Y,Z[,COUPS[,MATIÈRE]]] (la première arme de la scène tire vers ce point à l'image 0,
//!   sur la matière qu'il touche ou celle donnée ;
//!   l'instant rendu se choisit avec --bake-frame ou --time, les réglages sont ceux du bouton « Tirer »)
//!   [--throw X,Y,Z[,GRENADE[,CLOCHE]]] (le premier soldat lance une grenade vers ce point à l'image 0 :
//!   celle qu'il a en main, sinon GRENADE, un modèle du jeu, ou celle de sa faction ; CLOCHE en degrés)
//!   [--steps auto|MATIÈRE] (avec --video : bruits de pas, sur le sol du décor ou une matière du jeu)
//!   [--no-sky] [--sky-file FICHIER.xml] (ciel imposé à la carte : inclus lus à côté, textures du jeu)
//!   [--sky-hour HEURE] (ciel de la carte, choisi selon l'heure, 0 à 24 ; sans --sun*,
//!   le soleil et l'ambiance suivent aussi l'heure) [--no-fog] [--fog-density facteur]
//!   [--no-sky-light] (garde l'ambiance de --ambiance au lieu de celle du ciel de la carte)
//!   [--indar-perso] (ambiance d'Indar de PlanetSideLocal ; après --look)
//!   [--no-effects] (sans les effets animés des objets du décor ni leurs lumières)
//!   [--no-sun-rays] [--sun-rays facteur] (rayons du soleil : l'air éclairé, coupé par les ombres)
//!   [--particles auto|aucune|feuilles|sable|neige|papillons] [--particles-density facteur] [--particles-size facteur]
//!   [--wind facteur] [--wind-dir degrés] (particules d'ambiance ; « auto » suit le continent du décor)
//!   [--auraximas] (décoration d'Auraximas du Biolab centré sur le point du décor)
//!   (décor d'une carte autour du point X,Z du jeu ; sans asset, seul le décor est rendu)
//!   [--eye x,y,z] [--target x,y,z] [--fov degrés] [--size LxH] (caméra et taille d'image imposées)
//!   [--hold joue|repos] (le premier asset tient l'arme donnée par ARME.adr@R_WEAPON comme après un clic
//!   droit sur lui dans l'application)
//!   [--pov yeux|casque|epaule-d|epaule-g|torse[,STABILISATION]] (caméra embarquée sur le premier asset)
//!   [--anim CLIP|fichier.fbx] (clip du jeu, ou animation FBX Mixamo transférée sur le squelette)

use crate::camera::ViewParams;
use crate::camo::{Camo, TextureChoice};
use crate::decal::Decal;
use crate::anim::{AmbKey, AmbTrack, Interp, SunKey, SunTrack};
use crate::environment::{preset_by_name, preset_state, Ambiance, Lighting, SUN_PRESETS};
use crate::quality::{Preset, Quality, ShadowQuality};
use crate::render::{DrawItem, Lines, Renderer};
use crate::scene::{quat_from_euler_deg, Attachment, Scene};
use anyhow::{Context, Result};
use eframe::wgpu;
use forgelight::GameData;
use glam::Vec3;
use std::path::PathBuf;
use std::sync::Arc;

pub fn run(args: &[String]) -> Result<()> {
    let game_dir = args.first().context("dossier du jeu manquant")?;
    let out = args.get(1).context("fichier de sortie manquant")?;
    let mut assets = Vec::new();
    let mut poses = Vec::new();
    let mut yaw = 20.0f32;
    let mut tread = 0.0f32;
    // couches d'animation : (nom, additif, partie du corps)
    let mut layers: Vec<(String, bool, crate::clips::BodyPart)> = Vec::new();
    let mut part = crate::clips::BodyPart::All;
    let mut fade_in = 0i32;
    let mut dance: Option<f32> = None;
    let mut hold: Option<bool> = None;
    // vidéo : (fichier, nombre d'images)
    let mut video: Option<(String, i32)> = None;
    let mut anim_time = 0.0f32;
    let mut bake_frame: Option<f32> = None;
    let mut loops = 1u32;
    // gros plan : rapprochement de la caméra et décalage vertical de la visée
    let mut zoom = 1.0f32;
    let mut aim = 0.0f32;
    // qualité « Équilibré » sans suréchantillonnage : le rendu de capture d'origine
    let mut quality = Quality { supersample: 1, ..Quality::default() };
    // post-traitement du projet (neutre par défaut)
    let mut fx = crate::post::PostFx::default();
    let mut light: Option<Vec3> = None;
    let mut lighting = Lighting::default();
    let mut sun = SunTrack::default();
    let mut amb = AmbTrack::default();
    let mut camo = Camo::default();
    let mut decal = Decal::default();
    let mut decor: Option<crate::decor::DecorSettings> = None;
    let mut no_flora = false;
    let mut no_terrain = false;
    let mut no_sky = false;
    let mut sky_hour = crate::sky::DEFAULT_HOUR;
    // le soleil suit l'heure du ciel : --sky-hour donné, sans réglage de soleil explicite
    let mut sky_sun = false;
    let mut sun_given = false;
    let mut no_fog = false;
    let mut fog_density = 1.0f32;
    let mut sky_light = true;
    let mut effects = true;
    let mut indar_look = false;
    let mut decor_lights = 1.0f32;
    let mut recent: Option<PathBuf> = None;
    let mut old_map = false;
    let mut auraximas = false;
    let mut sun_rays = 1.0f32;
    let mut decor_ground: Option<f32> = None;
    let mut decor_shadow: Option<f32> = None;
    let mut decor_shadow_far: Option<f32> = None;
    let mut impact_args: Vec<String> = Vec::new();
    let mut fire_arg: Option<String> = None;
    let mut throw_arg: Option<String> = None;
    let mut fire_decor = None;
    let mut steps_arg: Option<String> = None;
    let mut eye_arg: Option<Vec3> = None;
    let mut target_arg: Option<Vec3> = None;
    // flou de mouvement : caméra au début de la pose (sinon immobile)
    let mut prev_eye: Option<Vec3> = None;
    let mut prev_target: Option<Vec3> = None;
    let mut fov = 40.0f32;
    let mut pov: Option<crate::mount::Mount> = None;
    let mut size_arg: Option<(u32, u32)> = None;
    let mut particles = crate::particles::Particles::default();
    let mut it = args[2..].iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--decor" => decor = Some(crate::decor::parse_arg(it.next().context("--decor ZONE:X,Z[,RAYON]")?)?),
            "--no-flora" => no_flora = true,
            "--no-terrain" => no_terrain = true,
            "--no-sky" => no_sky = true,
            "--sky-file" => crate::sky::set_sky_file(Some(it.next().context("--sky-file FICHIER.xml")?.into())),
            "--sky-hour" => {
                sky_hour = it.next().context("--sky-hour HEURE")?.parse()?;
                sky_sun = true;
            }
            "--no-fog" => no_fog = true,
            "--fog-density" => fog_density = it.next().context("--fog-density FACTEUR")?.parse()?,
            "--no-sky-light" => sky_light = false,
            "--no-effects" => effects = false,
            "--indar-perso" => {
                indar_look = true;
                fx.game_grading = true;
                fx.exposure += crate::decor::indar_look::EXPOSURE;
                fx.temperature = crate::decor::indar_look::TEMPERATURE;
            }
            "--no-sun-rays" => sun_rays = 0.0,
            "--decor-lights" => decor_lights = it.next().context("--decor-lights FORCE")?.parse()?,
            "--sun-rays" => sun_rays = it.next().context("--sun-rays FACTEUR")?.parse()?,
            "--particles" => {
                let k = it.next().context("--particles auto|aucune|feuilles|sable|neige|papillons")?;
                particles.kind = crate::particles::Kind::from_key(k).with_context(|| format!("particules « {k} » inconnues"))?;
            }
            "--particles-density" => particles.density = it.next().context("--particles-density FACTEUR")?.parse()?,
            "--particles-size" => particles.size = it.next().context("--particles-size FACTEUR")?.parse()?,
            "--wind" => particles.wind = it.next().context("--wind FACTEUR")?.parse()?,
            "--wind-dir" => particles.wind_dir = it.next().context("--wind-dir DEGRÉS")?.parse()?,
            "--decor-ground" => decor_ground = Some(it.next().context("--decor-ground HAUTEUR")?.parse()?),
            "--decor-shadow" => decor_shadow = Some(it.next().context("--decor-shadow MÈTRES")?.parse()?),
            "--decor-shadow-far" => decor_shadow_far = Some(it.next().context("--decor-shadow-far MÈTRES")?.parse()?),
            "--fire" => fire_arg = Some(it.next().context("--fire X,Y,Z")?.clone()),
            "--throw" => throw_arg = Some(it.next().context("--throw X,Y,Z")?.clone()),
            "--steps" => steps_arg = Some(it.next().context("--steps auto|MATIÈRE")?.clone()),
            "--impact" => impact_args.push(it.next().context("--impact NOM:X,Z")?.clone()),
            "--eye" => eye_arg = Some(Vec3::from_slice(&floats(it.next().context("--eye X,Y,Z")?, 3)?)),
            "--target" => target_arg = Some(Vec3::from_slice(&floats(it.next().context("--target X,Y,Z")?, 3)?)),
            "--prev-eye" => prev_eye = Some(Vec3::from_slice(&floats(it.next().context("--prev-eye X,Y,Z")?, 3)?)),
            "--prev-target" => prev_target = Some(Vec3::from_slice(&floats(it.next().context("--prev-target X,Y,Z")?, 3)?)),
            "--pov" => pov = Some(pov_arg(it.next().context("--pov EMPLACEMENT")?)?),
            "--fov" => fov = it.next().context("--fov DEGRÉS")?.parse()?,
            "--size" => {
                let s = it.next().context("--size LxH")?;
                let (w, h) = s.split_once('x').context("--size LxH")?;
                size_arg = Some((w.parse()?, h.parse()?));
            }
            "--pose" => poses.push(it.next().context("--pose OS=rx,ry,rz")?.clone()),
            "--yaw" => yaw = it.next().context("--yaw")?.parse()?,
            "--tread" => tread = it.next().context("--tread MÈTRES")?.parse()?,
            "--anim" => layers.push((it.next().context("--anim NOM")?.clone(), false, part)),
            "--add" => layers.push((it.next().context("--add NOM")?.clone(), true, part)),
            "--upper" => part = crate::clips::BodyPart::Upper,
            "--lower" => part = crate::clips::BodyPart::Lower,
            "--hold" => hold = Some(it.next().context("--hold joue|repos")? == "repos"),
            "--dance" => dance = Some(it.next().context("--dance SECONDES")?.parse()?),
            "--fade" => fade_in = it.next().context("--fade")?.parse()?,
            "--video" => {
                let file = it.next().context("--video FICHIER.mp4 IMAGES")?.clone();
                let n = it.next().context("--video FICHIER.mp4 IMAGES")?.parse()?;
                video = Some((file, n));
            }
            "--time" => anim_time = it.next().context("--time")?.parse()?,
            "--loops" => loops = it.next().context("--loops")?.parse()?,
            "--bake-frame" => bake_frame = Some(it.next().context("--bake-frame")?.parse()?),
            "--zoom" => zoom = it.next().context("--zoom FACTEUR")?.parse()?,
            "--aim" => aim = it.next().context("--aim MÈTRES")?.parse()?,
            "--no-relief" => quality.normal_maps = false,
            // textures d'un jeu installé plus récent (lu, jamais écrit)
            "--recent" | "--recent-textures" => recent = Some(PathBuf::from(it.next().context("--recent DOSSIER")?)),
            "--old-map" => old_map = true,
            "--auraximas" => auraximas = true,
            "--no-emissive" => quality.emissive = false,
            "--emissive" => quality.emissive_strength = it.next().context("--emissive INTENSITÉ")?.parse()?,
            "--quality" => {
                let k = it.next().context("--quality apercu|equilibre|final")?;
                quality = quality.with_preset(Preset::from_key(k).with_context(|| format!("qualité « {k} » inconnue"))?);
            }
            "--msaa" => quality.msaa = it.next().context("--msaa 1|2|4|8")?.parse()?,
            "--fxaa" => quality.fxaa = true,
            "--look" => {
                let v = it.next().context("--look neutre|cinema|jeu")?;
                fx = match v.as_str() {
                    "neutre" => crate::post::PostFx::default(),
                    "cinema" | "cinéma" => crate::post::PostFx::cinema(),
                    "jeu" | "live" => crate::post::PostFx::game(),
                    _ => anyhow::bail!("--look : neutre, cinema ou jeu"),
                };
            }
            "--exposure" => fx.exposure = it.next().context("--exposure IL")?.parse()?,
            "--tonemap" => {
                let v = it.next().context("--tonemap aucun|doux|aces|agx")?;
                fx.tonemap = crate::post::ToneMap::from_key(v).with_context(|| format!("rendu des tons « {v} » inconnu"))?;
            }
            "--contrast" => fx.contrast = it.next().context("--contrast FACTEUR")?.parse()?,
            "--saturation" => fx.saturation = it.next().context("--saturation FACTEUR")?.parse()?,
            "--temperature" => fx.temperature = it.next().context("--temperature -1..1")?.parse()?,
            "--tint" => fx.tint = it.next().context("--tint -1..1")?.parse()?,
            "--game-grading" => fx.game_grading = true,
            "--no-game-grading" => fx.game_grading = false,
            "--vignette" => fx.vignette = it.next().context("--vignette 0..1")?.parse()?,
            "--grain" => fx.grain = it.next().context("--grain 0..1")?.parse()?,
            "--lens-dirt" => fx.lens_dirt = it.next().context("--lens-dirt 0..1")?.parse()?,
            "--lens-curve" => fx.lens_curve = it.next().context("--lens-curve 0..1")?.parse()?,
            "--sun-flare" => fx.sun_flare = it.next().context("--sun-flare 0..1")?.parse()?,
            "--flare-zoom" => fx.flare_zoom = it.next().context("--flare-zoom FACTEUR")?.parse()?,
            "--sharpen" => fx.sharpen = it.next().context("--sharpen 0..1")?.parse()?,
            "--dof" => {
                // distance de mise au point, ou « auto » (la cible de la caméra)
                let v = it.next().context("--dof auto|MÈTRES")?;
                fx.dof = true;
                fx.focus_auto = v == "auto";
                if !fx.focus_auto {
                    fx.focus = v.parse()?;
                }
            }
            "--motion-blur" => fx.motion_blur = it.next().context("--motion-blur 0..2")?.parse()?,
            "--dof-blur" => fx.blur = it.next().context("--dof-blur % de la hauteur")?.parse()?,
            "--texture-sharpness" => quality.texture_sharpness = it.next().context("--texture-sharpness 0..1")?.parse()?,
            "--no-bicubic" => quality.texture_hq = false,
            "--no-fxaa" => quality.fxaa = false,
            "--no-specular-aa" => quality.specular_aa = false,
            "--flora-quality" => quality.flora_hq = it.next().context("--flora-quality basse|haute")?.as_str() != "basse",
            "--water-quality" => quality.water_hq = it.next().context("--water-quality basse|haute")?.as_str() != "basse",
            "--terrain-quality" => {
                let v = it.next().context("--terrain-quality basse|moyenne|haute|ultra")?;
                quality.terrain = match v.as_str() {
                    "basse" => crate::quality::TerrainQuality::Low,
                    "moyenne" => crate::quality::TerrainQuality::Medium,
                    "haute" => crate::quality::TerrainQuality::High,
                    "ultra" => crate::quality::TerrainQuality::Ultra,
                    _ => anyhow::bail!("--terrain-quality : basse, moyenne, haute ou ultra"),
                };
            }
            "--supersample" => quality.supersample = it.next().context("--supersample 1..4")?.parse()?,
            "--brightness" => quality.brightness = it.next().context("--brightness FACTEUR")?.parse()?,
            "--bloom" => quality.bloom = it.next().context("--bloom FORCE")?.parse()?,
            "--ao" => quality.ao = it.next().context("--ao FORCE")?.parse()?,
            "--ao-size" => quality.ao_size = it.next().context("--ao-size PART (0.01 à 0.125)")?.parse()?,
            "--no-bloom" => quality.bloom = 0.0,
            "--no-ao" => quality.ao = 0.0,
            "--no-ssr" => quality.ssr = false,
            "--shadow-quality" => {
                let k = it.next().context("--shadow-quality off|low|medium|high|ultra")?.to_lowercase();
                quality.shadows = match k.as_str() {
                    "off" | "aucune" => ShadowQuality::Off,
                    "low" | "basse" => ShadowQuality::Low,
                    "medium" | "moyenne" => ShadowQuality::Medium,
                    "high" | "haute" => ShadowQuality::High,
                    "ultra" => ShadowQuality::Ultra,
                    _ => anyhow::bail!("qualité d'ombre « {k} » inconnue"),
                };
            }
            "--no-shadows" => lighting.shadows = false,
            "--actors-lit" => lighting.decor_shades_actors = false,
            "--ground-shadow" => lighting.ground_shadow = it.next().context("--ground-shadow 0..1")?.parse()?,
            "--ambiance" => {
                let k = it.next().context("--ambiance NOM")?;
                lighting.ambiance = Ambiance::from_key(k).with_context(|| {
                    let names: Vec<_> = Ambiance::ALL.iter().map(|a| a.key()).collect();
                    format!("ambiance « {k} » inconnue ({})", names.join(", "))
                })?;
            }
            "--camo" => camo.choice = Camo::choice_from_arg(it.next().context("--camo aucun|defaut|TEXTURE")?),
            "--camo-scale" => camo.scale = it.next().context("--camo-scale RÉPÉTITIONS")?.parse()?,
            "--decal" => decal.choice = Decal::choice_from_arg(it.next().context("--decal aucune|defaut|TEXTURE")?),
            "--decal-opacity" => decal.opacity = it.next().context("--decal-opacity 0..1")?.parse()?,
            "--camo-int" => camo.strength = it.next().context("--camo-int 0..1")?.parse()?,
            "--camo-rot" => camo.rotation = it.next().context("--camo-rot DEGRÉS")?.parse()?,
            "--camo-opacity" => camo.opacity = it.next().context("--camo-opacity 0..1")?.parse()?,
            "--camo-gradient" => {
                let v = floats(it.next().context("--camo-gradient R,V,B,R,V,B,R,V,B (ombre, ton moyen, haute lumière)")?, 9)?;
                camo.shadow = [v[0], v[1], v[2]];
                camo.midtone = [v[3], v[4], v[5]];
                camo.highlight = [v[6], v[7], v[8]];
            }
            "--ambiance-rot" => lighting.rotation = it.next().context("--ambiance-rot DEGRÉS")?.parse()?,
            "--ambiance-int" => lighting.intensity = it.next().context("--ambiance-int FACTEUR")?.parse()?,
            "--light" => {
                let v = floats(it.next().context("--light X,Y,Z")?, 3)?;
                light = Some(Vec3::new(v[0], v[1], v[2]));
            }
            "--sun" => {
                sun_given = true;
                let v = floats(it.next().context("--sun AZIMUT,HAUTEUR")?, 2)?;
                (lighting.sun_azimuth, lighting.sun_elevation) = (v[0], v[1]);
            }
            "--sun-color" => {
                sun_given = true;
                let v = floats(it.next().context("--sun-color R,V,B")?, 3)?;
                lighting.sun_color = [v[0], v[1], v[2]];
            }
            "--sun-int" => {
                sun_given = true;
                lighting.sun_intensity = it.next().context("--sun-int FACTEUR")?.parse()?;
            }
            "--sun-preset" => {
                sun_given = true;
                let i = preset_index(it.next().context("--sun-preset NOM")?)?;
                lighting.apply_preset(i);
            }
            // IMAGE:PRÉRÉGLAGE ou IMAGE:AZIMUT,HAUTEUR[,R,V,B[,INTENSITÉ]] (le reste vient du soleil fixe)
            "--sun-key" => {
                sun_given = true;
                let arg = it.next().context("--sun-key IMAGE:PRÉRÉGLAGE|AZIMUT,HAUTEUR[,R,V,B[,INTENSITÉ]]")?;
                let (f, v) = arg.split_once(':').context("--sun-key attend IMAGE:…")?;
                let frame: i32 = f.trim().parse()?;
                let st = if v.chars().next().is_some_and(|c| c.is_alphabetic()) {
                    preset_state(preset_index(v)?).unwrap()
                } else {
                    let n: Vec<f32> = v.split(',').map(|x| x.trim().parse()).collect::<Result<_, _>>()?;
                    anyhow::ensure!(matches!(n.len(), 2 | 5 | 6), "--sun-key : 2, 5 ou 6 nombres attendus");
                    let mut st = lighting.sun_state();
                    (st.azimuth, st.elevation) = (n[0], n[1]);
                    if n.len() >= 5 {
                        st.color = [n[2], n[3], n[4]];
                    }
                    if n.len() == 6 {
                        st.intensity = n[5];
                    }
                    st
                };
                sun.set_key(SunKey::new(frame, st, Interp::Smooth));
            }
            "--background" => {
                let v = floats(it.next().context("--background R,V,B")?, 3)?;
                lighting.background = [v[0], v[1], v[2]];
            }
            // IMAGE:INTENSITÉ[,ROTATION[,R,V,B]] (le reste vient des réglages fixes)
            "--amb-key" => {
                let arg = it.next().context("--amb-key IMAGE:INTENSITÉ[,ROTATION[,R,V,B]]")?;
                let (f, v) = arg.split_once(':').context("--amb-key attend IMAGE:…")?;
                let n: Vec<f32> = v.split(',').map(|x| x.trim().parse()).collect::<Result<_, _>>()?;
                anyhow::ensure!(matches!(n.len(), 1 | 2 | 5), "--amb-key : 1, 2 ou 5 nombres attendus");
                let mut st = lighting.amb_state();
                st.intensity = n[0];
                if let Some(r) = n.get(1) {
                    st.rotation = *r;
                }
                if n.len() == 5 {
                    st.background = [n[2], n[3], n[4]];
                }
                amb.set_key(AmbKey::new(f.trim().parse()?, st, Interp::Smooth));
            }
            _ => assets.push(a.clone()),
        }
    }

    let mut gd = GameData::open(&PathBuf::from(game_dir))?;
    gd.set_recent(recent.as_deref())?;
    gd.load_namelist(&forgelight::default_namelist_path(), &Default::default())?;

    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .context("aucun GPU compatible")?;
    let desc = wgpu::DeviceDescriptor {
        required_features: adapter.features()
            & (wgpu::Features::TEXTURE_COMPRESSION_BC | wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES),
        ..Default::default()
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&desc, None))?;
    let mut renderer = Renderer::from_device(device, queue);
    renderer.detect_sample_counts(&adapter);
    renderer.set_noise(crate::sky::noise_volume(&gd).as_deref());

    lighting_for(&mut renderer, &lighting, &sun, &amb, light, bake_frame.unwrap_or(anim_time * 30.0));
    let env = crate::environment::build(&gd, lighting.ambiance)?;
    // AMBIANCE_PNG=fichier.png : enregistre le panorama d'ambiance construit (contrôle visuel)
    if let (Some(e), Some(p)) = (&env, std::env::var_os("AMBIANCE_PNG")) {
        crate::app::write_png(std::path::Path::new(&p), e.width, e.height, &e.mips[0])?;
    }
    renderer.set_environment(env.as_ref());
    quality.apply(&mut renderer, lighting.shadows);
    renderer.post_settings.fx = fx;
    let ss = quality.export_supersample();
    // mise au point : la cible de la caméra, ou la distance donnée
    let focus = |view: &ViewParams| if fx.focus_auto { (view.target - view.eye).length() } else { fx.focus };
    renderer.ground_shadow = lighting.ground_shadow;
    renderer.decor_shades_actors = lighting.decor_shades_actors;

    // particules : « auto » suit le continent du décor
    let kind = particles.kind.resolve(decor.as_ref().map(|d| d.zone.as_str()));
    crate::particles::prepare(&mut renderer, &gd, kind);
    renderer.set_particles(kind, &particles);
    if let Some(k) = kind {
        println!("particules : {}", k.key());
    }

    // flore du sol du décor, posée autour de la caméra juste avant chaque rendu
    let mut ground_flora: Option<crate::decor::GroundFlora> = None;
    let follow_flora = |flora: &mut Option<crate::decor::GroundFlora>, renderer: &mut Renderer, eye: Vec3| {
        if let Some(i) = flora.as_mut().and_then(|f| f.update(&gd, &[eye])) {
            renderer.set_flora(&i);
        }
    };
    if let Some(mut s) = decor.take() {
        s.old_map = old_map;
        if auraximas {
            s.auraximas = vec![s.center];
        }
        s.flora = !no_flora;
        s.terrain = !no_terrain;
        s.sky = !no_sky;
        s.sky_hour = sky_hour;
        s.fog = !no_fog;
        s.fog_density = fog_density;
        s.sky_light = sky_light;
        s.effects = effects;
        if indar_look {
            s.set_indar_look();
        }
        s.sun_rays = sun_rays > 0.0;
        s.sun_rays_strength = sun_rays.max(0.0);
        s.lamps = decor_lights > 0.0;
        s.lamps_strength = decor_lights.max(0.0);
        s.ground = decor_ground;
        let t0 = std::time::Instant::now();
        let (p, t) = (Default::default(), Default::default());
        let mut data = crate::decor::load(&gd, &s, &Default::default(), &p, &t)?;
        println!(
            "décor {} autour de ({}, {}) : {} instances, {} modèles, {} textures, {} lampes, {} balises, sol à {:.1} m ({:.1}s){}",
            s.zone,
            s.center[0],
            s.center[1],
            data.instances.len(),
            data.models.len(),
            data.textures.len(),
            data.lights.len(),
            data.beacons.len(),
            data.settings.ground.unwrap_or(0.0),
            t0.elapsed().as_secs_f32(),
            if data.failed.is_empty() { String::new() } else { format!(", {} acteurs illisibles", data.failed.len()) }
        );
        let fx = &data.effects;
        println!(
            "effets : {} fichiers, {} émetteurs, {} objets, {} zones au hasard, {} lumières, {} maillages, {} pièces non dessinées",
            fx.files.len(),
            fx.files.iter().map(|f| f.emitters.len()).sum::<usize>(),
            fx.files.iter().map(|f| f.anchors.len()).sum::<usize>(),
            fx.random.len(),
            fx.lights.len(),
            fx.instances.len(),
            fx.skipped
        );
        // EFFETS=1 : où jouent les effets (repère du studio)
        if std::env::var_os("EFFETS").is_some() {
            for f in &fx.files {
                let p = f.anchors.first().map(|a| a[3]);
                println!("  {} : {} émetteurs, {} objets, premier à {p:?}", f.file, f.emitters.len(), f.anchors.len());
            }
            for a in &fx.random {
                println!("  au hasard : {a:?}");
            }
            for l in &fx.lights {
                println!("  lumière : {l:?}");
            }
        }
        crate::decor::upload(&mut renderer, &data);
        if !impact_args.is_empty() {
            place_impacts(&gd, &mut renderer, &data, &impact_args)?;
        }
        fire_decor = data.relief.clone().map(|r| (r, data.settings.clone()));
        // CIEL_PNG=fichier.png : enregistre l'ambiance tirée du ciel (contrôle visuel)
        if let (Some((e, _)), Some(p)) = (data.sky.as_ref().and_then(|k| k.env.as_ref()), std::env::var_os("CIEL_PNG")) {
            crate::app::write_png(std::path::Path::new(&p), e.width, e.height, &e.preview())?;
        }
        ground_flora = data.ground_flora.take();
        if sky_sun && !sun_given {
            if let Some(sky_sun) = data.sky.as_ref().and_then(|k| k.sun.as_ref()) {
                lighting.set_sun_state(sky_sun.state());
                lighting.intensity = if sky_light { 1.0 } else { sky_sun.ambient() };
                println!("soleil du ciel à {sky_hour} h : {:?}", sky_sun.state());
                lighting_for(&mut renderer, &lighting, &sun, &amb, light, bake_frame.unwrap_or(anim_time * 30.0));
            }
        }
        if let Some(r) = decor_shadow {
            renderer.decor_shadow_range = r;
        }
        if let Some(r) = decor_shadow_far {
            renderer.decor_shadow_far = r;
        }
        if assets.is_empty() {
            let eye = eye_arg.unwrap_or(Vec3::new(70.0, 35.0, 70.0));
            let target_pt = target_arg.unwrap_or(Vec3::new(0.0, 5.0, 0.0));
            let view = ViewParams::new(eye, target_pt, fov);
            let (w, h) = size_arg.unwrap_or((1280, 720));
            let t0 = std::time::Instant::now();
            renderer.post_settings.focus = focus(&view);
            follow_flora(&mut ground_flora, &mut renderer, eye);
            let rgba = renderer.render_image(view.view_proj(w as f32 / h as f32), eye, &[], &Lines::default(), w, h, ss);
            println!("rendu en {:.2}s", t0.elapsed().as_secs_f32());
            crate::app::write_png(std::path::Path::new(out), w, h, &rgba)?;
            println!("écrit {out}");
            return Ok(());
        }
    }

    let mut scene = Scene::default();
    let mut first = None;
    for spec in &assets {
        // `Modele.adr@OS` : l'acteur entier suit cet os du premier (arme dans la main d'un MAX...)
        let (asset, bone) = match spec.split_once('@') {
            Some((a, b)) => (a, Some(b.to_string())),
            None => (spec.as_str(), None),
        };
        let model = Arc::new(gd.load_model(asset)?);
        for w in &model.warnings {
            eprintln!("{asset} : {w}");
        }
        for t in model.meshes.iter().flat_map(|m| m.render_textures()) {
            if renderer.has_texture(t) {
                continue;
            }
            match gd.load_texture_gpu(t) {
                Ok(img) => renderer.upload_texture(t, &img),
                Err(e) => eprintln!("texture {t} : {e:#}"),
            }
        }
        renderer.upload_model(asset, &model);
        let id = scene.add(asset, model);
        match first {
            None => first = Some(id),
            Some(p) => {
                scene.actor_mut(id).unwrap().attachment = Some(match bone {
                    Some(bone) => Attachment::Bone { parent: p, bone },
                    None => Attachment::BoneMerge { parent: p },
                })
            }
        }
    }
    let root = first.context("aucun asset")?;
    apply_appearance(&gd, &mut renderer, &mut scene, &camo, &decal)?;
    // avec les pas : comme dans l'application, le personnage et ses pieds suivent le relief
    if let (Some(_), Some((relief, s))) = (&steps_arg, &fire_decor) {
        scene.ground = Some(crate::relief::Footing { relief: relief.clone(), ground: s.ground.unwrap_or(0.0), max_slope: 35.0 });
    }
    let scene_ground = scene.ground.clone();
    if let Some(lowered) = hold {
        // (le nom du fichier ne dit pas toujours de quelle sorte d'arme il s'agit)
        crate::loadout::load(&gd, &gd.item_names(crate::loadout::is_weapon_file)?, &gd.index.names_with_ext("adr"));
        let held = crate::loadout::hold(&mut scene, root, &gd.load_network(crate::walk::NETWORK)?, lowered);
        anyhow::ensure!(held, "--hold : aucune arme en main (ARME.adr@R_WEAPON), ou sans tenue connue");
    }
    scene.evaluate(0.0);
    if let Some(secs) = dance {
        let a = scene.actor_mut(root).unwrap();
        let last = crate::dance::bake_horse_dance(a, 0, 30.0, 132.0, secs).context("squelette non humain")?;
        println!("danse écrite jusqu'à l'image {last}");
        scene.evaluate(bake_frame.unwrap_or(0.0));
    }
    if !layers.is_empty() {
        let is_fbx = |n: &str| n.to_ascii_lowercase().ends_with(".fbx");
        let net = match layers.iter().all(|(n, _, _)| is_fbx(n)) {
            true => None,
            false => Some(gd.load_network("ThirdPerson.mrn")?),
        };
        let mut last = 0;
        for (li, (name, additive, part)) in layers.iter().enumerate() {
            let clip = if is_fbx(name) {
                // animation FBX (Mixamo) transférée sur le squelette du personnage
                let anim = forgelight::fbx::FbxAnimation::parse(&std::fs::read(name).with_context(|| format!("lecture de {name}"))?)?;
                let sk = &scene.actor(root).unwrap().model.skeleton;
                crate::retarget::retarget(&anim, sk, name)?
            } else {
                let net = net.as_ref().unwrap();
                let info = net
                    .main_clips()
                    .into_iter()
                    .find(|c| c.name.eq_ignore_ascii_case(name))
                    .or_else(|| net.main_clips().into_iter().find(|c| c.name.to_ascii_lowercase().contains(&name.to_ascii_lowercase())))
                    .cloned()
                    .with_context(|| format!("clip introuvable : {name}"))?;
                crate::clips::DecodedClip::decode(net, &info)?
            };
            println!("couche {li} : {} ({:.2}s, {} images){}", clip.name, clip.duration(), clip.frames.len(), if *additive { " additive" } else { "" });
            let a = scene.actor_mut(root).unwrap();
            let mut root_tr = (li == 0 && !*additive).then_some(a.root_pose);
            let n = if li == 0 { loops } else { 1 };
            let mut end = 0;
            for l in 0..n {
                let opts = crate::clips::BakeOptions {
                    fps: 30.0,
                    speed: 1.0,
                    root_start: root_tr,
                    blend: crate::clips::BlendOptions {
                        mode: if *additive { crate::clips::BlendMode::Additive } else { crate::clips::BlendMode::Replace },
                        weight: 1.0,
                        mask: part.mask(&a.model.skeleton),
                    },
                    fade_in: if l == 0 && li > 0 { fade_in } else { 0 },
                    fade_out: 0,
                    ground: scene_ground.clone(),
                };
                let baked = clip.bake(a, end, &opts);
                end = baked.end;
                root_tr = baked.root;
            }
            last = last.max(end);
        }
        println!("clés écrites jusqu'à l'image {last}");
        for probe in [0.0, 10.0, 20.0, 40.0, last as f32] {
            scene.evaluate(probe);
            let a = scene.actor(root).unwrap();
            let (_, r, t) = a.root_world.to_scale_rotation_translation();
            let (yaw, _, _) = r.to_euler(glam::EulerRot::YXZ);
            println!("  image {probe:>5} : racine ({:.2}, {:.2}, {:.2}) lacet {:.1}°", t.x, t.y, t.z, yaw.to_degrees());
        }
        scene.evaluate(bake_frame.unwrap_or(anim_time * 30.0));
    }
    for p in &poses {
        let (bone, v) = p.split_once('=').context("--pose OS=rx,ry,rz")?;
        let e: Vec<f32> = v.split(',').map(|s| s.parse().unwrap_or(0.0)).collect();
        let a = scene.actor_mut(root).unwrap();
        let b = a.bone_index(bone).with_context(|| format!("os inconnu {bone}"))?;
        let mut t = a.pose[b];
        let q = quat_from_euler_deg(Vec3::new(e[0], e.get(1).copied().unwrap_or(0.0), e.get(2).copied().unwrap_or(0.0)));
        t.rotation = (t.rotation * q).normalize();
        a.key_bone(b, 0, t, Default::default());
    }
    if layers.is_empty() && dance.is_none() {
        scene.evaluate(0.0);
    }

    let place = fire_decor.as_ref().map(|(relief, s)| crate::gunfire::Place {
        zone: s.zone.clone(),
        origin: Vec3::new(s.center[0], s.ground.unwrap_or(0.0), s.center[1]),
        relief: Some(relief.clone()),
    });
    if let Some(a) = &fire_arg {
        place_shot(&mut scene, a, place.as_ref())?;
    }
    if let Some(a) = &throw_arg {
        place_throw(&mut scene, a, place.as_ref())?;
    }
    let arsenal = if scene.gunfire.is_empty() { None } else { Some(load_shots(&gd, &mut renderer, &mut scene)?) };
    let shoot = |renderer: &mut Renderer, scene: &mut Scene, frame: f32| {
        let Some((arsenal, catalog)) = &arsenal else { return };
        let fired = crate::gunfire::fire(scene, arsenal, frame, 30.0, place.as_ref(), catalog);
        if std::env::var_os("PS2_TIRS").is_some() {
            println!("tirs, image {frame} : {} lumière(s), {} trou(s)", fired.lights.len(), fired.marks.len());
            for l in &fired.lights {
                println!("  lumière {:.2} portée {:.1} couleur {:.2}", l.pos, l.range, l.color);
            }
            for m in &fired.marks {
                println!("  trou {} en {:?}", m.def, m.pos);
            }
            let mut files: Vec<_> = fired.effects.iter().map(|(f, a)| format!("{f} ×{}", a.len())).collect();
            files.sort();
            println!("  effets : {}", files.join(", "));
        }
        renderer.set_shots(fired, catalog);
    };
    let flying = |scene: &mut Scene, frame: f32| match &arsenal {
        Some((a, _)) => crate::gunfire::flying(scene, a, frame, 30.0, place.as_ref()),
        None => Vec::new(),
    };

    if let Some((file, n)) = &video {
        // caméra qui suit le personnage, 720p
        let (w, h) = (1280u32, 720u32);
        use crate::video::{Codec, FrameRate, RateMode, Speed, VideoParams};
        let params = VideoParams {
            codec: Codec::H264,
            width: w,
            height: h,
            rate: FrameRate::new(30, 1),
            mode: RateMode::Crf,
            target_bps: 8_000_000,
            max_bps: 12_000_000,
            crf: 20,
            speed: Speed::Medium,
        };
        // le son est entendu d'une caméra fixe : celle de la première image
        let mut track = None;
        if arsenal.is_some() || steps_arg.is_some() {
            scene.evaluate(0.0);
            let (lo, hi) = scene.actor(root).unwrap().bounds_world();
            let (c, y) = ((lo + hi) * 0.5, yaw.to_radians());
            let ear = crate::sound::Ear::of(&ViewParams::new(c + Vec3::new(y.sin(), 0.25, y.cos()) * 3.5, c, 40.0));
            let end = *n as f32 + 1.0;
            let mut voices = match &arsenal {
                Some((a, _)) => crate::gunfire::sounds_between(&mut scene, a, (0.0, end), 30.0, place.as_ref(), |_, _| ear),
                None => Vec::new(),
            };
            if let Some(m) = &steps_arg {
                use crate::footsteps::{sounds_between, Floor, Steps, Trace, VOLUME};
                let water = renderer.water_planes();
                let decor = fire_decor.as_ref().map(|(relief, s)| {
                    let ground = s.ground.unwrap_or(0.0);
                    (crate::relief::Footing { relief: relief.clone(), ground, max_slope: 90.0 }, s.zone.clone())
                });
                let floor = Floor { decor, water: &water, material: if m == "auto" { "" } else { m } };
                let steps = sounds_between(&mut scene, &Steps::load(&gd), &floor, &mut Trace::default(), 0.0, end, 30.0, |_, _| ear);
                voices.extend(steps.into_iter().map(|v| v.scaled(VOLUME)));
            }
            println!("son : {} voix", voices.len());
            track = Some(crate::export::Soundtrack { voices, rate: params.rate });
        }
        let mut enc = crate::export::Exporter::start(crate::export::Job::Video { path: file.into(), params }, track)?;
        let t0 = std::time::Instant::now();
        for f in 0..=*n {
            scene.evaluate(f as f32);
            lighting_for(&mut renderer, &lighting, &sun, &amb, light, f as f32);
            renderer.wakes = crate::wake::build(&scene, f as f32, 30.0, &renderer.water_planes());
            shoot(&mut renderer, &mut scene, f as f32);
            let (lo, hi) = scene.actor(root).unwrap().bounds_world();
            let center = (lo + hi) * 0.5;
            let y = yaw.to_radians();
            let eye = center + Vec3::new(y.sin(), 0.25, y.cos()) * 3.5;
            let view = ViewParams::new(eye, center, 40.0);
            let thrown = flying(&mut scene, f as f32);
            let items: Vec<DrawItem> = scene
                .drawn_actors()
                .map(|a| DrawItem { id: a.id, asset: a.asset.clone(), skin: a.skin_matrices(), root: a.root_world, highlight: false, camo: a.camo.clone(), decal: a.decal.clone(), tread: a.tread_distance(f as f32) + tread, prev_skin: Vec::new() })
                .chain(thrown)
                .collect();
            let mut lines = Lines::default();
            for i in -40..=40 {
                let g = i as f32 * 0.5;
                lines.line(Vec3::new(g, 0.0, -20.0), Vec3::new(g, 0.0, 20.0), [0.3, 0.3, 0.33, 0.6], false);
                lines.line(Vec3::new(-20.0, 0.0, g), Vec3::new(20.0, 0.0, g), [0.3, 0.3, 0.33, 0.6], false);
            }
            renderer.post_settings.focus = focus(&view);
            follow_flora(&mut ground_flora, &mut renderer, eye);
            let img = renderer.render_image(view.view_proj(w as f32 / h as f32), eye, &items, &lines, w, h, ss);
            enc.push_blocking(img)?;
        }
        enc.close_input();
        let path = enc.finish()?;
        println!("vidéo {} : {} images en {:.1}s", path.display(), n + 1, t0.elapsed().as_secs_f32());
        return Ok(());
    }
    // sillage dans l'eau du décor, à l'image rendue
    renderer.wakes = crate::wake::build(&scene, bake_frame.unwrap_or(anim_time * 30.0), 30.0, &renderer.water_planes());
    if arsenal.is_some() {
        let at = bake_frame.unwrap_or(anim_time * 30.0);
        scene.evaluate(at);
        renderer.particle_time = at / 30.0;
        shoot(&mut renderer, &mut scene, at);
    }
    let (lo, hi) = scene.actor(root).unwrap().bounds_world();
    let center = (lo + hi) * 0.5 + Vec3::Y * aim;
    let size = (hi - lo).length().max(0.5);
    let y = yaw.to_radians();
    let eye = eye_arg.unwrap_or(center + Vec3::new(y.sin(), 0.15, y.cos()) * size * 1.3 / zoom.max(0.1));
    let mut view = ViewParams::new(eye, target_arg.unwrap_or(center), fov);
    let (w, h) = size_arg.unwrap_or((900, 1000));
    // flou de mouvement : os au début de la pose (animation à 30 images/s)
    let frame = bake_frame.unwrap_or(anim_time * 30.0);
    if let Some(m) = pov.map(|m| crate::mount::Mount { actor: root, ..m }) {
        let t0 = std::time::Instant::now();
        let rig = crate::mount::rig(&mut scene, &m, frame).context("--pov : ce modèle n'a pas cet emplacement")?;
        view = m.view(&rig, fov);
        println!("caméra embarquée en {:?} : {view:.2?}", t0.elapsed());
    }
    let eye = view.eye;
    let mut thrown = flying(&mut scene, frame);
    let mut prev = if fx.motion_blur > 0.0 && (!layers.is_empty() || dance.is_some() || throw_arg.is_some()) {
        let f0 = frame - 30.0 * crate::post::MOTION_SHUTTER * fx.motion_blur.clamp(0.0, 2.0);
        for g in flying(&mut scene, f0) {
            if let Some(t) = thrown.iter_mut().find(|t| t.id == g.id) {
                t.prev_skin = g.skin;
            }
        }
        scene.skins_at(f0)
    } else {
        Default::default()
    };
    let items: Vec<DrawItem> = scene
        .drawn_actors()
        .map(|a| DrawItem {
            id: a.id,
            asset: a.asset.clone(),
            skin: a.skin_matrices(),
            root: a.root_world,
            highlight: false,
            camo: a.camo.clone(),
            decal: a.decal.clone(),
            tread: a.tread_distance(frame) + tread,
            prev_skin: prev.remove(&a.id).unwrap_or_default(),
        })
        .chain(thrown)
        .collect();
    let mut lines = Lines::default();
    for i in -6..=6 {
        let f = i as f32 * 0.5;
        lines.line(Vec3::new(f, 0.0, -3.0), Vec3::new(f, 0.0, 3.0), [0.3, 0.3, 0.33, 0.6], false);
        lines.line(Vec3::new(-3.0, 0.0, f), Vec3::new(3.0, 0.0, f), [0.3, 0.3, 0.33, 0.6], false);
    }
    renderer.post_settings.focus = focus(&view);
    follow_flora(&mut ground_flora, &mut renderer, eye);
    if prev_eye.is_some() || prev_target.is_some() {
        let pv = ViewParams::new(prev_eye.unwrap_or(view.eye), prev_target.unwrap_or(view.target), fov);
        renderer.post_settings.prev_vp = Some(pv.view_proj(w as f32 / h as f32));
    }
    let t0 = std::time::Instant::now();
    let rgba = renderer.render_image(view.view_proj(w as f32 / h as f32), eye, &items, &lines, w, h, ss);
    println!("rendu {w}×{h} (suréchantillonné {ss}×) en {:.2}s", t0.elapsed().as_secs_f32());
    crate::app::write_png(std::path::Path::new(out), w, h, &rgba)?;
    println!("écrit {out}");
    Ok(())
}

/// Emplacement de `--pov`, avec sa stabilisation (0 à 1).
fn pov_arg(arg: &str) -> Result<crate::mount::Mount> {
    use crate::mount::{Mount, Place};
    let (name, steady) = arg.split_once(',').unwrap_or((arg, "0"));
    let place = match name {
        "yeux" => Place::Eyes,
        "casque" => Place::Helmet,
        "epaule-d" => Place::ShoulderRight,
        "epaule-g" => Place::ShoulderLeft,
        "torse" => Place::Chest,
        _ => anyhow::bail!("--pov : emplacement inconnu « {name} »"),
    };
    Ok(Mount { place, steady: steady.parse()?, ..Default::default() })
}

/// Préréglage de soleil par son nom (ou son début).
fn preset_index(name: &str) -> Result<usize> {
    preset_by_name(name.trim()).with_context(|| {
        let names: Vec<_> = SUN_PRESETS.iter().map(|p| p.0).collect();
        format!("préréglage de soleil « {name} » inconnu ({})", names.join(", "))
    })
}

/// Soleil et ambiance d'une image : clés s'il y en a, sinon réglages fixes.
fn lighting_for(renderer: &mut Renderer, lighting: &Lighting, sun: &SunTrack, amb: &AmbTrack, light: Option<Vec3>, frame: f32) {
    let l = lighting.with_sun(sun.sample(frame).unwrap_or_else(|| lighting.sun_state()));
    // --light (direction brute) l'emporte sur l'azimut et la hauteur du soleil
    renderer.light_dir = light.unwrap_or_else(|| l.light_dir());
    renderer.sun_color = l.sun_radiance();
    let a = amb.sample(frame).unwrap_or_else(|| lighting.amb_state());
    renderer.env_rotation_deg = a.rotation;
    renderer.env_intensity = a.intensity;
    renderer.clear_color = a.background.map(|c| c as f64);
    // particules d'ambiance : temps de la timeline à 30 images/s
    renderer.particle_time = frame / 30.0;
}

/// « 1,2,3 » → n nombres
/// Ce que touche, le long du rayon (o, d), un tir ou un lancer vers `target` : le point, la normale et
/// la matière. Sans décor : le sol du studio si le point y est, sinon une surface face au tireur.
fn aimed(o: Vec3, d: Vec3, target: Vec3, place: Option<&crate::gunfire::Place>) -> Result<(Vec3, Vec3, String)> {
    let Some(place) = place else {
        return Ok((target, if target.y.abs() < 0.01 { Vec3::Y } else { -d }, "METAL".into()));
    };
    let hit = place.floor().and_then(|f| f.ray_surface(o, d, 3000.0)).context("aucune surface touchée")?;
    Ok((hit.point, hit.normal, crate::gunfire::surface_material(&hit, &place.zone)))
}

/// Tir de `--fire` : la première arme de la scène vise le point donné, à l'image 0.
fn place_shot(scene: &mut Scene, arg: &str, place: Option<&crate::gunfire::Place>) -> Result<()> {
    use crate::gunfire::{Burst, Weapon};
    let part: Vec<&str> = arg.split(',').map(str::trim).collect();
    anyhow::ensure!(part.len() >= 3, "--fire X,Y,Z[,COUPS[,MATIÈRE]]");
    let v = floats(&part[..3].join(","), 3)?;
    let (weapon, w) =
        scene.actors.iter().find_map(|a| Some((a.id, Weapon::of(&a.asset)?))).context("--fire : aucune arme à feu dans la scène")?;
    let target = Vec3::new(v[0], v[1], v[2]);
    let from = scene.world_at(weapon, 0.0).context("arme")?.w_axis.truncate();
    let (target, normal, material) = aimed(from, (target - from).normalize_or(Vec3::Z), target, place).context("--fire")?;
    scene.gunfire.push(Burst {
        id: 1,
        weapon,
        frame: 0,
        shots: part.get(3).map_or(Ok(w.shots), |n| n.parse())?,
        rate: w.rate,
        target: target.to_array(),
        normal: Some(normal.to_array()),
        material: part.get(4).map_or(material, |m| m.to_string()),
        spread: w.spread,
        speed: w.speed,
        tracer: true,
        recoil: 1.0,
        seed: 1,
        throw: None,
    });
    Ok(())
}

/// Lancer de `--throw` : le premier soldat de la scène, à l'image 0, vers la surface à la verticale du
/// point donné.
fn place_throw(scene: &mut Scene, arg: &str, place: Option<&crate::gunfire::Place>) -> Result<()> {
    use crate::grenade::{standard, Throw};
    let part: Vec<&str> = arg.split(',').map(str::trim).collect();
    anyhow::ensure!(part.len() >= 3, "--throw X,Y,Z[,GRENADE[,CLOCHE]]");
    let v = floats(&part[..3].join(","), 3)?;
    let who = scene.actors.iter().find(|a| a.is_soldier()).context("--throw : aucun soldat dans la scène")?;
    let faction = crate::skins::soldier_kind(&who.asset).map_or("", |k| k.0);
    let mut throw = Throw::new(part.get(3).filter(|g| !g.is_empty()).unwrap_or(&standard(faction).as_str()));
    if let Some(l) = part.get(4) {
        throw.loft = l.parse().context("--throw : CLOCHE en degrés")?;
    }
    let who = who.id;
    let target = Vec3::new(v[0], v[1], v[2]);
    let (target, normal, material) = aimed(target + Vec3::Y, Vec3::NEG_Y, target, place).context("--throw")?;
    scene.gunfire.push(crate::gunfire::Burst {
        id: 2,
        weapon: who,
        frame: 0,
        shots: 1,
        rate: 60.0,
        target: target.to_array(),
        normal: Some(normal.to_array()),
        material,
        spread: 0.0,
        speed: 0.0,
        tracer: false,
        recoil: 1.0,
        seed: 1,
        throw: Some(throw),
    });
    Ok(())
}

/// Lit les effets, les gestes et les trous de balles des tirs placés dans la scène.
fn load_shots(gd: &GameData, renderer: &mut Renderer, scene: &mut Scene) -> Result<(crate::gunfire::Arsenal, crate::impacts::Catalog)> {
    use crate::gunfire::{needs, Arsenal, Kicks, Weapon};
    let mut arsenal = Arsenal::load(gd, needs(scene));
    for mut b in std::mem::take(&mut scene.gunfire) {
        let asset = scene.actor(b.weapon).map(|a| a.asset.clone()).unwrap_or_default();
        let target = Vec3::from(b.target);
        if let Some(t) = &b.throw {
            println!("lancer : {} vers {target:.2} ({}), {t:?}", scene.grenade_thrown(&b).unwrap_or_default(), b.material);
        } else if let Some(w) = Weapon::of(&asset) {
            b.rate = arsenal.rate(&asset, &w);
            println!("tir : {asset} vers {target:.2} (normale {:.2?}, {}), {} coup(s), {} coups/min, {} m/s", b.normal, b.material, b.shots, b.rate, b.speed);
        }
        scene.gunfire.push(b);
    }
    arsenal.upload(renderer);
    scene.kicks = Some(Kicks::new(&gd.load_network(crate::walk::NETWORK)?, 30.0));
    let catalog = crate::impacts::Catalog::load(gd);
    if let Some(sheet) = crate::impacts::load_sheet(gd, &catalog) {
        renderer.set_impact_sheet([&sheet[0], &sheet[1], &sheet[2]]);
    }
    Ok((arsenal, catalog))
}

/// Impacts de `--impact` posés sur le décor chargé.
fn place_impacts(gd: &GameData, renderer: &mut Renderer, data: &crate::decor::DecorData, args: &[String]) -> Result<()> {
    use crate::impacts::{Catalog, Impact};
    let catalog = Catalog::load(gd);
    anyhow::ensure!(!catalog.defs.is_empty(), "--impact : table des impacts absente de ce jeu");
    let sheet = crate::impacts::load_sheet(gd, &catalog).context("--impact : planche DecalSheet illisible")?;
    renderer.set_impact_sheet([&sheet[0], &sheet[1], &sheet[2]]);
    let s = &data.settings;
    let ground = s.ground.unwrap_or(0.0);
    let relief = data.relief.clone().context("--impact : décor sans relief")?;
    let footing = crate::relief::Footing { relief, ground, max_slope: 90.0 };
    let origin = Vec3::new(s.center[0], ground, s.center[1]);
    let table = crate::fx::definitions(gd);
    let mut list = Vec::new();
    for (k, a) in args.iter().enumerate() {
        let (name, nums) = a.split_once(':').context("--impact NOM:X,Z")?;
        let n = nums.split(',').count();
        let v = floats(nums, if n == 2 { 2 } else { 6 })?;
        let (o, d) = match v[..] {
            [x, z] => (Vec3::new(x, 1000.0, z), -Vec3::Y),
            [x, y, z, dx, dy, dz] => (Vec3::new(x, y, z), Vec3::new(dx, dy, dz).normalize_or(-Vec3::Y)),
            _ => unreachable!(),
        };
        let hit = footing.ray_surface(o, d, 3000.0).with_context(|| format!("--impact {a} : aucune surface touchée"))?;
        let material = crate::gunfire::surface_material(&hit, &s.zone);
        println!("surface {} : {:?} → {material}", hit.object.as_deref().unwrap_or("terrain"), hit.material);
        // `auto` : le trou de balle du jeu pour la matière touchée
        let name = if name.eq_ignore_ascii_case("auto") {
            let hole = table.impact(crate::impacts::Cause::Bullet.row(), &material).decals.first().cloned();
            hole.with_context(|| format!("--impact {a} : le jeu ne laisse pas d'impact sur {material}"))?
        } else {
            name.to_string()
        };
        let def = catalog.get(&name).with_context(|| format!("--impact : décalcomanie inconnue « {name} »"))?;
        let (p, normal) = (hit.point, hit.normal);
        println!("impact {} ({}) en {p:.2}, normale {normal:.2}", def.name, crate::impacts::label(def));
        list.push(Impact::new(def, &s.zone, p + origin, normal, d, k as u64 + 1));
    }
    renderer.impacts = crate::impacts::drawn(&list, &s.zone, &catalog);
    Ok(())
}

fn floats(s: &str, n: usize) -> Result<Vec<f32>> {
    let v: Vec<f32> = s.split(',').map(|x| x.trim().parse()).collect::<Result<_, _>>()?;
    anyhow::ensure!(v.len() == n, "{n} nombres séparés par des virgules attendus : « {s} »");
    Ok(v)
}

/// Donne le même camouflage et la même décalcomanie à tous les acteurs, et charge les textures
/// choisies si besoin.
fn apply_appearance(gd: &GameData, renderer: &mut Renderer, scene: &mut Scene, camo: &Camo, decal: &Decal) -> Result<()> {
    for choice in [&camo.choice, &decal.choice] {
        if let TextureChoice::Texture(t) = choice {
            if !renderer.has_texture(t) {
                renderer.upload_texture(t, &gd.load_texture_gpu(t).with_context(|| format!("texture {t}"))?);
            }
        }
    }
    for a in &mut scene.actors {
        a.camo = camo.clone();
        a.decal = decal.clone();
    }
    Ok(())
}
