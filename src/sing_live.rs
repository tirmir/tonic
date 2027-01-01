//! The running layout of the SING & PLAY view: a chord strip, the words filling the
//! screen and scrolling by themselves, and a few buttons that are always there.

use super::*;

/// How long the words stay where the singer scrolled them.
const HOLD: Duration = Duration::from_secs(4);
const STRIP: f32 = 96.0;
const BUTTONS: f32 = 42.0;

/// Where the words should sit so that the current line is in the upper third.
pub(super) fn scroll_target(line_top: f32, line_h: f32, view_h: f32, content_h: f32) -> f32 {
    (line_top + line_h / 2.0 - view_h / 3.0).clamp(0.0, (content_h - view_h).max(0.0))
}

/// One frame of the gentle move towards `target`.
pub(super) fn glide(offset: f32, target: f32, dt: f32) -> f32 {
    let next = offset + (target - offset) * (1.0 - (-dt * 7.0).exp());
    if (target - next).abs() < 0.5 {
        target
    } else {
        next
    }
}

#[derive(Default)]
pub(super) struct Follow {
    offset: Option<f32>,
    /// Not known until the words have been laid out once.
    target: Option<f32>,
    /// The singer scrolled: leave the words alone until then.
    held: Option<Instant>,
    area: Option<Rect>,
}

impl SingRun {
    pub(super) fn is_live(&self) -> bool {
        self.simple && !self.editing && (self.clock.is_some() || self.listen.is_some())
    }

    /// A section's lyric lines, chord markers moved into the key being played.
    pub(super) fn lyric_lines(&self, sect: &str) -> Vec<Vec<Seg>> {
        let text = self.lyrics.text_for(sect);
        if text.trim().is_empty() {
            return vec![];
        }
        let mut lines = lyrics::parse(text);
        // chord markers are written in the taught key and move with the song
        for seg in lines.iter_mut().flatten() {
            if let Some(c) = &mut seg.chord {
                *c = transpose::symbol(c, self.d.song, self.shift);
            }
        }
        lines
    }

    pub(super) fn ui_live(&mut self, ui: &mut Ui, audio: &Audio) {
        let avail = ui.available_width();
        let w = (avail - 48.0).min(900.0);
        let pad = ((avail - w) / 2.0).max(0.0);
        let cur = self.now_slot();
        ui.horizontal_top(|ui| {
            ui.add_space(pad);
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.add_space(6.0);
                self.ui_strip(ui, cur);
                ui.add_space(8.0);
                let below = BUTTONS + 16.0;
                let h = (ui.available_height() - below).max(80.0);
                self.ui_words(ui, cur, w, h);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if Pill::new("■ STOP").kind(PillKind::Accent).width(130.0).show(ui).clicked() {
                        self.stop(audio);
                        self.reset();
                    }
                    if Pill::new("↺ RESTART").show(ui).clicked() {
                        let listening = self.listen.is_some();
                        self.stop(audio);
                        self.reset();
                        if listening {
                            self.listen_song(audio);
                        } else {
                            self.start_run(audio);
                        }
                    }
                    if Pill::new("CLICK").selected(self.click).show(ui).clicked() {
                        self.click = !self.click;
                    }
                    if Pill::new("SING").selected(self.sing).show(ui).on_hover_text("Use the microphone to check your singing").clicked() {
                        self.sing = !self.sing;
                        self.tally = Tally::default();
                    }
                    if self.sing {
                        ui.add_space(8.0);
                        let (text, good) = self.mic_line();
                        ui.label(caption_col(&text, if good { pal().text } else { pal().accent }));
                    }
                });
            });
        });
    }

    /// What the microphone hears, short enough to sit beside the buttons.
    fn mic_line(&self) -> (String, bool) {
        if let Some(e) = &self.mic_err {
            return (e.clone(), false);
        }
        let sung = self.sung.filter(|(_, t)| t.elapsed() < Duration::from_millis(500) || *t > Instant::now());
        let Some((hz, _)) = sung else { return ("SING ALONG".into(), true) };
        let flats = self.shift != 0 && transpose::prefers_flats(self.d.song, self.shift);
        let mut out = format!("YOU: {}", note_label(pitch::nearest_note(hz).0, flats));
        let good = self.meter.is_none_or(|m| m.1);
        if let Some((cents, good)) = self.meter {
            let word = match (self.d.melody.is_some(), good) {
                (_, true) => "IN TUNE",
                (false, false) => "NOT IN THIS CHORD",
                (true, false) if cents > 0.0 => "A LITTLE HIGH",
                (true, false) => "A LITTLE LOW",
            };
            out = format!("{out}  ·  {word}");
        }
        if let Some(pct) = self.tally.percent() {
            out = format!("{out}  ·  {pct}% SO FAR");
        }
        (out, good)
    }

    /// Section and bar, the chord, its beats, what each hand plays, and what comes next.
    fn ui_strip(&mut self, ui: &mut Ui, cur: Option<usize>) {
        let p = pal();
        let d = self.d.clone();
        let pos = self.pos();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), STRIP), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(18), p.surface);
        painter.rect_stroke(rect, CornerRadius::same(18), Stroke::new(1.0, p.line), StrokeKind::Inside);
        let Some(i) = cur else { return };
        let s = &d.slots[i];
        theme::paint_label(&painter, Pos2::new(rect.left() + 22.0, rect.top() + 36.0), Align2::LEFT_CENTER, d.spans[s.sect].name, 13.0, p.text);
        theme::paint_label(&painter, Pos2::new(rect.left() + 22.0, rect.top() + 60.0), Align2::LEFT_CENTER, &format!("BAR {} OF {}", s.bar + 1, d.bars.len()), 11.0, p.muted);
        let cell = 9.0;
        let left = rect.left() + 150.0;
        let top = rect.center().y - theme::dot_height(cell) / 2.0;
        let big = paint_chord_big(&painter, Pos2::new(left, top), &s.chord.name, cell, p.accent);
        // long names such as B♭m push the beats along
        let col = left + (big + 28.0).max(150.0);
        let n = (s.beats.ceil() as usize).min(8);
        match pos {
            Pos::Count(k) => {
                theme::paint_label(&painter, Pos2::new(col, rect.top() + 32.0), Align2::LEFT_CENTER, &format!("COUNT-IN  ·  {k}"), 20.0, p.text);
            }
            _ => {
                let gone = match pos {
                    Pos::At(b) => (b - s.start).floor() as i32 + 1,
                    _ => 0,
                };
                for k in 0..n {
                    let c = Pos2::new(col + 8.0 + k as f32 * 24.0, rect.top() + 32.0);
                    if (k as i32) < gone {
                        painter.circle_filled(c, 7.5, p.accent);
                    } else {
                        painter.circle_stroke(c, 7.0, Stroke::new(1.0, p.muted));
                    }
                }
            }
        }
        let flats = d.flats(i);
        let keys: Vec<String> = d.right[i].midis.iter().map(|&m| note_label(m as i32, flats)).collect();
        let hands = if self.hands == Hands::BassChord {
            format!("LEFT {}   ·   RIGHT {}", note_label(bass_key(s.chord.root) as i32, flats), keys.join(" "))
        } else {
            keys.join(" ")
        };
        theme::paint_label(&painter, Pos2::new(col, rect.top() + 68.0), Align2::LEFT_CENTER, &hands, 14.0, p.text);
        if let Some(ni) = self.next_slot(i) {
            let nx = &d.slots[ni];
            let rx = rect.right() - 24.0;
            theme::paint_label(&painter, Pos2::new(rx, rect.top() + 20.0), Align2::RIGHT_CENTER, "NEXT", 11.0, p.muted);
            let cell2 = 5.5;
            let w2 = chord_width(ui, &nx.chord.name, cell2);
            paint_chord_big(&painter, Pos2::new(rx - w2, rect.top() + 36.0), &nx.chord.name, cell2, p.text);
        }
    }

    /// The words of the part being played, or its chords where there are no words.
    fn ui_words(&mut self, ui: &mut Ui, cur: Option<usize>, w: f32, h: f32) {
        let p = pal();
        let d = self.d.clone();
        let (first, end) = self.slot_range();
        let pos = self.pos();
        let beat = match pos {
            Pos::At(b) => b,
            _ => d.slots.get(first).map(|s| s.start).unwrap_or(0.0),
        };
        let mut sects: Vec<usize> = d.slots[first..end].iter().map(|s| s.sect).collect();
        sects.dedup();
        let any_words = sects.iter().any(|&s| !self.lyric_lines(d.spans[s].name).is_empty());

        let now = Instant::now();
        let touched = self.follow.area.is_some_and(|a| ui.input(|i| i.pointer.hover_pos().is_some_and(|m| a.contains(m)) && (i.smooth_scroll_delta.y != 0.0 || i.pointer.primary_down())));
        if touched {
            self.follow.held = Some(now + HOLD);
        }
        let held = self.follow.held.is_some_and(|t| now < t);
        let mut sa = egui::ScrollArea::vertical().id_salt(("words", d.song.id)).auto_shrink([false, false]).max_height(h);
        if let Some(target) = self.follow.target.filter(|_| !held) {
            let dt = ui.input(|i| i.stable_dt).min(0.1);
            let next = self.follow.offset.map_or(target, |o| glide(o, target, dt));
            self.follow.offset = Some(next);
            sa = sa.vertical_scroll_offset(next);
            if next != target {
                ui.ctx().request_repaint();
            }
        }
        let mut focus: Option<(f32, f32)> = None;
        let out = ui
            .allocate_ui(Vec2::new(w, h), |ui| {
                ui.set_min_height(h);
                sa.show(ui, |ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let origin = ui.cursor().top();
                    if !any_words {
                        ui.label(theme::muted("No words yet: press STOP, then EDIT LYRICS, to add your own. Coming up:").size(14.0));
                    }
                    for &si in &sects {
                        let span = &d.spans[si];
                        let here = cur.is_some_and(|c| d.slots[c].sect == si);
                        let head = ui.label(caption_col(span.name, if here { p.accent } else { p.muted }));
                        let slots: Vec<usize> = (first..end).filter(|&k| d.slots[k].sect == si).collect();
                        let lines = self.lyric_lines(span.name);
                        if lines.is_empty() {
                            self.ui_coming(ui, &slots, cur, origin, &mut focus);
                            continue;
                        }
                        let refs: Vec<&Slot> = d.slots.iter().filter(|s| s.sect == si).collect();
                        let local = cur.filter(|_| here).and_then(|c| refs.iter().position(|s| std::ptr::eq(*s, &d.slots[c])));
                        let marked = local.and_then(|k| lyrics::current_line(&lines, &refs, k));
                        // without markers, guess from how far through the section we are
                        let full: Vec<usize> = (0..lines.len()).filter(|&l| !lines[l].is_empty()).collect();
                        let guess = local.map(|_| {
                            let from = refs.first().map_or(0.0, |s| s.start);
                            let len = refs.last().map_or(1.0, |s| s.start + s.beats) - from;
                            let k = ((beat - from) / len.max(1.0) * full.len() as f32).floor();
                            full[(k.max(0.0) as usize).min(full.len() - 1)]
                        });
                        let has_marks = lines.iter().flatten().any(|s| s.chord.is_some());
                        let follow = marked.or(if has_marks { full.first().copied().filter(|_| here) } else { guess });
                        if here && follow.is_none() {
                            focus = Some((head.rect.top() - origin, head.rect.height()));
                        }
                        for (li, segs) in lines.iter().enumerate() {
                            if segs.is_empty() {
                                ui.add_space(8.0);
                                continue;
                            }
                            let state = match marked {
                                Some(n) if n == li => 2,
                                Some(n) if li < n => 1,
                                _ => 0,
                            };
                            let r = draw_lyric_line(ui, segs, w, state, true);
                            if here && follow == Some(li) {
                                focus = Some((r.top() - origin, r.height()));
                            }
                        }
                    }
                    // room for the last line to come up into the upper third
                    ui.add_space(h * 0.66);
                })
            })
            .inner;
        self.follow.area = Some(out.inner_rect);
        if held {
            self.follow.offset = Some(out.state.clamped_offset().y);
        }
        if let Some((top, lh)) = focus {
            let target = scroll_target(top, lh, h, out.content_size.y);
            if self.follow.target.is_none_or(|t| (target - t).abs() > 0.5) {
                self.follow.target = Some(target);
                ui.ctx().request_repaint();
            }
        }
    }

    /// Chords still to come in a section without words, four to a row.
    fn ui_coming(&self, ui: &mut Ui, slots: &[usize], cur: Option<usize>, origin: f32, focus: &mut Option<(f32, f32)>) {
        let p = pal();
        let w = ui.available_width();
        for row in slots.chunks(4) {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 54.0), Sense::hover());
            let painter = ui.painter_at(rect);
            let cw = (w - 3.0 * 8.0) / 4.0;
            for (k, &i) in row.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(rect.left() + k as f32 * (cw + 8.0), rect.top()), Vec2::new(cw, 54.0));
                let now = cur == Some(i);
                painter.rect_filled(r, CornerRadius::same(12), if now { p.accent } else { p.surface });
                let ink = if now { egui::Color32::WHITE } else if cur.is_some_and(|c| i < c) { p.muted } else { p.text };
                painter.text(r.center(), Align2::CENTER_CENTER, &self.d.slots[i].chord.name, FontId::new(28.0, egui::FontFamily::Proportional), ink);
            }
            if cur.is_some_and(|c| row.contains(&c)) {
                *focus = Some((rect.top() - origin, rect.height()));
            }
        }
    }

    /// Chords of the part about to be played that the path has not taught yet.
    pub(super) fn unmet(&self) -> Vec<usize> {
        let Some(known) = &self.known else { return vec![] };
        let (first, end) = self.slot_range();
        let mut seen: Vec<&str> = Vec::new();
        let mut out = Vec::new();
        for i in first..end {
            let name = self.d.slots[i].chord.name.as_str();
            let plain = name.replace('♭', "b").replace('♯', "#");
            if !seen.contains(&name) && !known.iter().any(|k| *k == plain) {
                seen.push(name);
                out.push(i);
            }
        }
        out
    }

    /// A short look at the new shapes before the run; one press moves on.
    pub(super) fn ui_meet(&mut self, ui: &mut Ui, audio: &Audio, slots: &[usize]) {
        let p = pal();
        let d = self.d.clone();
        theme::card(ui, |ui| {
            ui.label(caption_col("MEET THESE FIRST", p.accent));
            let what = if slots.len() == 1 { "one chord" } else { "some chords" };
            ui.label(theme::body(&format!("This key uses {what} the path has not taught yet. Find each shape once, then play.")).size(14.0));
            ui.add_space(6.0);
            if Pill::new("ON TO THE SONG ▶").small().kind(PillKind::Accent).show(ui).clicked() {
                self.met = true;
            }
        });
        ui.add_space(8.0);
        let cw = ((ui.available_width() - 10.0) / 2.0).floor();
        for pair in slots.chunks(2) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for &i in pair {
                    let v = &d.right[i];
                    theme::card_frame().show(ui, |ui| {
                        ui.vertical(|ui| {
                            let inner = cw - 42.0;
                            ui.set_width(inner);
                            ui.horizontal(|ui| {
                                ui.label(theme::title(&d.slots[i].chord.name, 24.0));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if Pill::new("HEAR").small().show(ui).clicked() {
                                        audio.play_chord(&v.midis, 0.55, 1.6);
                                    }
                                });
                            });
                            let keys: Vec<(u8, u8)> = v.midis.iter().copied().zip(v.fingers.iter().copied()).collect();
                            crate::singplay_ui::picture(ui, &format!("meet{i}"), 55, 79, &keys, inner, false, d.flats(i));
                        });
                    });
                }
            });
            ui.add_space(6.0);
        }
    }
}
