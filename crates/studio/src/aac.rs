//! Piste son des vidéos MP4 : AAC-LC encodé par Windows (Media Foundation).
//!
//! L'encodeur est dans toutes les éditions de Windows sauf les « N » (sans le pack multimédia) :
//! son absence est une erreur à traiter, pas un plantage.

use anyhow::{ensure, Context, Result};
use forgelight::fsb::Sound;
use windows::core::GUID;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

/// `AACMFTEncoder`
const ENCODER: GUID = GUID::from_u128(0x93af0c51_2275_45d2_a35b_f2ba21caed00);
/// Échantillons par trame AAC.
pub const FRAME: u32 = 1024;
/// Octets par seconde (192 kbit/s, le plus haut de cet encodeur).
const BYTES_PER_SEC: u32 = 24_000;

/// Son encodé.
pub struct Track {
    pub rate: u32,
    pub channels: u16,
    /// `AudioSpecificConfig` du flux
    pub config: Vec<u8>,
    pub frames: Vec<Vec<u8>>,
    /// échantillons ajoutés au début par l'encodeur, à sauter à la lecture
    pub delay: u32,
    /// échantillons du son d'origine
    pub samples: u64,
    pub bitrate: u32,
}

/// Retard de l'encodeur de Windows (échantillons) : aucun, il ôte lui-même sa trame d'amorce
/// (mesuré par `raw_stream_is_in_time`, et sur les vidéos par `films_have_sound`).
const DELAY: u32 = 0;

struct Session;

impl Session {
    fn start() -> Result<Session> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_LITE) {
                CoUninitialize();
                return Err(e.into());
            }
        }
        Ok(Session)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

/// Encode un son stéréo à 48 kHz.
pub fn encode(s: &Sound) -> Result<Track> {
    // fil à part : COM y est réglé sans rien supposer de l'appelant
    std::thread::scope(|t| t.spawn(|| encode_here(s)).join().unwrap_or_else(|_| anyhow::bail!("encodeur AAC")))
}

fn encode_here(s: &Sound) -> Result<Track> {
    ensure!(s.rate == 48_000 && s.channels == 2, "AAC : stéréo à 48 kHz seulement");
    let _session = Session::start().context("Media Foundation")?;
    let mut frames = Vec::new();
    unsafe {
        let enc: IMFTransform = CoCreateInstance(&ENCODER, None, CLSCTX_INPROC_SERVER).context("encodeur AAC de Windows")?;
        let kind = |sub: &GUID, rate: u32| -> windows::core::Result<IMFMediaType> {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, sub)?;
            t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, s.rate)?;
            t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
            t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, rate)?;
            Ok(t)
        };
        let pcm = kind(&MFAudioFormat_PCM, s.rate * 4)?;
        pcm.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
        enc.SetInputType(0, &pcm, 0)?;
        enc.SetOutputType(0, &kind(&MFAudioFormat_AAC, BYTES_PER_SEC)?, 0)?;
        let room = enc.GetOutputStreamInfo(0)?.cbSize.max(8192);
        enc.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
        enc.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;

        // la dernière trame complète ne sort qu'une fois suivie d'assez de son
        let mut data = s.samples.clone();
        let whole = (s.samples.len() / 2).div_ceil(FRAME as usize) + 2;
        data.resize(whole * FRAME as usize * 2, 0);
        for (k, chunk) in data.chunks(FRAME as usize * 2).enumerate() {
            let bytes = chunk.len() as u32 * 2;
            let buffer = MFCreateMemoryBuffer(bytes)?;
            let mut to = std::ptr::null_mut();
            buffer.Lock(&mut to, None, None)?;
            std::ptr::copy_nonoverlapping(chunk.as_ptr().cast::<u8>(), to, bytes as usize);
            buffer.Unlock()?;
            buffer.SetCurrentLength(bytes)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            let tick = |k: usize| (k as i64 * FRAME as i64 * 10_000_000) / s.rate as i64;
            sample.SetSampleTime(tick(k))?;
            sample.SetSampleDuration(tick(k + 1) - tick(k))?;
            enc.ProcessInput(0, &sample, 0)?;
            drain(&enc, room, &mut frames)?;
        }
        enc.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0)?;
        enc.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)?;
        drain(&enc, room, &mut frames)?;
    }
    ensure!(!frames.is_empty(), "AAC : rien d'encodé");
    // seulement les trames qui servent
    let samples = s.samples.len() as u64 / 2;
    frames.truncate((samples + DELAY as u64).div_ceil(FRAME as u64) as usize);
    // AAC-LC (2), 48 kHz (indice 3), 2 canaux
    let config = ((2u16 << 11) | (3 << 7) | (2 << 3)).to_be_bytes().to_vec();
    Ok(Track { rate: s.rate, channels: 2, config, frames, delay: DELAY, samples, bitrate: BYTES_PER_SEC * 8 })
}

/// Sort les trames prêtes.
unsafe fn drain(enc: &IMFTransform, room: u32, frames: &mut Vec<Vec<u8>>) -> Result<()> {
    loop {
        let sample = MFCreateSample()?;
        sample.AddBuffer(&MFCreateMemoryBuffer(room)?)?;
        let mut out = [MFT_OUTPUT_DATA_BUFFER { pSample: std::mem::ManuallyDrop::new(Some(sample.clone())), ..Default::default() }];
        let mut status = 0;
        let r = enc.ProcessOutput(0, &mut out, &mut status);
        let [out] = out;
        drop(std::mem::ManuallyDrop::into_inner(out.pSample));
        drop(std::mem::ManuallyDrop::into_inner(out.pEvents));
        match r {
            Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(()),
            r => r?,
        }
        let buffer = sample.ConvertToContiguousBuffer()?;
        let (mut from, mut len) = (std::ptr::null_mut(), 0);
        buffer.Lock(&mut from, None, Some(&mut len))?;
        let bytes = std::slice::from_raw_parts(from, len as usize).to_vec();
        buffer.Unlock()?;
        if !bytes.is_empty() {
            frames.push(bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une demi-seconde de silence, puis un signal reconnaissable.
    pub fn chirp() -> Sound {
        let n = 48_000;
        let samples = (0..n)
            .flat_map(|i| {
                let t = i as f32 / 48_000.0;
                let v = if i < n / 2 { 0.0 } else { (t * (400.0 + 900.0 * t) * std::f32::consts::TAU).sin() * 12_000.0 };
                [v as i16, (v * 0.25) as i16]
            })
            .collect();
        Sound { rate: 48_000, channels: 2, samples }
    }

    #[test]
    fn encodes_every_sample() {
        // (Windows « N » et certains serveurs n'ont pas Media Foundation)
        let t = match encode(&chirp()) {
            Ok(t) => t,
            Err(e) => return eprintln!("pas d'encodeur AAC : {e:#}"),
        };
        assert_eq!(t.config, [0x11, 0x90]);
        assert!(t.frames.len() as u64 * FRAME as u64 >= t.samples + t.delay as u64);
        let bytes: usize = t.frames.iter().map(Vec::len).sum();
        assert!((4_000..40_000).contains(&bytes), "{bytes}");
        // un son très court, et un silence
        assert!(encode(&Sound { samples: vec![0; 200], ..chirp() }).is_ok());
    }

    /// Le flux nu (ADTS, sans MP4), relu par ffmpeg, commence où le son commence.
    #[test]
    fn raw_stream_is_in_time() {
        let (Some(ff), Ok(t)) = (crate::ffmpeg::probe(), encode(&chirp())) else { return println!("ffmpeg ou encodeur absent") };
        let mut adts = Vec::new();
        for f in &t.frames {
            let n = f.len() + 7;
            adts.extend([0xff, 0xf1, 0x4c, 0x80 | (n >> 11) as u8, (n >> 3) as u8, ((n & 7) << 5) as u8 | 0x1f, 0xfc]);
            adts.extend(f);
        }
        let path = std::env::temp_dir().join("planet_studio_test.aac");
        std::fs::write(&path, adts).unwrap();
        let out = std::process::Command::new(&ff.exe).args(["-v", "error", "-i"]).arg(&path).args(["-f", "s16le", "-"]).output().unwrap();
        let got: Vec<f64> = out.stdout.chunks_exact(4).map(|b| i16::from_le_bytes([b[0], b[1]]) as f64).collect();
        let want: Vec<f64> = chirp().samples.iter().step_by(2).map(|v| *v as f64).collect();
        let score = |lag: i64| (26_000..44_000).map(|i: i64| want[i as usize] * got.get((i + lag) as usize).unwrap_or(&0.0)).sum::<f64>();
        let lag = (-3000..=3000).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap();
        println!("décalage du flux nu : {lag}");
        assert_eq!(lag, t.delay as i64);
    }
}
