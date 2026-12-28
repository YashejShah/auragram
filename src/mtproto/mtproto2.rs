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

use super::crypto::{CryptoError, ige256_decrypt_inplace, ige256_encrypt_inplace, sha256};
use super::transport::MAX_FRAME_SIZE;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MtprotoError {
    #[error(transparent)]
    Crypto(#[from] CryptoError),
    #[error("invalid packet length")]
    InvalidLength,
    #[error("auth key id mismatch")]
    AuthKeyIdMismatch,
    #[error("session id mismatch")]
    SessionIdMismatch,
    #[error("message key mismatch")]
    MsgKeyMismatch,
    #[error("invalid message padding")]
    InvalidPadding,
}

pub fn auth_key_id(auth_key: &[u8; 256]) -> [u8; 8] {
    use sha1::{Digest, Sha1};
    let digest = Sha1::digest(auth_key);
    let mut out = [0u8; 8];
    out.copy_from_slice(&digest[12..20]);
    out
}

pub fn kdf(auth_key: &[u8; 256], msg_key: &[u8; 16], outgoing: bool) -> ([u8; 32], [u8; 32]) {
    let x = if outgoing { 0 } else { 8 };
    let sha256_a = sha256(&[msg_key, &auth_key[x..x + 36]]);
    let sha256_b = sha256(&[&auth_key[x + 40..x + 76], msg_key]);

    let mut aes_key = [0u8; 32];
    aes_key[..8].copy_from_slice(&sha256_a[..8]);
    aes_key[8..24].copy_from_slice(&sha256_b[8..24]);
    aes_key[24..].copy_from_slice(&sha256_a[24..]);

    let mut aes_iv = [0u8; 32];
    aes_iv[..8].copy_from_slice(&sha256_b[..8]);
    aes_iv[8..24].copy_from_slice(&sha256_a[8..24]);
    aes_iv[24..].copy_from_slice(&sha256_b[24..]);
    (aes_key, aes_iv)
}

/// Transport-prefix length (Intermediate mode): 4 length bytes, 8 auth key
/// id bytes, 16 message key bytes. The plaintext header is another 32 bytes.
pub const FRAME_PREFIX_LEN: usize = 4 + 8 + 16;
pub const PLAIN_HEADER_LEN: usize = 32;

/// Build the unencrypted frame: serialize the body directly behind the
/// plaintext header with the Intermediate transport prefix reserved, pad, and
/// fill every plaintext header field. Splitting this from `seal_frame` lets
/// callers serialize large payloads into their final resting place (one copy
/// total) and then hand the owned frame to a blocking thread for the heavy
/// hash-and-encrypt phase.
pub fn frame_plaintext<F>(
    msg_id: i64,
    seq_no: i32,
    salt: i64,
    session_id: &[u8; 8],
    body_len_hint: usize,
    write_body: F,
) -> Vec<u8>
where
    F: FnOnce(&mut Vec<u8>),
{
    let prefix = FRAME_PREFIX_LEN + PLAIN_HEADER_LEN;
    let mut frame = Vec::with_capacity(prefix + body_len_hint + 32);
    frame.resize(prefix, 0);
    write_body(&mut frame);
    let body_len = frame.len() - prefix;
    let plaintext_len = PLAIN_HEADER_LEN + body_len;
    let padding_len = (16 - ((plaintext_len + 12) % 16)) % 16 + 12;
    let padding_start = frame.len();
    frame.resize(padding_start + padding_len, 0);
    rand::RngCore::fill_bytes(&mut rand::rng(), &mut frame[padding_start..]);
    let plain = FRAME_PREFIX_LEN;
    frame[plain..plain + 8].copy_from_slice(&salt.to_le_bytes());
    frame[plain + 8..plain + 16].copy_from_slice(session_id);
    frame[plain + 16..plain + 24].copy_from_slice(&msg_id.to_le_bytes());
    frame[plain + 24..plain + 28].copy_from_slice(&seq_no.to_le_bytes());
    frame[plain + 28..plain + 32].copy_from_slice(&(body_len as i32).to_le_bytes());
    frame
}

/// Hash, key, and encrypt a frame built by `frame_plaintext` in place, then
/// fill the transport prefix. This is the CPU-heavy phase and is safe to run
/// on a blocking thread: it touches only the owned frame.
pub fn seal_frame(
    mut frame: Vec<u8>,
    auth_key: &[u8; 256],
    auth_key_id: &[u8; 8],
) -> Result<Vec<u8>, MtprotoError> {
    let digest = sha256(&[&auth_key[88..120], &frame[FRAME_PREFIX_LEN..]]);
    let mut msg_key = [0u8; 16];
    msg_key.copy_from_slice(&digest[8..24]);
    let (aes_key, aes_iv) = kdf(auth_key, &msg_key, true);
    ige256_encrypt_inplace(&mut frame[FRAME_PREFIX_LEN..], &aes_key, &aes_iv)?;
    frame[4..12].copy_from_slice(auth_key_id);
    frame[12..28].copy_from_slice(&msg_key);
    let payload_len = frame.len() as i32 - 4;
    frame[..4].copy_from_slice(&payload_len.to_le_bytes());
    Ok(frame)
}

pub fn pack_serialized(
    msg_id: i64,
    seq_no: i32,
    body: &[u8],
    salt: i64,
    session_id: &[u8; 8],
    auth_key: &[u8; 256],
    auth_key_id: &[u8; 8],
) -> Result<Vec<u8>, MtprotoError> {
    let frame = frame_plaintext(msg_id, seq_no, salt, session_id, body.len(), |out| {
        out.extend_from_slice(body)
    });
    let sealed = seal_frame(frame, auth_key, auth_key_id)?;
    // Historical shape: callers expect the packet without the 4-byte
    // Intermediate length prefix.
    Ok(sealed[4..].to_vec())
}

#[derive(Debug, Clone)]
pub struct PlainMessage {
    pub msg_id: i64,
    pub seq_no: i32,
    /// Message body. Backed by the decrypted receive buffer, so cloning or
    /// slicing it never copies payload bytes.
    pub body: bytes::Bytes,
}

fn valid_encrypted_packet_len(len: usize) -> bool {
    (24 + 32..=MAX_FRAME_SIZE).contains(&len) && (len - 24) % 16 == 0
}

pub fn unpack(
    mut packet: bytes::BytesMut,
    session_id: &[u8; 8],
    auth_key: &[u8; 256],
    auth_key_id: &[u8; 8],
) -> Result<PlainMessage, MtprotoError> {
    if !valid_encrypted_packet_len(packet.len()) {
        return Err(MtprotoError::InvalidLength);
    }
    if &packet[..8] != auth_key_id {
        return Err(MtprotoError::AuthKeyIdMismatch);
    }
    let mut msg_key = [0u8; 16];
    msg_key.copy_from_slice(&packet[8..24]);
    let (aes_key, aes_iv) = kdf(auth_key, &msg_key, false);
    ige256_decrypt_inplace(&mut packet[24..], &aes_key, &aes_iv)?;
    // Plaintext layout inside packet[24..]: salt (8), session id (8),
    // message id (8), seq no (4), body length (4), body, padding.
    let plain_len = packet.len() - 24;
    if plain_len < 32 + 12 {
        return Err(MtprotoError::InvalidLength);
    }
    let (msg_id, seq_no, length, padding_len) = {
        let plain = &packet[24..];
        if &plain[8..16] != session_id {
            return Err(MtprotoError::SessionIdMismatch);
        }
        let digest = sha256(&[&auth_key[96..128], plain]);
        if digest[8..24] != msg_key {
            return Err(MtprotoError::MsgKeyMismatch);
        }
        let msg_id = i64::from_le_bytes(plain[16..24].try_into().unwrap());
        let seq_no = i32::from_le_bytes(plain[24..28].try_into().unwrap());
        let length = i32::from_le_bytes(plain[28..32].try_into().unwrap()) as usize;
        let payload_len = plain.len() - 32;
        if length > payload_len {
            return Err(MtprotoError::InvalidLength);
        }
        let padding_len = payload_len - length;
        if !(12..=1024).contains(&padding_len) || payload_len % 4 != 0 {
            return Err(MtprotoError::InvalidPadding);
        }
        (msg_id, seq_no, length, padding_len)
    };
    let _ = padding_len;
    // Hand out a reference-counted slice of the decrypted receive buffer
    // instead of shifting the plaintext with memmoves.
    let body_start = 24 + 32;
    let body_end = body_start + length;
    let backing = packet.freeze();
    let body = backing.slice(body_start..body_end);
    Ok(PlainMessage {
        msg_id,
        seq_no,
        body,
    })
}

pub fn plaintext_message(msg_id: i64, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(20 + body.len());
    out.extend_from_slice(&0i64.to_le_bytes());
    out.extend_from_slice(&msg_id.to_le_bytes());
    out.extend_from_slice(&(body.len() as i32).to_le_bytes());
    out.extend_from_slice(body);
    out
}

pub fn parse_plaintext_message(packet: &[u8]) -> Result<(i64, Vec<u8>), MtprotoError> {
    if packet.len() < 20 || packet[..8] != [0u8; 8] {
        return Err(MtprotoError::InvalidLength);
    }
    let msg_id = i64::from_le_bytes(packet[8..16].try_into().unwrap());
    let len = i32::from_le_bytes(packet[16..20].try_into().unwrap()) as usize;
    if packet.len() != 20 + len {
        return Err(MtprotoError::InvalidLength);
    }
    Ok((msg_id, packet[20..].to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_roundtrip() {
        use super::super::crypto::random_bytes;
        let auth_key = random_bytes::<256>();
        let id = auth_key_id(&auth_key);
        let session = random_bytes::<8>();
        let body = b"test-body".repeat(100);

        // Build a server-direction packet: msg_key uses auth_key[96..128] and
        // the x=8 KDF half. This is what unpack() expects to receive.
        let mut data = Vec::new();
        data.extend_from_slice(&99i64.to_le_bytes());
        data.extend_from_slice(&session);
        data.extend_from_slice(&12345i64.to_le_bytes());
        data.extend_from_slice(&2i32.to_le_bytes());
        data.extend_from_slice(&(body.len() as i32).to_le_bytes());
        data.extend_from_slice(&body);
        let padding_len = (16 - ((data.len() + 12) % 16)) % 16 + 12;
        data.extend_from_slice(&vec![7u8; padding_len]);
        let digest = sha256(&[&auth_key[96..128], &data]);
        let mut msg_key = [0u8; 16];
        msg_key.copy_from_slice(&digest[8..24]);
        let (key, iv) = kdf(&auth_key, &msg_key, false);
        let mut encrypted = data.clone();
        super::super::crypto::ige256_encrypt_inplace(&mut encrypted, &key, &iv).unwrap();
        let mut packet = Vec::new();
        packet.extend_from_slice(&id);
        packet.extend_from_slice(&msg_key);
        packet.extend_from_slice(&encrypted);

        let msg = unpack(bytes::BytesMut::from(&packet[..]), &session, &auth_key, &id).unwrap();
        assert_eq!(msg.msg_id, 12345);
        assert_eq!(msg.seq_no, 2);
        assert_eq!(msg.body, body);
    }

    #[test]
    fn encrypted_packet_len_bounds_alignment_and_transport_limit() {
        assert!(valid_encrypted_packet_len(24 + 32));
        assert!(!valid_encrypted_packet_len(24 + 31));
        assert!(!valid_encrypted_packet_len(24 + 33));
        assert!(valid_encrypted_packet_len(MAX_FRAME_SIZE - 8));
        assert!(!valid_encrypted_packet_len(MAX_FRAME_SIZE + 8));
        assert!(!valid_encrypted_packet_len(MAX_FRAME_SIZE - 7));
    }

    #[test]
    fn plaintext_roundtrip() {
        let packet = plaintext_message(42, b"abc");
        let (id, body) = parse_plaintext_message(&packet).unwrap();
        assert_eq!(id, 42);
        assert_eq!(body, b"abc");
    }
}
