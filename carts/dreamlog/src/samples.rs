//! The recordings, such as they are: made up out of arithmetic when the cart
//! starts, one a frame, while the content note is being read.
//!
//! All are 8-bit and of a low rate, on purpose. Loops are built going round
//! in a circle, so that they have no seam.

use core::f32::consts::PI;

/// Which slot each is in, and the order they are made.
pub const PIANO: usize = 0;
pub const PIANO_LOW: usize = 1;
pub const VOICE: usize = 2;
pub const BREATH: usize = 3;
pub const RAIN: usize = 4;
pub const ROOM: usize = 5;
pub const NAMES: usize = 6;
pub const WATER: usize = 7;
pub const EMBER: usize = 8;
pub const TRAM: usize = 9;
pub const COUNT: usize = 10;

/// Samples a second, and the note it was "recorded" at (69 is a440).
pub const RATE: [(f32, f32); COUNT] = [
    (16_000.0, 69.0),
    (12_000.0, 48.0),
    (14_080.0, 57.0),
    (11_025.0, 60.0),
    (11_025.0, 60.0),
    (5_512.0, 60.0),
    (8_000.0, 60.0),
    (8_000.0, 60.0),
    (11_025.0, 60.0),
    (8_000.0, 60.0),
];

/// Where breathing in stops, and breathing out starts.
pub const BREATH_OUT: usize = 9_000;
/// How long each name on the radio has, in samples.
pub const NAME_LEN: usize = 14_000;

pub fn make(slot: usize) -> Vec<i8> {
    match slot {
        PIANO => piano(440.0, 16_000.0, 51_000, 11, 0.000_7, 1.0),
        PIANO_LOW => piano(130.813, 12_000.0, 50_000, 20, 0.000_25, 1.7),
        VOICE => voice(),
        BREATH => breath(),
        RAIN => rain(),
        ROOM => room(),
        NAMES => names(),
        WATER => water(),
        EMBER => ember(),
        TRAM => tram(),
        _ => Vec::new(),
    }
}

/// Numbers that look random and are the same every time.
struct Rnd(u32);
impl Rnd {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 8_388_608.0 - 1.0
    }
    /// 0 to 1.
    fn unit(&mut self) -> f32 {
        self.next() * 0.5 + 0.5
    }
}

/// To 8 bits, at most `top` of full scale, with a little noise so that quiet
/// tails go to hiss and not to steps.
fn eight(v: &[f32], top: f32) -> Vec<i8> {
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    let peak = v.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
    let k = 127.0 * top / peak;
    let mut r = Rnd(77);
    v.iter().map(|x| ((x - mean) * k + r.next() * 0.35).round().clamp(-127.0, 127.0) as i8).collect()
}

/// A resonance: what is near `hz` rings, `wide` Hz about it.
#[derive(Clone, Copy)]
struct Ring {
    a: f32,
    b: f32,
    k: f32,
    y: [f32; 2],
}
impl Ring {
    fn new(hz: f32, wide: f32, rate: f32) -> Ring {
        let mut r = Ring { a: 0.0, b: 0.0, k: 0.0, y: [0.0; 2] };
        r.tune(hz, wide, rate);
        r
    }
    fn tune(&mut self, hz: f32, wide: f32, rate: f32) {
        let q = 1.0 - PI * wide / rate;
        (self.a, self.b) = (2.0 * q * (2.0 * PI * hz / rate).cos(), -q * q);
        // About the same loudness wherever it is.
        self.k = (1.0 - q) * (2.0 * PI * hz / rate).sin().max(0.1) * 2.0;
    }
    fn go(&mut self, x: f32) -> f32 {
        let y = x * self.k + self.a * self.y[0] + self.b * self.y[1];
        self.y = [y, self.y[0]];
        y
    }
}

/// Fold the last `over` samples into the first, and drop them: a loop.
fn seamless(mut v: Vec<f32>, over: usize) -> Vec<f32> {
    let n = v.len() - over;
    for i in 0..over {
        let k = i as f32 / over as f32;
        // Noise adds up by power.
        v[i] = v[i] * k.sqrt() + v[n + i] * (1.0 - k).sqrt();
    }
    v.truncate(n);
    v
}

/// An upright that nobody has had tuned: strings stiff enough to be a little
/// sharp at the top, a pair to each note and not quite agreeing, and a felt
/// hammer you can hear.
fn piano(f0: f32, rate: f32, len: usize, partials: usize, stiff: f32, long: f32) -> Vec<i8> {
    let mut v = vec![0.0f32; len];
    for n in 1..=partials {
        let nf = n as f32;
        // The hammer lands an eighth of the way along, so the eighth is missing.
        let loud = (PI * nf / 8.2).sin().abs() / nf.powf(1.25);
        for (string, off) in [(0.62, 0.9994), (0.38, 1.0009f32)] {
            let hz = f0 * nf * (1.0 + stiff * nf * nf).sqrt() * off.powf(1.0 + 0.2 * nf);
            if hz > rate * 0.45 {
                continue;
            }
            let w = 2.0 * PI * hz / rate;
            let slow = (-1.0 / (rate * long * 1.5 / (1.0 + 0.35 * (nf - 1.0)))).exp();
            let turn = 2.0 * w.cos();
            let (mut a, mut b) = (-(w).sin(), 0.0f32);
            let mut fall = loud * string;
            for x in v.iter_mut() {
                *x += b * fall;
                fall *= slow;
                (a, b) = (b, turn * b - a);
            }
        }
    }
    let mut r = Rnd(5);
    let (mut thud, mut felt) = (Ring::new(180.0, 160.0, rate), 0.0);
    let quick = rate * 0.0025;
    for (i, x) in v.iter_mut().enumerate() {
        let t = i as f32;
        // The blow.
        if t < rate * 0.12 {
            felt += (r.next() - felt) * 0.35;
            *x += thud.go(felt * (-t / (rate * 0.008)).exp()) * 2.6 + felt * 0.10 * (-t / (rate * 0.012)).exp();
        }
        // Strings take a moment, fall fast at first, and there is an end.
        let fall = if t < rate { 1.0 + 0.5 * (-t / (rate * 0.18)).exp() } else { 1.0 };
        *x *= (t / quick).min(1.0) * ((len - i) as f32 / (rate * 0.5)).min(1.0) * fall;
    }
    eight(&v, 1.0)
}

/// Somebody singing with their mouth nearly shut: 128 turns of a note, going
/// round. It isn't quite the same each turn.
fn voice() -> Vec<i8> {
    const TURNS: usize = 128;
    const TURN: usize = 64;
    let len = TURNS * TURN;
    let mut v = vec![0.0f32; len];
    // One turn of a circle, to look sines up in.
    let table: Vec<f32> = (0..len).map(|i| (2.0 * PI * i as f32 / len as f32).sin()).collect();
    for n in 1..=20usize {
        let hz = 220.0 * n as f32;
        // "Oo", with a bit of "m" in it.
        let near = |at: f32, wide: f32| 1.0 / (1.0 + ((hz - at) / wide).powi(2));
        let loud = (near(330.0, 130.0) + 0.32 * near(850.0, 140.0) + 0.07 * near(2500.0, 300.0)) / (n as f32).powf(0.6);
        let (sway, off) = (1 + n % 3, n * 3100);
        for (i, x) in v.iter_mut().enumerate() {
            let push = (table[(i * sway) % len] * 0.04 * len as f32) as i32;
            let at = (i * n * TURNS) as i32 + push;
            *x += table[at.rem_euclid(len as i32) as usize] * loud * (1.0 + 0.22 * table[(i * sway + off) % len]);
        }
    }
    // And air.
    let mut r = Rnd(9);
    let mut air = Ring::new(900.0, 700.0, 14_080.0);
    let hiss: Vec<f32> = (0..len + 1000).map(|_| air.go(r.next())).collect();
    for (x, h) in v.iter_mut().zip(seamless(hiss, 1000)) {
        *x += h * 0.10;
    }
    eight(&v, 1.0)
}

/// In, through the nose; and out, which is lower.
fn breath() -> Vec<i8> {
    let rate = RATE[BREATH].0;
    let mut r = Rnd(21);
    let mut v = Vec::with_capacity(BREATH_OUT + 12_500);
    let ways = [
        (BREATH_OUT, 0.7, [(1150.0, 500.0), (2300.0, 900.0), (3700.0, 1200.0)]),
        (12_500, 0.22, [(520.0, 320.0), (1250.0, 500.0), (2500.0, 900.0)]),
    ];
    for (len, peak, rings) in ways {
        let mut rings = rings.map(|(hz, wide)| Ring::new(hz, wide, rate));
        for i in 0..len {
            let k = i as f32 / len as f32;
            let shape = if k < peak { k / peak } else { (1.0 - k) / (1.0 - peak) };
            let shape = shape * shape * (3.0 - 2.0 * shape);
            let x = r.next();
            v.push((rings[0].go(x) + 0.55 * rings[1].go(x) + 0.25 * rings[2].go(x)) * shape);
        }
    }
    eight(&v, 1.0)
}

/// Drops on a window, over the sound of the ones that missed.
fn rain() -> Vec<i8> {
    let rate = RATE[RAIN].0;
    let len = 44_100;
    let mut r = Rnd(1);
    let mut low = 0.0;
    let v: Vec<f32> = (0..len + 4000)
        .map(|_| {
            low += (r.next() - low) * 0.30;
            low * 0.10
        })
        .collect();
    let mut v = seamless(v, 4000);
    for _ in 0..420 {
        let at = (r.unit() * len as f32) as usize;
        // Most are small. Glass rings a little, and high.
        let size = r.unit().powi(4);
        let hz = 1300.0 + 2600.0 * r.unit() * (1.0 - 0.6 * size);
        let w = 2.0 * PI * hz / rate;
        let last = 60 + (260.0 * size) as usize;
        for i in 0..last {
            let k = i as f32 / last as f32;
            v[(at + i) % len] += (w * i as f32).sin() * (1.0 - k).powi(3) * (i as f32 / 5.0).min(1.0) * (0.03 + 0.20 * size);
        }
    }
    eight(&v, 0.9)
}

/// A room with nobody saying anything: the fridge, and air.
fn room() -> Vec<i8> {
    let len = RATE[ROOM].0 as usize * 3;
    let mut r = Rnd(3);
    let (mut a, mut b) = (0.0, 0.0);
    let air: Vec<f32> = (0..len + 2000)
        .map(|_| {
            a += (r.next() - a) * 0.12;
            b += (a - b) * 0.2;
            b
        })
        .collect();
    let mut v = seamless(air, 2000);
    for (hz, loud) in [(50.0, 0.05), (100.0, 0.10), (150.0, 0.025), (200.0, 0.035), (300.0, 0.012)] {
        for (i, x) in v.iter_mut().enumerate() {
            // Three seconds is a whole number of all of these.
            let k = 2.0 * PI * i as f32 / len as f32;
            *x += (k * 3.0 * hz).sin() * loud * (1.0 + 0.15 * (k * 2.0).sin());
        }
    }
    eight(&v, 0.9)
}

/// What a mouth is doing: for how long (ms), its two resonances to begin with
/// and to end with, how much voice and how much breath.
type Mouth = (f32, (f32, f32), (f32, f32), f32, f32);
const fn gap(ms: f32) -> Mouth {
    (ms, (400.0, 1200.0), (400.0, 1200.0), 0.0, 0.0)
}
const fn say(ms: f32, a: (f32, f32), b: (f32, f32), voice: f32) -> Mouth {
    (ms, a, b, voice, 0.02)
}
const fn hiss(ms: f32, at: (f32, f32), loud: f32) -> Mouth {
    (ms, at, at, 0.0, loud)
}
const OH: (f32, f32) = (480.0, 860.0);
const AH: (f32, f32) = (730.0, 1250.0);
const EH: (f32, f32) = (540.0, 1800.0);
const EE: (f32, f32) = (290.0, 2200.0);
const UH: (f32, f32) = (600.0, 1200.0);
const NN: (f32, f32) = (260.0, 1300.0);
const LL: (f32, f32) = (380.0, 1000.0);
const RR: (f32, f32) = (380.0, 1250.0);

/// A list being read, a surname and then a first name, by somebody who has
/// read a great many lists. It has the shape of `script::NAMES_READ`: Osei,
/// Kofi; Reid, Joanne; Cole, Ida; Nair, Priya; one that isn't read; Reid,
/// Callum. You can't make out a word of it.
#[rustfmt::skip]
const LIST: [&[Mouth]; 6] = [
    &[
        say(190.0, OH, OH, 1.0), hiss(100.0, (2000.0, 3300.0), 0.30), say(240.0, EH, EE, 0.9), gap(230.0),
        hiss(35.0, (900.0, 1500.0), 0.5), say(170.0, OH, OH, 1.0), hiss(90.0, (1200.0, 2800.0), 0.16), say(230.0, EE, EE, 0.7),
    ],
    &[
        say(80.0, RR, RR, 0.6), say(270.0, EE, EE, 0.9), gap(45.0), hiss(15.0, (1800.0, 3000.0), 0.3), gap(210.0),
        hiss(45.0, (1900.0, 2700.0), 0.35), say(110.0, OH, OH, 0.8), say(240.0, AH, EH, 1.0), say(130.0, NN, NN, 0.4),
    ],
    &[
        hiss(40.0, (800.0, 1400.0), 0.5), say(250.0, OH, OH, 1.0), say(130.0, LL, LL, 0.5), gap(230.0),
        say(260.0, AH, EE, 1.0), gap(40.0), hiss(12.0, (1800.0, 3000.0), 0.2), say(190.0, UH, UH, 0.6),
    ],
    &[
        say(90.0, NN, NN, 0.45), say(270.0, EH, RR, 1.0), gap(250.0),
        hiss(18.0, (700.0, 1500.0), 0.4), say(60.0, RR, RR, 0.6), say(230.0, EE, EE, 1.0), say(200.0, UH, UH, 0.6),
    ],
    &[],
    &[
        say(80.0, RR, RR, 0.6), say(270.0, EE, EE, 0.9), gap(45.0), hiss(15.0, (1800.0, 3000.0), 0.3), gap(210.0),
        hiss(40.0, (1000.0, 1700.0), 0.5), say(190.0, AH, AH, 1.0), say(80.0, LL, LL, 0.5), say(110.0, UH, UH, 0.6), say(150.0, NN, (240.0, 1000.0), 0.4),
    ],
];

fn names() -> Vec<i8> {
    let rate = RATE[NAMES].0;
    let mut v: Vec<f32> = Vec::with_capacity(NAME_LEN * 6);
    let mut r = Rnd(1941);
    for name in LIST {
        let whole: f32 = name.iter().map(|m| m.0).sum::<f32>().max(1.0);
        let (mut one, mut two) = (Ring::new(500.0, 90.0, rate), Ring::new(1500.0, 130.0, rate));
        let (mut turn, mut sofar) = (0.0f32, 0.0f32);
        let (mut voice, mut air) = (0.0f32, 0.0f32);
        let (mut hz, start) = (118.0, v.len());
        // A breath's worth of nothing before each.
        v.resize(start + 1200, 0.0);
        for &(ms, a, b, voiced, breathy) in name {
            let n = (ms * rate / 1000.0) as usize;
            for i in 0..n {
                if i % 16 == 0 {
                    let k = i as f32 / n as f32;
                    one.tune(a.0 + (b.0 - a.0) * k, 90.0, rate);
                    two.tune(a.1 + (b.1 - a.1) * k, 140.0, rate);
                    // The surname stays up, and the first name comes down.
                    let at = (sofar + ms * k) / whole;
                    hz = 118.0 - 34.0 * at * at + 9.0 * (at * 9.0).sin();
                }
                turn += hz / rate;
                turn -= turn.floor();
                voice += (voiced - voice) * 0.006;
                air += (breathy - air) * 0.02;
                let x = (turn * 2.0 - 1.0) * (1.0 - turn) * voice + r.next() * air;
                v.push(one.go(x) + 0.8 * two.go(x));
            }
            sofar += ms;
        }
        // Let the mouth finish.
        for _ in 0..200 {
            v.push(one.go(0.0) + 0.8 * two.go(0.0));
        }
        v.resize(start + NAME_LEN, 0.0);
    }
    // The hiss between stations is all through it, and comes and goes.
    let peak = v.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
    let len = v.len();
    let noise: Vec<f32> = (0..len + 2000).map(|_| r.next()).collect();
    let mut loud = 0.0;
    for (i, (x, h)) in v.iter_mut().zip(seamless(noise, 2000)).enumerate() {
        if i % 64 == 0 {
            let k = 2.0 * PI * i as f32 / len as f32;
            loud = 0.085 + 0.03 * (k * 5.0).sin() + 0.02 * (k * 13.0).sin();
        }
        *x = *x / peak + h * loud;
    }
    eight(&v, 1.0)
}

/// A pool at night, lapping at its own edge.
fn water() -> Vec<i8> {
    let rate = RATE[WATER].0;
    let len = 32_000;
    let mut r = Rnd(12);
    let (mut a, mut b) = (0.0, 0.0);
    let v: Vec<f32> = (0..len + 4000)
        .map(|_| {
            a += (r.next() - a) * 0.25;
            b += (a - b) * 0.25;
            b
        })
        .collect();
    let mut v = seamless(v, 4000);
    for (i, x) in v.iter_mut().enumerate() {
        let k = 2.0 * PI * i as f32 / len as f32;
        let lap = (0.5 + 0.5 * (k * 3.0).sin()).powi(3) + 0.7 * (0.5 + 0.5 * (k * 4.0 + 1.0).sin()).powi(4);
        *x *= 0.12 + 0.35 * lap;
    }
    // Drips: a bubble's note goes up as it closes.
    for _ in 0..13 {
        let at = (r.unit() * len as f32) as usize;
        let (hz, loud) = (480.0 + 700.0 * r.unit(), 0.03 + 0.05 * r.unit());
        let mut turn = 0.0;
        for i in 0..900 {
            let k = i as f32 / 900.0;
            turn += hz * (1.0 + 0.9 * k) / rate;
            v[(at + i) % len] += (2.0 * PI * turn).sin() * loud * (k * 14.0).min(1.0) * (1.0 - k).powi(3);
        }
    }
    eight(&v, 0.9)
}

/// Embers: a low draught, and cracks.
fn ember() -> Vec<i8> {
    let len = 33_000;
    let mut r = Rnd(40);
    let mut low = 0.0;
    let v: Vec<f32> = (0..len + 3000)
        .map(|_| {
            low += (r.next() - low) * 0.05;
            low * 0.22
        })
        .collect();
    let mut v = seamless(v, 3000);
    for _ in 0..85 {
        let at = (r.unit() * len as f32) as usize;
        let size = r.unit().powi(3);
        let last = 25 + (150.0 * size) as usize;
        let mut soft = 0.0;
        for i in 0..last {
            let k = i as f32 / last as f32;
            soft += (r.next() - soft) * 0.6;
            v[(at + i) % len] += soft * (1.0 - k).powi(2) * (i as f32 / 4.0).min(1.0) * (0.10 + 0.45 * size);
        }
    }
    eight(&v, 0.9)
}

/// Bogies over joints, two and two, and the motor's note under it.
fn tram() -> Vec<i8> {
    let rate = RATE[TRAM].0;
    let len = 19_200;
    let mut r = Rnd(9);
    let (mut a, mut b) = (0.0, 0.0);
    let v: Vec<f32> = (0..len + 3000)
        .map(|_| {
            a += (r.next() - a) * 0.09;
            b += (a - b) * 0.12;
            b * 1.2
        })
        .collect();
    let mut v = seamless(v, 3000);
    for (i, x) in v.iter_mut().enumerate() {
        // 2.4 seconds is a whole number of turns of these.
        let t = 2.0 * PI * i as f32 / rate;
        *x += 0.035 * (95.0 * t).sin() + 0.018 * (190.0 * t).sin() + 0.007 * (475.0 * t).sin();
    }
    for at in [0.10, 0.34, 1.30, 1.54] {
        let at = (at * rate) as usize;
        let mut ring = Ring::new(85.0, 45.0, rate);
        let mut iron = Ring::new(620.0, 160.0, rate);
        for i in 0..2400 {
            let k = i as f32 / 2400.0;
            let blow = if i < 60 { (i as f32 / 60.0 * PI).sin() } else { 0.0 };
            v[(at + i) % len] += (ring.go(blow) * 5.0 + iron.go(blow * r.next()) * 0.5) * (1.0 - k);
        }
    }
    eight(&v, 0.9)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(v: &[i8]) -> f32 {
        (v.iter().map(|&x| (x as f32).powi(2)).sum::<f32>() / v.len().max(1) as f32).sqrt()
    }

    #[test]
    fn they_all_fit_in_the_console_with_room_to_spare() {
        let mut whole = 0;
        for s in 0..COUNT {
            let v = make(s);
            whole += v.len();
            assert!(rms(&v) > 4.0, "slot {s} is all but silent");
            // Nothing sits off to one side.
            let mean = v.iter().map(|&x| x as f32).sum::<f32>() / v.len() as f32;
            assert!(mean.abs() < 2.5, "slot {s} leans by {mean}");
        }
        assert!(whole < 460 * 1024, "{whole} bytes");
    }

    #[test]
    fn loops_have_no_seam() {
        for s in [VOICE, RAIN, ROOM, NAMES, WATER, EMBER, TRAM] {
            let v = make(s);
            let step = |i: usize| (v[(i + 1) % v.len()] as f32 - v[i] as f32).abs();
            let mut all: Vec<f32> = (0..v.len()).map(step).collect();
            let seam = all.pop().unwrap();
            all.sort_by(f32::total_cmp);
            assert!(seam <= all[all.len() * 995 / 1000] + 1.0, "slot {s} jumps {seam} at its seam");
        }
    }

    #[test]
    fn what_plays_once_starts_and_ends_at_nothing() {
        for s in [PIANO, PIANO_LOW, BREATH] {
            let v = make(s);
            assert!(v[0].abs() <= 2 && v[v.len() - 1].abs() <= 2, "slot {s}");
        }
        let b = make(BREATH);
        assert!(b[BREATH_OUT].abs() <= 2 && b[BREATH_OUT - 1].abs() <= 2);
    }

    /// Pitch, by lining the wave up with itself.
    fn pitch(v: &[i8], rate: f32, near: f32) -> f32 {
        let like = |lag: f32| -> f32 {
            let (i, k) = (lag as usize, lag.fract());
            let n = v.len() - 2 * i.max(1) - 400;
            (0..n).map(|j| v[j] as f32 * (v[j + i] as f32 * (1.0 - k) + v[j + i + 1] as f32 * k)).sum()
        };
        // Ten turns off, to see small differences.
        let mid = 10.0 * rate / near;
        let best = (-80..=80).map(|c| mid * 2f32.powf(c as f32 / 1200.0)).max_by(|a, b| like(*a).total_cmp(&like(*b)));
        10.0 * rate / best.unwrap()
    }

    #[test]
    fn the_piano_and_the_voice_are_in_tune() {
        for s in [PIANO, PIANO_LOW, VOICE] {
            let (rate, midi) = RATE[s];
            let hz = 440.0 * 2f32.powf((midi - 69.0) / 12.0);
            let v = make(s);
            let from = if s == VOICE { 0 } else { 4000 };
            let got = pitch(&v[from..from + 8000], rate, hz);
            let cents = 1200.0 * (got / hz).log2();
            // It's an old piano. But the notes must agree with each other.
            assert!(cents.abs() < 8.0, "slot {s} is {cents} cents out");
        }
    }

    #[test]
    fn one_name_is_not_read() {
        let v = make(NAMES);
        assert_eq!(v.len(), NAME_LEN * 6);
        let loud: Vec<f32> = v.chunks(NAME_LEN).map(rms).collect();
        for (i, l) in loud.iter().enumerate() {
            assert!(if i == 4 { *l < 12.0 } else { *l > 13.0 }, "{loud:?}");
        }
    }
}
