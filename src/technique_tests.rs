use super::*;
use crate::songs::check_score;

/// Every exercise score in the section, with a name.
fn all_scores() -> Vec<(String, Score)> {
    let mut v: Vec<(String, Score)> = LEVELS.iter().map(|l| (format!("level {}", l.no), l.score())).collect();
    v.extend(warmups().into_iter().map(|w| (w.id, w.score)));
    for t in &TOUCHES {
        v.push((t.id.to_string(), Score::new(Clef::Treble, t.dsl)));
    }
    for p in &PEDALS {
        for c in p.chords {
            v.push((format!("{} {}", p.id, c.0), Score::new(Clef::Treble, &format!("{}w", c.1))));
        }
    }
    v
}

#[test]
fn every_exercise_is_complete_and_playable() {
    for (name, s) in all_scores() {
        check_score(&s).unwrap_or_else(|e| panic!("{name}: {e}"));
        for st in &s.staves {
            for e in &st.events {
                if e.is_rest() {
                    continue;
                }
                let m: Vec<i32> = e.notes.iter().map(|n| n.midi()).collect();
                assert!(m.iter().all(|m| (36..=96).contains(m)), "{name}: out of range {m:?}");
                assert_eq!(e.fingers.len(), e.notes.len(), "{name}: unfingered");
                assert!(e.fingers.iter().all(|f| (1..=5).contains(f)), "{name}: {:?}", e.fingers);
                assert!(m.iter().max().unwrap() - m.iter().min().unwrap() <= 12, "{name}: hand stretched");
            }
        }
    }
}

#[test]
fn levels_are_two_handed_short_and_numbered() {
    for (i, l) in LEVELS.iter().enumerate() {
        assert_eq!(l.no as usize, i + 1);
        let s = l.score();
        assert!(s.two_handed(), "{}", l.no);
        let bars = s.total_beats() / 4.0;
        assert!((4.0..=8.0).contains(&bars), "level {} has {bars} bars", l.no);
        let len: Vec<f32> = s.staves.iter().map(|st| st.events.iter().map(|e| e.beats).sum()).collect();
        assert!((len[0] - len[1]).abs() < 0.001);
        assert!(l.rung_bpm(0) < l.rung_bpm(1) && l.rung_bpm(1) < l.rung_bpm(2));
        assert_eq!(l.rung_bpm(2), l.bpm);
    }
}

#[test]
fn warmups_cover_every_group_with_unique_ids() {
    let w = warmups();
    for g in WarmGroup::ALL {
        assert!(w.iter().any(|x| x.group == g), "{g:?}");
    }
    let ids: BTreeSet<&str> = w.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(ids.len(), w.len());
    // keys without a settled fingering are skipped
    assert!(!w.iter().any(|x| x.id == "minor:Ab:1" || x.id == "minor:G#:1"));
    let c2 = w.iter().find(|x| x.id == "major:C:2").unwrap();
    assert_eq!(c2.score.total_beats(), 16.0);
    let f = c2.score.staves[0].events.iter().map(|e| e.finger(0)).collect::<Vec<_>>();
    assert_eq!(&f[..8], &[1, 2, 3, 1, 2, 3, 4, 1]);
}

#[test]
fn scales_have_the_right_steps() {
    for w in warmups() {
        let steps: &[i32] = match (w.group, w.id.ends_with(":1")) {
            (WarmGroup::Major, true) => &[2, 2, 1, 2, 2, 2, 1],
            (WarmGroup::Minor, true) => &[2, 1, 2, 2, 1, 3, 1],
            _ => continue,
        };
        for st in &w.score.staves {
            let m: Vec<i32> = st.events.iter().map(|e| e.notes[0].midi()).collect();
            assert_eq!(m[..8].windows(2).map(|p| p[1] - p[0]).collect::<Vec<_>>(), steps, "{}", w.id);
        }
    }
}

#[test]
fn contrary_motion_mirrors_from_a_shared_thumb() {
    let w = warmups().into_iter().find(|w| w.id == "contrary:major:C:1").unwrap();
    let midis = |s: usize| w.score.staves[s].events.iter().map(|e| e.notes[0].midi()).collect::<Vec<_>>();
    let (rh, lh) = (midis(0), midis(1));
    assert_eq!((rh[0], lh[0]), (60, 60));
    assert_eq!((rh[7], lh[7]), (72, 48));
    assert_eq!(w.score.staves[1].events[0].finger(0), 1);
    let e = expected(&w.score, HandChoice::Both);
    assert!(e[0].shared && e[1].shared && !e[2].shared);
}

#[test]
fn daily_warmup_rotates_by_date_and_exists() {
    let ids: BTreeSet<String> = warmups().into_iter().map(|w| w.id).collect();
    for day in 0..120 {
        let d = daily(day);
        assert_eq!(d, daily(day));
        assert_eq!(d.len(), 6);
        assert!(d.iter().all(|s| ids.contains(&s.0)), "{d:?}");
    }
    assert_ne!(daily(1), daily(2));
}

#[test]
fn hand_sync_measures_lead_and_lag() {
    assert!(hand_sync(&[]).is_none());
    let late = hand_sync(&[(1.0, 1.06), (2.0, 2.08)]).unwrap();
    assert!((late.mean_abs_ms - 70.0).abs() < 0.1 && (late.left_lag_ms - 70.0).abs() < 0.1);
    assert!(sync_tip(&late).starts_with("Your left hand arrives late"));
    let early = hand_sync(&[(1.0, 0.93)]).unwrap();
    assert!(sync_tip(&early).starts_with("Your left hand arrives early"));
    let mixed = hand_sync(&[(1.0, 1.07), (2.0, 1.93)]).unwrap();
    assert!(mixed.left_lag_ms.abs() < 1.0 && sync_tip(&mixed).contains("take turns"));
    assert!(sync_tip(&hand_sync(&[(1.0, 1.01)]).unwrap()).contains("together"));
}

fn play_level(no: usize, bpm: Option<f32>, lh_late: f64, held: f64, vel: [f32; 2]) -> (Take, Outcome) {
    let l = &LEVELS[no - 1];
    let exp = expected(&l.score(), HandChoice::Both);
    let spb = 60.0 / bpm.unwrap_or(60.0) as f64;
    let mut take = Take::new(exp.clone(), bpm);
    for e in &exp {
        // one physical press serves both hands on a shared key
        if e.shared && e.hand == 1 {
            continue;
        }
        let t = e.start as f64 * spb + if e.hand == 1 { lh_late } else { 0.0 };
        take.press(t, e.midi, Some(vel[e.hand]));
        take.release(t + held * e.beats as f64 * spb, e.midi);
    }
    let o = evaluate(&take);
    (take, o)
}

#[test]
fn a_clean_take_scores_each_hand_and_passes() {
    for no in 1..=LEVELS.len() {
        let bpm = Some(LEVELS[no - 1].bpm as f32);
        let held = 0.9;
        let (take, o) = play_level(no, bpm, 0.01, held, [0.6, 0.6]);
        assert!(take.done_waiting(), "level {no}");
        let (r, l) = (o.hands[0].unwrap(), o.hands[1].unwrap());
        assert_eq!((r.notes, l.notes), (100, 100), "level {no}");
        assert_eq!((r.timing, l.timing), (Some(100), Some(100)), "level {no}");
        assert_eq!(o.accuracy, 100);
        assert!((o.sync.unwrap().left_lag_ms - 10.0).abs() < 0.5);
    }
}

#[test]
fn wait_mode_takes_complete_in_order() {
    for no in 1..=LEVELS.len() {
        let (take, o) = play_level(no, None, 0.0, 0.9, [0.6, 0.6]);
        assert!(take.done_waiting(), "level {no}");
        assert_eq!(o.accuracy, 100, "level {no}");
    }
}

#[test]
fn level_judging_covers_sync_articulation_and_loudness() {
    let c = Calibration::default();
    let judge = |no: usize, stage, lag, held, vel| {
        let bpm = matches!(stage, Stage::Timed(_)).then_some(LEVELS[no - 1].bpm as f32);
        judge_level(&LEVELS[no - 1], stage, &play_level(no, bpm, lag, held, vel).1, c)
    };
    assert!(judge(1, Stage::Timed(2), 0.0, 0.9, [0.6, 0.6]).passed);
    let v = judge(1, Stage::Timed(2), 0.15, 0.9, [0.6, 0.6]);
    assert!(!v.passed && v.tip.contains("left hand arrives late"), "{v:?}");
    assert!(judge(1, Stage::Both, 0.10, 0.9, [0.6, 0.6]).passed);
    // level 11: right legato, left staccato
    let v = judge(11, Stage::Timed(2), 0.0, 0.95, [0.6, 0.6]);
    assert!(!v.passed && v.tip.contains("left hand notes shorter"), "{v:?}");
    let v = judge(11, Stage::Timed(2), 0.0, 0.3, [0.6, 0.6]);
    assert!(!v.passed && v.tip.contains("right hand notes longer"), "{v:?}");
    // level 13: loud right, soft left
    assert!(judge(13, Stage::Timed(2), 0.0, 0.9, [0.75, 0.45]).passed);
    assert!(!judge(13, Stage::Timed(2), 0.0, 0.9, [0.6, 0.58]).passed);
}

#[test]
fn missing_and_wrong_notes_are_charged_to_a_hand() {
    let exp = expected(&LEVELS[0].score(), HandChoice::Both);
    let mut take = Take::new(exp.clone(), Some(60.0));
    take.press(0.0, 60, None);
    take.press(0.02, 50, None); // wrong, near the left hand's C3
    let o = evaluate(&take);
    let (r, l) = (o.hands[0].unwrap(), o.hands[1].unwrap());
    assert_eq!(r.wrong, 0);
    assert_eq!(l.wrong, 1);
    assert!(l.missed > 0 && o.accuracy < 10);
    // a note far from its beat does not count
    let mut take = Take::new(exp, Some(60.0));
    assert!(!take.press(2.0, 60, None));
}

#[test]
fn one_hand_takes_only_ask_for_that_hand() {
    let e = expected(&LEVELS[0].score(), HandChoice::Left);
    assert!(e.iter().all(|x| x.hand == 1));
    let t = Take::new(e, None);
    assert_eq!(t.waiting_for(), vec![(48, 5)]);
}

#[test]
fn tempo_adapts() {
    let s = TempoState::default();
    assert_eq!(s.current(), WARM_START_BPM);
    let s = adapt(s, Pass::Clean);
    assert_eq!((s.bpm, s.best), (54, 50));
    let s = adapt(s, Pass::Poor);
    assert_eq!((s.bpm, s.poor), (54, 1));
    let s = adapt(s, Pass::Fair);
    assert_eq!(s.poor, 0);
    let s = adapt(adapt(s, Pass::Poor), Pass::Poor);
    assert_eq!((s.bpm, s.best, s.poor), (50, 50, 0));
    let low = TempoState { bpm: WARM_MIN_BPM, ..Default::default() };
    assert_eq!(adapt(adapt(low, Pass::Poor), Pass::Poor).bpm, WARM_MIN_BPM);
    assert_eq!(adapt(TempoState { bpm: WARM_MAX_BPM, ..Default::default() }, Pass::Clean).bpm, WARM_MAX_BPM);
}

#[test]
fn grading() {
    // 600 ms between notes: clean within 84 ms, poor above 150 ms
    assert_eq!(grade(100, Some(30.0), 600.0), Pass::Clean);
    assert_eq!(grade(100, Some(120.0), 600.0), Pass::Fair);
    assert_eq!(grade(90, Some(30.0), 600.0), Pass::Fair);
    assert_eq!(grade(100, Some(200.0), 600.0), Pass::Poor);
    assert_eq!(grade(60, Some(10.0), 600.0), Pass::Poor);
    assert_eq!(grade(100, None, 600.0), Pass::Poor);
}

#[test]
fn pedal_changes_are_classified() {
    let judge = |moves: &[Move], start| classify_change(moves, start, 10.0, Some(6.0));
    // lift just after the chord and press again
    assert_eq!(judge(&[(10.1, false), (10.3, true)], true), Change::Clean);
    // a hair early is forgiven
    assert_eq!(judge(&[(9.95, false), (10.2, true)], true), Change::Clean);
    // never lifted
    assert_eq!(judge(&[], true), Change::Blurred);
    assert_eq!(judge(&[(13.8, false)], true), Change::Blurred);
    // up before the new chord sounded
    assert_eq!(judge(&[(9.5, false), (10.2, true)], true), Change::Gap);
    assert_eq!(judge(&[(9.4, false), (9.6, true)], true), Change::Gap);
    assert_eq!(judge(&[], false), Change::Gap);
    // too late to lift, or too slow to press again
    assert_eq!(judge(&[(10.8, false), (11.0, true)], true), Change::Late);
    assert_eq!(judge(&[(10.1, false), (11.5, true)], true), Change::Late);
    assert_eq!(judge(&[(10.1, false)], true), Change::Late);
    // the previous change's own lift is not held against this one
    assert_eq!(classify_change(&[(6.2, false), (6.4, true), (7.1, false), (7.3, true)], true, 7.0, Some(6.0)), Change::Clean);
}

#[test]
fn cues_and_holds() {
    let cues = cue_times();
    let moves: Vec<Move> = cues.iter().map(|c| (c.0 + 0.1, c.1)).collect();
    assert!(judge_cues(&moves, &cues).iter().all(|c| c.is_some()));
    let slow: Vec<Move> = cues.iter().map(|c| (c.0 + 0.7, c.1)).collect();
    assert!(judge_cues(&slow, &cues).iter().all(|c| c.is_none()));
    assert_eq!(judge_hold(&[(1.3, true), (4.2, false)], false, 1.0, Some(1.6)), Hold::Held);
    assert_eq!(judge_hold(&[], true, 1.0, Some(1.6)), Hold::Held);
    assert_eq!(judge_hold(&[(3.0, true)], false, 1.0, Some(1.6)), Hold::NotCaught);
    assert_eq!(judge_hold(&[(1.2, true), (2.0, false)], false, 1.0, Some(1.6)), Hold::LiftedEarly);
    assert_eq!(judge_hold(&[(1.2, true)], false, 1.0, None), Hold::KeysStayedDown);
}

fn notes(spec: &[(f64, f64, f32)]) -> Vec<TouchNote> {
    spec.iter().map(|&(on, off, vel)| TouchNote { on, off: Some(off), vel }).collect()
}

fn vels(v: &[f32]) -> Vec<TouchNote> {
    v.iter().enumerate().map(|(i, &vel)| TouchNote { on: i as f64, off: Some(i as f64 + 0.8), vel }).collect()
}

#[test]
fn touch_is_classified() {
    let c = Calibration { soft: 0.3, loud: 0.7 };
    let j = |k, n: &[TouchNote]| judge_touch(k, n, c, 1.0);
    let joined = notes(&[(0.0, 1.02, 0.5), (1.0, 2.0, 0.5), (2.03, 3.0, 0.5)]);
    assert!(j(TouchKind::Legato, &joined).passed);
    let gappy = notes(&[(0.0, 0.5, 0.5), (1.0, 1.5, 0.5), (2.0, 2.5, 0.5)]);
    let r = j(TouchKind::Legato, &gappy);
    assert!(!r.passed && r.tip.contains("silences"), "{r:?}");
    let smeared = notes(&[(0.0, 1.9, 0.5), (1.0, 2.9, 0.5), (2.0, 2.5, 0.5)]);
    let r = j(TouchKind::Legato, &smeared);
    assert!(!r.passed && r.tip.contains("into each other"), "{r:?}");
    assert!(j(TouchKind::Staccato, &notes(&[(0.0, 0.2, 0.5), (1.0, 1.3, 0.5)])).passed);
    assert!(!j(TouchKind::Staccato, &joined).passed);
    assert!(j(TouchKind::Loud, &vels(&[0.7, 0.72, 0.68])).passed);
    assert!(!j(TouchKind::Loud, &vels(&[0.4, 0.45, 0.5])).passed);
    assert!(j(TouchKind::Soft, &vels(&[0.3, 0.32, 0.28])).passed);
    assert!(!j(TouchKind::Soft, &vels(&[0.6, 0.62, 0.5])).passed);
    let up = vels(&[0.3, 0.36, 0.44, 0.5, 0.58, 0.66]);
    assert!(j(TouchKind::Crescendo, &up).passed);
    assert!(!j(TouchKind::Diminuendo, &up).passed);
    let down = vels(&[0.66, 0.58, 0.5, 0.44, 0.36, 0.3]);
    assert!(j(TouchKind::Diminuendo, &down).passed);
    assert!(!j(TouchKind::Crescendo, &vels(&[0.5, 0.51, 0.5, 0.52])).passed);
    assert!(j(TouchKind::Even, &vels(&[0.5, 0.52, 0.49, 0.51])).passed);
    assert!(!j(TouchKind::Even, &vels(&[0.3, 0.7, 0.35, 0.68])).passed);
}

#[test]
fn calibration_needs_a_real_difference() {
    assert_eq!(Calibration::from_notes(&[0.3, 0.32, 0.31], &[0.8, 0.78, 0.79]), Some(Calibration { soft: 0.31, loud: 0.79 }));
    assert_eq!(Calibration::from_notes(&[0.5, 0.5], &[0.55, 0.56]), None);
    let c = Calibration { soft: 0.2, loud: 0.8 };
    assert!((c.scale(0.5) - 0.5).abs() < 1e-6);
}

#[test]
fn progress_records_passes_and_old_files_load() {
    let mut p = TechniqueProgress::default();
    assert_eq!(p.next_level(), 1);
    let l = &LEVELS[0];
    for s in [Stage::Right, Stage::Left, Stage::Both] {
        p.pass_level(l, s, None);
    }
    assert!(!p.levels[&1].passed());
    p.pass_level(l, Stage::Timed(2), hand_sync(&[(0.0, 0.02)]));
    assert!(p.levels[&1].passed());
    assert_eq!((p.next_level(), p.levels_passed(), p.best_level_bpm()), (2, 1, l.bpm));
    let q: TechniqueProgress = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(q.levels, p.levels);
    let old: crate::progress::Progress = serde_json::from_str(r#"{"completed":["1.1"]}"#).unwrap();
    assert!(old.technique.levels.is_empty() && !old.technique.pedal_seen);
}
