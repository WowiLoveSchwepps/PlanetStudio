//! Fonctions de hachage utilisées par le moteur Forgelight.

/// CRC-64 "Jones" (réfléchi, init = !0, xorout = !0), appliqué au nom
/// de fichier en MAJUSCULES. Sert d'identifiant des assets dans les .pack2.
pub fn crc64_jones(data: &[u8]) -> u64 {
    static TABLE: std::sync::OnceLock<[u64; 256]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        // polynôme 0xAD93D23594C935A9 réfléchi
        let poly: u64 = 0xAD93D23594C935A9u64.reverse_bits();
        let mut t = [0u64; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut c = i as u64;
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ poly } else { c >> 1 };
            }
            *e = c;
        }
        t
    });
    let mut crc = !0u64;
    for &b in data {
        crc = table[((crc ^ b as u64) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

/// Hash d'un nom d'asset tel que stocké dans les .pack2.
pub fn name_hash(name: &str) -> u64 {
    crc64_jones(name.to_ascii_uppercase().as_bytes())
}

/// Jenkins "one-at-a-time" en arithmétique *signée* (décalages arithmétiques),
/// comme le fait le moteur. Utilisé pour les définitions de matériaux (nom tel quel),
/// les textures et les os (nom en MAJUSCULES).
pub fn jenkins(data: &[u8]) -> u32 {
    let mut h: i32 = 0;
    for &c in data {
        h = h.wrapping_add(c as i32);
        h = h.wrapping_add(h.wrapping_shl(10));
        h ^= h >> 6;
    }
    h = h.wrapping_add(h.wrapping_shl(3));
    h ^= h >> 11;
    h = h.wrapping_add(h.wrapping_shl(15));
    h as u32
}

pub fn jenkins_upper(s: &str) -> u32 {
    jenkins(s.to_ascii_uppercase().as_bytes())
}

/// `lookup2` de Bob Jenkins (graine nulle) : clés des textes de `Locale/*_data.dat`.
pub fn lookup2(data: &[u8]) -> u32 {
    fn mix(a: &mut u32, b: &mut u32, c: &mut u32) {
        for (r, s, t) in [(13, 8, 13), (12, 16, 5), (3, 10, 15)] {
            *a = a.wrapping_sub(*b).wrapping_sub(*c) ^ (*c >> r);
            *b = b.wrapping_sub(*c).wrapping_sub(*a) ^ (*a << s);
            *c = c.wrapping_sub(*a).wrapping_sub(*b) ^ (*b >> t);
        }
    }
    let word = |b: &[u8]| b.iter().rev().fold(0u32, |w, &x| (w << 8) | x as u32);
    let (mut a, mut b, mut c) = (0x9e37_79b9u32, 0x9e37_79b9u32, 0u32);
    let blocks = data.chunks_exact(12);
    let tail = blocks.remainder();
    for k in blocks {
        a = a.wrapping_add(word(&k[0..4]));
        b = b.wrapping_add(word(&k[4..8]));
        c = c.wrapping_add(word(&k[8..12]));
        mix(&mut a, &mut b, &mut c);
    }
    let part = |i: usize, j: usize| word(&tail[i.min(tail.len())..j.min(tail.len())]);
    // l'octet bas de `c` est réservé à la longueur
    c = c.wrapping_add(data.len() as u32).wrapping_add(part(8, 11) << 8);
    a = a.wrapping_add(part(0, 4));
    b = b.wrapping_add(part(4, 8));
    mix(&mut a, &mut b, &mut c);
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_hashes() {
        assert_eq!(jenkins(b"Character"), 0x833509aa);
        assert_eq!(jenkins_upper("Armor_TR_Shared_All_DS.dds"), 0xe0f49baa);
        assert_eq!(jenkins_upper("WORLDROOT"), 0xa2897232);
        assert_eq!(lookup2(b"Global.Text.273"), 0xd890bb50);
        assert_eq!(lookup2(b"Global.Text.45"), 0x00042fc0);
        assert_eq!(lookup2(b"Global.Text.1234567"), 0xee0ac466);
    }
}
