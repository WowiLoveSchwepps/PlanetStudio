//! Sons du jeu : banques FMOD `.fsb` (FSB5), un seul son par fichier.
//!
//! En-tête (petit-boutiste) : `FSB5`, version, nombre de sons, tailles des en-têtes de sons, de la
//! table des noms et des données, codec ; il fait 60 octets en version 1, 64 en version 0. Suit,
//! pour chaque son, un mot de 64 bits : bit 0 : des blocs d'options suivent, bits 1-4 : fréquence,
//! bits 5-6 : canaux, bits 7-33 : place des données (× 16), bits 34-63 : nombre d'échantillons.
//! Un bloc d'options (32 bits : bit 0 : un autre suit, bits 1-24 : taille, bits 25-31 : type) peut
//! remplacer les canaux (type 1) ou la fréquence (type 2).
//!
//! Tirs, pas et explosions sont en IMA ADPCM : par canal, des blocs de 36 octets (4 d'en-tête :
//! premier échantillon et indice de pas, puis 32 de quartets) donnant 64 échantillons. Les moteurs
//! et la musique sont en Vorbis, sans les tables de décodage : pas lus.

use anyhow::{bail, ensure, Context, Result};

/// Son décodé, canaux entrelacés.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub rate: u32,
    pub channels: usize,
    pub samples: Vec<i16>,
}

const RATES: [u32; 11] = [4000, 8000, 11000, 11025, 16000, 22050, 24000, 32000, 44100, 48000, 96000];
const CHANNELS: [usize; 4] = [1, 2, 6, 8];

const PCM8: u32 = 1;
const PCM16: u32 = 2;
const IMA_ADPCM: u32 = 7;
const VORBIS: u32 = 15;

/// Octets et échantillons d'un bloc IMA ADPCM, par canal.
const BLOCK: usize = 36;
const BLOCK_SAMPLES: usize = 64;

fn u32_at(b: &[u8], at: usize) -> Result<u32> {
    let s = b.get(at..at + 4).context("FSB5 tronqué")?;
    Ok(u32::from_le_bytes(s.try_into().unwrap()))
}

impl Sound {
    /// Fichier WAV (PCM 16 bits).
    pub fn wav(&self) -> Vec<u8> {
        let (bytes, frame) = (self.samples.len() as u32 * 2, self.channels as u16 * 2);
        let mut b = Vec::with_capacity(44 + bytes as usize);
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + bytes).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&(self.channels as u16).to_le_bytes());
        b.extend_from_slice(&self.rate.to_le_bytes());
        b.extend_from_slice(&(self.rate * frame as u32).to_le_bytes());
        b.extend_from_slice(&frame.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&bytes.to_le_bytes());
        b.extend(self.samples.iter().flat_map(|v| v.to_le_bytes()));
        b
    }
}

/// Nom du premier son d'une banque : celui de son fichier, sans l'extension. La table des noms suit
/// les en-têtes des sons : la place de chaque nom (u32), puis les noms, terminés par un zéro.
pub fn name(b: &[u8]) -> Option<String> {
    let version = u32_at(b, 4).ok()?;
    let (headers, size) = (u32_at(b, 12).ok()? as usize, u32_at(b, 16).ok()? as usize);
    let base = if version == 0 { 64 } else { 60 };
    let table = b.get(base + headers..)?.get(..size)?;
    let name = table.get(u32_at(table, 0).ok()? as usize..)?;
    let name = std::str::from_utf8(name.split(|&c| c == 0).next()?).ok()?;
    (!name.is_empty()).then(|| name.to_string())
}

/// Décode le premier son d'une banque.
pub fn decode(b: &[u8]) -> Result<Sound> {
    ensure!(b.starts_with(b"FSB5"), "pas une banque FSB5");
    let version = u32_at(b, 4)?;
    ensure!(u32_at(b, 8)? > 0, "banque FSB5 vide");
    let (headers, names) = (u32_at(b, 12)? as usize, u32_at(b, 16)? as usize);
    let codec = u32_at(b, 24)?;
    let base = if version == 0 { 64 } else { 60 };

    let word = u32_at(b, base)? as u64 | (u32_at(b, base + 4)? as u64) << 32;
    let mut channels = CHANNELS[(word >> 5) as usize & 3];
    let mut rate = RATES.get((word >> 1) as usize & 15).copied();
    let offset = ((word >> 7) as usize & 0x7ff_ffff) * 16;
    let count = (word >> 34) as usize;
    let (mut at, mut more) = (base + 8, word & 1 != 0);
    while more {
        let chunk = u32_at(b, at)?;
        more = chunk & 1 != 0;
        let size = (chunk >> 1) as usize & 0xff_ffff;
        match chunk >> 25 {
            1 => channels = *b.get(at + 4).context("FSB5 tronqué")? as usize,
            2 => rate = Some(u32_at(b, at + 4)?),
            _ => {}
        }
        at += 4 + size;
    }
    let rate = rate.filter(|r| (1000..=192_000).contains(r)).context("fréquence FSB5 inconnue")?;
    ensure!((1..=8).contains(&channels), "FSB5 : {channels} canaux");
    let data = b.get(base + headers + names + offset..).context("FSB5 tronqué")?;

    let total = count * channels;
    let mut samples: Vec<i16> = match codec {
        PCM8 => data.iter().take(total).map(|&v| (v as i8 as i16) << 8).collect(),
        PCM16 => data.chunks_exact(2).take(total).map(|s| i16::from_le_bytes([s[0], s[1]])).collect(),
        IMA_ADPCM => ima(data, channels, count),
        VORBIS => bail!("son FSB5 en Vorbis : pas lu"),
        c => bail!("codec FSB5 {c} : pas lu"),
    };
    samples.truncate(total);
    ensure!(!samples.is_empty(), "FSB5 sans données");
    Ok(Sound { rate, channels, samples })
}

const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143,
    157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552,
    1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487,
    12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
const INDEX: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

/// Blocs IMA ADPCM : les en-têtes des canaux, puis leurs quartets par mots de 4 octets alternés
/// (quartet bas d'abord). L'en-tête est le premier échantillon ; le dernier quartet ne sert pas.
fn ima(data: &[u8], channels: usize, count: usize) -> Vec<i16> {
    let blocks = count.div_ceil(BLOCK_SAMPLES);
    let mut out = vec![0i16; blocks.min(data.len() / (BLOCK * channels)) * BLOCK_SAMPLES * channels];
    for (block, out) in data.chunks_exact(BLOCK * channels).zip(out.chunks_exact_mut(BLOCK_SAMPLES * channels)) {
        for c in 0..channels {
            let head = &block[c * 4..c * 4 + 4];
            let mut value = i16::from_le_bytes([head[0], head[1]]) as i32;
            let mut index = (head[2] as i32).clamp(0, 88);
            out[c] = value as i16;
            for k in 0..BLOCK_SAMPLES - 1 {
                let byte = block[4 * channels + (k / 8 * channels + c) * 4 + k % 8 / 2];
                let nibble = (if k % 2 == 0 { byte & 15 } else { byte >> 4 }) as i32;
                let step = STEPS[index as usize];
                let mut delta = step >> 3;
                if nibble & 1 != 0 {
                    delta += step >> 2;
                }
                if nibble & 2 != 0 {
                    delta += step >> 1;
                }
                if nibble & 4 != 0 {
                    delta += step;
                }
                value = (value + if nibble & 8 != 0 { -delta } else { delta }).clamp(-32768, 32767);
                index = (index + INDEX[nibble as usize & 7]).clamp(0, 88);
                out[(k + 1) * channels + c] = value as i16;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bank(codec: u32, word: u64, chunks: &[u8], data: &[u8]) -> Vec<u8> {
        let mut b = b"FSB5".to_vec();
        for v in [1, 1, 8 + chunks.len() as u32, 0, data.len() as u32, codec] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.resize(60, 0);
        b.extend_from_slice(&word.to_le_bytes());
        b.extend_from_slice(chunks);
        b.extend_from_slice(data);
        b
    }

    #[test]
    fn pcm_and_rate_chunk() {
        // 2 canaux, 2 échantillons, fréquence donnée par un bloc d'options (37 800 Hz)
        let word = 1 | 8 << 1 | 1 << 5 | 2u64 << 34;
        let mut chunk = (4u32 << 1 | 2 << 25).to_le_bytes().to_vec();
        chunk.extend_from_slice(&37_800u32.to_le_bytes());
        let data: Vec<u8> = [1i16, -2, 300, -400].iter().flat_map(|v| v.to_le_bytes()).collect();
        let s = decode(&bank(PCM16, word, &chunk, &data)).unwrap();
        assert_eq!(s, Sound { rate: 37_800, channels: 2, samples: vec![1, -2, 300, -400] });
        assert_eq!(s.wav().len(), 44 + 8);
    }

    #[test]
    fn ima_block() {
        // un bloc mono : départ à 1000, pas n° 0 (7) ; quartets 7 puis 15, le reste à 0
        let mut data = vec![0u8; BLOCK];
        data[..2].copy_from_slice(&1000i16.to_le_bytes());
        data[4] = 0xf7;
        let s = decode(&bank(IMA_ADPCM, 9 << 1 | 60 << 34, &[], &data)).unwrap();
        assert_eq!((s.rate, s.channels, s.samples.len()), (48_000, 1, 60));
        // 7 : +7/8 +7/4 +7/2 +7 = 0+1+3+7 ; puis pas n° 8 (16) : -(2+4+8+16)
        assert_eq!(&s.samples[..3], &[1000, 1011, 981]);
    }

    #[test]
    fn internal_name() {
        let mut b = bank(PCM16, 0, &[], b"\x04\0\0\0WPN_Test_01\0\0\0");
        // sans table de noms
        assert_eq!(name(&b), None);
        b[16..20].copy_from_slice(&18u32.to_le_bytes());
        assert_eq!(name(&b).as_deref(), Some("WPN_Test_01"));
        assert_eq!(name(&b[..70]), None);
        assert_eq!(name(b"FSB5"), None);
    }

    #[test]
    fn rejects_the_rest() {
        assert!(decode(b"RIFF").is_err());
        assert!(decode(b"FSB5").is_err());
        assert!(decode(&bank(VORBIS, 9 << 1 | 60 << 34, &[], &[0; 64])).is_err());
    }
}
