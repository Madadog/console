//! Save states: a snapshot of a running cart (linear memory, every mutable
//! global, and the console's video, input and sound state) in a small binary
//! format.
//!
//! WebAssembly only lets a host read exported globals, and compilers keep
//! some state (such as the stack pointer) in globals they do not export. So
//! before instantiating a cart, [`export_globals`] rewrites its export section
//! to export every mutable global under a private name.

use crate::audio::{Blep, Chip, FilterMode, Source, Stage, Voice, MAX_WAVE, VOICES};

pub const MAGIC: &[u8; 8] = b"LUMENST1";
/// Prefix of the exports added by [`export_globals`].
pub const GLOBAL_PREFIX: &str = "__lumen_g";

// ---------------------------------------------------------------- encoding

#[derive(Default)]
pub struct Enc {
    pub buf: Vec<u8>,
}

impl Enc {
    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    pub fn bool(&mut self, v: bool) {
        self.u8(v as u8);
    }
    pub fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn i32(&mut self, v: i32) {
        self.u32(v as u32);
    }
    pub fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }
    pub fn f64(&mut self, v: f64) {
        self.u64(v.to_bits());
    }
    pub fn bytes(&mut self, b: &[u8]) {
        self.u32(b.len() as u32);
        self.buf.extend_from_slice(b);
    }
    pub fn str(&mut self, s: &str) {
        self.bytes(s.as_bytes());
    }
    /// Bytes with runs of zeros collapsed: (literal length, literal, zero run)*.
    pub fn sparse(&mut self, b: &[u8]) {
        self.u32(b.len() as u32);
        let mut i = 0;
        while i < b.len() {
            let lit_start = i;
            // A literal ends where at least 16 zeros begin.
            while i < b.len() {
                if b[i] == 0 && b[i..].iter().take(16).all(|&x| x == 0) {
                    break;
                }
                i += 1;
            }
            self.bytes(&b[lit_start..i]);
            let zero_start = i;
            while i < b.len() && b[i] == 0 {
                i += 1;
            }
            self.u32((i - zero_start) as u32);
        }
    }
}

pub struct Dec<'a> {
    buf: &'a [u8],
    pos: usize,
}

pub type R<T> = Result<T, String>;

impl<'a> Dec<'a> {
    pub fn new(buf: &'a [u8]) -> Dec<'a> {
        Dec { buf, pos: 0 }
    }
    fn take(&mut self, n: usize) -> R<&'a [u8]> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.buf.len()).ok_or("save state is truncated")?;
        let s = &self.buf[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    pub fn u8(&mut self) -> R<u8> {
        Ok(self.take(1)?[0])
    }
    pub fn bool(&mut self) -> R<bool> {
        Ok(self.u8()? != 0)
    }
    pub fn u32(&mut self) -> R<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub fn i32(&mut self) -> R<i32> {
        Ok(self.u32()? as i32)
    }
    pub fn u64(&mut self) -> R<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    pub fn f32(&mut self) -> R<f32> {
        Ok(f32::from_bits(self.u32()?))
    }
    pub fn f64(&mut self) -> R<f64> {
        Ok(f64::from_bits(self.u64()?))
    }
    pub fn bytes(&mut self) -> R<&'a [u8]> {
        let n = self.u32()? as usize;
        self.take(n)
    }
    pub fn str(&mut self) -> R<String> {
        Ok(String::from_utf8_lossy(self.bytes()?).into_owned())
    }
    pub fn sparse(&mut self) -> R<Vec<u8>> {
        let n = self.u32()? as usize;
        if n > 1 << 32 {
            return Err("save state is corrupt".into());
        }
        let mut out = Vec::with_capacity(n);
        while out.len() < n {
            out.extend_from_slice(self.bytes()?);
            let zeros = self.u32()? as usize;
            out.resize(out.len() + zeros, 0);
        }
        if out.len() != n {
            return Err("save state is corrupt".into());
        }
        Ok(out)
    }
}

pub fn fnv1a(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

// --------------------------------------------------------- module patching

fn uleb(b: &[u8], pos: &mut usize) -> Option<u64> {
    let (mut v, mut shift) = (0u64, 0);
    loop {
        let byte = *b.get(*pos)?;
        *pos += 1;
        v |= ((byte & 0x7f) as u64) << shift;
        if byte & 0x80 == 0 {
            return Some(v);
        }
        shift += 7;
        if shift > 63 {
            return None;
        }
    }
}

fn skip_sleb(b: &[u8], pos: &mut usize) -> Option<()> {
    loop {
        let byte = *b.get(*pos)?;
        *pos += 1;
        if byte & 0x80 == 0 {
            return Some(());
        }
    }
}

fn put_uleb(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let byte = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn skip_limits(b: &[u8], pos: &mut usize) -> Option<()> {
    let flags = *b.get(*pos)?;
    *pos += 1;
    uleb(b, pos)?;
    if flags & 1 != 0 {
        uleb(b, pos)?;
    }
    Some(())
}

/// Skip a constant initializer expression up to and including its `end`.
fn skip_const_expr(b: &[u8], pos: &mut usize) -> Option<()> {
    loop {
        let op = *b.get(*pos)?;
        *pos += 1;
        match op {
            0x0b => return Some(()),
            0x41 | 0x42 => skip_sleb(b, pos)?,
            0x43 => *pos += 4,
            0x44 => *pos += 8,
            0x23 | 0xd2 => {
                uleb(b, pos)?;
            }
            0xd0 => *pos += 1,
            0x6a..=0x6c | 0x7c..=0x7e => {} // extended-const arithmetic
            _ => return None,
        }
    }
}

/// Indices of the module's mutable globals (counting imported ones first).
fn mutable_globals(b: &[u8]) -> Option<Vec<u32>> {
    let mut pos = 8;
    let mut index = 0u32;
    let mut out = Vec::new();
    while pos < b.len() {
        let id = b[pos];
        pos += 1;
        let size = uleb(b, &mut pos)? as usize;
        let end = pos.checked_add(size).filter(|&e| e <= b.len())?;
        let mut p = pos;
        match id {
            2 => {
                for _ in 0..uleb(b, &mut p)? {
                    for _ in 0..2 {
                        let n = uleb(b, &mut p)? as usize;
                        p += n;
                    }
                    let kind = *b.get(p)?;
                    p += 1;
                    match kind {
                        0x00 => {
                            uleb(b, &mut p)?;
                        }
                        0x01 => {
                            p += 1;
                            skip_limits(b, &mut p)?;
                        }
                        0x02 => skip_limits(b, &mut p)?,
                        0x03 => {
                            p += 1; // value type
                            if *b.get(p)? & 1 != 0 {
                                out.push(index);
                            }
                            p += 1;
                            index += 1;
                        }
                        0x04 => {
                            p += 1;
                            uleb(b, &mut p)?;
                        }
                        _ => return None,
                    }
                }
            }
            6 => {
                for _ in 0..uleb(b, &mut p)? {
                    let ty = *b.get(p)?;
                    if !matches!(ty, 0x7f | 0x7e | 0x7d | 0x7c | 0x70 | 0x6f) {
                        return None; // a type this patcher cannot skip
                    }
                    p += 1;
                    if *b.get(p)? & 1 != 0 {
                        out.push(index);
                    }
                    p += 1;
                    skip_const_expr(b, &mut p)?;
                    index += 1;
                }
            }
            _ => {}
        }
        pos = end;
    }
    Some(out)
}

/// Return `wasm` with every mutable global also exported as
/// `__lumen_g<index>`, plus the list of those export names. If the module
/// uses encodings this patcher does not understand, it is returned unchanged
/// (save states then cover memory and exported globals only).
pub fn export_globals(wasm: &[u8]) -> (Vec<u8>, Vec<String>) {
    let unchanged = || (wasm.to_vec(), Vec::new());
    if wasm.len() < 8 || &wasm[..4] != b"\0asm" {
        return unchanged();
    }
    let Some(globals) = mutable_globals(wasm) else { return unchanged() };
    if globals.is_empty() {
        return unchanged();
    }
    let names: Vec<String> = globals.iter().map(|i| format!("{GLOBAL_PREFIX}{i}")).collect();
    let mut out = wasm[..8].to_vec();
    let mut pos = 8;
    let mut done = false;
    while pos < wasm.len() {
        let id = wasm[pos];
        let mut p = pos + 1;
        let Some(size) = uleb(wasm, &mut p) else { return unchanged() };
        let end = p + size as usize;
        if end > wasm.len() {
            return unchanged();
        }
        if id == 7 && !done {
            let mut body = Vec::new();
            let mut q = p;
            let Some(count) = uleb(wasm, &mut q) else { return unchanged() };
            put_uleb(&mut body, count + names.len() as u64);
            body.extend_from_slice(&wasm[q..end]);
            for (name, &g) in names.iter().zip(&globals) {
                put_uleb(&mut body, name.len() as u64);
                body.extend_from_slice(name.as_bytes());
                body.push(0x03);
                put_uleb(&mut body, g as u64);
            }
            out.push(7);
            put_uleb(&mut out, body.len() as u64);
            out.extend_from_slice(&body);
            done = true;
        } else {
            out.extend_from_slice(&wasm[pos..end]);
        }
        pos = end;
    }
    if done { (out, names) } else { unchanged() }
}

// ----------------------------------------------------------- audio state

fn put_voice(e: &mut Enc, v: &Voice) {
    match v.source {
        Source::Wave => e.u8(0),
        Source::Noise { short } => e.u8(1 + short as u8),
    }
    for w in v.wave {
        e.f32(w);
    }
    e.u32(v.wave_len as u32);
    for x in [v.freq, v.volume, v.pan, v.attack, v.decay, v.sustain, v.release] {
        e.f32(x);
    }
    e.u8(v.filter as u8);
    e.f32(v.cutoff);
    e.f32(v.resonance);
    e.f64(v.phase);
    e.u32(v.lfsr as u32);
    e.f32(v.level);
    for x in v.blep.ring {
        e.f32(x);
    }
    e.u32(v.blep.n as u32);
    e.u8(v.stage as u8);
    for x in [v.env, v.release_from, v.vol_now, v.cutoff_now, v.ic1, v.ic2] {
        e.f32(x);
    }
    e.u32(v.quiet);
}

fn get_voice(d: &mut Dec) -> R<Voice> {
    let source = match d.u8()? {
        0 => Source::Wave,
        k => Source::Noise { short: k == 2 },
    };
    let mut v = Voice { source, ..Voice::default() };
    for w in v.wave.iter_mut() {
        *w = d.f32()?;
    }
    v.wave_len = (d.u32()? as usize).clamp(1, MAX_WAVE);
    for x in [&mut v.freq, &mut v.volume, &mut v.pan, &mut v.attack, &mut v.decay, &mut v.sustain, &mut v.release] {
        *x = d.f32()?;
    }
    v.filter = FilterMode::from_i32(d.u8()? as i32);
    v.cutoff = d.f32()?;
    v.resonance = d.f32()?;
    v.phase = d.f64()?;
    v.lfsr = d.u32()? as u16;
    v.level = d.f32()?;
    let mut blep = Blep::default();
    for x in blep.ring.iter_mut() {
        *x = d.f32()?;
    }
    blep.n = d.u32()? as usize % blep.ring.len();
    v.blep = blep;
    v.stage = match d.u8()? {
        1 => Stage::Attack,
        2 => Stage::Decay,
        3 => Stage::Sustain,
        4 => Stage::Release,
        _ => Stage::Idle,
    };
    for x in [&mut v.env, &mut v.release_from, &mut v.vol_now, &mut v.cutoff_now, &mut v.ic1, &mut v.ic2] {
        *x = d.f32()?;
    }
    v.quiet = d.u32()?;
    Ok(v)
}

pub fn put_chip(e: &mut Enc, c: &Chip) {
    for v in &c.voices {
        put_voice(e, v);
    }
    e.f32(c.master);
    for (x, y) in c.dc {
        e.f32(x);
        e.f32(y);
    }
    e.u64(c.carry);
}

pub fn get_chip(d: &mut Dec) -> R<Chip> {
    let mut c = Chip::default();
    for i in 0..VOICES {
        c.voices[i] = get_voice(d)?;
    }
    c.master = d.f32()?;
    for s in c.dc.iter_mut() {
        *s = (d.f32()?, d.f32()?);
    }
    c.carry = d.u64()?;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_round_trip() {
        let mut data = vec![0u8; 100_000];
        data[5] = 1;
        data[70_000..70_010].copy_from_slice(b"0123456789");
        data[99_999] = 7;
        let mut e = Enc::default();
        e.sparse(&data);
        assert!(e.buf.len() < 200, "{} bytes", e.buf.len());
        assert_eq!(Dec::new(&e.buf).sparse().unwrap(), data);
    }

    #[test]
    fn patches_mutable_globals_into_exports() {
        let wasm = wat::parse_str(
            r#"(module
                (global $sp (mut i32) (i32.const 1024))
                (global $k i32 (i32.const 5))
                (global $t (mut f64) (f64.const 1.5))
                (memory (export "memory") 1)
                (func (export "draw") (global.set $sp (i32.add (global.get $sp) (global.get $k)))))"#,
        )
        .unwrap();
        let (patched, names) = export_globals(&wasm);
        assert_eq!(names, ["__lumen_g0", "__lumen_g2"]);
        let engine = wasmi::Engine::default();
        let module = wasmi::Module::new(&engine, &patched[..]).expect("patched module is valid");
        let exported: Vec<String> = module.exports().map(|e| e.name().to_string()).collect();
        assert!(exported.contains(&"__lumen_g0".to_string()) && exported.contains(&"draw".to_string()));
    }
}
