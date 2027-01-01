#![allow(dead_code)]
mod agent;
mod app;
mod audio;
mod curriculum;
mod drills;
mod exam;
mod exam_ui;
mod glossary;
mod hilton;
mod input;
mod iphone;
mod keyboard_view;
mod lessons_a;
mod lessons_b;
mod lessons_c;
mod lessons_d;
mod lessons_e;
mod lessons_f;
mod music;
mod notify;
mod perf;
mod perf_ui;
mod plan;
mod progress;
mod remind;
mod review;
mod review_session;
mod sampler;
mod runner;
mod score;
mod screens;
mod sightread;
mod songs;
mod songs_b;
mod staff_view;
mod theme;
mod toolkit;
mod extras;
mod fingering;
mod compose;
mod compose_ui;
mod midifile;
mod lyrics;
mod mic;
mod pitch;
mod sargam;
mod sing;
mod singplay;
mod singplay_ui;
mod singsongs;
mod transpose;
mod takes;
mod technique;
mod technique_ui;
mod changes;
mod changes_ui;
mod ear;
mod ear_ui;
mod history;
mod improv;
mod improv_ui;
mod progress_ui;
mod waterfall;

use eframe::egui;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    // headless modes: no window, no audio
    if args.iter().any(|a| a == "--remind-now") || (args.iter().any(|a| a == "--remind") && args.iter().any(|a| a == "--test")) {
        std::process::exit(remind::run(true));
    }
    if args.iter().any(|a| a == "--remind") {
        std::process::exit(remind::run(false));
    }
    let snapshot = args.iter().position(|a| a == "--snapshot").and_then(|i| args.get(i + 1)).map(std::path::PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Tonic")
            .with_inner_size([1280.0, 860.0])
            .with_min_inner_size([1100.0, 760.0]),
        ..Default::default()
    };
    eframe::run_native("Tonic", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, snapshot.clone())))))
}
