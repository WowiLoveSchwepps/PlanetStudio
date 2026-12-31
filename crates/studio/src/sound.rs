//! Sons du jeu : ce que joue un événement sonore (`WPN_Carbine_NC_Mid_100ms`…), entendu depuis la
//! caméra, et le mélange de toutes les voix.
//!
//! Les événements sont dans une des tables `<Definitions>` des archives `data_x64_*` (voir
//! [`crate::fx::defs`]). Chacun a une version pour le tireur (`SubDef_FirstPerson`) et une pour les
//! autres (`SubDef_Default`), la seule lue : la caméra regarde de l'extérieur. Une version cite des
//! fichiers `.fsb` ou d'autres événements, avec une façon de les jouer (`playListType`) : un au
//! hasard, tous ensemble, le premier de près et le second de loin, ou le coup puis la fin de
//! rafale. S'y ajoutent volume, hauteur et leurs écarts au hasard, retard, et `rolloffScale` :
//! compris ici comme la distance (m) en deçà de laquelle le son est à plein volume. Les débris et
//! l'écho des explosions ne viennent pas d'un point : ils ont leurs haut-parleurs
//! (`speakerAssignments`), ramenés ici à deux.
//!
//! `propogationScale` (0 pour les tirs en rafale, 50 pour les snipers, absent des explosions) est
//! peut-être le retard du son avec la distance : non appliqué, le son reste calé sur l'image.
//!
//! Les tirages au hasard dépendent d'une graine : la vue et deux exports jouent les mêmes sons. La
//! lecture ([`crate::player`]) et les exports ([`mix`]) passent par les mêmes [`Playing`].

use crate::camera::ViewParams;
use forgelight::fsb::Sound;
use glam::Vec3;
use roxmltree::Node;
use std::collections::HashMap;
use std::sync::Arc;

/// Fréquence du son des exports (Hz).
pub const RATE: u32 = 48_000;
/// Marge laissée aux sons qui se superposent (les fichiers du jeu sont au maximum).
const MASTER: f32 = 0.7;
/// Au-delà, le mélange est écrasé en douceur au lieu de saturer.
const KNEE: f32 = 0.7;
/// Écart entre les oreilles : à 1, un son sur le côté ne s'entendrait que d'une.
const WIDTH: f32 = 0.8;
/// Événements imbriqués suivis au plus.
const DEPTH: u32 = 6;

/// Façon de jouer les éléments d'un événement.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Play {
    /// un au hasard, selon les poids
    Pick,
    /// tous ensemble
    Together,
    /// le premier en deçà de la première distance (m), le dernier au-delà de la seconde
    Crossfade(f32, f32),
    /// tir en rafale : le coup, puis la fin de la rafale
    Burst,
}

#[derive(Clone, Debug)]
struct Event {
    play: Play,
    files: Vec<(String, f32)>,
    children: Vec<u32>,
    /// dB, et baisse au hasard jusqu'à `quieter` dB
    volume: f32,
    quieter: f32,
    /// centièmes de demi-ton, et écart au hasard
    pitch: f32,
    pitch_range: f32,
    rolloff: f32,
    /// secondes
    delay: f32,
    attack: f32,
    /// chances de jouer (0 à 1)
    odds: f32,
    /// haut-parleurs imposés, un bit chacun (0 : le son vient de son point) : voir [`sides`]
    speakers: u32,
}

/// Part de chaque côté pour des haut-parleurs imposés : avant gauche 1 et droit 2, arrière gauche 4
/// et droit 8 (plus faibles), centre 16 et graves 32 (des deux côtés).
fn sides(speakers: u32) -> [f32; 2] {
    let level = if speakers & !12 == 0 { std::f32::consts::FRAC_1_SQRT_2 } else { 1.0 };
    let on = |mask: u32| if speakers & mask != 0 { level } else { 0.0 };
    match [on(1 | 4 | 16 | 32), on(2 | 8 | 16 | 32)] {
        // des deux côtés : même puissance que d'un seul
        [l, r] if l > 0.0 && r > 0.0 => [l * std::f32::consts::FRAC_1_SQRT_2, r * std::f32::consts::FRAC_1_SQRT_2],
        one => one,
    }
}

/// Événements sonores du jeu.
#[derive(Default)]
pub struct Events {
    by_id: HashMap<u32, Event>,
    /// nom (minuscules) → numéro
    names: HashMap<String, u32>,
}

impl Events {
    /// La table des événements sonores ? (`first` : sa première définition)
    pub fn is_table(first: Node) -> bool {
        first.children().any(|c| c.has_tag_name("SubDef_Default"))
    }

    pub fn add_table(&mut self, root: Node) {
        for n in root.children().filter(|n| n.has_tag_name("EffectDefinition")) {
            let id = |n: Node| n.attribute("id").and_then(|v| v.trim().parse::<u32>().ok());
            let (Some(i), Some(name)) = (id(n), n.attribute("name")) else { continue };
            let Some(d) = n.children().find(|c| c.has_tag_name("SubDef_Default")) else { continue };
            let num = |a: &str, default: f32| d.attribute(a).and_then(|v| v.trim().parse().ok()).unwrap_or(default);
            let play = match d.attribute("playListType") {
                Some("4") => Play::Together,
                Some("5") => Play::Crossfade(num("crossfadeDistanceMin", 0.0), num("crossfadeDistanceMax", 0.0)),
                Some("7") => Play::Burst,
                _ => Play::Pick,
            };
            let files = d
                .children()
                .filter(|c| c.has_tag_name("SoundDefinition"))
                .filter_map(|c| {
                    let w = c.attribute("weight").and_then(|v| v.trim().parse().ok()).unwrap_or(1.0f32);
                    Some((c.attribute("fileName")?.to_ascii_lowercase(), w.max(0.0)))
                })
                .collect();
            let children = d.children().filter(|c| c.has_tag_name("EffectDefinitionChild")).filter_map(id).collect();
            let e = Event {
                play,
                files,
                children,
                volume: num("volume_dB", 0.0),
                quieter: num("volumeVariance", 0.0).max(0.0),
                pitch: num("pitchCents", 0.0),
                pitch_range: num("pitchCentsOffset", 0.0),
                rolloff: num("rolloffScale", 1.0).max(0.01),
                delay: num("preDelay", 0.0).max(0.0) / 1000.0,
                attack: num("attackTime", 0.0).max(0.0) / 1000.0,
                odds: num("oddsOfPlaying", 100.0) / 100.0,
                speakers: num("speakerAssignments", 0.0) as u32,
            };
            self.by_id.insert(i, e);
            self.names.insert(name.to_ascii_lowercase(), i);
        }
    }

    pub fn find(&self, name: &str) -> Option<u32> {
        self.names.get(&name.to_ascii_lowercase()).copied()
    }

    /// Nom d'un événement (minuscules).
    #[cfg(test)]
    pub fn name(&self, id: u32) -> Option<&str> {
        self.names.iter().find(|(_, i)| **i == id).map(|(n, _)| n.as_str())
    }

    pub fn names(&self) -> impl Iterator<Item = (&str, u32)> {
        self.names.iter().map(|(n, i)| (n.as_str(), *i))
    }

    /// Le coup et la fin de rafale d'un événement de tir en rafale ; sinon l'événement lui-même.
    pub fn shot_and_tail(&self, id: u32) -> (u32, Option<u32>) {
        match self.by_id.get(&id) {
            Some(e) if e.play == Play::Burst && e.children.len() >= 2 => (e.children[0], Some(e.children[1])),
            _ => (id, None),
        }
    }

    /// Fichiers que peut jouer un événement.
    pub fn files(&self, id: u32) -> Vec<&str> {
        let mut out = Vec::new();
        self.collect(id, DEPTH, &mut out);
        out
    }

    /// Bruit continu : le jeu le reprend tant que dure ce qui le joue (`…_lp`).
    pub fn is_loop(&self, id: u32) -> bool {
        self.names.iter().any(|(n, i)| *i == id && (n.ends_with("_lp") || n.ends_with("_loop")))
    }

    /// Durée (s) du plus long son d'un événement.
    pub fn lasts(&self, clips: &Clips, id: u32) -> f32 {
        self.files(id).iter().filter_map(|f| clips.get(*f)).map(|c| c.data.len() as f32 / c.rate.max(1) as f32).fold(0.0, f32::max)
    }

    fn collect<'a>(&'a self, id: u32, depth: u32, out: &mut Vec<&'a str>) {
        let Some(e) = self.by_id.get(&id).filter(|_| depth > 0) else { return };
        out.extend(e.files.iter().map(|f| f.0.as_str()));
        for c in &e.children {
            self.collect(*c, depth - 1, out);
        }
    }

    /// Ajoute les voix d'un événement joué en `pos` à l'instant `at` (s), entendu par `ear`.
    pub fn play(&self, clips: &Clips, id: u32, at: f64, pos: Vec3, ear: &Ear, seed: u64, out: &mut Vec<Voice>) {
        let mut dice = Dice(seed);
        let heard = Heard { clips, pos, ear, distance: pos.distance(ear.eye) };
        self.play_in(id, &heard, at, 0.0, 1.0, DEPTH, &mut dice, out);
    }

    #[allow(clippy::too_many_arguments)]
    fn play_in(&self, id: u32, h: &Heard, at: f64, db: f32, gain: f32, depth: u32, dice: &mut Dice, out: &mut Vec<Voice>) {
        let Some(e) = self.by_id.get(&id).filter(|_| depth > 0) else { return };
        // tirages toujours faits, dans le même ordre : la distance n'en change pas la suite
        let (odds, choice, quieter, bend) = (dice.roll(), dice.roll(), dice.roll(), dice.roll());
        if odds >= e.odds {
            return;
        }
        let db = db + e.volume - e.quieter * quieter;
        let at = at + e.delay as f64;
        if !e.files.is_empty() {
            let total: f32 = e.files.iter().map(|f| f.1).sum();
            let mut left = choice * total;
            let file = e.files.iter().find(|f| {
                left -= f.1;
                left < 0.0
            });
            let Some(clip) = h.clips.get(&file.unwrap_or(&e.files[0]).0) else { return };
            let level = gain * 10f32.powf(db / 20.0) * (e.rolloff / h.distance.max(0.01)).min(1.0);
            let [l, r] = if e.speakers == 0 { h.ear.pan(h.pos) } else { sides(e.speakers) };
            let speed = 2f32.powf((e.pitch + e.pitch_range * bend) / 1200.0);
            let mut voice = |clip: &Arc<Clip>, gain| out.push(Voice { clip: clip.clone(), at, gain, speed, attack: e.attack });
            match &clip.sides {
                // un son stéréo garde sa largeur s'il n'est pas placé dans l'espace
                Some([left, right]) if e.speakers != 0 && l > 0.0 && r > 0.0 => {
                    voice(left, [level * l, 0.0]);
                    voice(right, [0.0, level * r]);
                }
                _ => voice(clip, [level * l, level * r]),
            }
            return;
        }
        let n = e.children.len();
        for (i, &c) in e.children.iter().enumerate() {
            let g = match e.play {
                Play::Together | Play::Burst => 1.0,
                Play::Pick => (i == ((choice * n as f32) as usize).min(n - 1)) as u32 as f32,
                Play::Crossfade(near, far) if n > 1 => {
                    let t = ((h.distance - near) / (far - near).max(1e-3)).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
                    if i == 0 {
                        t.cos()
                    } else if i == n - 1 {
                        t.sin()
                    } else {
                        0.0
                    }
                }
                Play::Crossfade(..) => 1.0,
            };
            // un élément muet garde ses tirages pour lui
            let mut own = Dice(dice.next());
            if g > 1e-3 {
                self.play_in(c, h, at, db, gain * g, depth - 1, &mut own, out);
            }
        }
    }
}

struct Heard<'a> {
    clips: &'a Clips,
    pos: Vec3,
    ear: &'a Ear,
    distance: f32,
}

/// Tirages au hasard reproductibles (SplitMix64).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// De 0 (compris) à 1 (exclu).
    fn roll(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// D'où l'on écoute : la caméra.
#[derive(Clone, Copy, Debug)]
pub struct Ear {
    pub eye: Vec3,
    right: Vec3,
}

impl Ear {
    pub fn of(v: &ViewParams) -> Ear {
        Ear { eye: v.eye, right: v.axes().0 }
    }

    /// Part de chaque oreille (gauche, droite), à puissance constante.
    fn pan(&self, pos: Vec3) -> [f32; 2] {
        let d = pos - self.eye;
        // tout près, le son est des deux côtés
        let side = self.right.dot(d) / d.length().max(1.0) * WIDTH;
        let a = (side + 1.0) * std::f32::consts::FRAC_PI_4;
        [a.cos(), a.sin()]
    }
}

/// Son en mémoire, ramené à un canal (pour être placé dans l'espace).
pub struct Clip {
    pub rate: u32,
    pub data: Vec<f32>,
    /// canaux gauche et droit d'un son stéréo
    sides: Option<[Arc<Clip>; 2]>,
}

impl From<Sound> for Clip {
    fn from(s: Sound) -> Self {
        let k = 1.0 / (32768.0 * s.channels as f32);
        let data = s.samples.chunks_exact(s.channels).map(|f| f.iter().map(|v| *v as f32).sum::<f32>() * k).collect();
        let side = |c: usize| {
            let data = s.samples.iter().skip(c).step_by(2).map(|v| *v as f32 / 32768.0).collect();
            Arc::new(Clip { rate: s.rate, data, sides: None })
        };
        Clip { rate: s.rate, data, sides: (s.channels == 2).then(|| [side(0), side(1)]) }
    }
}

/// Fichier (minuscules) → son.
pub type Clips = HashMap<String, Arc<Clip>>;

/// Un son à jouer.
#[derive(Clone)]
pub struct Voice {
    clip: Arc<Clip>,
    /// instant du départ (s)
    pub at: f64,
    gain: [f32; 2],
    speed: f32,
    /// montée du volume (s)
    attack: f32,
}

impl Voice {
    /// Le même son, plus ou moins fort.
    pub fn scaled(mut self, by: f32) -> Voice {
        self.gain = self.gain.map(|g| g * by);
        self
    }
}

#[cfg(test)]
impl std::fmt::Debug for Voice {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:p} {} {:?} {} {}", self.clip, self.at, self.gain, self.speed, self.attack)
    }
}

#[cfg(test)]
impl Voice {
    /// Un son constant, des deux côtés, dès l'instant 0.
    pub fn steady(value: f32, len: usize) -> Voice {
        Voice::raw(vec![value; len], 0.0, [1.0; 2])
    }
    pub fn raw(data: Vec<f32>, at: f64, gain: [f32; 2]) -> Voice {
        Voice { clip: Arc::new(Clip { rate: RATE, data, sides: None }), at, gain, speed: 1.0, attack: 0.0 }
    }
}

/// Voix en cours de lecture.
pub struct Playing {
    voice: Voice,
    /// place dans le son (échantillons du son) ; négative : pas encore commencé
    pos: f64,
}

impl Playing {
    /// `now` : instant (s) du premier échantillon qui sera demandé.
    pub fn new(voice: Voice, now: f64) -> Playing {
        let pos = (now - voice.at) * voice.clip.rate as f64 * voice.speed as f64;
        Playing { voice, pos }
    }

    /// Ajoute la suite du son à `out` (à `rate` Hz) ; faux quand il est fini.
    pub fn add_to(&mut self, out: &mut [[f32; 2]], rate: u32) -> bool {
        let data = &self.voice.clip.data;
        let step = self.voice.clip.rate as f64 * self.voice.speed as f64 / rate as f64;
        let end = data.len() as f64;
        let skip = if self.pos < 0.0 { (-self.pos / step).ceil() as usize } else { 0 };
        if skip >= out.len() {
            self.pos += step * out.len() as f64;
            return true;
        }
        self.pos += step * skip as f64;
        let rise = (self.voice.attack * self.voice.clip.rate as f32 * self.voice.speed).max(1e-3);
        let at = |i: isize| usize::try_from(i).ok().and_then(|i| data.get(i)).copied().unwrap_or(0.0);
        for o in &mut out[skip..] {
            if self.pos >= end {
                return false;
            }
            // interpolation cubique (Hermite)
            let i = self.pos as isize;
            let t = (self.pos - i as f64) as f32;
            let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            let v = b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
            let v = v * (self.pos as f32 / rise).min(1.0);
            o[0] += v * self.voice.gain[0];
            o[1] += v * self.voice.gain[1];
            self.pos += step;
        }
        self.pos < end
    }
}

/// Volume général, puis écrasement en douceur des crêtes : jamais au-delà de ±1.
pub fn finish(out: &mut [[f32; 2]], volume: f32) {
    for v in out.iter_mut().flatten() {
        let x = *v * MASTER * volume;
        let a = x.abs();
        *v = if a <= KNEE { x } else { (KNEE + (1.0 - KNEE) * ((a - KNEE) / (1.0 - KNEE)).tanh()).copysign(x) };
    }
}

/// Mélange les voix de l'instant 0 à `secs`, en stéréo 16 bits à [`RATE`] Hz.
pub fn mix(voices: Vec<Voice>, secs: f64) -> Sound {
    let mut out = vec![[0.0f32; 2]; (secs * RATE as f64).round().max(0.0) as usize];
    for v in voices {
        // chaque voix n'écrit que sur sa durée
        let from = ((v.at * RATE as f64).floor().max(0.0) as usize).min(out.len());
        Playing::new(v, from as f64 / RATE as f64).add_to(&mut out[from..], RATE);
    }
    finish(&mut out, 1.0);
    let samples = out.iter().flatten().map(|v| (v * 32767.0).round() as i16).collect();
    Sound { rate: RATE, channels: 2, samples }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = r#"<Definitions>
        <EffectDefinition name="Burst" id="1"><SubDef_Default playListType="7" interval="100">
            <EffectDefinitionChild id="2" name="Shoot"/><EffectDefinitionChild id="5" name="End"/></SubDef_Default></EffectDefinition>
        <EffectDefinition name="Shoot" id="2"><SubDef_Default playListType="5" crossfadeDistanceMin="100" crossfadeDistanceMax="200">
            <EffectDefinitionChild id="3" name="close"/><EffectDefinitionChild id="4" name="dist"/></SubDef_Default></EffectDefinition>
        <EffectDefinition name="close" id="3"><SubDef_Default playListType="2" rolloffScale="10" volumeVariance="3">
            <SoundDefinition fileName="A1.fsb" weight="1"/><SoundDefinition fileName="A2.fsb" weight="1"/></SubDef_Default></EffectDefinition>
        <EffectDefinition name="dist" id="4"><SubDef_Default playListType="2" rolloffScale="30" preDelay="50">
            <SoundDefinition fileName="B.fsb" weight="1"/></SubDef_Default></EffectDefinition>
        <EffectDefinition name="End" id="5"><SubDef_Default playListType="2"><SoundDefinition fileName="C.fsb" weight="1"/></SubDef_Default></EffectDefinition>
    </Definitions>"#;

    fn events() -> (Events, Clips) {
        let doc = roxmltree::Document::parse(TABLE).unwrap();
        let mut e = Events::default();
        assert!(Events::is_table(doc.root_element().children().find(|n| n.is_element()).unwrap()));
        e.add_table(doc.root_element());
        let clip = |v: f32| Arc::new(Clip { rate: RATE, data: vec![v; 480], sides: None });
        let clips = [("a1.fsb", 0.1), ("a2.fsb", 0.2), ("b.fsb", 0.3), ("c.fsb", 0.4)].map(|(n, v)| (n.to_string(), clip(v)));
        (e, clips.into_iter().collect())
    }

    fn ear() -> Ear {
        Ear::of(&ViewParams::new(Vec3::ZERO, Vec3::NEG_Z, 50.0))
    }

    fn heard(distance: f32, seed: u64) -> Vec<Voice> {
        let (e, clips) = events();
        let mut v = Vec::new();
        e.play(&clips, 2, 1.0, Vec3::NEG_Z * distance, &ear(), seed, &mut v);
        v
    }

    #[test]
    fn burst_has_a_shot_and_a_tail() {
        let (e, _) = events();
        assert_eq!(e.shot_and_tail(e.find("BURST").unwrap()), (2, Some(5)));
        assert_eq!(e.shot_and_tail(3), (3, None));
        assert_eq!(e.files(1), ["a1.fsb", "a2.fsb", "b.fsb", "c.fsb"]);
    }

    #[test]
    fn distance_picks_the_sound_and_its_level() {
        let near = heard(5.0, 1);
        assert_eq!(near.len(), 1);
        assert_eq!(near[0].at, 1.0);
        // plein volume en deçà de 10 m (à 3 dB près au hasard), puis moitié moins à 20 m
        let full = near[0].gain[0] / std::f32::consts::FRAC_1_SQRT_2;
        assert!((0.707..=1.0).contains(&full), "{full}");
        let far = heard(20.0, 1);
        assert!((near[0].gain[0] / far[0].gain[0] - 2.0).abs() < 1e-3);
        // au milieu du fondu : les deux ; au-delà : le lointain seul, avec son retard
        assert_eq!(heard(150.0, 1).len(), 2);
        let dist = heard(300.0, 1);
        assert_eq!(dist.len(), 1);
        assert!((dist[0].at - 1.05).abs() < 1e-6);
    }

    #[test]
    fn same_seed_same_sound() {
        let pick = |seed| heard(5.0, seed)[0].clip.data[0];
        assert_eq!(heard(5.0, 7)[0].gain, heard(5.0, 7)[0].gain);
        let picks: Vec<f32> = (0..32).map(pick).collect();
        assert!(picks.contains(&0.1) && picks.contains(&0.2));
    }

    #[test]
    fn a_sound_on_the_right_is_louder_there() {
        let [l, r] = ear().pan(Vec3::new(10.0, 0.0, 0.0));
        assert!(r > 2.0 * l && l > 0.0, "{l} {r}");
        let [l, r] = ear().pan(Vec3::new(0.0, 0.0, -10.0));
        assert!((l - r).abs() < 1e-6);
    }

    /// Débris d'un seul côté, écho stéréo devant l'auditeur : où que soit l'explosion.
    #[test]
    fn imposed_speakers_ignore_the_direction() {
        let table = r#"<Definitions>
            <EffectDefinition name="Explo" id="1"><SubDef_Default playListType="4">
                <EffectDefinitionChild id="2"/><EffectDefinitionChild id="3"/><EffectDefinitionChild id="4"/></SubDef_Default></EffectDefinition>
            <EffectDefinition name="debris_ls" id="2"><SubDef_Default playListType="2" speakerAssignments="4" rolloffScale="10">
                <SoundDefinition fileName="mono.fsb"/></SubDef_Default></EffectDefinition>
            <EffectDefinition name="echo" id="3"><SubDef_Default playListType="2" speakerAssignments="3" rolloffScale="10">
                <SoundDefinition fileName="stereo.fsb"/></SubDef_Default></EffectDefinition>
            <EffectDefinition name="off" id="4"><SubDef_Default playListType="2" oddsOfPlaying="0">
                <SoundDefinition fileName="mono.fsb"/></SubDef_Default></EffectDefinition>
        </Definitions>"#;
        let mut e = Events::default();
        e.add_table(roxmltree::Document::parse(table).unwrap().root_element());
        let clip = |channels, samples| Arc::new(Clip::from(Sound { rate: RATE, channels, samples }));
        let clips: Clips = [("mono.fsb", clip(1, vec![16384; 4])), ("stereo.fsb", clip(2, vec![16384, 0, 16384, 0]))]
            .map(|(n, c)| (n.to_string(), c))
            .into();
        let mut v = Vec::new();
        e.play(&clips, 1, 0.0, Vec3::X * 20.0, &ear(), 1, &mut v);
        let half = 0.5 * std::f32::consts::FRAC_1_SQRT_2;
        let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5;
        assert_eq!(v.len(), 3);
        assert!(near(v[0].gain, [half, 0.0]), "{:?}", v[0].gain);
        assert!(near(v[1].gain, [half, 0.0]) && near(v[2].gain, [0.0, half]));
        assert_eq!((v[1].clip.data[0], v[2].clip.data[0]), (0.5, 0.0));
    }

    #[test]
    fn mix_is_placed_in_time() {
        let clip = Arc::new(Clip { rate: 24_000, data: vec![0.5; 240], sides: None });
        let v = |at| Voice { clip: clip.clone(), at, gain: [1.0, 0.0], speed: 1.0, attack: 0.0 };
        // 10 ms de son à partir de 20 ms, et un son commencé 5 ms avant l'instant 0
        let pcm = mix(vec![v(0.02), v(-0.005)], 0.05);
        assert_eq!((pcm.rate, pcm.channels, pcm.samples.len()), (RATE, 2, 2400 * 2));
        let on = |ms: f64| pcm.samples[(ms * 48.0) as usize * 2] > 6000;
        assert!(on(2.0) && !on(6.0) && !on(19.0) && on(22.0) && on(28.0) && !on(31.0));
        assert!(pcm.samples.iter().skip(1).step_by(2).all(|v| *v == 0));
    }

    #[test]
    fn loud_mixes_do_not_clip() {
        let mut out = [[0.5, -0.5], [40.0, -40.0]];
        finish(&mut out, 1.0);
        assert_eq!(out[0], [0.35, -0.35]);
        assert!(out[1][0] <= 1.0 && out[1][0] > 0.99 && out[1][1] == -out[1][0]);
    }
}
