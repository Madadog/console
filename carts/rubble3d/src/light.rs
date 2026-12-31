//! The light that lies still: from torches, lava and crystals, and the shade in
//! corners. It is counted per block of 4 cells to a side and painted on the
//! corners of the meshes. What moves shines by the console's own lamps.
//!
//! Light goes round corners, but not through walls: each lamp spreads from
//! block to block, and is dimmer the longer its way is than the straight one.

use crate::cells::*;
use crate::maths::*;
use crate::stuff::*;

const LX: usize = NX / 4;
const LY: usize = NY / 4;
const LZ: usize = NZ / 4;
pub const BLOCKS: usize = LX * LY * LZ;
/// How many blocks a lamp reaches.
const REACH: i32 = 20;
const MOST: i32 = 26;
/// How much of the sky a block sees, in steps, and what a step takes away.
const SKY: u8 = 21;
const STEP_IN: f32 = 0.855;
/// How bright it is under the open sky at noon.
const NOON: f32 = 0.92;
/// More solid cells than this, of 64, let no light through.
const SHUT: u8 = 36;
/// The least there is anywhere.
const GLOOM: V3 = v3(0.115, 0.12, 0.165);

fn block(c: [i32; 3]) -> usize {
    (c[1] as usize * LZ + c[2] as usize) * LX + c[0] as usize
}
fn fits(c: [i32; 3]) -> bool {
    (c[0] as u32) < LX as u32 && (c[1] as u32) < LY as u32 && (c[2] as u32) < LZ as u32
}

fn share(k: u8) -> f32 {
    let k = k as f32 * (1.0 / 255.0);
    k * k
}

/// The box around two others.
fn join(a: [[i32; 3]; 2], b: [[i32; 3]; 2]) -> [[i32; 3]; 2] {
    [std::array::from_fn(|k| a[0][k].min(b[0][k])), std::array::from_fn(|k| a[1][k].max(b[1][k]))]
}
fn reach(l: &Lamp) -> i32 {
    let strong = l.rgb.x.max(l.rgb.y).max(l.rgb.z);
    ((REACH as f32 * strong.min(1.6).sqrt()).ceil() as i32).clamp(3, MOST)
}

pub fn rgb3(c: u32) -> V3 {
    v3((c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32) * (1.0 / 255.0)
}

#[derive(Clone, Copy)]
struct Way {
    i: u32,
    /// How far off, along each axis, and by which way.
    d: [i8; 3],
    way: u8,
}

#[derive(Clone, Copy, PartialEq)]
struct Lamp {
    at: [i32; 3],
    rgb: V3,
}

/// What a lamp gives to the blocks around it, so that it can be taken away
/// again: rows of blocks along x, each the number of the first and in the low
/// bits how many there are, and for every block the root of its share.
#[derive(Default, PartialEq)]
struct Glow {
    rows: Vec<u32>,
    shares: Vec<u8>,
}
const LONG: u32 = 6;
const _: () = assert!(BLOCKS < 1 << (32 - LONG) && 2 * MOST < 1 << LONG);

struct Lit {
    lamp: Lamp,
    reach: i32,
    on: Glow,
}

pub struct Light {
    /// Solid cells in each block.
    full: Vec<u8>,
    /// The light there is, and what of it is shown: that lags behind by as
    /// little as nobody sees.
    sum: Vec<V3>,
    now: Vec<V3>,
    /// The lamp in each chunk, and what it was counted with last.
    lamps: Vec<Option<Lamp>>,
    lit: Vec<Option<Lit>>,
    seen: Vec<u16>,
    stamp: u16,
    /// Chunks with a lamp to be counted anew.
    todo: Vec<u32>,
    waits: Vec<bool>,
    /// Those that something got in the way of, or out of it.
    barred: Vec<bool>,
    /// Blocks through which light goes now and didn't, or the other way round, a
    /// box for each chunk.
    turned: Vec<[[i32; 3]; 2]>,
    /// The box around those for which the sky hasn't been looked at.
    stale: Option<[[i32; 3]; 2]>,
    rest: u32,
    part: [[i32; 3]; 2],
    ways: Vec<Way>,
    other: Vec<bool>,
    spare_room: Glow,
    shares: Vec<u8>,
    /// How open to the sky each block is, if there is one at all, and over each
    /// column the first block above whatever stands there.
    sky: Vec<u8>,
    tops: Vec<u8>,
    dawn: [f32; SKY as usize + 1],
    was: Vec<u8>,
}

impl Default for Light {
    fn default() -> Light {
        Light::new()
    }
}

impl Light {
    pub fn new() -> Light {
        Light {
            full: vec![0; BLOCKS],
            sum: vec![V3::ZERO; BLOCKS],
            now: vec![V3::ZERO; BLOCKS],
            lamps: vec![None; CHUNKS],
            lit: (0..CHUNKS).map(|_| None).collect(),
            seen: vec![0; BLOCKS],
            stamp: 0,
            todo: Vec::new(),
            waits: vec![false; CHUNKS],
            barred: vec![false; CHUNKS],
            turned: Vec::new(),
            stale: None,
            rest: 0,
            part: [[0; 3]; 2],
            ways: Vec::new(),
            other: vec![false; CHUNKS],
            spare_room: Glow::default(),
            shares: vec![0; BLOCKS],
            sky: Vec::new(),
            was: Vec::new(),
            tops: Vec::new(),
            dawn: std::array::from_fn(|k| if k == 0 { 0.0 } else { STEP_IN.powi(SKY as i32 - k as i32) * NOON }),
        }
    }

    /// Takes the roof off the world.
    pub fn under_the_sky() -> Light {
        Light { sky: vec![0; BLOCKS], tops: vec![0; LX * LZ], ..Light::new() }
    }

    /// What shines by itself: whatever the sky does.
    pub fn glare(&self) -> u32 {
        if self.sky.is_empty() { !0 } else { !0xFE }
    }

    /// Whether there is nothing between a place and the sky, as far as is known.
    pub fn is_open(&self, p: V3) -> bool {
        let c = cell(p * 0.25);
        self.floor_at(p.x, p.z).is_none_or(|y| c[1] as f32 * 4.0 + 3.9 >= y)
    }

    /// How high whatever stands in a column goes, about.
    pub fn floor_at(&self, x: f32, z: f32) -> Option<f32> {
        let c = [(x * 0.25).floor() as i32, 0, (z * 0.25).floor() as i32];
        (fits(c) && !self.tops.is_empty()).then(|| self.tops[c[2] as usize * LX + c[0] as usize] as f32 * 4.0)
    }

    /// How open to the sky it is in the part that is being worked on.
    fn look_up(&mut self) {
        let [lo, hi] = self.part;
        for z in lo[2]..=hi[2] {
            for x in lo[0]..=hi[0] {
                let mut y = LY as i32;
                while y > 0 && self.full[block([x, y - 1, z])] <= SHUT {
                    y -= 1;
                }
                self.tops[z as usize * LX + x as usize] = y as u8;
            }
            for y in lo[1]..=hi[1] {
                let row = block([0, y, z]);
                for x in lo[0] as usize..=hi[0] as usize {
                    self.sky[row + x] = if y as u8 >= self.tops[z as usize * LX + x] { SKY } else { 0 };
                }
            }
        }
        // From the edges of what lies open, and from what is next to this part,
        // it goes on sideways and down, a step darker each time.
        let mut by: Vec<Vec<[i32; 3]>> = vec![Vec::new(); SKY as usize + 1];
        let top = |t: &[u8], x: i32, z: i32| t[z as usize * LX + x as usize] as i32;
        for z in lo[2]..=hi[2] {
            for x in lo[0]..=hi[0] {
                let own = top(&self.tops, x, z);
                let next = [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)].into_iter().filter(|c| fits([c.0, 0, c.1])).map(|c| top(&self.tops, c.0, c.1)).max().unwrap_or(0);
                (own.max(lo[1])..next.min(hi[1] + 1)).for_each(|y| by[SKY as usize].push([x, y, z]));
            }
        }
        for axis in 0..3 {
            for (at, inside) in [(lo[axis] - 1, lo[axis]), (hi[axis] + 1, hi[axis])] {
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                for a in lo[u]..=hi[u] {
                    for b in lo[v]..=hi[v] {
                        let mut c = [0; 3];
                        (c[axis], c[u], c[v]) = (at, a, b);
                        if !fits(c) {
                            break;
                        }
                        let k = self.sky[block(c)];
                        c[axis] = inside;
                        let i = block(c);
                        if k > 1 && self.sky[i] < k - 1 && self.full[i] <= SHUT {
                            self.sky[i] = k - 1;
                            by[k as usize - 1].push(c);
                        }
                    }
                }
            }
        }
        for k in (2..=SKY as usize).rev() {
            let mut n = 0;
            while n < by[k].len() {
                let c = by[k][n];
                n += 1;
                if self.sky[block(c)] as usize != k {
                    continue;
                }
                for s in SIDES {
                    let to = [c[0] + s[0], c[1] + s[1], c[2] + s[2]];
                    if (0..3).all(|k| (lo[k]..=hi[k]).contains(&to[k])) {
                        let i = block(to);
                        if (self.sky[i] as usize) < k - 1 && self.full[i] <= SHUT {
                            self.sky[i] = k as u8 - 1;
                            by[k - 1].push(to);
                        }
                    }
                }
            }
            by[k] = Vec::new();
        }
    }

    /// Counts what is in a chunk that changed.
    pub fn look(&mut self, w: &Cells, k: usize) {
        let at = chunk_at(k);
        let mut lamps = Vec::new();
        let mut far: Option<[[i32; 3]; 2]> = None;
        for by in 0..4 {
            for bz in 0..4 {
                for bx in 0..4 {
                    let mut full = 0;
                    let mut glow = V3::ZERO;
                    for y in 0..4 {
                        for z in 0..4 {
                            let row = index([at[0] + bx * 4, at[1] + by * 4 + y, at[2] + bz * 4 + z]);
                            for (x, &m) in w.mat[row..row + 4].iter().enumerate() {
                                full += is(m, F_SOLID | F_POWDER) as u8;
                                let g = info(m).glow;
                                // What is buried shines on nobody.
                                if g != 0 && w.shows(row + x) {
                                    let k = if m == TORCH { 0.5 } else if m == LAVA { 0.035 } else { 0.05 };
                                    glow += rgb3(g) * k;
                                }
                            }
                        }
                    }
                    let b = [at[0] / 4 + bx, at[1] / 4 + by, at[2] / 4 + bz];
                    let was = &mut self.full[block(b)];
                    if (*was > SHUT) != (full > SHUT) {
                        far = Some(far.map_or([b, b], |f| join(f, [b, b])));
                    }
                    *was = full;
                    if glow.len2() > 0.0 {
                        lamps.push(Lamp { at: b, rgb: glow.at_most(1.5) });
                    }
                }
            }
        }
        // Those that are close are taken together: a pool of lava has many.
        let mut lamp = lamps.first().copied();
        if lamps.len() > 1 {
            let n = lamps.len() as i32;
            let mid: [i32; 3] = std::array::from_fn(|k| lamps.iter().map(|l| l.at[k]).sum::<i32>() / n);
            let rgb = lamps.iter().fold(V3::ZERO, |s, l| s + l.rgb * 0.8).at_most(1.6);
            let off = |l: &Lamp| (0..3).map(|k| (l.at[k] - mid[k]).abs()).sum::<i32>();
            let at = lamps.iter().min_by_key(|l| off(l)).map_or(mid, |l| l.at);
            lamp = Some(Lamp { at, rgb });
        }
        let strong = |l: &Option<Lamp>| l.map_or(0.0, |l| l.rgb.x + l.rgb.z);
        let was = self.lamps[k];
        // Flames flicker, and lava runs to and fro: that alone is no other light.
        if let (Some(l), Some(o)) = (&mut lamp, was) {
            if (0..3).map(|k| (l.at[k] - o.at[k]).abs()).sum::<i32>() <= 2 && self.full[block(o.at)] <= SHUT {
                l.at = o.at;
            }
        }
        if lamp.is_some() != was.is_some() || lamp.zip(was).is_some_and(|(l, o)| l.at != o.at) || (strong(&lamp) - strong(&was)).abs() > 0.25 {
            self.lamps[k] = lamp;
            self.again(k);
        }
        if let Some(f) = far {
            self.turned.push(f);
            if !self.sky.is_empty() {
                self.stale = Some(self.stale.map_or(f, |s| join(s, f)));
            }
        }
    }

    fn again(&mut self, k: usize) {
        if !std::mem::replace(&mut self.waits[k], true) {
            self.todo.push(k as u32);
        }
    }

    /// Whether there is nothing left to work out.
    pub fn settled(&self) -> bool {
        self.todo.is_empty() && self.turned.is_empty() && self.stale.is_none()
    }

    /// Works on, for so many lamps of the usual size. Says which chunks have
    /// another light than before.
    pub fn work(&mut self, lamps: usize) -> Vec<usize> {
        self.rest = self.rest.saturating_sub(1);
        let mut any = false;
        if !self.turned.is_empty() {
            let turned = std::mem::take(&mut self.turned);
            // While a world is made that's nearly all of it.
            let all = turned.len() > 400;
            for k in 0..CHUNKS {
                let Some(l) = self.lamps[k] else { continue };
                let r = reach(&l);
                if all || turned.iter().any(|b| (0..3).all(|k| l.at[k] + r >= b[0][k] && l.at[k] - r <= b[1][k])) {
                    self.barred[k] = true;
                    self.again(k);
                }
            }
        }
        if self.rest == 0 {
            if let Some(s) = self.stale.take() {
                self.look_at_the_sky(s);
                self.rest = 6;
                any = true;
            }
        }
        let mut left = lamps as f32;
        while left > 0.0 && !self.todo.is_empty() {
            // Whoever waits longest comes first.
            let k = self.todo.remove(0) as usize;
            self.waits[k] = false;
            left -= self.count(k);
            any = true;
        }
        if !any {
            return Vec::new();
        }
        let all = (0..CHUNKS).filter(|&k| self.other[k]).collect();
        self.other.fill(false);
        all
    }

    fn look_at_the_sky(&mut self, s: [[i32; 3]; 2]) {
        // Only as far as light goes from there.
        let most = [LX, LY, LZ].map(|v| v as i32 - 1);
        self.part = [s[0].map(|v| (v - MOST).max(0)), std::array::from_fn(|k| (s[1][k] + MOST).min(most[k]))];
        let [lo, hi] = self.part;
        let rows = |y: i32, z: i32| block([lo[0], y, z])..block([hi[0], y, z]) + 1;
        self.was.clear();
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                self.was.extend_from_slice(&self.sky[rows(y, z)]);
            }
        }
        self.look_up();
        let mut n = 0;
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for i in rows(y, z) {
                    if self.sky[i] != self.was[n] {
                        self.now[i] = self.sum[i];
                        Light::shows(&mut self.other, i);
                    }
                    n += 1;
                }
            }
        }
    }

    /// A block looks different, and lights what is next to it as well.
    fn shows(other: &mut [bool], i: usize) {
        let (x, z, y) = (i % LX, i / LX % LZ, i / (LX * LZ));
        let k = (y / 4 * CZ + z / 4) * CX + x / 4;
        other[k] = true;
        if x % 4 == 0 && x > 0 { other[k - 1] = true }
        if x % 4 == 3 && x + 1 < LX { other[k + 1] = true }
        if z % 4 == 0 && z > 0 { other[k - CX] = true }
        if z % 4 == 3 && z + 1 < LZ { other[k + CX] = true }
        if y % 4 == 0 && y > 0 { other[k - CX * CZ] = true }
        if y % 4 == 3 && y + 1 < LY { other[k + CX * CZ] = true }
    }

    /// Counts a chunk's lamp anew. Says what that took, in lamps of the usual
    /// size.
    fn count(&mut self, k: usize) -> f32 {
        let old = self.lit[k].take();
        let Some(l) = self.lamps[k] else {
            let Some(o) = old else { return 0.01 };
            self.give(&o.on, o.lamp.rgb * -1.0);
            return 0.1;
        };
        let barred = std::mem::take(&mut self.barred[k]);
        let old = match old {
            // Brighter or darker, and all else as it was.
            Some(mut o) if !barred && o.lamp.at == l.at && (o.reach - reach(&l)).abs() <= 2 => {
                self.give(&o.on, l.rgb - o.lamp.rgb);
                o.lamp = l;
                self.lit[k] = Some(o);
                return 0.12;
            }
            old => old,
        };
        let mut on = std::mem::take(&mut self.spare_room);
        on.rows.clear();
        on.shares.clear();
        self.spread(l, &mut on);
        match old {
            // Where nothing got in the way, there is little to do.
            Some(o) if o.on == on => self.give(&on, l.rgb - o.lamp.rgb),
            Some(o) => {
                self.take_away(&o.on, o.lamp.rgb);
                self.give(&on, l.rgb);
                // What it gave and gives no more.
                self.give(&o.on, V3::ZERO);
            }
            None => self.give(&on, l.rgb),
        }
        self.lit[k] = Some(Lit { lamp: l, reach: reach(&l), on: Glow { rows: on.rows.as_slice().to_vec(), shares: on.shares.as_slice().to_vec() } });
        self.spare_room = on;
        (reach(&l) as f32 / REACH as f32).powi(3)
    }

    fn take_away(&mut self, on: &Glow, rgb: V3) {
        let mut n = 0;
        for &r in &on.rows {
            let (i, long) = ((r >> LONG) as usize, (r & ((1 << LONG) - 1)) as usize);
            for (s, &k) in self.sum[i..i + long].iter_mut().zip(&on.shares[n..]) {
                *s -= rgb * share(k);
            }
            n += long;
        }
    }

    /// Adds that light, and shows what can be told from before.
    fn give(&mut self, on: &Glow, rgb: V3) {
        let mut n = 0;
        for &r in &on.rows {
            let (i, long) = ((r >> LONG) as usize, (r & ((1 << LONG) - 1)) as usize);
            for (at, &k) in (i..i + long).zip(&on.shares[n..]) {
                let s = self.sum[at] + rgb * share(k);
                self.sum[at] = s;
                let o = self.now[at];
                if (o.x - s.x).abs().max((o.y - s.y).abs()).max((o.z - s.z).abs()) > 0.035 {
                    self.now[at] = s;
                    Light::shows(&mut self.other, at);
                }
            }
            n += long;
        }
    }

    /// Which blocks a lamp gets to, and how much of it.
    fn spread(&mut self, l: Lamp, on: &mut Glow) {
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.seen.fill(0);
            self.stamp = 1;
        }
        let reach = reach(&l) as f32;
        let lo = l.at.map(|v| -v.min(100));
        let hi: [i32; 3] = std::array::from_fn(|k| ([LX, LY, LZ][k] as i32 - 1 - l.at[k]).min(100));
        let mut most = [(0, 0); 3];
        let mut ways = std::mem::take(&mut self.ways);
        ways.clear();
        ways.push(Way { i: block(l.at) as u32, d: [0; 3], way: 0 });
        self.seen[block(l.at)] = self.stamp;
        let mut k = 0;
        while k < ways.len() {
            let Way { i, d, way } = ways[k];
            k += 1;
            let e = d.map(|v| v as i32);
            let straight = ((e[0] * e[0] + e[1] * e[1] + e[2] * e[2]) as f32).sqrt();
            let least = (e[0].abs() + e[1].abs() + e[2].abs()).max(1);
            let round = way.max(1) as f32 / least as f32;
            let far = straight * round * round / reach;
            if far >= 1.0 {
                continue;
            }
            self.shares[i as usize] = ((1.0 - far) * 255.0) as u8;
            for k in 0..3 {
                most[k] = (most[k].0.min(e[k]), most[k].1.max(e[k]));
            }
            if way == 255 {
                continue;
            }
            let at = i as usize;
            let mut go = |n: usize, d: [i8; 3]| {
                let seen = &mut self.seen[n];
                if *seen != self.stamp {
                    *seen = self.stamp;
                    if self.full[n] <= SHUT {
                        ways.push(Way { i: n as u32, d, way: way + 1 });
                    }
                }
            };
            let [x, y, z] = d;
            if e[0] < hi[0] { go(at + 1, [x + 1, y, z]) }
            if e[0] > lo[0] { go(at - 1, [x - 1, y, z]) }
            if e[1] < hi[1] { go(at + LX * LZ, [x, y + 1, z]) }
            if e[1] > lo[1] { go(at - LX * LZ, [x, y - 1, z]) }
            if e[2] < hi[2] { go(at + LX, [x, y, z + 1]) }
            if e[2] > lo[2] { go(at - LX, [x, y, z - 1]) }
        }
        self.ways = ways;
        // Put in order, and in less room.
        let from = |y: i32, z: i32| block([l.at[0] + most[0].0, l.at[1] + y, l.at[2] + z]);
        let long = (most[0].1 - most[0].0 + 1) as usize;
        for y in most[1].0..=most[1].1 {
            for z in most[2].0..=most[2].1 {
                let i = from(y, z);
                let row = &mut self.shares[i..i + long];
                let mut x = 0;
                while x < long {
                    if row[x] == 0 {
                        x += 1;
                        continue;
                    }
                    let n = row[x..].iter().position(|&k| k == 0).unwrap_or(long - x);
                    on.rows.push(((i + x) as u32) << LONG | n as u32);
                    on.shares.extend_from_slice(&row[x..x + n]);
                    x += n;
                }
                row.fill(0);
            }
        }
    }

    /// The light on something at `p` that faces `n`: what there is always, and
    /// how much of the sky's there is.
    pub fn both(&self, p: V3, n: V3) -> (V3, f32) {
        let q = (p + n * 2.6) * 0.25 - v3(0.5, 0.5, 0.5);
        let c = cell(q);
        let f = q - low(c);
        let (mut sum, mut weight, mut full, mut open) = (V3::ZERO, 0.001, 0.0, 0.0);
        for k in 0..8 {
            let b = [c[0] + (k & 1), c[1] + (k >> 1 & 1), c[2] + (k >> 2)];
            if !fits(b) {
                if !self.sky.is_empty() && b[1] >= 0 {
                    // Past the edges it is as bright as here.
                    continue;
                }
                full += 0.125;
                continue;
            }
            let t = (if k & 1 == 1 { f.x } else { 1.0 - f.x }) * (if k & 2 == 2 { f.y } else { 1.0 - f.y }) * (if k & 4 == 4 { f.z } else { 1.0 - f.z });
            let i = block(b);
            let solid = self.full[i] as f32 / 64.0;
            full += t * solid;
            // Inside walls there is none, and that says nothing.
            let t = t * (1.0 - solid * 0.96) + 0.0005;
            sum += self.now[i] * t;
            if !self.sky.is_empty() {
                open += self.dawn[self.sky[i] as usize] * t;
            }
            weight += t;
        }
        let shade = 1.0 - 0.75 * full.min(0.85);
        ((sum * (1.0 / weight) + GLOOM) * shade, open / weight * shade)
    }

    /// All of it, as it is at noon.
    pub fn on(&self, p: V3, n: V3) -> V3 {
        let (l, s) = self.both(p, n);
        l + v3(s, s, s)
    }

    /// The same as a colour, 0xRRGGBBAA. Under an open sky the last says how
    /// much of it comes from there, as `d3::DAYLIT` has it.
    pub fn paint(&self, p: V3, n: V3, side: f32) -> u32 {
        let (l, s) = self.both(p, n);
        if self.sky.is_empty() {
            return colour(l * side, 255);
        }
        let all = l + v3(s, s, s);
        colour(all * side, ((s / (all.x + all.y + all.z).max(0.01) * 3.0).min(1.0) * 254.0) as u32 + 1)
    }
}

pub fn colour(c: V3, a: u32) -> u32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
    b(c.x) << 24 | b(c.y) << 16 | b(c.z) << 8 | a
}
