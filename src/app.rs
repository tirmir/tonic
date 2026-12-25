//! Application shell: navigation, input pump, runner integration, keyboard dock, snapshots.

use crate::audio::Audio;
use crate::curriculum::{self, Lesson, Unit};
use crate::drills;
use crate::input::{Input, Source, NoteEvt};
use crate::keyboard_view::{self, KbOpts};
use crate::music::{self};
use crate::progress::{Progress, ThemeMode};
use crate::plan::PlanAct;
use crate::runner::{Exit, RunKind, Runner};
use crate::songs::{self, Song};
use crate::theme::{self, caption, pal, Pill};
use eframe::egui::{self, Align2, CornerRadius, Key, Margin, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Screen {
    Today,
    Course,
    Practice,
    Technique,
    Songbook,
    Piano,
    Toolkit,
    Settings,
    /// Mock exams: reached from Practice, not in the sidebar.
    Exam,
    /// Chord changes: a TECHNIQUE card.
    Changes,
    /// Play by ear: from Practice.
    Ear,
    /// Improvise: from Practice or Piano.
    Improv,
    /// Progress: from Today.
    Progress,
}

pub const NAV: [(Screen, &str); 8] = [
    (Screen::Today, "TODAY"),
    (Screen::Course, "COURSE"),
    (Screen::Practice, "PRACTICE"),
    (Screen::Technique, "TECHNIQUE"),
    (Screen::Songbook, "SONGBOOK"),
    (Screen::Piano, "PIANO"),
    (Screen::Toolkit, "TOOLKIT"),
    (Screen::Settings, "SETTINGS"),
];

pub enum Act {
    Lesson(String),
    Drill(String),
    Song(String),
    /// Sing-along song (id from `singsongs`).
    Sing(String),
    Review,
    Sight(u8),
    Nav(Screen),
    /// Today's 3-minute finger warm-up.
    Warmup,
}

pub struct Snap {
    pub dir: PathBuf,
    pub scenes: Vec<&'static str>,
    pub i: usize,
    pub frame: u32,
    pub requested: bool,
    pub shot: std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<egui::ColorImage>>>>,
}

pub struct App {
    pub audio: Audio,
    pub input: Input,
    pub progress: Progress,
    pub units: Vec<Unit>,
    pub songs: Vec<Song>,
    pub screen: Screen,
    pub runner: Option<Box<Runner>>,
    pub sing: Option<Box<crate::sing::SingRun>>,
    pub names: bool,
    pub pc_keys: bool,
    pub pending: Option<Act>,
    pub applied_dark: Option<bool>,
    pub sustain: bool,
    pub pedal_last: bool,
    pub piano_history: Vec<String>,
    pub confirm_reset: bool,
    pub tool: crate::toolkit::ToolState,
    /// Piano screen tab: 0 PLAY, 1 RECORD, 2 COMPOSE.
    pub piano_tab: usize,
    pub rec: crate::takes::RecState,
    pub comp: crate::compose_ui::CompState,
    pub exam: crate::exam_ui::ExamState,
    pub tech: crate::technique_ui::TechState,
    pub changes: crate::changes_ui::ChangesState,
    pub ear: crate::ear_ui::EarState,
    pub improv: crate::improv_ui::ImprovState,
    /// Keys lit on the keyboard by playback (takes, compositions).
    pub extra_held: Vec<u8>,
    /// Finger numbers for the hinted keys of the next dock drawn.
    pub(crate) dock_fingers: Vec<(u8, u8)>,
    /// The Course screen is showing the Bill Hilton tab.
    pub hilton_tab: bool,
    /// Snapshot scenes: vertical scroll offset for page().
    pub snap_scroll: Option<f32>,
    pub snap: Option<Snap>,
    pub applied_mode: Option<ThemeMode>,
    // practice-time tracking
    pub last_frame: Instant,
    pub last_interact: Instant,
    pub last_note: Option<Instant>,
    pub acc_secs: f32,
    pub last_save: Instant,
    pub dirty: bool,
}

/// Seconds without any interaction after which a lesson stops counting as practice.
const IDLE_RUNNER: f32 = 90.0;
/// Piano screen only counts while notes were played within this window.
const IDLE_PIANO: f32 = 60.0;

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, snapshot: Option<PathBuf>) -> App {
        theme::install_fonts(&cc.egui_ctx);
        let mut progress = Progress::load();
        let snapshot_mode = snapshot.is_some();
        if snapshot_mode {
            progress = Progress::default();
            progress.dry = true;
            for id in ["1.1", "1.2", "1.3", "1.4", "2.1", "2.2", "2.3", "2.4", "2.5", "3.1"] {
                progress.completed.insert(id.to_string());
            }
            let (y, m, d) = crate::progress::local_ymd();
            let t = crate::progress::days_from_civil(y, m, d);
            for i in 0..3 {
                progress.practice_days.insert(crate::progress::ymd_string(t - i));
            }
            progress.best.insert("drill:treble".into(), 8);
            crate::extras::seed_snapshot(&mut progress);
            crate::technique_ui::seed_snapshot(&mut progress);
            crate::hilton::seed_snapshot(&mut progress.hilton);
        } else {
            crate::extras::backfill(&mut progress);
        }
        let audio = Audio::new();
        audio.set_volume(if snapshot_mode { 0.0 } else { progress.settings.volume });
        audio.set_sampled(progress.settings.instrument_sampled);
        audio.start_sample_loading();
        let input = Input::new(&cc.egui_ctx);
        let names = progress.settings.names_default;
        let units = curriculum::all_units();
        if !snapshot_mode {
            let st = &progress.settings;
            crate::agent::ensure(st.reminder, st.reminder_hour, st.reminder_min);
            if st.reminder {
                crate::notify::request_authorization();
            }
        }
        let snap = snapshot.map(|dir| Snap {
            dir,
            scenes: Self::pick_scenes(vec![
                "changes", "changes_run", "changes_result", "ear", "ear_answered", "improv", "progress", "progress_empty",
                "light_changes", "light_changes_run", "light_changes_result", "light_ear", "light_ear_answered", "light_improv", "light_progress", "light_progress_empty",
                "song_auclair", "tech_home", "tech_hands", "tech_level", "tech_level_result", "tech_warms", "tech_warm", "tech_warm_result", "tech_pedals", "tech_pedal", "tech_touches", "tech_touch",
                "light_tech_home", "light_tech_hands", "light_tech_level", "light_tech_level_result", "light_tech_warms", "light_tech_warm", "light_tech_warm_result", "light_tech_pedals", "light_tech_pedal", "light_tech_touches", "light_tech_touch",
                "today", "course", "lesson_info", "lesson_staff", "lesson_quiz", "lesson_play", "lesson_rhythm", "lesson_grand", "lesson_minuet", "practice",
                "songbook", "piano", "piano_notes", "circle", "explorer", "metronome", "glossary", "settings", "done", "light_today", "light_course", "light_lesson_info",
                "light_lesson_staff", "light_lesson_quiz", "light_lesson_play", "light_lesson_rhythm", "light_lesson_grand", "light_practice", "light_songbook",
                "light_piano", "light_piano_notes", "light_circle", "light_explorer", "light_metronome", "light_glossary", "light_settings", "light_done",
                "review_run", "sight_run", "sight_result", "light_review_run", "light_sight_run", "light_sight_result",
                "piano_take", "song_wf", "compose", "piano_take_list", "compose_lower", "light_piano_take", "light_song_wf", "light_compose", "light_piano_take_list", "light_compose_lower",
                "exam_picker", "exam_alto", "exam_tenor", "exam_result", "exam_review", "light_exam_picker", "light_exam_alto", "light_exam_tenor", "light_exam_result", "light_exam_review", "settings_instrument", "light_settings_instrument", "practice_exams", "light_practice_exams", "triplets", "light_triplets",
                "hilton", "hilton_lower", "hilton_step", "hilton_elise", "light_hilton", "light_hilton_lower", "light_hilton_step", "light_hilton_elise",
                "song_fingers", "light_song_fingers", "song_left", "light_song_left", "song_right", "light_song_right", "scale", "light_scale", "scale_play", "light_scale_play", "levels_1", "light_levels_1", "levels_2", "light_levels_2", "levels_3", "light_levels_3", "levels_4", "light_levels_4", "levels_5", "light_levels_5", "levels_6", "light_levels_6", "levels_7", "light_levels_7", "levels_8", "light_levels_8", "levels_9", "light_levels_9", "song_l1", "light_song_l1", "song_l3", "light_song_l3", "song_l6", "light_song_l6", "song_cards", "light_song_cards", "song_cards_low", "light_song_cards_low", "song_hand_result", "light_song_hand_result",
                "songbook_sing", "songbook_famous", "sing_trad", "sing_trad_wf", "sing_famous", "sing_lyrics_edit", "sing_intro", "sing_done", "sing_trad_low", "sing_famous_low", "light_sing_trad_low", "light_songbook_sing", "light_songbook_famous", "light_sing_trad", "light_sing_famous", "light_sing_lyrics_edit", "light_sing_done",
            ]),
            i: 0,
            frame: 0,
            requested: false,
            shot: Default::default(),
        });
        App {
            audio,
            input,
            progress,
            units,
            songs: songs::all_songs(),
            screen: Screen::Today,
            runner: None,
            sing: None,
            names,
            pc_keys: false,
            pending: None,
            applied_dark: None,
            applied_mode: None,
            last_frame: Instant::now(),
            last_interact: Instant::now(),
            last_note: None,
            acc_secs: 0.0,
            last_save: Instant::now(),
            dirty: false,
            sustain: false,
            pedal_last: false,
            piano_history: vec![],
            confirm_reset: false,
            tool: crate::toolkit::ToolState::default(),
            piano_tab: 0,
            rec: Default::default(),
            comp: Default::default(),
            exam: Default::default(),
            tech: Default::default(),
            changes: Default::default(),
            ear: Default::default(),
            improv: Default::default(),
            extra_held: vec![],
            dock_fingers: vec![],
            hilton_tab: false,
            snap_scroll: None,
            snap,
        }
    }

    /// `TONIC_SCENES=a,b,c` limits a snapshot run to those scenes.
    fn pick_scenes(all: Vec<&'static str>) -> Vec<&'static str> {
        match std::env::var("TONIC_SCENES") {
            Ok(v) if !v.is_empty() => {
                let want: Vec<&str> = v.split(',').collect();
                all.into_iter().filter(|s| want.contains(s)).collect()
            }
            _ => all,
        }
    }

    // ------------------------------------------------------------ actions

    pub fn start_lesson(&mut self, id: &str) {
        if id.starts_with(crate::hilton::PREFIX) {
            self.runner = crate::hilton::runner(id).map(Box::new);
            return;
        }
        if let Some((u, l)) = curriculum::find_lesson(&self.units, id) {
            let idx = u.lessons.iter().position(|x| x.id == l.id).unwrap_or(0) + 1;
            let cap = format!("UNIT {:02}  ·  LESSON {}", u.number, idx);
            self.runner = Some(Box::new(Runner::new(RunKind::Lesson, cap, u.number, l.clone())));
        }
    }

    pub fn start_drill(&mut self, id: &str) {
        let l: Lesson = drills::generate(id);
        let cap = "PRACTICE  ·  10 QUESTIONS".to_string();
        self.runner = Some(Box::new(Runner::new(RunKind::Drill(id.to_string()), cap, 0, l)));
    }

    pub fn start_song(&mut self, id: &str) {
        if let Some(s) = self.songs.iter().find(|s| s.id == id) {
            self.runner = Some(Box::new(Runner::for_song(s)));
        }
    }

    pub fn start_sing(&mut self, id: &str) {
        if let Some(song) = crate::singsongs::find(id) {
            let seen = self.progress.settings.sing_intro_seen;
            self.sing = Some(Box::new(crate::sing::SingRun::new(song, seen, self.snap.is_none())));
        }
    }

    pub fn plan_act(&self, a: &PlanAct) -> Option<Act> {
        match a {
            PlanAct::Drill(id) => Some(Act::Drill(id.clone())),
            PlanAct::Lesson(id) => Some(Act::Lesson(id.clone())),
            PlanAct::Song(id) => Some(Act::Song(id.clone())),
            PlanAct::Review => Some(Act::Review),
            PlanAct::Warmup => Some(Act::Warmup),
            PlanAct::None => Some(Act::Nav(Screen::Piano)),
        }
    }

    fn apply(&mut self, a: Act) {
        if self.rec.is_recording() && !matches!(a, Act::Nav(Screen::Piano)) {
            self.rec_stop();
        }
        self.audio.stop();
        // leaving a sing-along drops its microphone
        self.sing = None;
        if let Act::Nav(s) = a {
            if self.screen == Screen::Improv && s != Screen::Improv {
                self.leave_improv();
            }
            if s == Screen::Improv {
                self.improv.came_from_piano(self.screen == Screen::Piano);
            }
            if s == Screen::Changes {
                self.changes.home();
            }
            self.ear.leave();
        }
        match a {
            Act::Sing(id) => self.start_sing(&id),
            Act::Lesson(id) => self.start_lesson(&id),
            Act::Drill(id) => self.start_drill(&id),
            Act::Song(id) => self.start_song(&id),
            Act::Review => self.start_review(),
            Act::Warmup => self.open_technique(true),
            Act::Sight(l) => self.start_sight(l),
            Act::Nav(s) => {
                if self.screen == Screen::Toolkit && s != Screen::Toolkit {
                    self.audio.metronome_stop();
                    self.tool.metro_on = false;
                }
                self.screen = s;
                self.runner = None;
                if s == Screen::Technique {
                    self.tech.home();
                }
            }
        }
    }

    pub fn next_incomplete(&self) -> Option<&Lesson> {
        self.units.iter().flat_map(|u| u.lessons.iter()).find(|l| !self.progress.is_done(&l.id))
    }

    fn close_sing(&mut self) {
        self.audio.stop();
        self.audio.all_off();
        self.sing = None;
    }

    fn close_runner(&mut self) {
        self.audio.stop();
        self.audio.all_off();
        self.runner = None;
    }

    // ------------------------------------------------------------ theme

    /// Resolve SYSTEM / LIGHT / DARK to a concrete palette and apply it when it changes.
    fn sync_theme(&mut self, ctx: &egui::Context) {
        let mode = self.progress.settings.theme_mode;
        if self.applied_mode != Some(mode) {
            self.applied_mode = Some(mode);
            ctx.set_theme(match mode {
                ThemeMode::System => egui::ThemePreference::System,
                ThemeMode::Light => egui::ThemePreference::Light,
                ThemeMode::Dark => egui::ThemePreference::Dark,
            });
        }
        let dark = match mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(true),
        };
        if self.applied_dark != Some(dark) {
            self.applied_dark = Some(dark);
            theme::set_dark(dark);
            theme::apply_style(ctx);
        }
    }

    pub fn cycle_theme(&mut self) {
        let s = &mut self.progress.settings;
        s.theme_mode = s.theme_mode.next();
        self.progress.save();
    }

    // ------------------------------------------------------------ practice time

    /// Count active practice seconds. Lessons/drills/songs count while the user interacts;
    /// the piano screen counts only while notes were played in the last minute.
    fn track_time(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().min(2.0);
        self.last_frame = now;
        if self.snap.is_some() {
            return;
        }
        let interacted = ctx.input(|i| !i.events.is_empty() || i.pointer.any_down());
        if interacted {
            self.last_interact = now;
        }
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let since = |t: Instant| now.duration_since(t).as_secs_f32();
        let active = focused
            && match &self.runner {
                Some(r) => !r.finished && since(self.last_interact) < IDLE_RUNNER,
                None if self.sing.is_some() => since(self.last_interact) < IDLE_RUNNER,
                None if self.screen == Screen::Technique => self.tech.in_exercise() && (self.tech.running() || self.last_note.map(|t| since(t) < IDLE_PIANO).unwrap_or(false)),
                None if matches!(self.screen, Screen::Changes | Screen::Ear | Screen::Improv) => {
                    self.changes.running() && self.screen == Screen::Changes
                        || self.improv.playing() && since(self.last_interact) < IDLE_RUNNER
                        || self.last_note.map(|t| since(t) < IDLE_PIANO).unwrap_or(false)
                }
                None if self.screen == Screen::Exam => self.exam.phase == crate::exam_ui::Phase::Paper && since(self.last_interact) < IDLE_RUNNER,
                None => self.screen == Screen::Piano && self.last_note.map(|t| since(t) < IDLE_PIANO).unwrap_or(false),
            };
        if active {
            self.acc_secs += dt;
            let whole = self.acc_secs.floor();
            if whole >= 1.0 {
                self.acc_secs -= whole;
                self.progress.add_active_secs(whole as u32);
                self.dirty = true;
            }
            // keep frames coming once a second even without input
            ctx.request_repaint_after(Duration::from_secs(1));
        } else if self.runner.is_some() || self.sing.is_some() || self.screen == Screen::Piano || self.screen == Screen::Exam {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if self.dirty && now.duration_since(self.last_save).as_secs() >= 30 {
            self.flush();
        }
    }

    pub fn flush(&mut self) {
        if self.dirty {
            self.progress.save();
            self.dirty = false;
        }
        self.last_save = Instant::now();
    }

    // ------------------------------------------------------------ input

    fn pump(&mut self, ctx: &egui::Context) {
        // do not leave buttons focused so Space / Enter stay ours
        if !ctx.egui_wants_keyboard_input() {
            if let Some(id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        }
        // P stands in for the pedal only in pedalling exercises, and only until a real one is seen
        self.input.pedal_key = self.screen == Screen::Technique && self.runner.is_none() && self.tech.in_pedal() && !self.progress.technique.pedal_seen;
        self.input.poll_keys(ctx);
        let events: Vec<NoteEvt> = self.input.drain();
        for e in &events {
            if e.is_tap() {
                continue;
            }
            let sound = e.src != Source::Midi || self.progress.settings.midi_sound;
            if e.down {
                self.last_note = Some(Instant::now());
                if sound {
                    self.audio.note_on(e.midi, e.vel.clamp(0.1, 1.0));
                }
                if self.screen == Screen::Piano && self.runner.is_none() && self.piano_tab == 2 && !ctx.egui_wants_keyboard_input() {
                    self.comp.key_note(e.midi);
                }
                if self.screen == Screen::Piano && self.runner.is_none() {
                    self.piano_history.push(music::midi_name(e.midi as i32, false));
                    if self.piano_history.len() > 14 {
                        self.piano_history.remove(0);
                    }
                }
            } else {
                self.audio.note_off(e.midi);
            }
            if self.rec.is_recording() {
                self.rec.note(e.midi, e.down, e.vel, e.at);
            }
        }
        if let Some(r) = &mut self.runner {
            r.on_events(&events, &self.audio);
        } else if let Some(sg) = &mut self.sing {
            sg.on_events(&events);
        } else if self.screen == Screen::Exam {
            self.exam.on_events(&events, &self.audio);
        }
        let pedals = self.input.drain_pedal();
        if pedals.iter().any(|e| !e.stand_in) && !self.progress.technique.pedal_seen {
            self.progress.technique.pedal_seen = true;
            self.dirty = true;
        }
        if self.runner.is_none() && self.sing.is_none() {
            match self.screen {
                Screen::Changes => self.changes.on_events(&events),
                Screen::Ear => self.ear.on_events(&events, &mut self.progress),
                _ => {}
            }
        }
        if self.runner.is_none() && self.screen == Screen::Technique {
            self.tech.on_pedal(&pedals);
            self.tech.on_events(&events, &mut self.progress);
        }
        // sustain pedal from MIDI
        let pedal = self.input.pedal_down();
        if pedal != self.pedal_last {
            self.pedal_last = pedal;
            self.audio.set_sustain(pedal || self.sustain);
        }
        self.rec.sustain(pedal || self.sustain);
    }

    fn runner_keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (enter, digits) = ctx.input(|i| {
            let mut d = None;
            for (n, k) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4].iter().enumerate() {
                if i.key_pressed(*k) {
                    d = Some(n);
                }
            }
            (i.key_pressed(Key::Enter), d)
        });
        if let Some(r) = &mut self.runner {
            if let Some(n) = digits {
                r.press_option(n, &self.audio);
            }
            if enter && !r.finished && r.can_continue() {
                r.next(&self.audio);
            }
        }
    }

    // ------------------------------------------------------------ dock

    /// Toolbar + keyboard. Used by the lesson runner and the piano screen.
    #[allow(clippy::too_many_arguments)]
    pub fn dock(&mut self, ui: &mut Ui, id: &str, lo: u8, hi: u8, show: &[(u8, String)], hints: &[u8], height: f32, flats: bool, toolbar: bool) {
        self.dock_ex(ui, id, lo, hi, show, hints, height, flats, toolbar, None);
    }

    /// Like `dock`, with an optional view drawn directly above the keyboard (same width).
    #[allow(clippy::too_many_arguments)]
    pub fn dock_ex(&mut self, ui: &mut Ui, id: &str, lo: u8, hi: u8, show: &[(u8, String)], hints: &[u8], height: f32, flats: bool, toolbar: bool, mut above: Option<&mut dyn FnMut(&mut Ui)>) {
        let p = pal();
        if toolbar {
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.spacing_mut().item_spacing.x = 8.0;
                if Pill::new("NAMES").small().selected(self.names).show(ui).clicked() {
                    self.names = !self.names;
                }
                if Pill::new("PC KEYS").small().selected(self.pc_keys).show(ui).clicked() {
                    self.pc_keys = !self.pc_keys;
                }
                if Pill::new("OCT −").small().show(ui).clicked() {
                    self.input.shift_octave(-1);
                }
                if Pill::new("OCT +").small().show(ui).clicked() {
                    self.input.shift_octave(1);
                }
                ui.label(caption(&format!("A KEY = {}", music::midi_name(self.input.pc_base, false))));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(24.0);
                    let status = self.input.midi_status();
                    let connected = status != "NO MIDI";
                    ui.label(caption(&status));
                    let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
                    if connected {
                        ui.painter().circle_filled(r.center(), 3.5, p.accent);
                    } else {
                        ui.painter().circle_stroke(r.center(), 3.0, Stroke::new(1.0, p.muted));
                    }
                });
            });
            ui.add_space(6.0);
        }
        let mut evs = Vec::new();
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width() - 24.0);
                if let Some(f) = above.as_mut() {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    f(ui);
                }
                let input = &self.input;
                let extra = &self.extra_held;
                let held = |m: u8| input.is_held(m) || extra.contains(&m);
                let o = KbOpts {
                    id,
                    lo,
                    hi,
                    names: self.names,
                    pc_keys: self.pc_keys,
                    pc_base: input.pc_base,
                    show,
                    hints,
                    fingers: &self.dock_fingers,
                    held: &held,
                    height,
                    prefer_flats: flats,
                };
                evs = keyboard_view::show(ui, &o);
            });
        });
        for e in evs {
            self.input.push(e.midi, e.down, 0.72, Source::Mouse);
            ui.ctx().request_repaint();
        }
    }

    // ------------------------------------------------------------ layout

    fn sidebar(&mut self, ui: &mut Ui) {
        let p = pal();
        egui::Panel::left("nav")
            .exact_size(212.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(p.bg).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin::symmetric(20, 24)))
            .show(ui, |ui| {
                // wordmark
                let cell = 4.0;
                let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width("TONIC", cell) + 16.0, theme::dot_height(cell)), Sense::hover());
                theme::dot_text(ui.painter(), r.min, "TONIC", cell, p.text, None);
                ui.painter().circle_filled(Pos2::new(r.min.x + theme::dot_width("TONIC", cell) + 9.0, r.min.y + 3.0), 3.2, p.accent);
                ui.add_space(30.0);
                for (s, name) in NAV {
                    let parent = match self.screen {
                        Screen::Exam | Screen::Ear | Screen::Improv => Screen::Practice,
                        Screen::Changes => Screen::Technique,
                        Screen::Progress => Screen::Today,
                        s => s,
                    };
                    let active = parent == s;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        ui.painter().rect_filled(rect, CornerRadius::same(10), p.surface);
                    }
                    let c = Pos2::new(rect.left() + 14.0, rect.center().y);
                    if active {
                        ui.painter().circle_filled(c, 3.5, p.accent);
                    } else {
                        ui.painter().circle_stroke(c, 3.0, Stroke::new(1.0, p.line));
                    }
                    theme::paint_label(ui.painter(), Pos2::new(rect.left() + 30.0, rect.center().y), Align2::LEFT_CENTER, name, 12.0, if active { p.text } else { p.muted });
                    if resp.clicked() {
                        self.pending = Some(Act::Nav(s));
                    }
                }
                let mut cycle = false;
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    let mode = self.progress.settings.theme_mode;
                    let tip = "Appearance: click to cycle SYSTEM, LIGHT, DARK";
                    if Pill::new(&format!("◐  {}", mode.label())).small().show(ui).on_hover_text(tip).clicked() {
                        cycle = true;
                    }
                    ui.add_space(4.0);
                    let status = self.input.midi_status();
                    ui.label(caption(&status));
                    let streak = self.progress.streak();
                    ui.label(caption(&format!("{} DAY STREAK", streak)));
                });
                if cycle {
                    self.cycle_theme();
                }
            });
    }

    fn runner_view(&mut self, ui: &mut Ui) {
        let p = pal();
        let Some(mut r) = self.runner.take() else { return };
        let ctx = ui.ctx().clone();
        let mut close = false;
        let mut exit = Exit::None;

        if r.finished {
            if !r.recorded {
                r.recorded = true;
                match &r.kind {
                    RunKind::Lesson => {
                        let id = r.lesson.id.clone();
                        self.progress.complete(&id);
                    }
                    RunKind::Drill(id) => {
                        let key = format!("drill:{}", id);
                        self.progress.record_best(&key, r.correct_count());
                    }
                    RunKind::Song(_) | RunKind::Review | RunKind::Sight(_) => self.progress.mark_today(),
                }
                if let (RunKind::Song(id), Some(rep)) = (&r.kind, r.perf_report()) {
                    self.progress.history.song(id, rep.notes, rep.timing, rep.dynamics, crate::progress::today_num());
                }
                crate::extras::on_run_finished(&mut self.progress, &r);
            }
            let best = if let RunKind::Drill(id) = &r.kind { self.progress.best.get(&format!("drill:{}", id)).copied() } else { None };
            egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
                exit = r.done_screen(ui, best);
            });
        } else {
            r.fingers = self.progress.settings.fingers;
            // dock first (bottom-most), then footer, header
            let (lo, hi) = r.dock_range();
            self.dock_fingers = r.dock_fingers();
            let (show, hints) = r.dock_marks(lo, hi);
            let flats = r.prefer_flats();
            let wf = r.wf_frame(&self.audio, &ctx, lo, hi, 150.0);
            let mut wf_click: Option<usize> = None;
            egui::Panel::bottom("dock")
                .resizable(false)
                .frame(egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 14 }))
                .show(ui, |ui| match &wf {
                    Some(d) => {
                        let mut hook = |ui: &mut Ui| {
                            wf_click = crate::waterfall::show(ui, d);
                        };
                        self.dock_ex(ui, "dock", lo, hi, &show, &hints, 110.0, flats, false, Some(&mut hook));
                    }
                    None => self.dock(ui, "dock", lo, hi, &show, &hints, 132.0, flats, true),
                });
            self.dock_fingers.clear();
            if let Some(b) = wf_click {
                r.pick_bar(b, &self.audio);
            }
            let (mut back, mut cont, mut skip) = (false, false, false);
            egui::Panel::bottom("footer").resizable(false).frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
                let (b, c, s) = r.footer(ui);
                back = b;
                cont = c;
                skip = s;
            });
            egui::Panel::top("rhead").resizable(false).frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
                close = r.header(ui);
            });
            egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
                r.body(ui, &self.audio, self.names);
            });
            if r.fingers != self.progress.settings.fingers {
                self.progress.settings.fingers = r.fingers;
                self.progress.save();
            }
            if let Some((song, hand, score)) = r.hand_result.take() {
                self.progress.record_song_hand(&song, hand, score);
            }
            if back {
                r.back(&self.audio);
            }
            if cont {
                r.next(&self.audio);
            }
            if skip {
                r.skip(&self.audio);
            }
        }
        let _ = ctx;
        let sight_req = r.sight_req.take();
        self.runner = Some(r);
        if let Some(l) = sight_req {
            self.audio.stop();
            self.start_sight(l);
        }
        if close {
            self.close_runner();
        }
        match exit {
            Exit::Close => {
                self.close_runner();
            }
            Exit::Next => {
                let id = self.runner.as_ref().map(|r| r.lesson.id.clone()).unwrap_or_default();
                let next = if id.starts_with(crate::hilton::PREFIX) { crate::hilton::next_lesson_id(&id).map(str::to_string) } else { curriculum::next_lesson(&self.units, &id).map(|l| l.id.clone()) };
                self.close_runner();
                match next {
                    Some(n) => self.start_lesson(&n),
                    None => self.screen = Screen::Course,
                }
            }
            Exit::Again => {
                let kind = self.runner.as_ref().map(|r| r.kind.clone());
                self.close_runner();
                match kind {
                    Some(RunKind::Drill(id)) => self.start_drill(&id),
                    Some(RunKind::Song(id)) => self.start_song(&id),
                    Some(RunKind::Review) => self.start_review(),
                    Some(RunKind::Sight(l)) => self.start_sight(l),
                    _ => {}
                }
            }
            Exit::None => {}
        }
    }

    fn sing_view(&mut self, ui: &mut Ui) {
        let p = pal();
        let Some(mut r) = self.sing.take() else { return };
        let mut close = false;
        let (lo, hi) = r.dock_range();
        let show = r.dock_keys();
        let flats = r.prefer_flats();
        let wf = r.wf_frame(lo, hi, 150.0);
        let mut wf_click: Option<usize> = None;
        egui::Panel::bottom("dock")
            .resizable(false)
            .frame(egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 14 }))
            .show(ui, |ui| match &wf {
                Some(d) => {
                    let mut hook = |ui: &mut Ui| {
                        wf_click = crate::waterfall::show(ui, d);
                    };
                    self.dock_ex(ui, "dock", lo, hi, &show, &[], 110.0, flats, false, Some(&mut hook));
                }
                None => self.dock(ui, "dock", lo, hi, &show, &[], 132.0, flats, true),
            });
        if let Some(b) = wf_click {
            r.pick_bar(b, &self.audio);
        }
        egui::Panel::top("shead").resizable(false).frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            close = r.header(ui);
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            r.body(ui, &self.audio, self.names);
        });
        if r.intro_dismissed {
            r.intro_dismissed = false;
            self.progress.settings.sing_intro_seen = true;
            self.progress.save();
        }
        if r.take_finished() {
            if let Some(rep) = r.perf_report() {
                let id = format!("sing:{}", r.song().id);
                self.progress.history.song(&id, rep.notes, rep.timing, rep.dynamics, crate::progress::today_num());
            }
            self.progress.mark_today();
        }
        self.sing = Some(r);
        if close {
            self.close_sing();
        }
    }

    // ------------------------------------------------------------ snapshots

    fn snapshot_step(&mut self, ctx: &egui::Context) {
        let Some(sn) = &mut self.snap else { return };
        sn.frame += 1;
        ctx.request_repaint();
        let scene = sn.scenes.get(sn.i).copied();
        let Some(scene) = scene else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        };
        if sn.frame == 1 {
            self.setup_scene(scene);
        }
        let sn = self.snap.as_mut().unwrap();
        if sn.frame == 10 && !sn.requested {
            sn.requested = true;
            let slot = sn.shot.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                if let Ok(mut g) = slot.lock() {
                    *g = Some(img);
                }
            })));
        }
        let shot = sn.shot.lock().ok().and_then(|mut g| g.take());
        if let Some(img) = shot.as_ref() {
            let sn = self.snap.as_mut().unwrap();
            let mut bytes = Vec::with_capacity(img.pixels.len() * 4);
            for c in &img.pixels {
                bytes.extend_from_slice(&[c.r(), c.g(), c.b(), c.a()]);
            }
            let _ = std::fs::create_dir_all(&sn.dir);
            let path = sn.dir.join(format!("{:02}_{}.png", sn.i, scene));
            let _ = image::save_buffer(&path, &bytes, img.size[0] as u32, img.size[1] as u32, image::ColorType::Rgba8);
            println!("saved {}", path.display());
            sn.i += 1;
            sn.frame = 0;
            sn.requested = false;
        }
    }

    fn setup_scene(&mut self, scene: &str) {
        self.runner = None;
        self.audio.stop();
        self.input.clear_held();
        self.snap_scroll = None;
        let light = scene.starts_with("light_");
        self.progress.settings.theme_mode = if light { ThemeMode::Light } else { ThemeMode::Dark };
        let scene = scene.trim_start_matches("light_");
        self.piano_history.clear();
        let goto = |app: &mut App, id: &str, step: usize| {
            app.start_lesson(id);
            if let Some(r) = &mut app.runner {
                r.goto(step);
            }
        };
        self.tech.home();
        self.leave_improv();
        match scene {
            s if s.starts_with("changes") => {
                self.screen = Screen::Changes;
                crate::progress_ui::seed_snapshot(&mut self.progress);
                self.changes.demo(s, &self.audio);
            }
            "ear" | "ear_answered" => {
                self.screen = Screen::Ear;
                self.ear.demo(scene, &self.audio, &mut self.progress);
            }
            "improv" => {
                self.screen = Screen::Improv;
                self.improv.demo(&self.audio);
            }
            "progress" => {
                self.screen = Screen::Progress;
                crate::progress_ui::seed_snapshot(&mut self.progress);
            }
            "progress_empty" => {
                self.screen = Screen::Progress;
                self.progress.practice_secs.clear();
                self.progress.history = Default::default();
                self.progress.review = Default::default();
            }
            s if s.starts_with("tech_") => {
                self.screen = Screen::Technique;
                self.tech.demo(s, &self.audio, &mut self.progress);
            }
            "today" => self.screen = Screen::Today,
            "course" => self.screen = Screen::Course,
            "lesson_info" => goto(self, "1.1", 2),
            "lesson_staff" => goto(self, "3.1", 1),
            "lesson_quiz" => goto(self, "3.2", 2),
            "lesson_play" => goto(self, "4.1", 4),
            "lesson_rhythm" => goto(self, "2.2", 3),
            "lesson_grand" => goto(self, "4.5", 3),
            "lesson_minuet" => goto(self, "6.7", 0),
            "practice" => self.screen = Screen::Practice,
            "songbook" => self.screen = Screen::Songbook,
            "piano" => self.screen = Screen::Piano,
            "piano_notes" => {
                self.screen = Screen::Piano;
                for m in [60u8, 64, 67] {
                    self.input.push(m, true, 0.7, Source::Mouse);
                }
            }
            "circle" => {
                self.screen = Screen::Toolkit;
                self.tool.tab = 0;
                self.tool.circle_sel = 2;
            }
            "explorer" => {
                self.screen = Screen::Toolkit;
                self.tool.tab = 1;
            }
            "metronome" => {
                self.screen = Screen::Toolkit;
                self.tool.tab = 2;
            }
            "glossary" => {
                self.screen = Screen::Toolkit;
                self.tool.tab = 3;
            }
            "settings" => self.screen = Screen::Settings,
            "review_run" => self.start_review(),
            "sight_run" => self.start_sight(5),
            "sight_result" => {
                self.start_sight(5);
                if let Some(mut r) = self.runner.take() {
                    crate::extras::demo_play(&mut r, &self.audio);
                    self.runner = Some(r);
                }
            }
            "piano_take" => {
                self.screen = Screen::Piano;
                self.piano_tab = 1;
                self.rec = Default::default();
                self.rec.load_demo();
            }
            "song_wf" => {
                self.screen = Screen::Songbook;
                self.start_song("ode");
                if let Some(r) = &mut self.runner {
                    r.snapshot_song((2, 3), 11);
                }
            }
            "song_auclair" => {
                self.screen = Screen::Songbook;
                self.progress.settings.fingers = true;
                self.start_song("auclair");
                if let Some(r) = &mut self.runner {
                    r.snapshot_hand(crate::score::HandChoice::Both, 27);
                }
            }
            "song_fingers" => {
                self.screen = Screen::Songbook;
                self.progress.settings.fingers = true;
                self.start_song("ode");
            }
            "song_left" => {
                self.screen = Screen::Songbook;
                self.start_song("ode");
                if let Some(r) = &mut self.runner {
                    r.snapshot_hand(crate::score::HandChoice::Left, 2);
                }
            }
            "song_right" => {
                self.screen = Screen::Songbook;
                self.start_song("grace");
                if let Some(r) = &mut self.runner {
                    r.snapshot_hand(crate::score::HandChoice::Right, 3);
                }
            }
            "song_hand_result" => {
                self.screen = Screen::Songbook;
                self.start_song("grace");
                if let Some(mut r) = self.runner.take() {
                    r.snapshot_hand(crate::score::HandChoice::Right, 0);
                    r.wf = false;
                    crate::extras::demo_play(&mut r, &self.audio);
                    self.runner = Some(r);
                }
            }
            "scale" => goto(self, "6.2", 3),
            "scale_play" => goto(self, "6.3", 2),
            "song_cards" => {
                self.screen = Screen::Songbook;
                self.progress.song_hands.insert("ode".into(), crate::progress::HandBest { right: Some(96), left: Some(88), both: None });
                self.snap_scroll = Some(2250.0);
            }
            "song_cards_low" => {
                self.screen = Screen::Songbook;
                self.progress.song_hands.insert("greensleeves".into(), crate::progress::HandBest { right: Some(91), left: None, both: None });
                self.snap_scroll = Some(2900.0);
            }
            "piano_take_list" => {
                self.screen = Screen::Piano;
                self.piano_tab = 1;
                self.rec = Default::default();
                self.rec.load_demo();
                self.snap_scroll = Some(600.0);
            }
            "compose_lower" => {
                self.screen = Screen::Piano;
                self.piano_tab = 2;
                self.comp = crate::compose_ui::CompState::demo();
                self.snap_scroll = Some(700.0);
            }
            "compose" => {
                self.screen = Screen::Piano;
                self.piano_tab = 2;
                self.comp = crate::compose_ui::CompState::demo();
            }
            "settings_instrument" => self.screen = Screen::Settings,
            "hilton" | "hilton_lower" => {
                self.screen = Screen::Course;
                self.hilton_tab = true;
                if scene == "hilton_lower" {
                    self.snap_scroll = Some(1150.0);
                }
            }
            "hilton_step" => goto(self, "bh.3", 4),
            "hilton_elise" => goto(self, "bh.18", 5),
            "practice_exams" => {
                self.screen = Screen::Practice;
                self.snap_scroll = Some(0.0);
            }
            "exam_picker" => {
                self.screen = Screen::Exam;
                let mut pr = std::mem::take(&mut self.progress);
                self.exam.demo_picker(&mut pr);
                self.progress = pr;
            }
            "exam_alto" => {
                self.screen = Screen::Exam;
                self.exam.demo_clef(3, crate::score::Clef::Alto);
            }
            "exam_tenor" => {
                self.screen = Screen::Exam;
                self.exam.demo_clef(5, crate::score::Clef::Tenor);
            }
            "exam_result" | "exam_review" => {
                self.screen = Screen::Exam;
                let mut pr = std::mem::take(&mut self.progress);
                self.exam.demo_result(&mut pr, &self.audio);
                pr.dry = true;
                self.progress = pr;
                if scene == "exam_review" {
                    self.snap_scroll = Some(560.0);
                }
            }
            "triplets" => goto(self, "13.3", 0),
            "songbook_sing" => {
                self.screen = Screen::Songbook;
                self.snap_scroll = Some(5430.0);
            }
            s if s.starts_with("levels_") => {
                self.screen = Screen::Songbook;
                let page: f32 = s[7..].parse().unwrap_or(1.0);
                self.snap_scroll = Some((page - 1.0) * 660.0);
            }
            "song_l1" | "song_l3" | "song_l6" => {
                self.screen = Screen::Songbook;
                self.progress.settings.fingers = true;
                self.start_song(match scene {
                    "song_l1" => "jacques",
                    "song_l3" => "susanna",
                    _ => "clementi",
                });
            }
            "songbook_famous" => {
                self.screen = Screen::Songbook;
                self.snap_scroll = Some(5810.0);
            }
            "sing_trad" | "sing_trad_wf" | "sing_trad_low" => {
                self.screen = Screen::Songbook;
                self.start_sing("raghupati");
                if let Some(r) = &mut self.sing {
                    r.snapshot(Some(10.0), true, false);
                    r.snapshot_sing(-22.0, true, 78);
                    r.wf = scene == "sing_trad_wf";
                    r.ab = Some((1, 2));
                }
                if scene == "sing_trad_low" {
                    self.snap_scroll = Some(700.0);
                }
            }
            "sing_famous" | "sing_famous_low" => {
                self.screen = Screen::Songbook;
                self.start_sing("kabira");
                if let Some(r) = &mut self.sing {
                    r.snapshot(Some(13.0), true, false);
                    r.snapshot_sing(12.0, false, 64);
                }
                if scene == "sing_famous_low" {
                    self.snap_scroll = Some(700.0);
                }
            }
            "sing_lyrics_edit" => {
                self.screen = Screen::Songbook;
                self.start_sing("resham");
                if let Some(r) = &mut self.sing {
                    r.snapshot(None, true, true);
                }
            }
            "sing_intro" => {
                self.screen = Screen::Songbook;
                self.start_sing("jana");
            }
            "sing_done" => {
                self.screen = Screen::Songbook;
                self.start_sing("jana");
                if let Some(r) = &mut self.sing {
                    r.snapshot_done();
                    r.snapshot_sing(8.0, true, 81);
                }
            }
            "done" => {
                self.start_lesson("1.1");
                if let Some(r) = &mut self.runner {
                    r.finished = true;
                    r.recorded = true;
                }
            }
            _ => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.snap.is_some() {
            self.snapshot_step(&ctx);
        }
        self.sync_theme(&ctx);
        self.pump(&ctx);
        self.track_time(&ctx);
        self.runner_keys(&ctx);
        ctx.data_mut(|d| match self.snap_scroll {
            Some(o) => {
                d.insert_temp(egui::Id::NULL.with("snap_scroll"), o);
            }
            None => d.remove::<f32>(egui::Id::NULL.with("snap_scroll")),
        });
        self.extra_held = if self.screen == Screen::Piano && self.runner.is_none() {
            match self.piano_tab {
                1 => self.rec.playing_notes(&self.audio),
                2 => self.comp.active_notes(&self.audio),
                _ => vec![],
            }
        } else {
            vec![]
        };
        if self.audio.seq_active() || self.tool.metro_on || self.rec.is_recording() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
        if self.runner.is_some() {
            self.runner_view(ui);
        } else if self.sing.is_some() {
            self.sing_view(ui);
        } else if self.screen == Screen::Exam && self.exam.phase != crate::exam_ui::Phase::Picker {
            self.exam_view(ui);
        } else if self.screen == Screen::Technique && self.tech.in_exercise() {
            self.technique_view(ui);
        } else {
            self.sidebar(ui);
            let p = pal();
            let screen = self.screen;
            if screen == Screen::Piano {
                self.screen_piano(ui);
            } else if screen == Screen::Changes {
                self.screen_changes(ui);
            } else if screen == Screen::Ear {
                self.screen_ear(ui);
            } else if screen == Screen::Improv {
                self.screen_improv(ui);
            } else {
                egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| match screen {
                    Screen::Today => self.screen_today(ui),
                    Screen::Course => self.screen_course(ui),
                    Screen::Practice => self.screen_practice(ui),
                    Screen::Technique => self.screen_technique(ui),
                    Screen::Songbook => self.screen_songbook(ui),
                    Screen::Toolkit => self.screen_toolkit(ui),
                    Screen::Settings => self.screen_settings(ui),
                    Screen::Exam => self.screen_exam(ui),
                    Screen::Progress => self.screen_progress(ui),
                    Screen::Piano | Screen::Changes | Screen::Ear | Screen::Improv => {}
                });
            }
        }
        if let Some(a) = self.pending.take() {
            self.apply(a);
        }
        let _ = Instant::now;
        let _ = Rect::NOTHING;
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.dirty = true;
        self.flush();
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let c = pal().bg;
        [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 1.0]
    }
}
