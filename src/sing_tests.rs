use super::*;
use crate::input::Source;
use crate::singplay::{Kind, STAGES};
use crate::singsongs::find;

fn step(at: At) -> SingRun {
    let Kind::Song(def) = STAGES[at.0].steps[at.1].kind else { panic!("not a song step") };
    SingRun::coached(at, def, find(def.song).unwrap(), 0, 0, false)
}

/// Play the chords of the current range on a pretend clock, missing those `skip` says.
fn perform(r: &mut SingRun, bass: bool, skip: impl Fn(usize) -> bool) {
    let bpm = r.tempo;
    let spb = 60.0 / bpm as f64;
    let (lo, _) = r.range();
    let t0 = Instant::now();
    r.clock = Some(Clock { t0, count_in: 0.0, bpm, lo, len: None, pass: 0 });
    let (first, end) = r.slot_range();
    let d = r.d.clone();
    for i in first..end {
        if skip(i - first) {
            continue;
        }
        let s = &d.slots[i];
        let at = t0 + Duration::from_secs_f64((s.start - lo) as f64 * spb);
        let mut keys = d.right[i].midis.clone();
        if bass {
            keys.push(bass_key(s.chord.root));
        }
        let down: Vec<NoteEvt> = keys.iter().map(|&midi| NoteEvt { midi, down: true, vel: 0.7, at, src: Source::Midi }).collect();
        r.on_events(&down);
        let up: Vec<NoteEvt> = down.iter().map(|e| NoteEvt { down: false, ..*e }).collect();
        r.on_events(&up);
    }
    r.finish_pass(true);
}

#[test]
fn the_songbook_player_is_as_it_was() {
    let r = SingRun::new(find("raghupati").unwrap(), true, false);
    assert!(r.hands == Hands::Left && r.pattern == Pattern::Block && r.shows_staff());
    assert!(r.dock_hints().is_empty() && r.coached_step().is_none());
    assert_eq!(r.tempo, 92.0);
}

#[test]
fn a_step_opens_slow_with_both_hands_on_its_section() {
    let r = step((5, 2));
    assert!(r.hands == Hands::BassChord && !r.shows_staff());
    assert_eq!(r.tempo_pct, 60.0);
    let i = r.d.spans.iter().position(|s| s.name == "VERSE").unwrap();
    assert_eq!(r.ab, Some((r.d.spans[i].first_bar, r.d.spans[i].first_bar + r.d.spans[i].bars - 1)));
    // the keys lit: one low bass note under a three-note chord
    let keys = r.dock_keys();
    assert!(keys.len() == 4 && keys[0].0 < 48 && keys[1..].iter().all(|k| k.0 >= 55));
    assert_eq!(r.dock_hints()[0], (36, 5));
    assert_eq!(r.d.right.len(), r.d.slots.len());
}

#[test]
fn the_first_song_test_judges_chords_and_speed() {
    let at = (5, 5);
    let mut r = step(at);
    assert!(r.ab.is_none());
    perform(&mut r, true, |_| false);
    assert_eq!(r.take_acts(), [CoachAct::Done(at)]);
    assert!(r.coach.as_ref().unwrap().result.as_ref().unwrap().0);

    // the right hand alone does not make a clean change
    let mut r = step(at);
    perform(&mut r, false, |_| false);
    assert!(r.take_acts().is_empty());
    // one chord in four missed is below eight in ten
    let mut r = step(at);
    perform(&mut r, true, |i| i % 4 == 0);
    assert!(r.take_acts().is_empty());
    // one in eight is fine
    let mut r = step(at);
    perform(&mut r, true, |i| i % 8 == 0);
    assert_eq!(r.take_acts(), [CoachAct::Done(at)]);
    // too slow, or only part of the song, does not count
    let mut r = step(at);
    r.tempo_pct = 50.0;
    perform(&mut r, true, |_| false);
    assert!(r.take_acts().is_empty());
    let mut r = step(at);
    r.ab = Some((0, 3));
    perform(&mut r, true, |_| false);
    assert!(r.take_acts().is_empty());
}

#[test]
fn a_section_test_passes_on_its_section_and_practice_never_does() {
    let at = (8, 5);
    let mut r = step(at);
    assert!(r.ab.is_some());
    perform(&mut r, true, |_| false);
    assert_eq!(r.take_acts(), [CoachAct::Done(at)]);
    let mut r = step((5, 2));
    perform(&mut r, true, |_| false);
    assert!(r.take_acts().is_empty() && r.coach.as_ref().unwrap().result.is_none());
}

#[test]
fn a_new_key_moves_the_chords_the_lights_and_the_melody() {
    let mut r = step((5, 2));
    r.set_shift(1, None);
    assert_eq!(r.take_shift_change(), Some(1));
    assert_eq!(r.take_shift_change(), None);
    assert_eq!(r.d.slots[0].chord.name, "D♭");
    assert!(r.prefer_flats());
    assert_eq!(r.dock_hints()[0].0, 37);
    assert!(r.ab.is_some(), "the section stays looped");
    perform(&mut r, true, |_| false);
    assert_eq!(r.last_pass.map(|(h, t)| h == t), Some(true), "scored in the new key");

    let mut r = SingRun::new(find("jana").unwrap(), true, false);
    r.set_shift(2, None);
    assert_eq!((r.d.mel_notes[0].2, r.d.sa, r.d.sa_name.as_deref()), (62, Some(62), Some("D")));
    assert_eq!(r.d.sargam_txt[0], "Sa");
    assert_eq!(r.d.letter_txt[0], "D");
    r.set_shift(0, None);
    assert_eq!(r.d.mel_notes[0].2, 60);
}

#[test]
fn the_current_line_is_kept_in_the_upper_third() {
    use super::live::{glide, scroll_target};
    // near the top there is nothing to scroll
    assert_eq!(scroll_target(0.0, 56.0, 300.0, 900.0), 0.0);
    // further down, the middle of the line sits a third of the way down
    let t = scroll_target(400.0, 56.0, 300.0, 900.0);
    assert!((400.0 + 28.0 - t - 100.0).abs() < 0.01, "{t}");
    // never past the end, and short words never move
    assert_eq!(scroll_target(880.0, 56.0, 300.0, 900.0), 600.0);
    assert_eq!(scroll_target(100.0, 56.0, 300.0, 200.0), 0.0);
    // the move is gradual and does arrive
    let mut o = 0.0;
    let first = glide(o, 200.0, 1.0 / 60.0);
    assert!(first > 0.0 && first < 40.0, "{first}");
    for _ in 0..120 {
        o = glide(o, 200.0, 1.0 / 60.0);
    }
    assert_eq!(o, 200.0);
}

#[test]
fn a_running_player_is_live_only_in_the_simple_view() {
    let song = crate::singsongs::find("tumitna").unwrap();
    for simple in [false, true] {
        let mut r = SingRun::new(song, true, false);
        if simple {
            r.simple_view();
        }
        assert!(!r.is_live(), "stopped");
        r.snapshot(Some(4.0), false, false);
        assert_eq!(r.is_live(), simple);
        r.snapshot_done();
        assert!(!r.is_live(), "finished");
    }
}

#[test]
fn an_easier_key_is_offered_only_when_there_is_one() {
    use crate::transpose::{black_chords, easier_neighbour, RANGE};
    for id in ["tumitna", "raghupati", "jana"] {
        let Some(song) = crate::singsongs::find(id) else { continue };
        for shift in -RANGE..=RANGE {
            let here = black_chords(song, shift).0;
            let better = [shift - 1, shift + 1].iter().any(|&s| s.abs() <= RANGE && black_chords(song, s).0 < here);
            match easier_neighbour(song, shift) {
                Some(s) => {
                    assert_eq!((s - shift).abs(), 1);
                    assert!(black_chords(song, s).0 < here);
                }
                None => assert!(!better, "{id} {shift}"),
            }
        }
    }
    let song = crate::singsongs::find("tumitna").unwrap();
    // D flat is next door to C; C is already the easiest
    assert_eq!(easier_neighbour(song, 1), Some(0));
    assert_eq!(easier_neighbour(song, 0), None);
}

#[test]
fn new_chords_are_listed_before_the_run() {
    let song = crate::singsongs::find("tumitna").unwrap();
    let mut r = SingRun::new(song, true, false);
    r.simple_view();
    assert!(r.unmet().is_empty(), "nothing to show unless asked");
    r.meet_first(vec!["C", "Am", "F", "G"]);
    assert!(r.unmet().is_empty(), "all taught");
    r.set_shift(1, None);
    let names: Vec<String> = r.unmet().iter().map(|&i| r.d.slots[i].chord.name.clone()).collect();
    assert_eq!(names.len(), 4, "{names:?}");
}
