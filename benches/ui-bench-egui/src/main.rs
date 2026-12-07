use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "Bram UI Bench — egui",
        options,
        Box::new(|_cc| Ok(Box::new(BenchApp::new()))),
    )
}

struct BenchApp {
    active_server: usize,
    active_channel: usize,
    muted: bool,
    deafened: bool,
    messages: Vec<(String, String)>,
}

impl BenchApp {
    fn new() -> Self {
        let messages = (0..200)
            .map(|i| {
                (
                    format!("User{}", (i % 12) + 1),
                    format!("Synthetic benchmark message #{i} — testing scrolling, typography, and layout."),
                )
            })
            .collect();
        Self {
            active_server: 0,
            active_channel: 0,
            muted: false,
            deafened: false,
            messages,
        }
    }
}

impl eframe::App for BenchApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("server_rail").exact_size(68.0).show_inside(ui, |ui| {
            for i in 0..8 {
                let selected = i == self.active_server;
                if ui.selectable_label(selected, format!("S{}", i + 1)).clicked() {
                    self.active_server = i;
                }
            }
        });

        egui::Panel::left("channel_sidebar").exact_size(240.0).show_inside(ui, |ui| {
            ui.heading(format!("Server {}", self.active_server + 1));
            ui.separator();
            egui::ScrollArea::vertical().max_height(ui.available_height() - 48.0).show(ui, |ui| {
                for c in 0..10 {
                    let label = if c < 7 { format!("# channel-{}", c + 1) } else { format!("voice-{}", c - 6) };
                    if ui.selectable_label(c == self.active_channel, label).clicked() {
                        self.active_channel = c;
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("BramUser");
                if ui.button(if self.muted { "Unmute" } else { "Mute" }).clicked() {
                    self.muted = !self.muted;
                }
                if ui.button(if self.deafened { "Undeaf" } else { "Deaf" }).clicked() {
                    self.deafened = !self.deafened;
                }
            });
        });

        egui::Panel::right("member_list").exact_size(220.0).show_inside(ui, |ui| {
            ui.label("ONLINE — 24");
            egui::ScrollArea::vertical().show(ui, |ui| {
                for m in 1..=24 {
                    ui.label(format!("● Member {m}"));
                }
            });
        });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (author, body) in &self.messages {
                    ui.strong(author);
                    ui.label(body);
                    ui.add_space(6.0);
                }
            });
        });
    }
}
