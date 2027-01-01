//! Navigation screens: Today, Course, Practice, Songbook, Piano, Settings.

use crate::app::{Act, App};
use crate::curriculum;
use crate::drills::DRILLS;
use crate::music;
use crate::plan::{self, PlanAct};
use crate::progress::{self, ThemeMode};
use crate::theme::{self, caption, pal, DotState, Pill, PillKind};
use eframe::egui::{self, Align2, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

pub fn page(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let mut sa = egui::ScrollArea::vertical().auto_shrink([false, false]);
    if let Some(o) = ui.data(|d| d.get_temp::<f32>(egui::Id::NULL.with("snap_scroll"))) {
        sa = sa.vertical_scroll_offset(o);
    }
    sa.show(ui, |ui| {
        egui::Frame::new().inner_margin(Margin { left: 40, right: 40, top: 32, bottom: 48 }).show(ui, |ui| {
            // never wider than the window, or narrow windows clip the right edge
            ui.set_max_width(ui.available_width().min(980.0));
            add(ui);
        });
    });
}

pub fn page_head(ui: &mut Ui, cap: &str, title: &str) {
    ui.label(caption(cap));
    ui.add_space(6.0);
    let cell = theme::fit_cell(title, 6.0, ui.available_width());
    theme::dot_heading(ui, title, cell);
    ui.add_space(22.0);
}

fn section(ui: &mut Ui, text: &str) {
    ui.add_space(18.0);
    ui.label(caption(text));
    ui.add_space(6.0);
}

fn stat_tile(ui: &mut Ui, cap: &str, value: &str, accent: bool) {
    let p = pal();
    theme::card(ui, |ui| {
        ui.set_min_height(86.0);
        ui.label(caption(cap));
        ui.add_space(10.0);
        let cell = 5.0;
        let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width(value, cell), theme::dot_height(cell)), Sense::hover());
        theme::dot_text(ui.painter(), r.min, value, cell, if accent { p.accent } else { p.text }, None);
    });
}

/// Daily goal: dot-matrix "07/15 MIN" and a row of dots filling red.
fn goal_card(ui: &mut Ui, mins: u32, goal: u32) {
    let p = pal();
    let reached = mins >= goal;
    theme::card(ui, |ui| {
        ui.label(caption(if reached { "GOAL REACHED" } else { "ACTIVE PRACTICE TODAY" }));
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let text = format!("{:02}/{:02} MIN", mins.min(99), goal);
            let cell = 5.0;
            let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width(&text, cell) + 8.0, theme::dot_height(cell)), Sense::hover());
            theme::dot_text(ui.painter(), r.min, &text, cell, if reached { p.accent } else { p.text }, Some(p.raised));
            ui.add_space(16.0);
            let w = ui.available_width().max(60.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, theme::dot_height(cell)), Sense::hover());
            let n = goal.clamp(5, 30);
            let step = (w / n as f32).min(26.0);
            let lit = ((mins.min(goal) as f32 * n as f32 / goal.max(1) as f32).floor() as u32).min(n);
            for i in 0..n {
                let c = Pos2::new(r.left() + step * 0.5 + step * i as f32, r.center().y);
                if i < lit {
                    ui.painter().circle_filled(c, step.min(26.0) * 0.28, p.accent);
                } else {
                    ui.painter().circle_stroke(c, step.min(26.0) * 0.24, Stroke::new(1.0, p.line));
                }
            }
        });
        ui.add_space(8.0);
        let note = if reached { "Nice work. Anything more is a bonus.".to_string() } else { format!("{} more minute{} to reach today's goal.", goal - mins, if goal - mins == 1 { "" } else { "s" }) };
        ui.label(theme::muted(&note).size(13.0));
    });
}

impl App {
    pub fn screen_today(&mut self, ui: &mut Ui) {
        let p = pal();
        let hour = progress::local_hour();
        let greeting = if hour < 12 { "GOOD MORNING" } else if hour < 18 { "GOOD AFTERNOON" } else { "GOOD EVENING" };
        let total = curriculum::total_lessons(&self.units);
        let done = self.units.iter().flat_map(|u| u.lessons.iter()).filter(|l| self.progress.is_done(&l.id)).count();
        let streak = self.progress.streak();
        let next = self.next_incomplete().cloned();
        let cur_unit = next.as_ref().and_then(|l| curriculum::find_lesson(&self.units, &l.id)).map(|(u, _)| u.number).unwrap_or(self.units.last().map(|u| u.number).unwrap_or(1));
        let day_idx = {
            let (y, m, d) = progress::local_ymd();
            progress::days_from_civil(y, m, d).rem_euclid(DRILLS.len() as i64) as usize
        };
        let status = self.input.midi_status();
        let units = self.units.clone();
        let goal = self.progress.settings.goal_minutes;
        let mins_today = self.progress.minutes_today();
        let today_plan = {
            let (y, m, d) = progress::local_ymd();
            plan::build(&self.units, &self.songs, &self.progress, progress::days_from_civil(y, m, d))
        };
        let review_due = self.review_due();
        let mut plan_start: Option<PlanAct> = None;
        let mut act: Option<Act> = None;
        page(ui, |ui| {
            // header with dot grid
            let w = ui.available_width();
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 150.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(20), p.surface);
            theme::dot_grid(ui.painter(), rect.shrink(1.0), 14.0);
            ui.painter().rect_stroke(rect, CornerRadius::same(20), Stroke::new(1.0, p.line), StrokeKind::Inside);
            let cell = theme::fit_cell(greeting, 5.5, w - 80.0);
            theme::dot_text(ui.painter(), Pos2::new(rect.left() + 32.0, rect.top() + 34.0), greeting, cell, p.text, None);
            theme::paint_label(ui.painter(), Pos2::new(rect.left() + 32.0, rect.bottom() - 34.0), Align2::LEFT_CENTER, &format!("{}  ·  A LITTLE EVERY DAY GOES A LONG WAY", progress::today_string()), 11.0, p.muted);
            ui.painter().circle_filled(Pos2::new(rect.right() - 36.0, rect.top() + 36.0), 5.0, p.accent);
            ui.add_space(16.0);

            ui.columns(3, |cols| {
                stat_tile(&mut cols[0], "LESSONS DONE", &format!("{}/{}", done, total), false);
                stat_tile(&mut cols[1], "DAY STREAK", &streak.to_string(), streak > 0);
                stat_tile(&mut cols[2], "CURRENT UNIT", &format!("{:02}", cur_unit), false);
            });

            section(ui, "TODAY'S PRACTICE");
            goal_card(ui, mins_today, goal);
            ui.add_space(8.0);
            if Pill::new("SEE MY PROGRESS").small().show(ui).clicked() {
                act = Some(Act::Nav(crate::app::Screen::Progress));
            }
            ui.add_space(12.0);
            theme::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(caption("TODAY'S PLAN"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(caption(&format!("{} MIN", today_plan.total_minutes())));
                    });
                });
                ui.add_space(6.0);
                for (i, item) in today_plan.items().iter().enumerate() {
                    if i > 0 {
                        theme::hairline(ui);
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(30.0, 40.0), Sense::hover());
                        theme::dot_text(ui.painter(), Pos2::new(r.left(), r.center().y - theme::dot_height(3.0) / 2.0), &(i + 1).to_string(), 3.0, p.accent, None);
                        ui.vertical(|ui| {
                            ui.set_width((ui.available_width() - 170.0).max(160.0));
                            ui.label(caption(&format!("{}  ·  {} MIN", item.label, item.minutes)));
                            ui.add_space(2.0);
                            ui.label(theme::title(&item.title, 17.0));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let kind = if matches!(item.label, "LESSON" | "SONG" | "FREE PLAY" | "SING & PLAY") { PillKind::Accent } else { PillKind::Outline };
                            if Pill::new("START").small().kind(kind).width(90.0).show(ui).clicked() {
                                plan_start = Some(item.act.clone());
                            }
                        });
                    });
                    ui.add_space(8.0);
                }
            });

            ui.add_space(12.0);
            crate::extras::review_card(ui, review_due, &mut act);

            section(ui, "UP NEXT");
            theme::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width((ui.available_width() - 180.0).max(200.0));
                        match &next {
                            Some(l) => {
                                let (u, _) = curriculum::find_lesson(&units, &l.id).unwrap();
                                ui.label(caption(&format!("UNIT {:02}  ·  {}", u.number, u.title)));
                                ui.add_space(4.0);
                                ui.label(theme::title(&l.title, 26.0));
                                ui.add_space(2.0);
                                ui.label(caption(&format!("{} STEPS  ·  ABOUT {} MIN", l.steps.len(), l.minutes)));
                            }
                            None => {
                                ui.label(caption("COURSE COMPLETE"));
                                ui.add_space(4.0);
                                ui.label(theme::title("You've finished every lesson.", 24.0));
                                ui.label(theme::muted("Keep your skills sharp in PRACTICE or play pieces from the SONGBOOK."));
                            }
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match &next {
                        Some(l) => {
                            let label = if done == 0 { "START" } else { "CONTINUE" };
                            if Pill::new(label).kind(PillKind::Accent).width(140.0).show(ui).clicked() {
                                act = Some(Act::Lesson(l.id.clone()));
                            }
                        }
                        None => {
                            if Pill::new("OPEN SONGBOOK").kind(PillKind::Accent).show(ui).clicked() {
                                act = Some(Act::Nav(crate::app::Screen::Songbook));
                            }
                        }
                    });
                });
            });

            section(ui, "COURSE MAP");
            theme::card(ui, |ui| {
                let mut found_next = false;
                for u in &units {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(34.0, 20.0), Sense::hover());
                        theme::paint_label(ui.painter(), r.left_center(), Align2::LEFT_CENTER, &format!("{:02}", u.number), 11.0, p.muted);
                        for l in &u.lessons {
                            let done = self.progress.is_done(&l.id);
                            let state = if done {
                                DotState::Done
                            } else if !found_next {
                                found_next = true;
                                DotState::Next
                            } else {
                                DotState::Todo
                            };
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::click());
                            theme::status_dot(ui.painter(), r.center(), state, if state == DotState::Next { 6.0 } else { 5.0 });
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                act = Some(Act::Lesson(l.id.clone()));
                            }
                            resp.on_hover_text(format!("{}  {}", l.id, l.title));
                        }
                        ui.add_space(8.0);
                        ui.label(theme::muted(&u.title.to_lowercase()).size(12.0));
                    });
                }
            });

            section(ui, "QUICK PRACTICE");
            ui.columns(3, |cols| {
                for (i, col) in cols.iter_mut().enumerate() {
                    let d = &DRILLS[(day_idx + i) % DRILLS.len()];
                    theme::card(col, |ui| {
                        ui.set_min_height(120.0);
                        ui.label(theme::title(d.title, 16.0));
                        ui.add_space(2.0);
                        ui.label(theme::muted(d.blurb).size(13.0));
                        ui.add_space(10.0);
                        if Pill::new("START").small().show(ui).clicked() {
                            act = Some(Act::Drill(d.id.to_string()));
                        }
                    });
                }
            });

            section(ui, "HOW TO PLAY");
            theme::card(ui, |ui| {
                theme::rich_paragraph(ui, "Use the on-screen keyboard with your mouse, your **Mac keyboard**, or a **MIDI keyboard**. The bottom row of letters is a piano: **A W S E D F T G Y H U J K O L P ; '** play C up to F, with the black keys on the row above. **Z** and **X** shift the octave, and **Space** taps rhythms.", 14.5);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
                    if status != "NO MIDI" {
                        ui.painter().circle_filled(r.center(), 3.5, p.accent);
                    } else {
                        ui.painter().circle_stroke(r.center(), 3.0, Stroke::new(1.0, p.muted));
                    }
                    ui.label(caption(&format!("MIDI: {}", status)));
                });
            });
        });
        if let Some(pa) = plan_start {
            act = self.plan_act(&pa);
        }
        if act.is_some() {
            self.pending = act;
        }
    }

    pub fn screen_course(&mut self, ui: &mut Ui) {
        let p = pal();
        let units = self.units.clone();
        let next_id = self.next_incomplete().map(|l| l.id.clone());
        let mut act: Option<Act> = None;
        if self.hilton_tab {
            return self.screen_hilton(ui);
        }
        let mut tab = false;
        page(ui, |ui| {
            crate::hilton::course_tabs(ui, &mut tab);
            page_head(ui, "ELEVEN UNITS  ·  EVERYTHING UNLOCKED", "COURSE");
            for u in &units {
                theme::card(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let num = format!("{:02}", u.number);
                        let cell = 5.0;
                        let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width(&num, cell) + 16.0, theme::dot_height(cell)), Sense::hover());
                        theme::dot_text(ui.painter(), r.min, &num, cell, p.accent, None);
                        ui.vertical(|ui| {
                            ui.label(theme::title(&u.title, 19.0));
                            ui.label(theme::muted(&u.blurb).size(13.5));
                        });
                    });
                    ui.add_space(8.0);
                    for l in &u.lessons {
                        let done = self.progress.is_done(&l.id);
                        let is_next = next_id.as_deref() == Some(l.id.as_str());
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::click());
                        if resp.hovered() || is_next {
                            ui.painter().rect_filled(rect, CornerRadius::same(10), p.raised);
                        }
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let st = if done { DotState::Done } else if is_next { DotState::Next } else { DotState::Todo };
                        theme::status_dot(ui.painter(), Pos2::new(rect.left() + 20.0, rect.center().y), st, 5.0);
                        ui.painter().text(Pos2::new(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, &l.title, egui::FontId::proportional(15.0), p.text);
                        let right = format!("{} MIN", l.minutes);
                        theme::paint_label(ui.painter(), Pos2::new(rect.right() - 16.0, rect.center().y), Align2::RIGHT_CENTER, &right, 10.5, p.muted);
                        if is_next {
                            theme::paint_label(ui.painter(), Pos2::new(rect.right() - 84.0, rect.center().y), Align2::RIGHT_CENTER, "NEXT", 10.5, p.accent);
                        }
                        if resp.clicked() {
                            act = Some(Act::Lesson(l.id.clone()));
                        }
                    }
                });
                ui.add_space(8.0);
            }
        });
        self.hilton_tab = tab;
        if act.is_some() {
            self.pending = act;
        }
    }

    pub fn screen_practice(&mut self, ui: &mut Ui) {
        let mut act: Option<Act> = None;
        let due = self.review_due();
        let unlocked = crate::sightread::unlocked_level(&self.progress.completed);
        let mut setting = self.progress.sight.level;
        let best: Vec<Option<u32>> = DRILLS.iter().map(|d| self.progress.best.get(&format!("drill:{}", d.id)).copied()).collect();
        page(ui, |ui| {
            page_head(ui, "TEN QUESTIONS EACH  ·  FRESH EVERY TIME", "PRACTICE");
            crate::extras::practice_extras(ui, due, &mut setting, unlocked, &mut act);
            for pair in DRILLS.chunks(2).enumerate() {
                let (ri, chunk) = pair;
                ui.columns(2, |cols| {
                    for (ci, d) in chunk.iter().enumerate() {
                        let b = best[ri * 2 + ci];
                        theme::card(&mut cols[ci], |ui| {
                            ui.set_min_height(130.0);
                            ui.label(caption(&match b {
                                Some(v) => format!("BEST {}/10", v),
                                None => "NOT PLAYED YET".to_string(),
                            }));
                            ui.add_space(4.0);
                            ui.label(theme::title(d.title, 18.0));
                            ui.label(theme::muted(d.blurb).size(13.5));
                            ui.add_space(10.0);
                            if Pill::new("START").kind(PillKind::Accent).small().show(ui).clicked() {
                                act = Some(Act::Drill(d.id.to_string()));
                            }
                        });
                    }
                });
                ui.add_space(4.0);
            }
        });
        self.progress.sight.level = setting;
        if act.is_some() {
            self.pending = act;
        }
    }

    pub fn screen_songbook(&mut self, ui: &mut Ui) {
        let mut act: Option<Act> = None;
        let p = pal();
        // (id, title, composer, blurb, notes, hand results, finished a one-hand song)
        let songs: Vec<(String, String, String, String, usize, Option<crate::progress::HandBest>, bool)> = self
            .songs
            .iter()
            .map(|s| {
                let best = self.progress.song_hands.get(s.id).copied().unwrap_or_default();
                let two = s.score.two_handed();
                (s.id.to_string(), s.title.to_string(), s.composer.to_string(), s.blurb.to_string(), s.score.onsets().len(), two.then_some(best), !two && best.both.is_some())
            })
            .collect();
        let next = crate::songs_b::suggested(&self.progress);
        page(ui, |ui| {
            page_head(ui, "PLAY ALONG  ·  WAIT MODE", "SONGBOOK");
            if let Some(s) = next.and_then(|id| songs.iter().find(|s| s.0 == id)) {
                ui.label(theme::muted(&format!("Suggested next: {}. Every song is open, so play in any order.", s.1)).size(13.5));
            }
            for (level, head, note, ids) in crate::songs_b::LEVELS {
                section(ui, &format!("LEVEL {level}  ·  {head}"));
                ui.label(theme::muted(note).size(13.0));
                ui.add_space(8.0);
                for (id, title, composer, blurb, notes, hands, done) in ids.iter().filter_map(|i| songs.iter().find(|s| s.0 == *i)) {
                    let is_next = next == Some(id.as_str());
                    theme::card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width((ui.available_width() - 150.0).max(240.0));
                                ui.horizontal(|ui| {
                                    if is_next {
                                        ui.label(theme::caption_col("NEXT", p.accent));
                                    }
                                    ui.label(caption(&format!("{}  ·  {} NOTES{}", composer, notes, if *done { "  ·  PLAYED" } else { "" })));
                                });
                                ui.add_space(2.0);
                                ui.label(theme::title(title, 19.0));
                                ui.label(theme::muted(blurb).size(13.5));
                                if let Some(best) = hands {
                                    ui.add_space(6.0);
                                    hand_markers(ui, best);
                                }
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if Pill::new("PLAY").kind(PillKind::Accent).width(100.0).show(ui).clicked() {
                                    act = Some(Act::Song(id.clone()));
                                }
                            });
                        });
                    });
                    ui.add_space(2.0);
                }
            }
            use crate::singsongs::{Group, SONGS};
            for (group, head, note) in [
                (Group::Traditional, "INDIA & NEPAL  ·  SING ALONG", "Traditional tunes with the melody, sargam syllables and a chord chart. No words are included: sing the ones you know, or add your own."),
                (Group::Famous, "FAMOUS SONGS  ·  CHORD CHARTS", "Chords only, simplified for beginners. Play the chords, sing from memory, and keep your own lyrics in MY LYRICS."),
            ] {
                section(ui, head);
                ui.label(theme::muted(note).size(13.0));
                ui.add_space(8.0);
                for s in SONGS.iter().filter(|s| s.group == group) {
                    theme::card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width((ui.available_width() - 150.0).max(240.0));
                                let info = if group == Group::Traditional { format!("{}  ·  {}", s.by, s.key_note) } else { format!("{}  ·  {}  ·  {}/{}  ·  {} BPM", s.by, s.key_note, s.time.0, s.time.1, s.bpm as i32) };
                                ui.label(caption(&info));
                                ui.add_space(2.0);
                                ui.label(theme::title(s.title, 19.0));
                                ui.label(theme::muted(s.blurb).size(13.5));
                                if !s.caution.is_empty() {
                                    ui.add_space(2.0);
                                    ui.label(theme::caption_col(s.caution, p.accent));
                                }
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if Pill::new("SING").kind(PillKind::Accent).width(100.0).show(ui).clicked() {
                                    act = Some(Act::Sing(s.id.to_string()));
                                }
                            });
                        });
                    });
                    ui.add_space(2.0);
                }
            }
        });
        if act.is_some() {
            self.pending = act;
        }
    }

    pub fn screen_piano(&mut self, ui: &mut Ui) {
        let p = pal();
        egui::Panel::bottom("pianodock")
            .resizable(false)
            .frame(egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 18 }))
            .show(ui, |ui| {
                // while composing, spell the keys as the tune's key does
                let flats = self.piano_tab == 2 && self.comp.c.key < 0;
                self.dock(ui, "piano", 36, 96, &[], &[], 210.0, flats, true);
            });
        let held = self.input.held_notes();
        let label = music::detect(&held);
        let last = self.piano_history.last().cloned();
        let mut clear = false;
        let mut toggle_sustain = false;
        let sustain = self.sustain;
        let history = self.piano_history.clone();
        let tab = self.piano_tab;
        let mut new_tab = tab;
        let mut improvise = false;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            page(ui, |ui| {
                page_head(ui, ["FREE PLAY  ·  FIVE OCTAVES", "RECORD  ·  REPLAY  ·  EXPORT", "WRITE A SHORT TUNE"][tab.min(2)], "PIANO");
                ui.horizontal(|ui| {
                    for (i, name) in ["PLAY", "RECORD", "COMPOSE"].iter().enumerate() {
                        if Pill::new(name).selected(tab == i).show(ui).clicked() {
                            new_tab = i;
                        }
                    }
                    improvise = Pill::new("IMPROVISE").show(ui).clicked();
                });
                ui.add_space(18.0);
                if tab == 1 {
                    self.piano_record(ui);
                    return;
                }
                if tab == 2 {
                    self.piano_compose(ui);
                    return;
                }
                theme::card(ui, |ui| {
                    let w = ui.available_width();
                    ui.set_min_height(170.0);
                    ui.label(caption(if label.is_some() { "NOW PLAYING" } else { "PLAY ANY KEY" }));
                    ui.add_space(14.0);
                    let (text, active) = match (&label, &last) {
                        (Some(t), _) => (t.clone(), true),
                        (None, Some(l)) => (l.clone(), false),
                        _ => ("READY".to_string(), false),
                    };
                    let cell = theme::fit_cell(&text, 9.0, w - 40.0);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(theme::dot_width(&text, cell).max(10.0), theme::dot_height(cell)), Sense::hover());
                    theme::dot_text(ui.painter(), r.min, &text, cell, if active { p.accent } else { p.muted }, Some(p.raised));
                });
                section(ui, "RECENT NOTES");
                ui.horizontal_wrapped(|ui| {
                    if history.is_empty() {
                        ui.label(theme::muted("Nothing yet. Click the keyboard, type on your Mac keys, or plug in a MIDI keyboard."));
                    }
                    for (i, h) in history.iter().enumerate() {
                        let a = i + 1 == history.len();
                        ui.label(theme::caption_col(h, if a { p.text } else { p.muted }));
                    }
                });
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if Pill::new("SUSTAIN").selected(sustain).small().show(ui).clicked() {
                        toggle_sustain = true;
                    }
                    if Pill::new("CLEAR HISTORY").small().show(ui).clicked() {
                        clear = true;
                    }
                });
                ui.add_space(6.0);
                ui.label(theme::muted("Hold several keys to see the chord name, or two keys to see the interval.").size(13.0));
            });
        });
        if improvise {
            self.pending = Some(Act::Nav(crate::app::Screen::Improv));
        }
        if new_tab != self.piano_tab {
            self.piano_tab = new_tab;
            self.audio.stop();
            self.audio.all_off();
        }
        if clear {
            self.piano_history.clear();
        }
        if toggle_sustain {
            self.sustain = !self.sustain;
            self.audio.set_sustain(self.sustain || self.pedal_last);
        }
    }

    pub fn screen_settings(&mut self, ui: &mut Ui) {
        let mut changed = false;
        let mut mode = self.progress.settings.theme_mode;
        let mut reminder = self.progress.settings.reminder;
        let mut rh = self.progress.settings.reminder_hour;
        let mut rm = self.progress.settings.reminder_min;
        let mut goal = self.progress.settings.goal_minutes;
        let mut rem_changed = false;
        let mut iphone = self.progress.settings.iphone_reminders;
        let mut iphone_toggled = false;
        let mut iphone_retry = false;
        let iphone_status = self.iphone_demo.clone().unwrap_or_else(crate::iphone::status);
        let mut send_test = false;
        let agent_ok = crate::agent::bundle_binary().is_some();
        let agent_in = crate::agent::installed();
        let mut vol = self.progress.settings.volume;
        let mut midi_sound = self.progress.settings.midi_sound;
        let mut names_default = self.progress.settings.names_default;
        let mut do_reset = false;
        let mut confirm = self.confirm_reset;
        let mut sampled = self.progress.settings.instrument_sampled;
        let sstate = self.audio.sampler_state();
        let (sdone, stotal) = self.audio.sampler_progress();
        let (szones, slayers) = self.audio.sampler_info();
        let mut open_folder = false;
        if matches!(sstate, crate::audio::SamplerState::Loading | crate::audio::SamplerState::Idle) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        page(ui, |ui| {
            page_head(ui, "MAKE IT YOURS", "SETTINGS");
            theme::card(ui, |ui| {
                ui.label(caption("APPEARANCE"));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    for m in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
                        if Pill::new(m.label()).selected(mode == m).show(ui).clicked() && mode != m {
                            mode = m;
                            changed = true;
                        }
                    }
                    ui.label(theme::muted("SYSTEM follows macOS and switches live.").size(13.0));
                });
                ui.add_space(14.0);
                theme::hairline(ui);
                ui.add_space(14.0);
                ui.label(caption("MASTER VOLUME"));
                ui.add_space(6.0);
                if ui.add(egui::Slider::new(&mut vol, 0.0..=1.0).show_value(false)).changed() {
                    changed = true;
                }
                ui.add_space(14.0);
                theme::hairline(ui);
                ui.add_space(14.0);
                ui.label(caption("INSTRUMENT"));
                ui.add_space(6.0);
                let ready = sstate == crate::audio::SamplerState::Ready;
                ui.horizontal(|ui| {
                    if Pill::new("SYNTH").selected(!sampled || !ready).show(ui).clicked() && sampled {
                        sampled = false;
                        changed = true;
                    }
                    if Pill::new("SAMPLED PIANO").selected(sampled && ready).enabled(ready).show(ui).clicked() && !sampled {
                        sampled = true;
                        changed = true;
                    }
                    if Pill::new("OPEN FOLDER").small().show(ui).clicked() {
                        open_folder = true;
                    }
                });
                ui.add_space(6.0);
                match sstate {
                    crate::audio::SamplerState::Loading | crate::audio::SamplerState::Idle => {
                        let n = if stotal > 0 { format!("  {}/{}", sdone, stotal) } else { String::new() };
                        ui.label(caption(&format!("LOADING PIANO…{}", n)));
                    }
                    crate::audio::SamplerState::Ready => {
                        ui.label(theme::muted(&format!("{} samples, {} velocity layers loaded. Falls back to the synth if a note has no sample.", szones, slayers)).size(13.0));
                    }
                    crate::audio::SamplerState::None => {
                        ui.label(theme::muted("Add samples to ~/Library/Application Support/Tonic/samples (WAV or FLAC, one file per note, like C4v8.flac).").size(13.0));
                    }
                }
                ui.add_space(14.0);
                theme::hairline(ui);
                ui.add_space(14.0);
                ui.label(caption("MIDI KEYBOARD"));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if Pill::new("PLAYS SOUND").selected(midi_sound).show(ui).clicked() {
                        midi_sound = !midi_sound;
                        changed = true;
                    }
                    ui.label(theme::muted("Turn off if your keyboard has its own speakers.").size(13.0));
                });
                ui.add_space(14.0);
                theme::hairline(ui);
                ui.add_space(14.0);
                ui.label(caption("NOTE NAMES ON KEYS"));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if Pill::new("SHOW BY DEFAULT").selected(names_default).show(ui).clicked() {
                        names_default = !names_default;
                        changed = true;
                    }
                    ui.label(theme::muted("You can also toggle NAMES above any keyboard.").size(13.0));
                });
            });
            ui.add_space(12.0);
            theme::card(ui, |ui| {
                ui.label(caption("DAILY GOAL"));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if Pill::new("−").small().show(ui).clicked() && goal > 5 {
                        goal -= 5;
                        changed = true;
                    }
                    ui.label(caption(&format!("{} MIN A DAY", goal)));
                    if Pill::new("+").small().show(ui).clicked() && goal < 60 {
                        goal += 5;
                        changed = true;
                    }
                    ui.label(theme::muted("Counts active time in lessons, practice, songs and the piano.").size(13.0));
                });
                ui.add_space(14.0);
                theme::hairline(ui);
                ui.add_space(14.0);
                ui.label(caption("DAILY REMINDER"));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if Pill::new(if reminder { "ON" } else { "OFF" }).selected(reminder).show(ui).clicked() {
                        reminder = !reminder;
                        rem_changed = true;
                    }
                    ui.add_space(8.0);
                    ui.add_enabled_ui(reminder || iphone, |ui| {
                        if Pill::new("−").small().show(ui).on_hover_text("Hour earlier").clicked() {
                            rh = (rh + 23) % 24;
                            rem_changed = true;
                        }
                        ui.label(caption(&format!("{:02}", rh)));
                        if Pill::new("+").small().show(ui).on_hover_text("Hour later").clicked() {
                            rh = (rh + 1) % 24;
                            rem_changed = true;
                        }
                        ui.label(caption(":"));
                        if Pill::new("−").small().show(ui).on_hover_text("Minutes earlier").clicked() {
                            rm = (rm + 55) % 60;
                            rem_changed = true;
                        }
                        ui.label(caption(&format!("{:02}", rm)));
                        if Pill::new("+").small().show(ui).on_hover_text("Minutes later").clicked() {
                            rm = (rm + 5) % 60;
                            rem_changed = true;
                        }
                    });
                    if Pill::new("SEND TEST").small().show(ui).clicked() {
                        send_test = true;
                    }
                });
                ui.add_space(6.0);
                let note = if !reminder && iphone {
                    "No notification from Tonic. The background agent stays, to top up the iPhone reminders."
                } else if !reminder {
                    "No reminder. The background agent is removed."
                } else if !agent_ok {
                    "The agent is installed only when Tonic runs from the app bundle (Tonic.app)."
                } else if agent_in {
                    "A 15-minute plan arrives as a notification at this time. Clicking it opens Tonic."
                } else {
                    "Agent not installed yet."
                };
                ui.label(theme::muted(note).size(13.0));
                ui.add_space(14.0);
                theme::hairline(ui);
                ui.add_space(14.0);
                ui.label(caption("IPHONE REMINDERS"));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if Pill::new(if iphone { "ON" } else { "OFF" }).selected(iphone).show(ui).clicked() {
                        iphone = !iphone;
                        iphone_toggled = true;
                    }
                    ui.label(theme::muted("Alerts your iPhone at the time above, even while this Mac sleeps.").size(13.0));
                });
                ui.add_space(6.0);
                ui.label(theme::muted("Tonic adds a week of reminders to its own list in Apple Reminders, and iCloud syncs them. Use the same Apple Account on the Mac and iPhone, with Reminders switched on in iCloud on both.").size(13.0));
                if iphone && reminder {
                    ui.label(theme::muted("While this works, this Mac shows the Reminders alert at that time instead of Tonic's own notification.").size(13.0));
                }
                // when off there is only something to say if clearing up failed
                if iphone || matches!(iphone_status, crate::iphone::Status::Error(_)) {
                    use crate::iphone::Status;
                    ui.add_space(8.0);
                    ui.label(theme::body(&iphone_status.line()).size(13.0));
                    let retry = match iphone_status {
                        Status::Waiting => Some("ALLOW"),
                        Status::Denied | Status::NoICloud | Status::Error(_) => Some("TRY AGAIN"),
                        _ => None,
                    };
                    if let Some(label) = retry {
                        ui.add_space(6.0);
                        if Pill::new(label).small().show(ui).clicked() {
                            iphone_retry = true;
                        }
                    }
                }
            });
            ui.add_space(12.0);
            theme::card(ui, |ui| {
                ui.label(caption("PROGRESS"));
                ui.add_space(6.0);
                if !confirm {
                    if Pill::new("RESET PROGRESS").show(ui).clicked() {
                        confirm = true;
                    }
                } else {
                    ui.label(theme::body("This clears completed lessons, streaks and best scores. It cannot be undone."));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if Pill::new("YES, RESET").kind(PillKind::Accent).show(ui).clicked() {
                            do_reset = true;
                            confirm = false;
                        }
                        if Pill::new("CANCEL").show(ui).clicked() {
                            confirm = false;
                        }
                    });
                }
                ui.add_space(10.0);
                ui.label(theme::muted("Saved in ~/Library/Application Support/Tonic").size(12.5));
            });
            ui.add_space(12.0);
            theme::card(ui, |ui| {
                ui.label(caption("ABOUT"));
                ui.add_space(4.0);
                ui.label(theme::muted("Tonic teaches piano and music theory together, one small step at a time. Curriculum written for adult beginners.").size(13.5));
            });
        });
        self.confirm_reset = confirm;
        if open_folder {
            if let Some(d) = crate::sampler::user_dir() {
                let _ = std::fs::create_dir_all(&d);
                let _ = std::process::Command::new("open").arg(&d).spawn();
            }
        }
        if send_test {
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::process::Command::new(exe).arg("--remind-now").spawn();
            }
        }
        let goal_changed = goal != self.progress.settings.goal_minutes;
        if rem_changed || iphone_toggled {
            changed = true;
        }
        if changed {
            let s = &mut self.progress.settings;
            s.theme_mode = mode;
            s.goal_minutes = goal;
            s.reminder = reminder;
            s.reminder_hour = rh;
            s.reminder_min = rm;
            s.volume = vol;
            s.midi_sound = midi_sound;
            s.names_default = names_default;
            s.iphone_reminders = iphone;
            s.instrument_sampled = sampled;
            self.audio.set_sampled(sampled);
            self.audio.set_volume(vol);
            self.progress.save();
            if rem_changed || iphone_toggled {
                crate::agent::apply(reminder || iphone, rh, rm);
            }
            if rem_changed && reminder {
                crate::notify::request_authorization();
            }
            if rem_changed || iphone_toggled || goal_changed {
                // only turning it on may show the permission prompt
                crate::iphone::submit(&self.progress, iphone_toggled && iphone);
            }
        }
        if iphone_retry {
            crate::iphone::submit(&self.progress, true);
        }
        if do_reset {
            self.progress.reset();
            crate::iphone::submit(&self.progress, false);
        }
        let _ = Rect::NOTHING;
    }
}

/// The practice path of a two-hand song: right, then left, then both. A filled dot is done.
fn hand_markers(ui: &mut Ui, best: &crate::progress::HandBest) {
    use crate::score::HandChoice;
    let p = pal();
    ui.horizontal(|ui| {
        for (i, h) in [HandChoice::Right, HandChoice::Left, HandChoice::Both].into_iter().enumerate() {
            if i > 0 {
                ui.label(theme::caption("→"));
            }
            let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
            match best.get(h) {
                Some(v) => {
                    ui.painter().circle_filled(r.center(), 4.0, p.accent);
                    ui.label(theme::caption_col(&format!("{} {}%", h.label(), v), p.text));
                }
                None => {
                    ui.painter().circle_stroke(r.center(), 3.5, Stroke::new(1.0, p.muted));
                    ui.label(theme::caption(h.label()));
                }
            }
        }
    });
}
