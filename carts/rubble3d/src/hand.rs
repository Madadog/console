//! Handing a run on to whoever joins it.
//!
//! A copy of all that a game has in memory would be hundreds of megabytes. So
//! whoever comes makes the place from its seed, and is only told what is
//! different, as a file would have it (see `keep.rs`). That leaves out a few
//! things, such as what is in the air just then. So that everyone goes on from
//! the very same place, those who are here already put down their run at that
//! moment and take it up again from the same bytes.

use crate::arms::*;
use crate::cells::*;
use crate::gen::Layer;
use crate::keep::*;
use crate::maths::*;
use crate::party::*;
use crate::player::Hero;
use crate::run::*;
use crate::save::Kept;
use crate::stalls::Card;

/// How many bytes the place may take. Nothing is kept in a file here.
const ROOM: usize = 400 * 1024;

/// A place as it was made, but for its cells.
pub struct Mold {
    cast: Cast,
    layer: Layer,
}

impl Mold {
    pub fn of(made: &(Cells, Layer)) -> Mold {
        Mold { cast: made.0.cast_off(), layer: made.1.clone() }
    }
}

/// A run on its way.
pub struct Hand {
    pub seed: u32,
    pub depth: u32,
    hero: Hero,
    crew: Crew,
    past: Past,
    /// Too much happened to put the place back: everyone makes it again.
    pub afresh: bool,
}

fn put_hero(out: &mut Vec<u8>, h: &Hero) {
    let b = Kept { run: Some((0, 0, h.clone())), ..Kept::default() }.write();
    out.extend((b.len() as u32).to_le_bytes());
    out.extend(b);
}

struct In<'a>(&'a [u8]);

impl<'a> In<'a> {
    fn some(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn n(&mut self) -> Option<u32> {
        self.some(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f(&mut self) -> Option<f32> {
        self.n().map(f32::from_bits).filter(|v| v.is_finite())
    }
    fn hero(&mut self) -> Option<Hero> {
        let n = self.n()? as usize;
        Kept::read(self.some(n)?)?.run.map(|r| r.2)
    }
}

/// Boons that were looked at and not taken, by number. 255 for none.
fn put_owed(out: &mut Vec<u8>, o: Option<[Option<Card>; 3]>) {
    let of = |c: Option<Card>| if let Some(Card::Boon(b)) = c { b as u8 } else { 255 };
    out.push(o.is_some() as u8);
    out.extend(o.unwrap_or_default().map(of));
}
fn get_owed(i: &mut In) -> Option<Option<[Option<Card>; 3]>> {
    let b = i.some(4)?;
    Some((b[0] == 1).then(|| [b[1], b[2], b[3]].map(|k| BOONS.get(k as usize).map(|&b| Card::Boon(b)))))
}

impl Run {
    /// Whether this is a moment at which somebody could come in.
    pub fn may_hand_on(&self) -> bool {
        self.trial.is_none() && !self.is_lost() && !self.is_won() && self.leaves().is_none()
    }

    /// All of it that matters, as bytes.
    pub fn hand_on(&mut self) -> Vec<u8> {
        self.face(0);
        let mut out = b"HAND".to_vec();
        let here = self.chart();
        self.hero.realm.note(here);
        out.extend(self.seed.to_le_bytes());
        out.extend(self.depth.to_le_bytes());
        put_hero(&mut out, &self.hero);
        let c = self.crew(true);
        out.extend([c.down as u8 | (self.site.w.scars.too_many() as u8) << 1, c.all.len() as u8, c.gone.len() as u8]);
        for m in &c.all {
            out.extend([m.seat as u8, m.down as u8 | (m.hero.winded as u8) << 1]);
            out.extend(m.token.to_le_bytes());
            put_hero(&mut out, &m.hero);
            put_owed(&mut out, m.owed);
            let (p, yaw, pitch) = m.at.unwrap_or_default();
            for v in [p.x, p.y, p.z, yaw, pitch] {
                out.extend(v.to_le_bytes());
            }
        }
        for (token, h) in &c.gone {
            out.extend(token.to_le_bytes());
            put_hero(&mut out, h);
        }
        let mut p = Packer::within(self, ROOM);
        while !p.go_on(&self.site.w, 64) {}
        out.extend(p.finish());
        out
    }
}

impl Hand {
    pub fn open(b: &[u8]) -> Option<Hand> {
        let mut i = In(b.strip_prefix(b"HAND")?);
        let (seed, depth) = (i.n()?, i.n()?);
        if depth >= 1000 {
            return None;
        }
        let hero = i.hero()?;
        let n = i.some(3)?;
        let mut crew = Crew { down: n[0] & 1 != 0, ..Crew::default() };
        for _ in 0..n[1].min(SEATS as u8 - 1) {
            let f = i.some(2)?;
            let token = i.n()?;
            let mut hero = i.hero()?;
            hero.winded = f[1] & 2 != 0;
            let owed = get_owed(&mut i)?;
            let (p, yaw, pitch) = (v3(i.f()?, i.f()?, i.f()?), i.f()?, i.f()?);
            crew.all.push(Mate { seat: (f[0] as usize).min(SEATS - 1), token, hero, down: f[1] & 1 != 0, owed, at: Some((p, yaw, pitch)) });
        }
        for _ in 0..n[2] {
            crew.gone.push((i.n()?, i.hero()?));
        }
        Some(Hand { seed, depth, hero, crew, past: Past::open(i.0)?, afresh: n[0] & 2 != 0 })
    }

    /// Whether it is about this place.
    pub fn is_at(&self, r: &Run) -> bool {
        (self.seed, self.depth) == (r.seed, r.depth)
    }

    /// Takes the run up in a place that was just made, or was put back.
    pub fn take(self, w: Cells, m: &Mold) -> Run {
        let mut r = Run::as_left(self.hero, self.depth, self.seed, (w, m.layer.clone()), Some(&self.past));
        r.muster(self.crew);
        r
    }

    /// The same where somebody is already. If that can't be done, they have to
    /// make the place again.
    pub fn take_here(self, r: &mut Run, m: Option<&Mold>) -> Result<(), Hand> {
        let Some(m) = m.filter(|_| self.is_at(r)) else { return Err(self) };
        if !r.site.w.recast(&m.cast) {
            return Err(self);
        }
        let w = std::mem::replace(&mut r.site.w, Cells::none());
        *r = self.take(w, m);
        Ok(())
    }

    /// On ground that was just made.
    pub fn take_new(self, made: (Cells, Layer), m: &Mold) -> Run {
        let mut w = made.0;
        w.scars.begin();
        w.recast(&m.cast);
        self.take(w, m)
    }
}
