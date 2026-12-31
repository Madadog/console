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
struct Lamp {
    at: [i32; 3],
    rgb: V3,
}

pub struct Light {
    /// Solid cells in each block.
    full: Vec<u8>,
    now: Vec<V3>,
    next: Vec<V3>,
    /// The lamps in each chunk.
    lamps: Vec<Vec<Lamp>>,
    seen: Vec<u16>,
    stamp: u16,
    todo: Vec<Lamp>,
    busy: bool,
    /// The blocks that changed, from the lowest to the highest, and those that
    /// may be lit another way for it.
    stale: Option<[[i32; 3]; 2]>,
    part: [[i32; 3]; 2],
    ways: Vec<([i32; 3], i32)>,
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
            now: vec![V3::ZERO; BLOCKS],
            next: vec![V3::ZERO; BLOCKS],
            lamps: vec![Vec::new(); CHUNKS],
            seen: vec![0; BLOCKS],
            stamp: 0,
            todo: Vec::new(),
            busy: false,
            stale: None,
            part: [[0; 3]; 2],
            ways: Vec::new(),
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
        if lamps.len() > 1 {
            let n = lamps.len() as i32;
            let mid: [i32; 3] = std::array::from_fn(|k| lamps.iter().map(|l| l.at[k]).sum::<i32>() / n);
            let rgb = lamps.iter().fold(V3::ZERO, |s, l| s + l.rgb * 0.8).at_most(1.6);
            let off = |l: &Lamp| (0..3).map(|k| (l.at[k] - mid[k]).abs()).sum::<i32>();
            let at = lamps.iter().min_by_key(|l| off(l)).map_or(mid, |l| l.at);
            lamps = vec![Lamp { at, rgb }];
        }
        let sum = |l: &Vec<Lamp>| l.iter().map(|l| l.rgb.x + l.rgb.z).sum::<f32>();
        if lamps.len() != self.lamps[k].len() || (sum(&lamps) - sum(&self.lamps[k])).abs() > 0.25 {
            let all = at.map(|v| v / 4);
            far = Some([all, all.map(|v| v + 3)]);
        }
        self.lamps[k] = lamps;
        if let Some(f) = far {
            self.stale = Some(self.stale.map_or(f, |s| join(s, f)));
        }
    }

    /// Whether there is nothing left to work out.
    pub fn settled(&self) -> bool {
        !self.busy && self.stale.is_none()
    }

    /// Works on, for so many lamps of the usual size. Once all are done, says which chunks have
    /// another light than before.
    pub fn work(&mut self, lamps: usize) -> Vec<usize> {
        if !self.busy {
            let Some(s) = self.stale.take() else { return Vec::new() };
            self.busy = true;
            // Only as far as light goes from there, and only what shines so far.
            let most = [LX, LY, LZ].map(|v| v as i32 - 1);
            self.part = [s[0].map(|v| (v - MOST).max(0)), std::array::from_fn(|k| (s[1][k] + MOST).min(most[k]))];
            let part = self.part;
            let near = |l: &&Lamp| (0..3).all(|k| l.at[k] + reach(l) >= part[0][k] && l.at[k] - reach(l) <= part[1][k]);
            self.todo = self.lamps.iter().flatten().filter(near).copied().collect();
            for y in part[0][1]..=part[1][1] {
                for z in part[0][2]..=part[1][2] {
                    self.next[block([part[0][0], y, z])..=block([part[1][0], y, z])].fill(V3::ZERO);
                }
            }
            return Vec::new();
        }
        if !self.todo.is_empty() {
            // Those that reach far count for more, as they take longer.
            let mut left = lamps as f32;
            while left > 0.0 {
                let Some(l) = self.todo.pop() else { break };
                left -= (reach(&l) as f32 / REACH as f32).powi(3);
                self.spread(l);
            }
            return Vec::new();
        }
        self.busy = false;
        let mut other = vec![false; CHUNKS];
        let part = self.part.map(|c| c.map(|v| v as usize));
        for y in part[0][1]..=part[1][1] {
            for z in part[0][2]..=part[1][2] {
                let row = (y * LZ + z) * LX;
                let row = row + part[0][0]..row + part[1][0] + 1;
                for (x, (now, next)) in self.now[row.clone()].iter_mut().zip(&self.next[row]).enumerate() {
                    // What is too little to see stays, or it would add up unseen.
                    if (now.x - next.x).abs() <= 0.035 && (now.y - next.y).abs() <= 0.035 && (now.z - next.z).abs() <= 0.035 {
                        continue;
                    }
                    *now = *next;
                    let x = x + part[0][0];
                    // A block lights what is next to it as well.
                    for (x, y, z) in [(x, y, z), (x.saturating_sub(1), y, z), (x + 1, y, z), (x, y.saturating_sub(1), z), (x, y + 1, z), (x, y, z.saturating_sub(1)), (x, y, z + 1)] {
                        if x < LX && y < LY && z < LZ {
                            other[(y / 4 * CZ + z / 4) * CX + x / 4] = true;
                        }
                    }
                }
            }
        }
        (0..CHUNKS).filter(|&k| other[k]).collect()
    }

    fn spread(&mut self, l: Lamp) {
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.seen.fill(0);
            self.stamp = 1;
        }
        let reach = reach(&l) as f32;
        let part = self.part;
        let mut ways = std::mem::take(&mut self.ways);
        ways.clear();
        ways.push((l.at, 0));
        self.seen[block(l.at)] = self.stamp;
        let mut k = 0;
        while k < ways.len() {
            let (c, way) = ways[k];
            k += 1;
            let d = [c[0] - l.at[0], c[1] - l.at[1], c[2] - l.at[2]];
            let straight = ((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) as f32).sqrt();
            let least = (d[0].abs() + d[1].abs() + d[2].abs()).max(1);
            let round = (way.max(1) as f32 / least as f32).powi(2);
            let far = straight * round / reach;
            if far >= 1.0 {
                continue;
            }
            let i = block(c);
            if (0..3).all(|k| (part[0][k]..=part[1][k]).contains(&c[k])) {
                self.next[i] += l.rgb * ((1.0 - far) * (1.0 - far));
            }
            if self.full[i] > SHUT && way > 0 {
                continue;
            }
            for s in SIDES {
                let n = [c[0] + s[0], c[1] + s[1], c[2] + s[2]];
                if fits(n) && self.seen[block(n)] != self.stamp {
                    self.seen[block(n)] = self.stamp;
                    if self.full[block(n)] <= SHUT {
                        ways.push((n, way + 1));
                    }
                }
            }
        }
        self.ways = ways;
    }

    /// The light on something at `p` that faces `n`.
    pub fn on(&self, p: V3, n: V3) -> V3 {
        let q = (p + n * 2.6) * 0.25 - v3(0.5, 0.5, 0.5);
        let c = cell(q);
        let f = q - low(c);
        let (mut sum, mut weight, mut full) = (V3::ZERO, 0.001, 0.0);
        for k in 0..8 {
            let b = [c[0] + (k & 1), c[1] + (k >> 1 & 1), c[2] + (k >> 2)];
            if !fits(b) {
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
            weight += t;
        }
        let shade = 1.0 - 0.75 * full.min(0.85);
        (sum * (1.0 / weight) + GLOOM) * shade
    }

    /// The same as a colour, 0xRRGGBBAA.
    pub fn paint(&self, p: V3, n: V3, side: f32) -> u32 {
        colour(self.on(p, n) * side, 255)
    }
}

pub fn colour(c: V3, a: u32) -> u32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
    b(c.x) << 24 | b(c.y) << 16 | b(c.z) << 8 | a
}
