//! Finding the way on foot.

use crate::maths::V3;
use crate::shapes::*;
use crate::stuff::*;
use crate::world::*;

/// How far one would drop for a short cut.
const DROP: i32 = 2;

pub struct Nav {
    seen: Vec<u32>,
    from: Vec<u32>,
    round: u32,
    queue: Vec<u32>,
}

/// Whether one can be in this cell: it is open, or has something low in it.
fn open(w: &World, c: Cell) -> bool {
    let (m, s) = w.get(c);
    m == AIR || matches!(s, SLAB | 3..=6 | 11..=14)
}

/// Whether there is something to stand on in this cell.
pub fn footing(w: &World, c: Cell) -> bool {
    let (m, s) = w.get(c);
    if m != AIR {
        return matches!(s, SLAB | 3..=6 | 11..=14) && open(w, [c[0], c[1] + 1, c[2]]) && w.at([c[0], c[1] + 1, c[2]]) == AIR;
    }
    let (b, t) = w.get([c[0], c[1] - 1, c[2]]);
    b != AIR && forms()[t as usize].cover[2] != 0 && w.at([c[0], c[1] + 1, c[2]]) == AIR
}

impl Nav {
    pub fn new() -> Nav {
        Nav { seen: vec![0; CELLS], from: vec![0; CELLS], round: 0, queue: Vec::new() }
    }

    /// The cells to go through, from the next one on, to the first that will do.
    /// Looks at no more than `most` places. Without one that will do, to
    /// whichever comes `nearest`.
    pub fn path(&mut self, w: &World, at: V3, most: usize, done: impl Fn(Cell) -> bool, nearest: Option<V3>) -> Option<Vec<Cell>> {
        let mut c = cell(at + V3::UP * 0.3);
        for _ in 0..4 {
            if footing(w, c) {
                break;
            }
            c[1] -= 1;
        }
        if !inside(c) {
            return None;
        }
        self.round += 1;
        let start = index(c) as u32;
        self.queue.clear();
        self.queue.push(start);
        self.seen[start as usize] = self.round;
        let mut k = 0;
        let mut end = None;
        let mut close = (f32::MAX, start);
        while k < self.queue.len() && k < most {
            let i = self.queue[k];
            k += 1;
            let c = place(i as usize);
            if done(c) {
                end = Some(i);
                break;
            }
            if let Some(to) = nearest {
                let d = (middle(c) - to).len2();
                if d < close.0 {
                    close = (d, i);
                }
            }
            let up = w.at([c[0], c[1] + 2, c[2]]) == AIR;
            for d in WAYS {
                for dy in (-DROP..=1).rev() {
                    let n = [c[0] + d[0], c[1] + dy, c[2] + d[1]];
                    if dy == 1 && !up || !inside(n) {
                        continue;
                    }
                    if footing(w, n) {
                        // Down only through what is open.
                        let j = index(n);
                        if self.seen[j] != self.round && (dy >= 0 || (n[1] + 1..=c[1] + 1).all(|y| w.at([n[0], y, n[2]]) == AIR)) {
                            self.seen[j] = self.round;
                            self.from[j] = i;
                            self.queue.push(j as u32);
                        }
                        break;
                    }
                }
            }
        }
        let mut i = end.or(nearest.map(|_| close.1))?;
        let mut path = Vec::new();
        while i != start {
            path.push(place(i as usize));
            i = self.from[i as usize];
        }
        path.reverse();
        Some(path)
    }
}
