//! The PROGRESS screen, reached from TODAY. It shows only what was really recorded.

use crate::app::{Act, App, Screen};
use crate::history::{self, History};
use crate::progress::{self, Progress};
use crate::screens::{page, page_head};
use crate::theme::{self, caption, caption_col, pal, Pill, PillKind};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};

/// How many recent songs the averages look at.
const RECENT: usize = 10;

enum Go {
    Act(Act),
    Changes(Vec<String>),
    Technique(String),
}

fn date_label(day: i64) -> String {
    let s = progress::ymd_string(day);
    let month = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
    let m: usize = s[5..7].parse().unwrap_or(1);
    format!("{} {}", s[8..].trim_start_matches('0'), month[(m - 1).min(11)])
}

/// Minutes per day as bars against the daily goal.
fn minutes_chart(ui: &mut Ui, days: &[(i64, Option<u32>)], goal: u32) {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 170.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let plot = Rect::from_min_max(Pos2::new(rect.left() + 36.0, rect.top() + 14.0), Pos2::new(rect.right() - 4.0, rect.bottom() - 22.0));
    let top = days.iter().filter_map(|d| d.1).map(|s| s as f32 / 60.0).fold(goal as f32 * 1.25, f32::max);
    let y = |m: f32| plot.bottom() - m / top * plot.height();
    let label = |pos: Pos2, a: Align2, t: &str| {
        theme::paint_label(&painter, pos, a, t, 9.5, p.muted);
    };
    painter.line_segment([Pos2::new(plot.left(), plot.bottom()), Pos2::new(plot.right(), plot.bottom())], Stroke::new(1.0, p.line));
    label(Pos2::new(plot.left() - 8.0, plot.bottom()), Align2::RIGHT_CENTER, "0");
    let gy = y(goal as f32);
    let mut x = plot.left();
    while x < plot.right() {
        painter.line_segment([Pos2::new(x, gy), Pos2::new((x + 5.0).min(plot.right()), gy)], Stroke::new(1.0, p.muted));
        x += 9.0;
    }
    label(Pos2::new(plot.left() - 8.0, gy), Align2::RIGHT_CENTER, &goal.to_string());
    let slot = plot.width() / days.len().max(1) as f32;
    for (i, (day, secs)) in days.iter().enumerate() {
        let cx = plot.left() + slot * (i as f32 + 0.5);
        let w = (slot - 4.0).max(2.0);
        if let Some(s) = secs {
            let m = *s as f32 / 60.0;
            if *s > 0 {
                let r = Rect::from_min_max(Pos2::new(cx - w / 2.0, y(m).min(plot.bottom() - 2.0)), Pos2::new(cx + w / 2.0, plot.bottom()));
                let col: Color32 = if m >= goal as f32 { p.accent } else { p.muted };
                painter.rect_filled(r, CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, col);
            }
        }
        if i % 7 == (days.len() - 1) % 7 {
            label(Pos2::new(cx, plot.bottom() + 12.0), if i + 1 == days.len() { Align2::RIGHT_CENTER } else { Align2::CENTER_CENTER }, &date_label(*day));
        }
    }
    if let Some(pos) = resp.hover_pos().filter(|q| plot.x_range().contains(q.x)) {
        let i = (((pos.x - plot.left()) / slot) as usize).min(days.len() - 1);
        let (day, secs) = days[i];
        let text = match secs {
            Some(s) => format!("{}: {} min", date_label(day), s / 60),
            None => format!("{}: no record", date_label(day)),
        };
        resp.on_hover_text_at_pointer(text);
    }
}

/// A small line of values in date order.
fn spark(ui: &mut Ui, values: &[(i64, u32)], w: f32) {
    let p = pal();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::hover());
    let lo = values.iter().map(|v| v.1).min().unwrap_or(0) as f32;
    let hi = values.iter().map(|v| v.1).max().unwrap_or(1) as f32;
    let (d0, d1) = (values.first().map(|v| v.0).unwrap_or(0), values.last().map(|v| v.0).unwrap_or(0));
    let at = |v: (i64, u32)| {
        let fx = if d1 > d0 { (v.0 - d0) as f32 / (d1 - d0) as f32 } else { 1.0 };
        let fy = if hi > lo { (v.1 as f32 - lo) / (hi - lo) } else { 0.5 };
        Pos2::new(rect.left() + 5.0 + fx * (rect.width() - 10.0), rect.bottom() - 5.0 - fy * (rect.height() - 10.0))
    };
    for w in values.windows(2) {
        ui.painter().line_segment([at(w[0]), at(w[1])], Stroke::new(2.0, p.muted));
    }
    if let Some(&last) = values.last() {
        ui.painter().circle_filled(at(last), 4.0, p.accent);
    }
}

fn cell(ui: &mut Ui, w: f32, text: &str, col: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::hover());
    ui.painter_at(r).text(r.left_center(), Align2::LEFT_CENTER, text, FontId::proportional(14.0), col);
}

fn exercise_title(id: &str) -> String {
    if let Some(n) = id.strip_prefix("level:").and_then(|n| n.parse::<u32>().ok()) {
        return crate::technique::LEVELS.iter().find(|l| l.no == n).map(|l| format!("Level {n}: {}", l.title)).unwrap_or_else(|| id.into());
    }
    crate::technique::warmups().into_iter().find(|w| w.id == id).map(|w| w.title).unwrap_or_else(|| id.into())
}

/// A review tag in words.
fn weak_name(tag: &str) -> String {
    let (kind, rest) = tag.split_once(':').unwrap_or(("", tag));
    match kind {
        "note" => rest.split_once(':').map(|(c, n)| format!("Reading {n} in the {c} clef")).unwrap_or_else(|| rest.into()),
        "letter" => format!("Finding {rest} on the keys"),
        "interval" => format!("Hearing the {rest}"),
        "chord" => format!("Hearing {} chords", rest.to_lowercase()),
        "keysig" => match rest.parse::<i8>() {
            Ok(k) => format!("Key signature of {} major", crate::music::major_key_name(k)),
            Err(_) => rest.into(),
        },
        "scale" => format!("The {rest} major scale"),
        _ => tag.into(),
    }
}

fn weak_spots(progress: &Progress) -> Vec<(String, u32, u32)> {
    let today = progress::today_num();
    let mut v: Vec<_> = progress.review.items.iter().filter(|(_, r)| r.misses > 0).collect();
    v.sort_by(|a, b| b.1.weakness(today).partial_cmp(&a.1.weakness(today)).unwrap().then(a.0.cmp(b.0)));
    v.into_iter().take(6).map(|(k, r)| (k.clone(), r.misses, r.hits)).collect()
}

fn nothing_yet(progress: &Progress) -> bool {
    progress.practice_secs.is_empty() && progress.history.log.is_empty() && weak_spots(progress).is_empty()
}

fn song_title(app: &[crate::songs::Song], id: &str) -> Option<String> {
    match id.strip_prefix("sing:") {
        Some(s) => crate::singsongs::find(s).map(|s| s.title.to_string()),
        None => app.iter().find(|s| s.id == id).map(|s| s.title.to_string()),
    }
}

/// Demo data for snapshots only.
pub fn seed_snapshot(p: &mut Progress) {
    let t = progress::today_num();
    p.practice_secs.clear();
    for back in 0..19i64 {
        let mins = [18, 0, 12, 22, 16, 7, 15, 0, 25, 14, 9, 17, 19, 0, 11, 6, 16, 13, 8][back as usize];
        p.practice_secs.insert(progress::ymd_string(t - back), mins * 60);
    }
    let mut h = History::default();
    for (i, bpm) in [56u32, 60, 60, 66, 72].iter().enumerate() {
        h.tempo("five:C", *bpm, t - 16 + i as i64 * 4);
    }
    for (i, bpm) in [46u32, 50, 54].iter().enumerate() {
        h.tempo("level:2", *bpm, t - 9 + i as i64 * 3);
    }
    for (pair, n) in [("C-G", 26), ("C-Am", 31), ("Am-F", 17), ("F-G", 14)] {
        h.change(pair, n, t - 1);
    }
    h.song("ode", 92, Some(78), Some(70), t - 3);
    h.song("grace", 84, Some(66), None, t - 1);
    p.history = h;
}

impl App {
    pub fn screen_progress(&mut self, ui: &mut Ui) {
        let p = pal();
        let mut go: Option<Go> = None;
        let pr = &self.progress;
        let songs = &self.songs;
        page(ui, |ui| {
            if Pill::new("← TODAY").small().show(ui).clicked() {
                go = Some(Go::Act(Act::Nav(Screen::Today)));
            }
            page_head(ui, "WHAT YOU HAVE REALLY DONE", "PROGRESS");
            if nothing_yet(pr) {
                theme::card(ui, |ui| {
                    ui.label(theme::title("Your chart starts today", 22.0));
                    ui.label(theme::muted("Practise for a few minutes and the first bar appears here. Tempos, chord changes and song results are kept from now on."));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if Pill::new("WARM UP").kind(PillKind::Accent).small().show(ui).clicked() {
                            go = Some(Go::Act(Act::Warmup));
                        }
                        if Pill::new("CHORD CHANGES").small().show(ui).clicked() {
                            go = Some(Go::Act(Act::Nav(Screen::Changes)));
                        }
                        if Pill::new("SONGBOOK").small().show(ui).clicked() {
                            go = Some(Go::Act(Act::Nav(Screen::Songbook)));
                        }
                    });
                });
                return;
            }
            let goal = pr.settings.goal_minutes;
            let days = history::last_days(&pr.practice_secs, progress::today_num(), 30);
            let (practised, met) = history::days_practised(&days, goal);
            theme::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(caption(&format!("MINUTES A DAY  ·  LAST 30 DAYS  ·  {} DAY STREAK", pr.streak())));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if Pill::new("PRACTISE TODAY").small().show(ui).clicked() {
                            go = Some(Go::Act(Act::Nav(Screen::Today)));
                        }
                    });
                });
                if practised == 0 {
                    ui.label(theme::title("Your chart starts today", 18.0));
                } else {
                    minutes_chart(ui, &days, goal);
                    ui.label(theme::muted(&format!("Goal reached on {met} of {practised} day{} practised. The dashed line is your goal; red bars reached it.", if practised == 1 { "" } else { "s" })).size(12.5));
                }
            });

            ui.add_space(12.0);
            ui.label(caption("TECHNIQUE TEMPOS"));
            theme::card(ui, |ui| {
                let series = pr.history.tempo_series();
                if series.is_empty() {
                    ui.label(theme::muted("No tempos yet. Play a warm-up with the click and it is recorded here."));
                    if Pill::new("WARM UP").small().show(ui).clicked() {
                        go = Some(Go::Act(Act::Warmup));
                    }
                }
                for (id, values) in series.iter().take(6) {
                    ui.horizontal(|ui| {
                        cell(ui, 300.0, &exercise_title(id), p.text);
                        spark(ui, values, 220.0);
                        let (a, b) = (values[0].1, values[values.len() - 1].1);
                        let text = if values.len() > 1 { format!("{a} to {b} BPM") } else { format!("{b} BPM") };
                        cell(ui, 130.0, &text, p.text);
                        if Pill::new("PRACTISE").small().show(ui).clicked() {
                            go = Some(Go::Technique(id.clone()));
                        }
                    });
                }
            });

            ui.add_space(12.0);
            ui.label(caption("BEST CLEAN CHORD CHANGES A MINUTE"));
            theme::card(ui, |ui| {
                if pr.history.changes.is_empty() {
                    ui.label(theme::muted("No one-minute tests yet."));
                    if Pill::new("CHORD CHANGES").small().show(ui).clicked() {
                        go = Some(Go::Act(Act::Nav(Screen::Changes)));
                    }
                }
                let mut rows: Vec<(&String, &u32)> = pr.history.changes.iter().collect();
                rows.sort_by(|a, b| a.1.cmp(b.1).then(a.0.cmp(b.0)));
                let top = rows.iter().map(|r| *r.1).max().unwrap_or(1).max(1);
                for (name, best) in rows.into_iter().take(8) {
                    let slow = pr.history.slowest() == Some(name.as_str());
                    ui.horizontal(|ui| {
                        cell(ui, 170.0, &name.replace('-', "  ·  "), p.text);
                        let (r, _) = ui.allocate_exact_size(Vec2::new(300.0, 30.0), Sense::hover());
                        let w = (*best as f32 / top as f32 * r.width()).max(3.0);
                        let bar = Rect::from_min_size(Pos2::new(r.left(), r.center().y - 6.0), Vec2::new(w, 12.0));
                        ui.painter().rect_filled(bar, CornerRadius { nw: 0, ne: 4, sw: 0, se: 4 }, if slow { p.accent } else { p.muted });
                        cell(ui, 50.0, &best.to_string(), p.text);
                        let (r, _) = ui.allocate_exact_size(Vec2::new(70.0, 30.0), Sense::hover());
                        if slow {
                            theme::paint_label(ui.painter(), r.left_center(), Align2::LEFT_CENTER, "SLOWEST", 10.0, p.accent);
                        }
                        if Pill::new("PRACTISE").small().show(ui).clicked() {
                            go = Some(Go::Changes(name.split('-').map(str::to_string).collect()));
                        }
                    });
                }
            });

            ui.add_space(12.0);
            ui.label(caption(&format!("SONGS  ·  AVERAGE OF YOUR LAST {RECENT} OR FEWER")));
            theme::card(ui, |ui| {
                let Some(a) = pr.history.song_averages(RECENT) else {
                    ui.label(theme::muted("No finished songs recorded yet."));
                    if Pill::new("SONGBOOK").small().show(ui).clicked() {
                        go = Some(Go::Act(Act::Nav(Screen::Songbook)));
                    }
                    return;
                };
                ui.horizontal(|ui| {
                    for (name, v) in [("NOTES", Some(a.notes)), ("TIMING", a.timing), ("DYNAMICS", a.dynamics)] {
                        ui.vertical(|ui| {
                            ui.set_width(150.0);
                            ui.label(caption(name));
                            let text = v.map(|v| format!("{v}%")).unwrap_or_else(|| "-".into());
                            theme::dot_label(ui, &text, 4.5, p.text);
                        });
                    }
                });
                let weakest = pr.history.weakest_song(RECENT).and_then(|id| song_title(songs, id).map(|t| (id.to_string(), t)));
                if let Some((id, title)) = weakest {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(theme::muted(&format!("From {} song{}. Most room to grow: {title}.", a.songs, if a.songs == 1 { "" } else { "s" })));
                        if Pill::new("PRACTISE").small().show(ui).clicked() {
                            go = Some(Go::Act(match id.strip_prefix("sing:") {
                                Some(s) => Act::Sing(s.to_string()),
                                None => Act::Song(id.clone()),
                            }));
                        }
                    });
                }
            });

            ui.add_space(12.0);
            ui.label(caption("WEAK SPOTS"));
            theme::card(ui, |ui| {
                let weak = weak_spots(pr);
                if weak.is_empty() {
                    ui.label(theme::muted("Nothing missed yet."));
                    return;
                }
                for (tag, misses, hits) in weak {
                    ui.horizontal(|ui| {
                        cell(ui, 320.0, &weak_name(&tag), p.text);
                        ui.label(caption_col(&format!("MISSED {misses}  ·  RIGHT {hits}"), p.muted));
                    });
                }
                ui.add_space(6.0);
                if Pill::new("START REVIEW").kind(PillKind::Accent).small().show(ui).clicked() {
                    go = Some(Go::Act(Act::Review));
                }
            });
        });
        match go {
            Some(Go::Act(a)) => self.pending = Some(a),
            Some(Go::Changes(c)) => {
                self.changes.open(c);
                self.screen = Screen::Changes;
            }
            Some(Go::Technique(id)) => {
                self.screen = Screen::Technique;
                self.tech.open_exercise(&id, &self.progress);
            }
            None => {}
        }
    }
}
