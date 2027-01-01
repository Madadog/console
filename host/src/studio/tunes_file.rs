//! Writes sound files. They are read by `tunes.rs`, which carts share.

use crate::tunes::{Tunes, KNOBS, SOUNDS};
use std::fmt::Write;

pub fn write(t: &Tunes) -> String {
    let mut s = String::from("amigo-sounds 1\n\n#     name        ");
    for k in KNOBS {
        write!(s, " {:>4}", &k.name[..k.name.len().min(4)]).ok();
    }
    s.push('\n');
    let used = (0..SOUNDS).rev().find(|&i| t.sounds[i].name[0] != 0).map_or(0, |i| i + 1);
    for x in &t.sounds[..used] {
        let name = if x.name[0] == 0 { "-" } else { x.name() };
        write!(s, "sound {name:<12}").ok();
        x.knobs.iter().for_each(|k| s.push_str(&format!(" {k:>4}")));
        s.push('\n');
    }
    write!(s, "\ntempo {}\nsong", t.tempo).ok();
    t.song[..t.song_len].iter().for_each(|p| s.push_str(&format!(" {p}")));
    s.push('\n');
    for (i, p) in t.patterns.iter().enumerate() {
        if p.iter().flatten().all(|c| c[1] == 0) {
            continue;
        }
        write!(s, "\npattern {i}\n").ok();
        for row in p {
            let cells: Vec<String> = row.iter().map(|&[n, x]| if x == 0 { ".".into() } else { format!("{n}:{}", x - 1) }).collect();
            let line = cells.iter().map(|c| format!("{c:<7}")).collect::<String>();
            s.push_str(line.trim_end());
            s.push('\n');
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_come_back_as_they_were() {
        let mut t = super::super::starter::tunes();
        t.sounds[31] = super::super::starter::sound("twelve_chars", [7, 12, -48, 24, 240, 120, 240, 100, 100, 0, 100, 100]);
        t.patterns[31][31][3] = [127, 32];
        let text = write(&t);
        assert!(Tunes::parse(text.as_bytes()).unwrap() == t);
        assert!(Tunes::parse(text.replace('\n', "\r\n").as_bytes()).unwrap() == t);
        assert!(Tunes::parse(write(&Tunes::EMPTY).as_bytes()).unwrap() == Tunes::EMPTY);
        for (bad, line) in [("sound x 1 2", 1), ("tempo fast", 1), ("\nsong 99", 2), ("pattern 0\n60:1", 2), ("what", 1), ("sound a 9 60 0 0 8 0 8 60 0 100 0 0", 1)] {
            assert_eq!(Tunes::parse(bad.as_bytes()).err(), Some(line), "{bad}");
        }
    }
}
