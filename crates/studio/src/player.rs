//! Lecture du son dans la vue : une sortie audio, et les voix que l'application programme un peu
//! d'avance sur la tête de lecture.
//!
//! La vue avance par à-coups (une image d'écran à la fois) : placer chaque coup d'après l'instant
//! du dernier affichage ferait boiter une rafale. Les voix sont donc placées sur l'horloge de la
//! sortie audio, calée une fois sur la timeline ([`Player::tick`]) et recalée seulement si les deux
//! s'écartent.

use crate::sound::{finish, Playing, Voice};
use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// Avance (s) des voix programmées sur la tête de lecture.
pub const AHEAD: f64 = 0.25;
/// Écart (s) entre la timeline et le son à partir duquel on les recale.
const SLIP: f64 = 0.06;
/// Extinction (s) des sons coupés : sans elle, un claquement.
const FADE: f32 = 0.02;

enum Order {
    /// une voix, et l'échantillon de la sortie où elle commence
    Play(Voice, f64),
    Volume(f32),
    Silence,
}

/// Ce que fait le fil audio.
struct Mixer {
    orders: Receiver<Order>,
    rate: u32,
    volume: f32,
    voices: Vec<Playing>,
    /// voix coupées, et ce qui reste de leur volume
    dying: Vec<Playing>,
    left: f32,
    /// échantillons joués depuis l'ouverture
    clock: Arc<AtomicU64>,
    mix: Vec<[f32; 2]>,
    tail: Vec<[f32; 2]>,
}

impl Mixer {
    fn new(orders: Receiver<Order>, rate: u32, clock: Arc<AtomicU64>) -> Mixer {
        Mixer { orders, rate, volume: 1.0, voices: Vec::new(), dying: Vec::new(), left: 0.0, clock, mix: Vec::new(), tail: Vec::new() }
    }

    /// Les `n` échantillons suivants.
    fn next(&mut self, n: usize) -> &[[f32; 2]] {
        let clock = self.clock.load(Ordering::Relaxed);
        for o in self.orders.try_iter() {
            match o {
                Order::Play(v, start) => {
                    let now = v.at + (clock as f64 - start) / self.rate as f64;
                    self.voices.push(Playing::new(v, now));
                }
                Order::Volume(v) => self.volume = v,
                Order::Silence => {
                    self.dying = std::mem::take(&mut self.voices);
                    self.left = 1.0;
                }
            }
        }
        self.mix.clear();
        self.mix.resize(n, [0.0; 2]);
        let rate = self.rate;
        self.voices.retain_mut(|v| v.add_to(&mut self.mix, rate));
        if !self.dying.is_empty() {
            self.tail.clear();
            self.tail.resize(n, [0.0; 2]);
            self.dying.retain_mut(|v| v.add_to(&mut self.tail, rate));
            let step = 1.0 / (FADE * rate as f32);
            for (o, t) in self.mix.iter_mut().zip(&self.tail) {
                self.left = (self.left - step).max(0.0);
                o[0] += t[0] * self.left;
                o[1] += t[1] * self.left;
            }
            if self.left == 0.0 {
                self.dying.clear();
            }
        }
        finish(&mut self.mix, self.volume);
        self.clock.store(clock + n as u64, Ordering::Relaxed);
        &self.mix
    }
}

/// Sortie audio ouverte.
struct Output {
    // (fermée avec la structure)
    _stream: cpal::Stream,
    orders: Sender<Order>,
    clock: Arc<AtomicU64>,
    /// la sortie a disparu (casque débranché) : à rouvrir
    dead: Arc<AtomicBool>,
    rate: u32,
}

impl Output {
    fn open() -> Result<Output> {
        let device = cpal::default_host().default_output_device().context("aucune sortie audio")?;
        let config = device.default_output_config()?;
        let (orders, rx) = channel();
        let clock = Arc::new(AtomicU64::new(0));
        let dead = Arc::new(AtomicBool::new(false));
        let rate = config.sample_rate();
        let mixer = Mixer::new(rx, rate, clock.clone());
        let format = config.sample_format();
        let config: cpal::StreamConfig = config.into();
        let stream = match format {
            SampleFormat::F32 => stream::<f32>(&device, config, mixer, dead.clone()),
            SampleFormat::I16 => stream::<i16>(&device, config, mixer, dead.clone()),
            SampleFormat::I24 => stream::<cpal::I24>(&device, config, mixer, dead.clone()),
            SampleFormat::I32 => stream::<i32>(&device, config, mixer, dead.clone()),
            f => anyhow::bail!("format audio {f}"),
        }?;
        stream.play()?;
        Ok(Output { _stream: stream, orders, clock, dead, rate })
    }
}

fn stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut mixer: Mixer,
    dead: Arc<AtomicBool>,
) -> Result<cpal::Stream> {
    let channels = config.channels as usize;
    Ok(device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            let mix = mixer.next(data.len() / channels);
            for (out, [l, r]) in data.chunks_mut(channels).zip(mix) {
                match out {
                    [one] => *one = T::from_sample((l + r) * 0.5),
                    [a, b, rest @ ..] => {
                        *a = T::from_sample(*l);
                        *b = T::from_sample(*r);
                        rest.fill(T::from_sample(0.0));
                    }
                    [] => {}
                }
            }
        },
        move |e: cpal::Error| match e.kind() {
            ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => {}
            _ => {
                eprintln!("son : {e}");
                dead.store(true, Ordering::Relaxed);
            }
        },
        None,
    )?)
}

/// Calage de la sortie audio sur la timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Anchor {
    /// instant de la timeline (s) et échantillon de la sortie qui lui correspond
    time: f64,
    sample: f64,
}

/// Lecture de la timeline.
#[derive(Default)]
pub struct Player {
    out: Option<Output>,
    /// dernière erreur d'ouverture : pas de nouvel essai avant la prochaine lecture
    failed: bool,
    volume: Option<f32>,
    anchor: Option<Anchor>,
    /// dernier instant vu, et instant jusqu'où les voix sont programmées
    last: f64,
    until: f64,
}

/// Bruits à programmer : ceux qui commencent entre ces deux instants (s) de la timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub from: f64,
    pub to: f64,
    /// début de lecture : ce qui a commencé avant `from` résonne encore
    pub fresh: bool,
}

impl Player {
    /// La lecture est à l'instant `time` (s) et s'arrêtera à `end` : ce qu'il faut programmer.
    pub fn tick(&mut self, time: f64, end: f64, volume: f32) -> Option<Window> {
        if self.out.as_ref().is_some_and(|o| o.dead.load(Ordering::Relaxed)) {
            self.out = None;
            self.volume = None;
            self.anchor = None;
        }
        if self.out.is_none() && !self.failed {
            match Output::open() {
                Ok(o) => self.out = Some(o),
                Err(e) => {
                    eprintln!("son : {e:#}");
                    self.failed = true;
                }
            }
        }
        let out = self.out.as_ref()?;
        if self.volume != Some(volume) {
            let _ = out.orders.send(Order::Volume(volume));
            self.volume = Some(volume);
        }
        let sample = out.clock.load(Ordering::Relaxed) as f64;
        self.window(time, end, sample, out.rate as f64)
    }

    fn window(&mut self, time: f64, end: f64, sample: f64, rate: f64) -> Option<Window> {
        let fresh = self.anchor.is_none();
        let slipped = |a: Anchor| ((sample - a.sample) / rate - (time - a.time)).abs() > SLIP;
        if self.anchor.is_none_or(slipped) {
            self.anchor = Some(Anchor { time, sample });
        }
        // début, ou retour en arrière (boucle, tête déplacée)
        if fresh || time < self.last {
            self.until = time;
        }
        self.last = time;
        let from = self.until.max(time);
        let to = (time + AHEAD).min(end);
        if to <= from {
            return None;
        }
        self.until = to;
        Some(Window { from, to, fresh })
    }

    pub fn play(&mut self, voices: Vec<Voice>) {
        let (Some(out), Some(a)) = (&self.out, self.anchor) else { return };
        for v in voices {
            let start = a.sample + (v.at - a.time) * out.rate as f64;
            let _ = out.orders.send(Order::Play(v, start));
        }
    }

    /// La lecture s'est arrêtée.
    pub fn stop(&mut self) {
        self.failed = false;
        if self.anchor.take().is_some() {
            if let Some(out) = &self.out {
                let _ = out.orders.send(Order::Silence);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_moment_is_scheduled_once() {
        let mut p = Player::default();
        // 60 affichages par seconde, sortie à 48 kHz
        let w = p.window(1.0, 10.0, 5000.0, 48_000.0).unwrap();
        assert_eq!(w, Window { from: 1.0, to: 1.25, fresh: true });
        let mut upto = w.to;
        for k in 1..60 {
            let dt = k as f64 / 60.0;
            let w = p.window(1.0 + dt, 10.0, 5000.0 + dt * 48_000.0, 48_000.0).unwrap();
            assert_eq!(w.from, upto);
            assert!(!w.fresh);
            upto = w.to;
        }
        // même calage du début à la fin
        assert_eq!(p.anchor, Some(Anchor { time: 1.0, sample: 5000.0 }));
    }

    #[test]
    fn loops_and_slips_move_the_anchor() {
        let mut p = Player::default();
        p.window(1.9, 2.0, 0.0, 48_000.0).unwrap();
        assert_eq!(p.window(1.95, 2.0, 2400.0, 48_000.0), None);
        // boucle : retour au début
        let w = p.window(0.01, 2.0, 5280.0, 48_000.0).unwrap();
        assert_eq!((w.from, w.fresh), (0.01, false));
        assert_eq!(p.anchor.unwrap().sample, 5280.0);
        // l'affichage a calé 300 ms, plafonnées à 250 : le son est recalé, sans rejouer
        let w = p.window(0.26, 2.0, 5280.0 + 0.4 * 48_000.0, 48_000.0).unwrap();
        assert_eq!(w.from, 0.26);
        assert_eq!(p.anchor.unwrap().time, 0.26);
    }

    #[test]
    fn silence_fades_out() {
        let (tx, rx) = channel();
        let mut m = Mixer::new(rx, 48_000, Arc::new(AtomicU64::new(100)));
        tx.send(Order::Play(Voice::steady(0.5, 48_000), 110.0)).unwrap();
        let out = m.next(480).to_vec();
        assert_eq!(out[9], [0.0; 2]);
        assert!(out[20][0] > 0.1);
        tx.send(Order::Silence).unwrap();
        let out = m.next(1920).to_vec();
        assert!(out[0][0] > 0.1 && out[480][0] < out[0][0] && out[1000][0] == 0.0);
        assert!(m.voices.is_empty() && m.dying.is_empty());
        assert_eq!(m.clock.load(Ordering::Relaxed), 100 + 480 + 1920);
    }

    /// Joue une seconde de silence sur la vraie sortie audio.
    #[test]
    #[ignore = "demande une sortie audio"]
    fn opens_the_default_output() {
        let out = Output::open().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1000));
        let n = out.clock.load(Ordering::Relaxed) as f32 / out.rate as f32;
        println!("{} Hz, {n:.2} s jouées en 1 s", out.rate);
        assert!((0.8..1.3).contains(&n));
    }
}
