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

use crate::tl::generated::types;
use crate::tl::primitives::TlBytes;
use num_bigint::BigUint;
use num_traits::Zero;
use rand::RngCore;
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PasswordError {
    #[error("unsupported password KDF algorithm")]
    UnsupportedAlgorithm,
    #[error("password SRP fields are missing")]
    MissingSrpFields,
}

fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    for part in parts {
        h.update(part);
    }
    h.finalize().into()
}

fn xor(a: [u8; 32], b: [u8; 32]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for i in 0..32 {
        out[i] = a[i] ^ b[i];
    }
    out
}

fn bigint(bytes: &[u8]) -> BigUint {
    BigUint::from_bytes_be(bytes)
}

/// SRP values are fixed-width 256-byte big-endian in Telegram's protocol
/// (pyroblack's itob is `i.to_bytes(256, "big")` — k, the M1 inputs and the
/// transmitted A all use the padded form; minimal-length encoding makes the
/// server compute a different M1 and reject correct passwords).
fn bytes256(value: &BigUint) -> Vec<u8> {
    let raw = value.to_bytes_be();
    if raw.len() >= 256 {
        return raw;
    }
    let mut padded = vec![0u8; 256 - raw.len()];
    padded.extend_from_slice(&raw);
    padded
}

fn password_hash(
    algo: &types::ctor::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow,
    password: &str,
) -> [u8; 32] {
    let hash1 = sha256(&[&algo.salt1.0, password.as_bytes(), &algo.salt1.0]);
    let hash2 = sha256(&[&algo.salt2.0, &hash1, &algo.salt2.0]);
    let mut hash3 = [0u8; 64];
    pbkdf2::pbkdf2_hmac::<sha2::Sha512>(&hash2, &algo.salt1.0, 100_000, &mut hash3);
    sha256(&[&algo.salt2.0, &hash3, &algo.salt2.0])
}

pub fn compute_password_check(
    password_state: &types::ctor::AccountPassword,
    password: &str,
) -> Result<types::InputCheckPasswordSRP, PasswordError> {
    let Some(algo) = password_state.current_algo.as_deref() else {
        return Err(PasswordError::MissingSrpFields);
    };
    let types::PasswordKdfAlgo::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow(
        algo,
    ) = algo
    else {
        return Err(PasswordError::UnsupportedAlgorithm);
    };
    let (Some(srp_b), Some(srp_id)) = (&password_state.srp__b, password_state.srp_id) else {
        return Err(PasswordError::MissingSrpFields);
    };

    let p_bytes = algo.p.0.clone();
    let p = bigint(&p_bytes);
    let g = BigUint::from(algo.g as u32);
    let g_bytes = bytes256(&g);
    let b_bytes = srp_b.0.clone();
    let b = bigint(&b_bytes);
    let x_bytes = password_hash(algo, password);
    let x = bigint(&x_bytes);
    let g_x = g.modpow(&x, &p);
    let k = bigint(&sha256(&[&p_bytes, &g_bytes]));
    let kg_x = (k * g_x) % &p;

    let (a_bytes, a_random, u) = loop {
        let mut random = [0u8; 256];
        rand::rng().fill_bytes(&mut random);
        let a = bigint(&random);
        let a_pub = g.modpow(&a, &p);
        let a_pub_bytes = bytes256(&a_pub);
        let u = bigint(&sha256(&[&a_pub_bytes, &b_bytes]));
        if !u.is_zero() {
            break (a_pub_bytes, a, u);
        }
    };

    let g_b = if b >= kg_x {
        (b - kg_x) % &p
    } else {
        (&p + b - kg_x) % &p
    };
    let ux = u * x;
    let exponent = a_random + ux;
    let s = g_b.modpow(&exponent, &p);
    let s_bytes = bytes256(&s);
    let k_bytes = sha256(&[&s_bytes]);
    let m1 = sha256(&[
        &xor(sha256(&[&p_bytes]), sha256(&[&g_bytes])),
        &sha256(&[&algo.salt1.0]),
        &sha256(&[&algo.salt2.0]),
        &a_bytes,
        &b_bytes,
        &k_bytes,
    ]);

    Ok(types::InputCheckPasswordSRP::InputCheckPasswordSRP(
        types::ctor::InputCheckPasswordSRP {
            srp_id,
            a: TlBytes(a_bytes),
            m1: TlBytes(m1.to_vec()),
        },
    ))
}

/// The empty-password check for accounts without 2FA yet.
pub fn empty_password_check() -> types::InputCheckPasswordSRP {
    types::InputCheckPasswordSRP::InputCheckPasswordEmpty(types::ctor::InputCheckPasswordEmpty {})
}

/// Build `account.PasswordInputSettings` for setting/removing 2FA.
/// `current_algo` must come from the live `account.Password` state — the
/// group constants (g, p) are per-account. `new_password: None` removes 2FA.
pub fn build_new_settings(
    kdf_template: Option<&types::PasswordKdfAlgo>,
    new_password: Option<&str>,
    hint: &str,
) -> Result<types::AccountPasswordInputSettings, PasswordError> {
    let (new_algo, new_hash) = match new_password {
        Some(password) => {
            let types::PasswordKdfAlgo::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow(
                template,
            ) = kdf_template.ok_or(PasswordError::MissingSrpFields)?
            else {
                return Err(PasswordError::UnsupportedAlgorithm);
            };
            // Telegram's SRP specification: append 32 sufficiently random
            // bytes to the server-provided salt1; salt2 stays unchanged.
            let mut salt1 = template.salt1.0.clone();
            let mut extension = [0u8; 32];
            rand::rng().fill_bytes(&mut extension);
            salt1.extend_from_slice(&extension);
            let algo =
                types::ctor::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow {
                    salt1: TlBytes(salt1),
                    salt2: template.salt2.clone(),
                    g: template.g,
                    p: template.p.clone(),
                };
            // The transmitted hash is v = pow(g, x) mod p padded to 2048
            // bits, not the raw password hash x.
            let x = password_hash(&algo, password);
            let p = bigint(&algo.p.0);
            let g = BigUint::from(algo.g as u32);
            let v = g.modpow(&bigint(&x), &p);
            (
                Some(types::PasswordKdfAlgo::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow(
                    algo,
                )),
                Some(TlBytes(bytes256(&v))),
            )
        }
        // Removal: an explicitly present but empty hash, with the unknown
        // KDF constructor, as Telegram's SRP documentation specifies.
        None => (
            Some(types::PasswordKdfAlgo::PasswordKdfAlgoUnknown(
                types::ctor::PasswordKdfAlgoUnknown {},
            )),
            Some(TlBytes(vec![])),
        ),
    };
    Ok(
        types::AccountPasswordInputSettings::AccountPasswordInputSettings(
            types::ctor::AccountPasswordInputSettings {
                new_algo: new_algo.map(Box::new),
                new_password_hash: new_hash,
                hint: Some(hint.to_string()),
                email: None,
                new_secure_settings: None,
            },
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn template_algo() -> types::PasswordKdfAlgo {
        types::ctor::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow {
            salt1: TlBytes(vec![7; 4]),
            salt2: TlBytes(vec![9; 4]),
            g: 5,
            // A fixed 256-bit prime (2^255 - 2^32 - 977, a well-known prime
            // used in secp256k1's field). Small toy moduli make g^x mod p
            // collapse into a handful of values, so assertions that two runs
            // produce different verifiers fail by coincidence — with p=23
            // roughly one run in eight. Anything realistically large keeps
            // the arithmetic checks valid without that flakiness.
            // secp256k1 field prime: FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEFFFFFC2F
            p: TlBytes(vec![
                0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                0xff, 0xff, 0xff, 0xfe, 0xff, 0xff, 0xfc, 0x2f,
            ]),
        }
        .into()
    }

    #[test]
    fn new_password_settings_store_padded_modpow_hash_not_raw_kdf_output() {
        let settings = build_new_settings(Some(&template_algo()), Some("correct horse"), "hint")
            .expect("settings");
        let types::AccountPasswordInputSettings::AccountPasswordInputSettings(value) = settings;
        let types::PasswordKdfAlgo::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow(
            algo,
        ) = value.new_algo.as_deref().unwrap()
        else {
            panic!("expected modpow KDF algorithm");
        };

        // salt1 keeps the server prefix and gains exactly 32 random bytes;
        // salt2 is the server value unchanged.
        assert!(algo.salt1.0.starts_with(&[7; 4]));
        assert_eq!(algo.salt1.0.len(), 36);
        assert_eq!(algo.salt2.0, vec![9; 4]);

        let hash = value.new_password_hash.clone().expect("hash present");
        assert_eq!(
            hash.0.len(),
            256,
            "the stored verifier is padded to 2048 bits"
        );

        // The stored value is v = pow(g, x) mod p computed from the output
        // algorithm, never the raw 32-byte password hash x.
        let x = password_hash(algo, "correct horse");
        let p = bigint(&algo.p.0);
        let g = BigUint::from(algo.g as u32);
        let expected = g.modpow(&bigint(&x), &p);
        assert_eq!(bigint(&hash.0), expected);
        assert_ne!(
            &hash.0[..32],
            &x[..],
            "raw password hash must not be stored"
        );

        // Two runs use different random salt extensions.
        let again = build_new_settings(Some(&template_algo()), Some("correct horse"), "hint")
            .expect("settings");
        let types::AccountPasswordInputSettings::AccountPasswordInputSettings(other) = again;
        assert_ne!(value.new_password_hash, other.new_password_hash);
    }

    #[test]
    fn removal_settings_use_empty_present_hash_and_unknown_algo() {
        let settings = build_new_settings(Some(&template_algo()), None, "").expect("settings");
        let types::AccountPasswordInputSettings::AccountPasswordInputSettings(value) = settings;
        assert!(matches!(
            value.new_algo.as_deref(),
            Some(types::PasswordKdfAlgo::PasswordKdfAlgoUnknown(_))
        ));
        assert_eq!(
            value.new_password_hash.as_ref().map(|hash| hash.0.len()),
            Some(0)
        );
        assert_eq!(value.hint.as_deref(), Some(""));
    }

    #[test]
    fn unsupported_or_missing_algorithm_is_rejected() {
        assert!(matches!(
            build_new_settings(None, Some("x"), ""),
            Err(PasswordError::MissingSrpFields)
        ));
        let unknown: types::PasswordKdfAlgo = types::ctor::PasswordKdfAlgoUnknown {}.into();
        assert!(matches!(
            build_new_settings(Some(&unknown), Some("x"), ""),
            Err(PasswordError::UnsupportedAlgorithm)
        ));
    }
}
