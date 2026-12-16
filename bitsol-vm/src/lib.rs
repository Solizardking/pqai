//! bitSOL VM v1: allocation-free policy validator, commitment and evaluator.
//!
//! Rust twin of `src/bitsol_vm.py`, checked against the same
//! `vectors/bitsol-vm-v1.json`. `#![no_std]`, no heap, bounded recursion
//! (depth <= 16) and bounded work (nodes <= 64), so it is shaped for an
//! on-chain host. It is a REFERENCE implementation: it does not verify any
//! signature (the caller passes the schemes it already verified), binds no
//! message or replay domain, has not been deployed to any chain, and is
//! unaudited.
//!
//! Encoding: `"BSVM" | 1 | expr` where
//! `0x01 SIG u16le | 0x02 ALL n e* | 0x03 ANY n e* | 0x04 THRESHOLD k n e* |
//!  0x05 BEFORE u64le | 0x06 AFTER u64le | 0x07 CHAIN u8`.
#![no_std]

use sha2::{Digest, Sha256};

pub const MAGIC: &[u8; 4] = b"BSVM";
pub const VERSION: u8 = 1;
pub const DOMAIN: &[u8] = b"bitsol-vm/policy/v1";
pub const MAX_DEPTH: usize = 16;
pub const MAX_NODES: usize = 64;
pub const MAX_CHILDREN: usize = 16;

const OP_SIG: u8 = 1;
const OP_ALL: u8 = 2;
const OP_ANY: u8 = 3;
const OP_THRESHOLD: u8 = 4;
const OP_BEFORE: u8 = 5;
const OP_AFTER: u8 = 6;
const OP_CHAIN: u8 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    BadMagic,
    BadVersion,
    Truncated,
    TrailingBytes,
    UnknownOpcode(u8),
    BadChildCount,
    BadThreshold,
    TooDeep,
    TooManyNodes,
}

/// Where a policy is being evaluated: a chain id and that chain's own clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    pub chain: u8,
    pub height: u64,
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
    nodes: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self.pos.checked_add(n).ok_or(Error::Truncated)?;
        let s = self.data.get(self.pos..end).ok_or(Error::Truncated)?;
        self.pos = end;
        Ok(s)
    }
    fn byte(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }
}

fn header(data: &[u8]) -> Result<Cursor<'_>, Error> {
    if data.len() < 4 || &data[..4] != MAGIC {
        return Err(Error::BadMagic);
    }
    if data.len() < 5 || data[4] != VERSION {
        return Err(Error::BadVersion);
    }
    Ok(Cursor { data, pos: 5, nodes: 0 })
}

/// Walk one expression. When `eval` is `Some`, returns whether it holds;
/// every child is always consumed so the cursor stays in sync (no short-circuit).
fn walk(
    c: &mut Cursor<'_>,
    depth: usize,
    eval: Option<(&[u16], Context)>,
) -> Result<bool, Error> {
    c.nodes += 1;
    if depth > MAX_DEPTH {
        return Err(Error::TooDeep);
    }
    if c.nodes > MAX_NODES {
        return Err(Error::TooManyNodes);
    }
    let op = c.byte()?;
    match op {
        OP_SIG => {
            let b = c.take(2)?;
            let scheme = u16::from_le_bytes([b[0], b[1]]);
            Ok(eval.map_or(false, |(v, _)| v.contains(&scheme)))
        }
        OP_ALL | OP_ANY | OP_THRESHOLD => {
            let k = if op == OP_THRESHOLD { c.byte()? as usize } else { 0 };
            let n = c.byte()? as usize;
            if !(1..=MAX_CHILDREN).contains(&n) {
                return Err(if op == OP_THRESHOLD { Error::BadThreshold } else { Error::BadChildCount });
            }
            if op == OP_THRESHOLD && !(1..=n).contains(&k) {
                return Err(Error::BadThreshold);
            }
            let mut ok = 0usize;
            for _ in 0..n {
                if walk(c, depth + 1, eval)? {
                    ok += 1;
                }
            }
            Ok(match op {
                OP_ALL => ok == n,
                OP_ANY => ok >= 1,
                _ => ok >= k,
            })
        }
        OP_BEFORE | OP_AFTER => {
            let b = c.take(8)?;
            let h = u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
            Ok(eval.map_or(false, |(_, ctx)| if op == OP_BEFORE { ctx.height < h } else { ctx.height >= h }))
        }
        OP_CHAIN => {
            let ch = c.byte()?;
            Ok(eval.map_or(false, |(_, ctx)| ctx.chain == ch))
        }
        other => Err(Error::UnknownOpcode(other)),
    }
}

/// Reject anything that is not exactly one canonical v1 policy.
pub fn validate(policy: &[u8]) -> Result<(), Error> {
    let mut c = header(policy)?;
    walk(&mut c, 1, None)?;
    if c.pos != policy.len() {
        return Err(Error::TrailingBytes);
    }
    Ok(())
}

/// `SHA-256("bitsol-vm/policy/v1" || policy)`; fails unless `policy` validates.
pub fn commitment(policy: &[u8]) -> Result<[u8; 32], Error> {
    validate(policy)?;
    let mut h = Sha256::new();
    h.update(DOMAIN);
    h.update(policy);
    Ok(h.finalize().into())
}

/// Evaluate a policy given the scheme ids the caller has ALREADY verified.
pub fn evaluate(policy: &[u8], verified: &[u16], ctx: Context) -> Result<bool, Error> {
    let mut c = header(policy)?;
    let ok = walk(&mut c, 1, Some((verified, ctx)))?;
    if c.pos != policy.len() {
        return Err(Error::TrailingBytes);
    }
    Ok(ok)
}
