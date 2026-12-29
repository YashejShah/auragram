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

//! AES-256 implemented directly on x86 AES-NI intrinsics with runtime feature
//! detection. The RustCrypto `aes` crate's runtime dispatch does not reliably
//! engage its hardware backend on x86_64 (its parallel-block throughput is
//! indistinguishable from the soft fallback unless the user compiles with
//! `-C target-feature=+aes`, which library consumers cannot be asked to do),
//! so the hot MTProto paths call these intrinsics when the CPU supports them
//! and fall back to the portable crate otherwise.

#![cfg(target_arch = "x86_64")]

use core::arch::x86_64::*;

#[inline(always)]
fn have_aesni() -> bool {
    // is_x86_feature_detected caches the cpuid result after the first call.
    std::arch::is_x86_feature_detected!("aes")
}

pub fn aesni_available() -> bool {
    have_aesni()
}

#[derive(Clone, Copy)]
pub struct Aes256Ni {
    enc_keys: [__m128i; 15],
    dec_keys: [__m128i; 15],
}

// The key schedule registers are plain integer vectors; moving them across
// threads is no different from moving a [u8; 16].
unsafe impl Send for Aes256Ni {}
unsafe impl Sync for Aes256Ni {}

#[target_feature(enable = "aes")]
unsafe fn keygen_assist1(a: __m128i, b: __m128i) -> __m128i {
    let mut x = a;
    let b2 = _mm_shuffle_epi32(b, 0xff);
    x = _mm_xor_si128(x, _mm_slli_si128(x, 4));
    x = _mm_xor_si128(x, _mm_slli_si128(x, 4));
    x = _mm_xor_si128(x, _mm_slli_si128(x, 4));
    _mm_xor_si128(x, b2)
}

#[target_feature(enable = "aes")]
unsafe fn keygen_assist2(a: __m128i, b: __m128i) -> __m128i {
    let mut x = a;
    let b2 = _mm_shuffle_epi32(b, 0xaa);
    x = _mm_xor_si128(x, _mm_slli_si128(x, 4));
    x = _mm_xor_si128(x, _mm_slli_si128(x, 4));
    x = _mm_xor_si128(x, _mm_slli_si128(x, 4));
    _mm_xor_si128(x, b2)
}

#[target_feature(enable = "aes")]
unsafe fn expand_keys(key: &[u8; 32]) -> ([__m128i; 15], [__m128i; 15]) {
    unsafe {
        let mut keys = [_mm_setzero_si128(); 15];
        let mut a = _mm_loadu_si128(key.as_ptr() as *const __m128i);
        let mut b = _mm_loadu_si128(key.as_ptr().add(16) as *const __m128i);
        keys[0] = a;
        keys[1] = b;
        macro_rules! expand {
            ($rcon:expr, $idx:expr, $more:expr) => {{
                let t = _mm_aeskeygenassist_si128(b, $rcon);
                a = keygen_assist1(a, t);
                keys[$idx] = a;
                if $more {
                    let t2 = _mm_aeskeygenassist_si128(a, 0x00);
                    b = keygen_assist2(b, t2);
                    keys[$idx + 1] = b;
                }
            }};
        }
        expand!(0x01, 2, true);
        expand!(0x02, 4, true);
        expand!(0x04, 6, true);
        expand!(0x08, 8, true);
        expand!(0x10, 10, true);
        expand!(0x20, 12, true);
        expand!(0x40, 14, false);
        let mut dec = [_mm_setzero_si128(); 15];
        dec[0] = keys[14];
        for i in 1..14 {
            dec[i] = _mm_aesimc_si128(keys[14 - i]);
        }
        dec[14] = keys[0];
        (keys, dec)
    }
}

#[allow(dead_code)]
impl Aes256Ni {
    pub fn new(key: &[u8; 32]) -> Self {
        let (enc_keys, dec_keys) = unsafe { expand_keys(key) };
        Self { enc_keys, dec_keys }
    }

    /// Encrypt one 16-byte block.
    ///
    /// # Safety
    /// Requires the `aes` target feature; only call after `aesni_available()`.
    #[target_feature(enable = "aes")]
    pub unsafe fn encrypt_block(&self, block: &mut [u8; 16]) {
        unsafe {
            let mut x = _mm_loadu_si128(block.as_ptr() as *const __m128i);
            x = _mm_xor_si128(x, self.enc_keys[0]);
            for i in 1..14 {
                x = _mm_aesenc_si128(x, self.enc_keys[i]);
            }
            x = _mm_aesenclast_si128(x, self.enc_keys[14]);
            _mm_storeu_si128(block.as_mut_ptr() as *mut __m128i, x);
        }
    }

    /// Decrypt one 16-byte block.
    ///
    /// # Safety
    /// Requires the `aes` target feature.
    #[target_feature(enable = "aes")]
    pub unsafe fn decrypt_block(&self, block: &mut [u8; 16]) {
        unsafe {
            let mut x = _mm_loadu_si128(block.as_ptr() as *const __m128i);
            x = _mm_xor_si128(x, self.dec_keys[0]);
            for i in 1..14 {
                x = _mm_aesdec_si128(x, self.dec_keys[i]);
            }
            x = _mm_aesdeclast_si128(x, self.dec_keys[14]);
            _mm_storeu_si128(block.as_mut_ptr() as *mut __m128i, x);
        }
    }
}

/// AES-256 IGE encryption over `data` in place.
///
/// # Safety
/// Requires the `aes` target feature; only call after `aesni_available()`.
#[target_feature(enable = "aes")]
pub unsafe fn ige256_encrypt_inplace(data: &mut [u8], key: &[u8; 32], iv: &[u8; 32]) {
    unsafe {
        let cipher = Aes256Ni::new(key);
        let mut iv1 = _mm_loadu_si128(iv.as_ptr() as *const __m128i);
        let mut iv2 = _mm_loadu_si128(iv.as_ptr().add(16) as *const __m128i);
        for chunk in data.chunks_exact_mut(16) {
            let p = _mm_loadu_si128(chunk.as_ptr() as *const __m128i);
            let x = _mm_xor_si128(p, iv1);
            let mut y = _mm_xor_si128(x, cipher.enc_keys[0]);
            for i in 1..14 {
                y = _mm_aesenc_si128(y, cipher.enc_keys[i]);
            }
            y = _mm_aesenclast_si128(y, cipher.enc_keys[14]);
            let c = _mm_xor_si128(y, iv2);
            _mm_storeu_si128(chunk.as_mut_ptr() as *mut __m128i, c);
            iv1 = c;
            iv2 = p;
        }
    }
}

/// AES-256 IGE decryption over `data` in place.
///
/// # Safety
/// Requires the `aes` target feature; only call after `aesni_available()`.
#[target_feature(enable = "aes")]
pub unsafe fn ige256_decrypt_inplace(data: &mut [u8], key: &[u8; 32], iv: &[u8; 32]) {
    unsafe {
        let cipher = Aes256Ni::new(key);
        let mut iv1 = _mm_loadu_si128(iv.as_ptr() as *const __m128i);
        let mut iv2 = _mm_loadu_si128(iv.as_ptr().add(16) as *const __m128i);
        for chunk in data.chunks_exact_mut(16) {
            let c = _mm_loadu_si128(chunk.as_ptr() as *const __m128i);
            let x = _mm_xor_si128(c, iv2);
            let mut y = _mm_xor_si128(x, cipher.dec_keys[0]);
            for i in 1..14 {
                y = _mm_aesdec_si128(y, cipher.dec_keys[i]);
            }
            y = _mm_aesdeclast_si128(y, cipher.dec_keys[14]);
            let p = _mm_xor_si128(y, iv1);
            _mm_storeu_si128(chunk.as_mut_ptr() as *mut __m128i, p);
            iv1 = c;
            iv2 = p;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ni_matches_reference_vectors() {
        if !aesni_available() {
            return;
        }
        // NIST-style AES-256 known-answer check against the portable crate.
        use aes::Aes256;
        use aes::cipher::{BlockCipherEncrypt, KeyInit, array::Array};
        let key = [7u8; 32];
        let cipher = Aes256Ni::new(&key);
        let reference = Aes256::new_from_slice(&key).unwrap();
        for seed in 0u8..8 {
            let mut block = [seed.wrapping_mul(37).wrapping_add(1); 16];
            let mut reference_block = Array::from(block);
            reference.encrypt_block(&mut reference_block);
            unsafe { cipher.encrypt_block(&mut block) };
            assert_eq!(block, <[u8; 16]>::from(reference_block));
            let mut roundtrip = block;
            unsafe { cipher.decrypt_block(&mut roundtrip) };
            assert_eq!(roundtrip, [seed.wrapping_mul(37).wrapping_add(1); 16]);
        }
    }

    #[test]
    fn ni_ige_roundtrip_and_cross_implementation_match() {
        if !aesni_available() {
            return;
        }
        let mut key = [0u8; 32];
        let mut iv = [0u8; 32];
        for i in 0..32 {
            key[i] = i as u8;
            iv[i] = (i * 3 + 1) as u8;
        }
        let data: Vec<u8> = (0..4096u32).map(|i| (i % 251) as u8).collect();
        let mut ni_buf = data.clone();
        unsafe { ige256_encrypt_inplace(&mut ni_buf, &key, &iv) };
        // Cross-check against the portable implementation used as fallback.
        let mut reference = data.clone();
        crate::mtproto::crypto::ige256_encrypt_inplace_soft(&mut reference, &key, &iv).unwrap();
        assert_eq!(ni_buf, reference);
        let mut decrypted = ni_buf.clone();
        unsafe { ige256_decrypt_inplace(&mut decrypted, &key, &iv) };
        assert_eq!(decrypted, data);
        // And the decrypt direction must match the portable decrypt too.
        let mut reference_plain = ni_buf.clone();
        crate::mtproto::crypto::ige256_decrypt_inplace_soft(&mut reference_plain, &key, &iv)
            .unwrap();
        assert_eq!(reference_plain, data);
    }
}
