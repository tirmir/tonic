use super::*;
use crate::changes::voicings;
use crate::plan::{self, PlanAct};
use crate::progress::Progress;
use crate::singsongs::find;

fn chords_of(id: &str) -> Vec<String> {
    let mut v = missing(find(id).unwrap(), 0, &[]);
    v.sort();
    v
}

#[test]
fn ten_stages_of_short_steps_each_with_a_voice_and_a_judged_finish() {
    assert_eq!(STAGES.len(), 10);
    for (s, stage) in STAGES.iter().enumerate() {
        assert!((3..=6).contains(&stage.steps.len()), "stage {}", s + 1);
        assert!(!stage.goal.is_empty() && stage.goal.ends_with('.'));
        for step in stage.steps {
            assert!(!step.voice.is_empty() && !step.how.is_empty() && step.minutes > 0, "{}", step.title);
            match step.kind {
                Kind::Song(d) => {
                    let song = find(d.song).unwrap();
                    assert!(d.section.is_none_or(|n| song.sections.iter().any(|x| x.name == n)), "{} {:?}", d.song, d.section);
                }
                Kind::Drill(d) => assert_eq!(voicings(&d.chords.iter().map(|c| c.to_string()).collect::<Vec<_>>()).len(), d.chords.len()),
                _ => {}
            }
        }
        let last = stage.steps.last().unwrap().kind;
        assert!(matches!(last, Kind::Hold(_) | Kind::Drill(_) | Kind::Song(_)), "stage {} has no finish test", s + 1);
        // kind: slow
        if let Kind::Drill(d) = last {
            assert!(d.bpm <= 60);
        }
        if let Kind::Song(d) = last {
            assert!(d.tempo <= 70);
        }
    }
}

#[test]
fn no_step_asks_for_a_chord_before_it_is_taught() {
    let mut known: Vec<&str> = Vec::new();
    for (s, stage) in STAGES.iter().enumerate() {
        known.extend(stage.teaches);
        for step in stage.steps {
            match step.kind {
                Kind::Song(d) => assert_eq!(missing(find(d.song).unwrap(), 0, &known), Vec::<String>::new(), "stage {} {}", s + 1, d.song),
                Kind::Drill(d) => assert!(d.chords.iter().all(|c| known.contains(c)), "stage {} {:?}", s + 1, d.chords),
                Kind::Cards(c) | Kind::Bass(c) => assert!(c.iter().all(|c| known.contains(c)), "stage {} {c:?}", s + 1),
                Kind::Hold(c) => assert!(known.contains(&c)),
                _ => {}
            }
        }
    }
}

#[test]
fn the_chords_the_path_names_are_the_ones_in_the_charts() {
    assert_eq!(chords_of("tumitna"), ["Am", "C", "F", "G"]);
    assert_eq!(chords_of("resham"), ["Am", "D", "G"]);
    assert_eq!(chords_of("railgaree"), ["C", "D", "Em", "G"]);
    assert_eq!(chords_of("abhinajao"), ["C", "D", "F", "G"]);
    assert_eq!(chords_of("terarasta"), ["Am", "C", "D", "Dm", "Em", "F", "G"]);
    assert_eq!(find("abhinajao").unwrap().time, (3, 4));
    assert_eq!(find("lagjagale").unwrap().time, (6, 8));
    // the section the three-time test asks for really uses all four
    let s = find("abhinajao").unwrap();
    let i = s.sections.iter().position(|x| x.name == "VERSE B").unwrap();
    let mut used: Vec<String> = s.slots().iter().filter(|x| x.sect == i).map(|x| x.chord.name.clone()).collect();
    used.sort();
    used.dedup();
    assert_eq!(used, ["C", "D", "F", "G"]);
}

#[test]
fn the_cards_keep_the_hand_still() {
    let v = voicings(&["C", "Am", "F", "G"].map(String::from));
    assert_eq!(v[0].midis, [60, 64, 67]);
    assert_eq!(v[1].midis, [60, 64, 69]);
    assert_eq!(v[2].midis, [60, 65, 69]);
    assert_eq!(v[3].midis, [59, 62, 67]);
}

#[test]
fn passing_the_last_step_finishes_a_stage_and_nothing_is_locked() {
    let mut p = SingPlayProgress::default();
    assert_eq!(p.next(), Some((0, 0)));
    assert!(p.learned().is_empty());
    p.finish_step((0, 0));
    assert_eq!(p.next(), Some((0, 1)));
    assert!(!p.stage_done(0));
    // "I can already do this": the finish test alone
    p.finish_step((2, STAGES[2].steps.len() - 1));
    assert!(p.stage_done(2) && (0..STAGES[2].steps.len()).all(|i| p.step_done((2, i))));
    assert_eq!(p.next(), Some((0, 1)), "earlier stages are still suggested");
    assert_eq!(p.learned(), ["F", "G"]);
    // a finish test is not skipped by ticking the others
    p.finish_step((0, 1));
    assert_eq!(p.next(), Some((0, 2)));
    p.finish_step((0, 2));
    assert_eq!(p.next(), Some((1, 0)));
    for s in 0..10 {
        p.finish_step((s, STAGES[s].steps.len() - 1));
    }
    assert_eq!(p.next(), None);
    assert_eq!(p.learned(), ["C", "Am", "F", "G", "D", "Em", "Dm"]);
}

#[test]
fn losing_the_thread_eases_the_next_try_and_success_clears_it() {
    let mut p = SingPlayProgress::default();
    assert_eq!(p.ease((4, 0)), 0);
    p.lost.insert("5.1".into(), 7);
    assert_eq!(p.ease((4, 0)), 20);
    p.finish_step((4, 0));
    assert_eq!(p.ease((4, 0)), 0);
}

#[test]
fn songs_are_listed_by_the_chords_still_missing() {
    let mut p = SingPlayProgress::default();
    for s in [0, 1, 2] {
        p.finish_step((s, STAGES[s].steps.len() - 1));
    }
    let list = playable(&p);
    assert_eq!(list.len(), crate::singsongs::SONGS.len());
    assert!(list.windows(2).all(|w| w[0].1.len() <= w[1].1.len()));
    let of = |id: &str| list.iter().find(|x| x.0.id == id).unwrap().1.clone();
    assert!(of("tumitna").is_empty());
    assert_eq!(of("resham"), ["D"]);
    assert_eq!(of("tumhiho").len(), 3); // Dm, Em, E
    // a key change changes what is missing
    p.set_shift("tumitna", 2);
    assert_eq!(missing(find("tumitna").unwrap(), p.shift("tumitna"), &p.learned()), ["D", "Bm", "A"]);
    p.set_shift("tumitna", 0);
    assert!(p.keys.is_empty());
    // "you know N of M" counts distinct chords
    assert_eq!(chord_count(find("yosamjhine").unwrap(), 0), 7);
    assert_eq!(chord_count(find("resham").unwrap(), 0), 3);
}

#[test]
fn todays_plan_follows_the_switch() {
    let units = crate::curriculum::all_units();
    let songs = crate::songs::all_songs();
    let mut p = Progress::default();
    p.dry = true;
    let off = plan::build(&units, &songs, &p, 100);
    assert_eq!(off.items().len(), 4);
    assert_eq!(off.lesson.act, PlanAct::Lesson("1.1".into()));

    p.singplay.daily_plan = true;
    for g in [5, 15, 60] {
        p.settings.goal_minutes = g;
        let on = plan::build(&units, &songs, &p, 100);
        assert_eq!(on.items().len(), 2);
        assert_eq!(on.total_minutes(), g);
        assert_eq!(on.lesson.act, PlanAct::SingStep((0, 0)));
        assert_eq!(on.review.act, PlanAct::SingSong("tumitna".into()));
    }
    p.settings.goal_minutes = 15;
    let on = plan::build(&units, &songs, &p, 100);
    let (_, body) = plan::message(&on, 0, 15, 0);
    assert_eq!(body, "Today: Sing & Play, Stage 1 · Find C · then a song: Tum Itna Jo Muskura Rahe Ho (listen and hum)");
    let phone = crate::iphone::input(&p, &units, &songs, 100, 600);
    assert!(phone.plans.iter().all(|x| x.contains("Sing & Play, Stage 1 · Find C")));
    assert_eq!(phone.later, "Next in Sing & Play: Stage 1 · Find C. Open Tonic for the full plan.");

    p.singplay.daily_plan = false;
    assert_eq!(plan::build(&units, &songs, &p, 100).lesson.act, off.lesson.act);
    let phone = crate::iphone::input(&p, &units, &songs, 100, 600);
    assert!(phone.later.starts_with("Next lesson in your course:"));
    assert!(phone.plans.iter().all(|x| !x.contains("Sing & Play")));
}

#[test]
fn old_save_files_load_and_new_progress_survives_a_round_trip() {
    let old = r#"{"completed":["1.1"],"settings":{"goal_minutes":20},"best":{"drill:treble":8}}"#;
    let p: Progress = serde_json::from_str(old).unwrap();
    assert!(p.is_done("1.1") && p.singplay == SingPlayProgress::default() && !p.singplay.daily_plan);
    let partial: Progress = serde_json::from_str(r#"{"singplay":{"daily_plan":true}}"#).unwrap();
    assert!(partial.singplay.daily_plan && partial.singplay.done.is_empty());
    let mut p = Progress::default();
    p.singplay.finish_step((0, 2));
    p.singplay.set_shift("tumitna", -3);
    p.singplay.low = Some(45);
    let back: Progress = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(back.singplay, p.singplay);
}

fn play(j: &mut Judge, beat: f64, bpm: f64, keys: &[u8]) {
    let t = beat * 60.0 / bpm;
    for &k in keys {
        j.press(t, beat, k);
        j.run.release(k);
    }
}

#[test]
fn a_drill_takes_any_inversion_and_passes_at_eight_in_ten() {
    let Kind::Drill(d) = get((2, 3)).kind else { panic!() };
    let set = voicings(&d.chords.iter().map(|c| c.to_string()).collect::<Vec<_>>());
    let mut j = Judge::new(&d, set);
    // root position, first and second inversions, high and low
    let shapes: [&[u8]; 4] = [&[48, 52, 55], &[60, 64, 69], &[72, 77, 81], &[50, 55, 59]];
    for i in 0..=d.changes {
        // three changes in sixteen are missed
        if ![3, 7, 11].contains(&i) {
            play(&mut j, i as f64 * 4.0, d.bpm as f64, shapes[i % 4]);
        }
        j.run.advance(i as f64 * 4.0 + 2.0);
    }
    let s = j.score();
    assert_eq!((s.clean, s.changes, s.pulse), (13, 16, None));
    assert!(s.passed());
    assert!(!Score { clean: 12, changes: 16, pulse: None }.passed());
}

#[test]
fn the_two_hand_finish_wants_the_bass_and_the_pulse() {
    let Kind::Drill(d) = get((3, 3)).kind else { panic!() };
    assert!(d.bass && d.pulse);
    let set = || voicings(&d.chords.iter().map(|c| c.to_string()).collect::<Vec<_>>());
    let bass = [36u8, 45, 41, 43];
    let right: [&[u8]; 4] = [&[60, 64, 67], &[60, 64, 69], &[60, 65, 69], &[59, 62, 67]];
    let run = |with_bass: bool, beats: &[u32]| {
        let mut j = Judge::new(&d, set());
        for i in 0..=d.changes {
            for &b in beats {
                let at = (i * 4) as f64 + b as f64;
                let mut keys = right[i % 4].to_vec();
                if b == 0 && with_bass {
                    keys.push(bass[i % 4]);
                }
                play(&mut j, at, d.bpm as f64, &keys);
            }
        }
        j.score()
    };
    let full = run(true, &[0, 1, 2, 3]);
    assert_eq!((full.clean, full.changes, full.pulse), (12, 12, Some(100)));
    assert!(full.passed());
    assert_eq!(run(false, &[0, 1, 2, 3]).clean, 0);
    let held = run(true, &[0]);
    assert_eq!((held.clean, held.pulse), (12, Some(25)));
    assert!(!held.passed(), "the pulse was not played");
}

#[test]
fn nothing_in_the_section_draws_written_music() {
    for src in [include_str!("singplay_ui.rs"), include_str!("singplay.rs")] {
        assert!(!src.contains("staff_view") && !src.contains("StaffOpts"));
    }
    for (s, stage) in STAGES.iter().enumerate() {
        for (i, step) in stage.steps.iter().enumerate() {
            let def = match step.kind {
                Kind::Song(d) => d,
                _ => continue,
            };
            let r = crate::sing::SingRun::coached((s, i), def, find(def.song).unwrap(), 0, 0, false);
            assert!(!r.shows_staff());
        }
    }
    for song in crate::singsongs::SONGS {
        let mut r = crate::sing::SingRun::new(song, true, false);
        r.simple_view();
        assert!(!r.shows_staff(), "{}", song.id);
    }
}
