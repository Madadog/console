//! The codex and the score: what goes round the rules, and can be checked
//! without a console.

use super::*;
use crate::codex::*;
use crate::score::{self, Mood, BAR, BARS, BASS, DRUM, LEAD, LOOP, THEMES};

#[test]
fn the_codex_remembers_what_a_run_showed() {
    // Every entry has a bit of its own.
    let mut c = Codex::default();
    let all: Vec<Entry> = PAGES.iter().flat_map(|p| p.entries()).collect();
    assert_eq!(c.total(), (0, all.len()));
    for (i, &e) in all.iter().enumerate() {
        assert!(!c.has(e) && c.add(e) && c.has(e) && !c.add(e), "{e:?}");
        assert_eq!(c.total().0, i + 1, "{e:?} shares a bit");
    }
    assert!(PAGES.iter().all(|&p| c.found(p) == p.entries().len()));

    // A run shows its skills, runes, words, relics and foes, once each.
    let mut c = Codex::default();
    let mut s = with(&[Skill::Bolt]);
    add_rune(&mut s, 0, Rune::Volt, 1);
    add_rune(&mut s, 0, Rune::Surge, 1);
    s.relics[Relic::Oracle as usize] = true;
    let at = s.player.pos + v2(60.0, 0.0);
    let e = s.make_enemy(Kind::Crab, at, false);
    s.enemies.push(e);
    let new = c.look(&s);
    for e in [Entry::Skill(Skill::Bolt), Entry::Rune(Rune::Volt), Entry::Rune(Rune::Surge), Entry::Word(Word::Storm), Entry::Relic(Relic::Oracle)] {
        assert!(new.contains(&e), "{e:?}");
    }
    assert!(!c.has(Entry::Foe(Kind::Crab)), "it hasn't come up yet");
    s.enemies[0].spawn = 0.0;
    s.enemies[0].mark = Some(Mark::Shelled);
    assert_eq!(c.look(&s), [Entry::Foe(Kind::Crab), Entry::Mark(Mark::Shelled)]);
    assert!(c.look(&s).is_empty());
    let mut s = facing(GLEANER);
    s.enemies[0].spawn = 0.0;
    assert!(c.look(&s).contains(&Entry::Boss(GLEANER)));
}

#[test]
fn every_theme_holds_together() {
    for (i, t) in THEMES.iter().enumerate() {
        assert_eq!(t.tune.len(), BARS * 8, "theme {i}");
        // Each bar's tune lands on a note of the bar's chord.
        for bar in 0..BARS {
            let (d, _) = t.sung(bar * 8).unwrap_or_else(|| panic!("theme {i}: bar {bar} starts with nothing"));
            let up = (d - t.chords[bar] as i32).rem_euclid(7);
            assert!(matches!(up, 0 | 2 | 4), "theme {i}: bar {bar} opens on degree {d} over chord {}", t.chords[bar]);
        }
        let mut loud = Vec::new();
        for mood in [Mood::Calm, Mood::Fight, Mood::Boss] {
            let mut n = [0; score::PARTS];
            for k in 0..LOOP {
                let notes = score::step(t, mood, k);
                assert_eq!(notes, score::step(t, mood, k + LOOP), "it goes round");
                for (part, note) in notes.iter().enumerate() {
                    let Some(note) = note else { continue };
                    n[part] += 1;
                    assert!(note.vol > 0.0 && note.vol <= 1.0 && note.steps > 0.0);
                    match part {
                        BASS => assert!((28.0..=60.0).contains(&note.midi), "theme {i}: bass {}", note.midi),
                        DRUM => {}
                        _ => assert!((48.0..=96.0).contains(&note.midi), "theme {i}: part {part} at {}", note.midi),
                    }
                }
            }
            assert!(n[BASS] >= BARS, "theme {i} {mood:?}");
            assert_eq!(n[DRUM] > 0, mood != Mood::Calm);
            assert_eq!(n[LEAD] > 0, mood == Mood::Boss);
            loud.push(n.iter().sum::<usize>());
        }
        // More goes on the worse it gets.
        assert!(loud.windows(2).all(|w| w[1] > w[0]), "theme {i}: {loud:?}");
        assert!(LOOP as f32 / t.steps_per_second() > 14.0);
    }
    assert_eq!(LOOP, BAR * BARS);
}
