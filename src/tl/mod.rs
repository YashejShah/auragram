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

//! Telegram TL runtime used by auragram's generated schema.

pub mod entities_gen;
pub mod error;
pub mod generated;
pub mod primitives;

pub use error::{TlError, TlResult};

/// Cursor over a TL byte slice.
pub type TlCursor<'a> = &'a mut &'a [u8];

/// Types that can be serialized without necessarily carrying a constructor id.
pub trait TlWrite {
    fn write_body(&self, out: &mut Vec<u8>);

    fn write_vec(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.write_body(&mut out);
        out
    }
}

/// Types that can be deserialized from a body with no leading constructor id.
pub trait TlRead: Sized {
    fn read_body(cur: &mut &[u8]) -> TlResult<Self>;
}

/// Shallow scan for entities embedded in an invoke response, mirroring
/// PyroBlack: responses carrying top-level `users`/`chats` constructor fields
/// expose them here so the client can cache access hashes automatically
/// instead of relying on every method to remember. Implementations are
/// generated for the schema types; the default finds nothing.
pub trait TlEntities {
    fn entity_users(&self) -> &[generated::types::User] {
        &[]
    }

    fn entity_chats(&self) -> &[generated::types::Chat] {
        &[]
    }
}

impl TlEntities for bool {}
impl TlEntities for i32 {}
impl TlEntities for i64 {}
impl TlEntities for u32 {}
impl TlEntities for u64 {}
impl TlEntities for f64 {}
impl TlEntities for String {}
impl<T> TlEntities for Vec<T> {}
// Option delegates like Box: an absent value scans empty, a present one
// scans its contents. A blanket empty impl here would silently swallow any
// future delegation routed through an optional field, the same shadowing
// trap the Box impl originally had.
impl<T: TlEntities> TlEntities for Option<T> {
    fn entity_users(&self) -> &[generated::types::User] {
        self.as_ref().map_or(&[], |inner| inner.entity_users())
    }

    fn entity_chats(&self) -> &[generated::types::Chat] {
        self.as_ref().map_or(&[], |inner| inner.entity_chats())
    }
}
impl<T: TlEntities> TlEntities for Box<T> {
    fn entity_users(&self) -> &[generated::types::User] {
        (**self).entity_users()
    }

    fn entity_chats(&self) -> &[generated::types::Chat] {
        (**self).entity_chats()
    }
}

/// A TL constructor or RPC function.
pub trait TlObject: TlWrite {
    const CONSTRUCTOR_ID: u32;

    fn write_object(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&Self::CONSTRUCTOR_ID.to_le_bytes());
        self.write_body(out);
    }

    fn object_vec(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64);
        self.write_object(&mut out);
        out
    }
}

/// A polymorphic TL type whose serialized form starts with a constructor id.
pub trait TlReadObject: Sized {
    fn read_object(cur: &mut &[u8]) -> TlResult<Self>;
}

pub fn take<'a>(cur: &mut &'a [u8], n: usize) -> TlResult<&'a [u8]> {
    if cur.len() < n {
        return Err(TlError::UnexpectedEof {
            needed: n,
            remaining: cur.len(),
        });
    }
    let (head, tail) = cur.split_at(n);
    *cur = tail;
    Ok(head)
}
