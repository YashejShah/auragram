//  auragram - Telegram MTProto API Client Library for Rust
//  Copyright (C) 2026-present irisXDR <https://github.com/irisXDR>
//
//  This file is part of auragram.
//
//  auragram is free software: you can redistribute it and/or modify
//  it under the terms of the GNU Affero General Public License v3.0 as published
//  by the Free Software Foundation, either version 3 of the License, or
//  (at your option) any later version.
//
//  auragram is distributed in the hope that it will be useful,
//  but WITHOUT ANY WARRANTY; without even the implied warranty of
//  MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//  GNU Affero General Public License v3.0 for more details.
//
//  auragram is inspired from Pyroblack <https://github.com/eymarv/pyroblack>
//
//  You should have received a copy of the GNU Affero General Public License v3.0
//  along with auragram.  If not, see <http://www.gnu.org/licenses/>.

//! AES-256 implemented directly on aarch64 NEON cryptographic intrinsics
//! with runtime feature detection. The per-block abstraction of the
//! RustCrypto `aes` crate forces every block through a memory round trip and
//! a dispatch boundary, which costs a large fraction of the serial IGE chain;
//! fusing the rounds into the IGE loop keeps the whole chain in SIMD
//! registers. The key expansion applies the standard Rijndael column
//! recurrence, using `vaeseq_u8` with a zero round key as the S-box oracle,
//! the same well-known technique the RustCrypto backends use.

#![cfg(target_arch = "aarch64")]

use core::arch::aarch64::*;

#[inline(always)]
fn have_aes() -> bool {
    // The detection result is cached after the first call.
    std::arch::is_aarch64_feature_detected!("aes")
}

pub fn aes_hw_available() -> bool {
    have_aes()
}

const ROUND_CONSTS: [u32; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

/// S-box applied to each byte of a word, using a single AES encryption round
/// with an all-zero round key as the substitution oracle.
#[target_feature(enable = "aes")]
unsafe fn sub_word(input: u32) -> u32 {
    unsafe {
        let v = vreinterpretq_u8_u32(vdupq_n_u32(input));
        let subbed = vaeseq_u8(v, vdupq_n_u8(0));
        vgetq_lane_u32(vreinterpretq_u32_u8(subbed), 0)
    }
}

/// AES-256 key expansion producing the 15 round keys for encryption and the
/// inverse-cipher-equivalent round keys for decryption.
#[target_feature(enable = "aes")]
unsafe fn expand_keys(key: &[u8; 32]) -> ([uint8x16_t; 15], [uint8x16_t; 15]) {
    unsafe {
        let mut enc_keys = [vdupq_n_u8(0); 15];
        let columns = &mut *(enc_keys.as_mut_ptr() as *mut [u32; 60]);
        for (i, chunk) in key.chunks_exact(4).enumerate() {
            columns[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        // AES-256: NK = 8 columns of key material, 60 columns total.
        for i in 8..60 {
            let mut word = columns[i - 1];
            if i % 8 == 0 {
                word = sub_word(word).rotate_right(8) ^ ROUND_CONSTS[i / 8 - 1];
            } else if i % 8 == 4 {
                word = sub_word(word);
            }
            columns[i] = columns[i - 8] ^ word;
        }
        let mut dec_keys = [vdupq_n_u8(0); 15];
        for i in 0..15 {
            let k = enc_keys[14 - i];
            dec_keys[i] = if i == 0 || i == 14 { k } else { vaesimcq_u8(k) };
        }
        (enc_keys, dec_keys)
    }
}

pub struct Aes256Neon {
    enc_keys: [uint8x16_t; 15],
    dec_keys: [uint8x16_t; 15],
}

// The round key registers are plain integer vectors; moving them across
// threads is no different from moving a [u8; 16].
unsafe impl Send for Aes256Neon {}
unsafe impl Sync for Aes256Neon {}

impl Aes256Neon {
    /// # Safety
    /// Requires the `aes` target feature; only construct after
    /// `aes_hw_available()` returned true.
    #[target_feature(enable = "aes")]
    pub unsafe fn new(key: &[u8; 32]) -> Self {
        unsafe {
            let (enc_keys, dec_keys) = expand_keys(key);
            Self { enc_keys, dec_keys }
        }
    }
}

/// AES-256 encryption rounds over register state: 13 full rounds plus the
/// final round, matching the serial structure of the cipher exactly.
#[target_feature(enable = "aes")]
#[inline]
unsafe fn encrypt_rounds(enc_keys: &[uint8x16_t; 15], input: uint8x16_t) -> uint8x16_t {
    unsafe {
        let mut b = input;
        for &k in &enc_keys[..13] {
            b = vaeseq_u8(b, k);
            b = vaesmcq_u8(b);
        }
        b = vaeseq_u8(b, enc_keys[13]);
        veorq_u8(b, enc_keys[14])
    }
}

#[target_feature(enable = "aes")]
#[inline]
unsafe fn decrypt_rounds(dec_keys: &[uint8x16_t; 15], input: uint8x16_t) -> uint8x16_t {
    unsafe {
        let mut b = input;
        for &k in &dec_keys[..13] {
            b = vaesdq_u8(b, k);
            b = vaesimcq_u8(b);
        }
        b = vaesdq_u8(b, dec_keys[13]);
        veorq_u8(b, dec_keys[14])
    }
}

/// AES-256 IGE encryption over `data` in place.
///
/// # Safety
/// Requires the `aes` target feature; only call after `aes_hw_available()`.
#[target_feature(enable = "aes")]
pub unsafe fn ige256_encrypt_inplace(data: &mut [u8], key: &[u8; 32], iv: &[u8; 32]) {
    unsafe {
        let cipher = Aes256Neon::new(key);
        let mut iv1 = vld1q_u8(iv.as_ptr());
        let mut iv2 = vld1q_u8(iv.as_ptr().add(16));
        for chunk in data.chunks_exact_mut(16) {
            let p = vld1q_u8(chunk.as_ptr());
            let x = veorq_u8(p, iv1);
            let y = encrypt_rounds(&cipher.enc_keys, x);
            let c = veorq_u8(y, iv2);
            vst1q_u8(chunk.as_mut_ptr(), c);
            iv1 = c;
            iv2 = p;
        }
    }
}

/// AES-256 IGE decryption over `data` in place.
///
/// # Safety
/// Requires the `aes` target feature; only call after `aes_hw_available()`.
#[target_feature(enable = "aes")]
pub unsafe fn ige256_decrypt_inplace(data: &mut [u8], key: &[u8; 32], iv: &[u8; 32]) {
    unsafe {
        let cipher = Aes256Neon::new(key);
        let mut iv1 = vld1q_u8(iv.as_ptr());
        let mut iv2 = vld1q_u8(iv.as_ptr().add(16));
        for chunk in data.chunks_exact_mut(16) {
            let c = vld1q_u8(chunk.as_ptr());
            let x = veorq_u8(c, iv2);
            let y = decrypt_rounds(&cipher.dec_keys, x);
            let p = veorq_u8(y, iv1);
            vst1q_u8(chunk.as_mut_ptr(), p);
            iv1 = c;
            iv2 = p;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neon_matches_reference_vectors() {
        if !aes_hw_available() {
            return;
        }
        use aes::Aes256;
        use aes::cipher::{BlockCipherEncrypt, KeyInit, array::Array};
        let key = [7u8; 32];
        let cipher = unsafe { Aes256Neon::new(&key) };
        let reference = Aes256::new_from_slice(&key).unwrap();
        for seed in 0u8..8 {
            let plain = [seed.wrapping_mul(37).wrapping_add(1); 16];
            // Encrypt through the fused rounds and compare with the crate.
            let input = unsafe { vld1q_u8(plain.as_ptr()) };
            let encrypted = unsafe { encrypt_rounds(&cipher.enc_keys, input) };
            let mut out = [0u8; 16];
            unsafe { vst1q_u8(out.as_mut_ptr(), encrypted) };
            let mut reference_block = Array::from(plain);
            reference.encrypt_block(&mut reference_block);
            assert_eq!(out, <[u8; 16]>::from(reference_block));
            let decrypted = unsafe { decrypt_rounds(&cipher.dec_keys, encrypted) };
            let mut back = [0u8; 16];
            unsafe { vst1q_u8(back.as_mut_ptr(), decrypted) };
            assert_eq!(back, plain);
        }
    }

    #[test]
    fn neon_ige_roundtrip_and_cross_implementation_match() {
        if !aes_hw_available() {
            return;
        }
        let mut key = [0u8; 32];
        let mut iv = [0u8; 32];
        for i in 0..32 {
            key[i] = i as u8;
            iv[i] = (i * 3 + 1) as u8;
        }
        let data: Vec<u8> = (0..4096u32).map(|i| (i % 251) as u8).collect();
        let mut neon_buf = data.clone();
        unsafe { ige256_encrypt_inplace(&mut neon_buf, &key, &iv) };
        let mut reference = data.clone();
        crate::mtproto::crypto::ige256_encrypt_inplace_soft(&mut reference, &key, &iv).unwrap();
        assert_eq!(neon_buf, reference);
        let mut decrypted = neon_buf.clone();
        unsafe { ige256_decrypt_inplace(&mut decrypted, &key, &iv) };
        assert_eq!(decrypted, data);
        let mut reference_plain = neon_buf.clone();
        crate::mtproto::crypto::ige256_decrypt_inplace_soft(&mut reference_plain, &key, &iv)
            .unwrap();
        assert_eq!(reference_plain, data);
    }
}
