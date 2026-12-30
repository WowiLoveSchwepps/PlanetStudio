//! Export vidéo dans un second processus, sans fenêtre : le même programme, lancé avec
//! `--export-job`. Il ouvre une copie figée du projet et la rend avec le code de l'application ;
//! pendant ce temps, on modifie le projet ou on en ouvre un autre.
//!
//! Dialogue par les flux standard : l'application écrit le travail (une ligne de JSON) sur
//! l'entrée du processus, puis `stop` pour l'arrêter (le fichier se termine avec les images déjà
//! rendues), et `stop` encore pour abandonner un encodage en 2 passes ; il répond par des lignes
//! [`PREFIX`]. Une entrée fermée vaut un abandon : l'export ne survit pas à l'application.

use super::export_ui::VideoSettings;
use super::{Config, StudioApp};
use crate::export::{self, Exporter, Job, VideoFormat};
use crate::ffmpeg::Backend;
use crate::render::Lines;
use crate::scene::ProjectFile;
use crate::video::VideoParams;
use anyhow::{anyhow, bail, Context, Result};
use eframe::{egui, egui_wgpu, wgpu};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Argument qui lance le programme en processus d'export.
pub const ARG: &str = "--export-job";
/// Début des lignes destinées à l'application (le reste de la sortie est ignoré).
const PREFIX: &str = "@export ";
/// Intervalle entre deux nouvelles de l'avancement.
const REPORT_EVERY: Duration = Duration::from_millis(200);

/// Vrai dans le processus d'export : il n'écrit jamais les réglages de l'utilisateur.
static WORKER: AtomicBool = AtomicBool::new(false);

pub(super) fn is_worker() -> bool {
    WORKER.load(Ordering::Relaxed)
}

/// Tout ce qui fait la vidéo, figé au moment où l'export est demandé.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct JobSpec {
    /// projet et réglages de l'application (JSON)
    pub project: String,
    pub config: String,
    pub video: VideoSettings,
    pub dir: String,
    pub ffmpeg: Option<PathBuf>,
    /// portée des ombres précises du décor (réglage de la vue, absent du projet)
    pub decor_shadow_range: f32,
}

/// Nouvelles du processus d'export.
#[derive(Serialize, Deserialize)]
pub(super) enum Event {
    /// projet chargé, le rendu commence
    Started,
    /// images rendues, puis avancement et étape du fil d'écriture (voir [`export::Progress`])
    Progress { rendered: usize, done: usize, stage: usize },
    Done { path: PathBuf, note: Option<String> },
    /// arrêté ; `file` : ce qui était rendu est écrit
    Stopped { file: bool },
    Failed(String),
    /// le processus est terminé (ajouté par l'application, jamais envoyé)
    Closed,
}

// ------------------------------------------------------------------ côté application

/// Processus d'export en cours.
pub(super) struct Worker {
    child: Child,
    /// un message arrête l'export, un second l'abandonne ; le canal fermé aussi
    stop: Sender<()>,
    pub events: Receiver<Event>,
    /// fin de la sortie d'erreur, pour expliquer un plantage
    log: Arc<Mutex<VecDeque<String>>>,
}

impl Worker {
    pub fn spawn(job: &JobSpec, ctx: &egui::Context) -> Result<Self> {
        let mut line = serde_json::to_vec(job)?;
        line.push(b'\n');
        let mut c = Command::new(crate::update::running_exe()?);
        c.arg(ARG).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            // l'application passe devant l'export (et devant ffmpeg, qui hérite de cette priorité)
            const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
            c.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
        }
        let mut child = c.spawn().context(tr!("lancement du processus d'export", "starting the export process"))?;
        let mut stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let (stop, stopped) = channel::<()>();
        std::thread::spawn(move || {
            if stdin.write_all(&line).and_then(|()| stdin.flush()).is_ok() {
                while stopped.recv().is_ok() && stdin.write_all(b"stop\n").is_ok() {}
            }
        });
        let log = Arc::new(Mutex::new(VecDeque::new()));
        let l = log.clone();
        let errors = std::thread::spawn(move || {
            for line in BufReader::new(stderr).split(b'\n').map_while(|x| x.ok()) {
                let mut l = l.lock().unwrap();
                if l.len() == 20 {
                    l.pop_front();
                }
                l.push_back(String::from_utf8_lossy(&line).trim().to_string());
            }
        });
        let (tx, events) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).split(b'\n').map_while(|x| x.ok()) {
                let line = String::from_utf8_lossy(&line);
                if let Some(e) = line.trim().strip_prefix(PREFIX).and_then(|j| serde_json::from_str(j).ok()) {
                    let _ = tx.send(e);
                    ctx.request_repaint();
                }
            }
            let _ = errors.join();
            let _ = tx.send(Event::Closed);
            ctx.request_repaint();
        });
        Ok(Self { child, stop, events, log })
    }

    pub fn stop(&self) {
        let _ = self.stop.send(());
    }

    /// Après [`Event::Closed`] sans résultat : ce qui a fait tomber le processus.
    pub fn crash(&mut self) -> String {
        let code = self.child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
        let log = self.log.lock().unwrap();
        // le message d'un « panic » suit la ligne qui l'annonce
        let why = match log.iter().rposition(|l| l.contains("panicked at")) {
            Some(i) => log.iter().skip(i + 1).find(|l| !l.is_empty()),
            None => log.iter().rev().find(|l| !l.is_empty()),
        };
        let why = why.cloned().unwrap_or_default();
        trf!(
            "l'export s'est arrêté tout seul (code {code}) ; si la mémoire graphique manque, réduisez la taille ou le suréchantillonnage. {why}",
            "the export stopped by itself (code {code}); if graphics memory is short, lower the size or the supersampling. {why}"
        )
    }
}

impl StudioApp {
    /// Fige le projet et ses réglages d'export.
    pub(super) fn job_spec(&self, ffmpeg: Option<PathBuf>) -> Result<JobSpec> {
        Ok(JobSpec {
            project: self.project_json()?,
            config: serde_json::to_string(&self.config)?,
            video: self.config.export.video.clone(),
            dir: self.config.export.dir.trim().to_string(),
            ffmpeg,
            decor_shadow_range: self.renderer.decor_shadow_range,
        })
    }
}

// ------------------------------------------------------------------ processus d'export

/// Arrêt demandé par l'application.
#[derive(Default)]
struct Halt {
    /// ne plus rendre d'images, finir le fichier
    stop: AtomicBool,
    /// ne pas finir les 2 passes non plus
    cancel: AtomicBool,
}

impl Halt {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

fn send(e: &Event) {
    if let Ok(json) = serde_json::to_string(e) {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{PREFIX}{json}");
        let _ = out.flush();
    }
}

/// Point d'entrée du processus d'export (`--export-job`).
pub fn run() {
    WORKER.store(true, Ordering::Relaxed);
    let halt = Arc::new(Halt::default());
    send(&match work(&halt) {
        Ok(e) => e,
        Err(e) => Event::Failed(format!("{e:#}")),
    });
}

fn work(halt: &Arc<Halt>) -> Result<Event> {
    let mut input = BufReader::new(std::io::stdin());
    let mut line = String::new();
    input.read_line(&mut line)?;
    let job: JobSpec = serde_json::from_str(&line).context(tr!("travail d'export illisible", "unreadable export job"))?;
    let h = halt.clone();
    std::thread::spawn(move || {
        // premier `stop`
        let gone = |r: std::io::Result<usize>| !matches!(r, Ok(n) if n > 0);
        let closed = gone(input.read_line(&mut String::new()));
        h.stop.store(true, Ordering::Relaxed);
        // second `stop`, ou l'application n'est plus là
        if !closed {
            let _ = input.read_line(&mut String::new());
        }
        h.cancel.store(true, Ordering::Relaxed);
    });

    let project: ProjectFile = serde_json::from_str(&job.project)?;
    let mut config: Config = serde_json::from_str(&job.config)?;
    config.export.video = job.video;
    config.export.dir = job.dir;
    let options = crate::wgpu_options();
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
    let rs = pollster::block_on(egui_wgpu::RenderState::create(&options, &instance, None, None, 1, false))
        .map_err(|e| anyhow!("{e}"))?;
    let mut app = StudioApp::build(rs, egui::Context::default(), config);
    app.renderer.decor_shadow_range = job.decor_shadow_range;
    if !app.load_for_export(project, halt)? {
        return Ok(Event::Stopped { file: false });
    }
    send(&Event::Started);
    app.render_video(job.ffmpeg, halt)
}

impl StudioApp {
    /// Ouvre le jeu puis le projet, et attend que tout soit chargé ; faux : arrêté entre-temps.
    fn load_for_export(&mut self, project: ProjectFile, halt: &Halt) -> Result<bool> {
        let actors = project.actors.len();
        let decor = project.decor.is_some();
        self.open_game();
        while self.game.is_none() {
            if let Some(e) = &self.game_error {
                bail!("{e}");
            }
            if !self.wait_loader(halt) {
                return Ok(false);
            }
        }
        self.load_project(project);
        while !self.pending.is_empty() || self.decor.loading || self.network_loading {
            let before = self.pending.len();
            if !self.wait_loader(halt) {
                return Ok(false);
            }
            // un modèle illisible : mieux vaut le dire qu'une vidéo sans lui
            if self.pending.len() < before && self.scene.actors.len() + self.pending.len() < actors {
                bail!("{}", self.status);
            }
        }
        if decor && self.decor.applied.is_none() {
            bail!("{}", self.status);
        }
        self.sync_camo_textures();
        self.sync_impacts();
        self.scene.timeline.fps = self.fps;
        self.scene.ground = self.footing();
        self.scene.walking = self.walking();
        Ok(true)
    }

    fn wait_loader(&mut self, halt: &Halt) -> bool {
        std::thread::sleep(Duration::from_millis(5));
        self.poll_loader();
        !halt.stopped()
    }

    /// Rend et écrit la vidéo réglée dans la configuration.
    fn render_video(&mut self, ffmpeg: Option<PathBuf>, halt: &Halt) -> Result<Event> {
        let (count, step) = self.export_frames();
        let first = self.export_range().0 as f64;
        let ((w, h), job) = self.video_job(ffmpeg)?;
        let v = self.config.export.video.clone();
        let track = if v.sound && v.format != VideoFormat::Gif {
            self.soundtrack(first as f32, count as f64 * step, self.export_rate())
        } else {
            None
        };
        self.rendering_export = true;
        // qualité des exports avant de créer la cible (l'anticrénelage en dépend)
        self.sync_lighting();
        let s = self.export_quality().export_supersample().max(1);
        let aspect = w as f32 / h as f32;
        let lines = if v.grid { self.ground_grid() } else { Lines::default() };
        // le son peut être long à préparer : rien n'est encore écrit
        if halt.stopped() {
            return Ok(Event::Stopped { file: false });
        }
        let mut ex = Exporter::start(job, track)?;
        let mut told = Instant::now();
        let mut report = |ex: &Exporter, rendered: usize| {
            if told.elapsed() >= REPORT_EVERY {
                told = Instant::now();
                let p = &ex.progress;
                send(&Event::Progress { rendered, done: p.done.load(Ordering::Relaxed), stage: p.stage.load(Ordering::Relaxed) });
            }
        };
        let mut waiting = None;
        let mut stopped = false;
        let mut rendered = 0;
        for k in 0..count {
            // au moins une image : un fichier vide serait une erreur
            stopped = k > 0 && halt.stopped();
            if stopped {
                break;
            }
            let f = (first + k as f64 * step) as f32;
            self.frame = f;
            self.prepare_gunfire_export();
            self.scene.evaluate(f);
            self.apply_lighting_at(f);
            self.apply_gunfire(f);
            let view = self.real_shot(f);
            self.set_focus(&view);
            self.follow_flora(Some(view.eye));
            let mut items = self.draw_items(false);
            self.motion_start(&mut items, f, |a, f0| Some(a.real_shot(f0).view_proj(aspect)));
            // l'image précédente n'est reprise qu'une fois celle-ci lancée : la carte graphique ne l'attend pas
            let image = self.renderer.start_image(view.view_proj(aspect), view.eye, &items, &lines, w, h, s);
            if let Some(j) = waiting.replace(image) {
                let rgba = self.renderer.finish_image(j);
                if ex.push_blocking(rgba).is_err() {
                    // l'erreur du fil d'écriture est plus parlante que « l'export s'est arrêté »
                    ex.finish()?;
                    bail!(tr!("l'export s'est arrêté", "the export stopped"));
                }
            }
            rendered = k + 1;
            report(&ex, rendered);
        }
        if let Some(j) = waiting {
            let rgba = self.renderer.finish_image(j);
            let _ = ex.push_blocking(rgba);
        }
        self.renderer.release_export_target();
        // arrêté : le fil termine ce qu'il a reçu (vidéo partielle, ou images déjà écrites)
        ex.close_input();
        while !ex.is_finished() {
            if halt.cancelled() {
                ex.cancel();
            }
            std::thread::sleep(Duration::from_millis(20));
            report(&ex, rendered);
        }
        let progress = ex.progress.clone();
        let path = match ex.finish() {
            Err(_) if halt.cancelled() => return Ok(Event::Stopped { file: false }),
            r => r?,
        };
        let note = progress.note.lock().ok().and_then(|mut n| n.take());
        Ok(if stopped { Event::Stopped { file: true } } else { Event::Done { path, note } })
    }

    /// Taille et travail du fil d'écriture pour la vidéo réglée.
    fn video_job(&self, ffmpeg: Option<PathBuf>) -> Result<((u32, u32), Job)> {
        let dir = PathBuf::from(self.config.export.dir.trim());
        std::fs::create_dir_all(&dir).with_context(|| tr!("Dossier invalide", "Invalid folder"))?;
        let v = &self.config.export.video;
        let rate = self.export_rate();
        let (mut w, mut h) = self.video_size();
        let job = match v.format {
            VideoFormat::H264 | VideoFormat::Hevc | VideoFormat::Av1 => {
                // 4:2:0 : dimensions paires
                w &= !1;
                h &= !1;
                let codec = v.format.codec().unwrap();
                let name = export::clean_name(&v.name, &["mp4"], "film");
                let params = VideoParams {
                    codec,
                    width: w,
                    height: h,
                    rate,
                    mode: v.mode,
                    target_bps: (v.target_mbps * 1e6) as u32,
                    max_bps: (v.max_mbps.max(v.target_mbps) * 1e6) as u32,
                    crf: v.crf(codec),
                    speed: v.speed,
                };
                let path = dir.join(format!("{name}.mp4"));
                match (v.encoder, ffmpeg) {
                    (Backend::Builtin, _) => Job::Video { path, params },
                    (backend, Some(exe)) => Job::Ffmpeg { path, params, exe, backend },
                    (_, None) => bail!(tr!("ffmpeg introuvable", "ffmpeg not found")),
                }
            }
            VideoFormat::Gif => {
                let name = export::clean_name(&v.name, &["gif"], "film");
                Job::Gif { path: dir.join(format!("{name}.gif")), width: w, height: h, rate, repeat: v.gif_loop }
            }
            VideoFormat::Sequence => {
                let base = export::clean_name(&v.name, &[], "image");
                Job::Sequence { dir, base, format: v.seq_format, quality: v.seq_quality, width: w, height: h }
            }
        };
        Ok(((w, h), job))
    }
}
