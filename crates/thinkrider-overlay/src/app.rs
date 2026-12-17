use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Key, PointerButton, Sense, ViewportCommand,
};
use thinkrider_ble::TrainerStatus;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use crate::OverlayConfig;
use crate::view::{Freshness, GearView};

const LIVE: Color32 = Color32::WHITE;
const DIMMED: Color32 = Color32::from_gray(140);
const DOT_LIVE: Color32 = Color32::from_rgb(76, 217, 100);
const DOT_BUSY: Color32 = Color32::from_rgb(255, 196, 0);
const DOT_DOWN: Color32 = Color32::from_rgb(255, 69, 58);

pub(crate) struct OverlayApp {
    config: OverlayConfig,
    status: watch::Receiver<TrainerStatus>,
    /// The monitor size is only known after the first frame, so the window
    /// is moved to its anchor once it becomes available.
    placed: bool,
}

impl OverlayApp {
    pub(crate) fn new(config: OverlayConfig, status: watch::Receiver<TrainerStatus>) -> Self {
        Self {
            config,
            status,
            placed: false,
        }
    }

    fn place_window(&mut self, ctx: &egui::Context) {
        if self.placed {
            return;
        }
        if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
            let pos =
                self.config
                    .anchor
                    .position(monitor, self.config.window_size(), self.config.margin);
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
            self.placed = true;
        } else {
            // Ask for another frame until the platform reports the monitor.
            ctx.request_repaint();
        }
    }
}

/// Drag, Esc and right-click only work when click-through is off.
fn handle_input(ui: &egui::Ui, response: &egui::Response) {
    let ctx = ui.ctx();
    if response.drag_started_by(PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if response.clicked_by(PointerButton::Secondary) || ctx.input(|i| i.key_pressed(Key::Escape)) {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

impl eframe::App for OverlayApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.place_window(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.draw(ui));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Fully transparent; the rounded panel is painted in `draw`.
        [0.0; 4]
    }
}

impl OverlayApp {
    fn draw(&self, ui: &mut egui::Ui) {
        let status = self.status.borrow().clone();
        let view = GearView::from(&status);
        let scale = self.config.scale;

        let rect = ui.max_rect();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        if !self.config.click_through {
            handle_input(ui, &response);
        }

        let painter = ui.painter();
        let bg_alpha = (self.config.background_opacity.clamp(0.0, 1.0) * 255.0).round();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0..=255"
        )]
        let bg = Color32::from_black_alpha(bg_alpha as u8);
        painter.rect_filled(rect, CornerRadius::same(16), bg);

        let text_color = match view.freshness {
            Freshness::Live => LIVE,
            Freshness::Stale | Freshness::Waiting => DIMMED,
        };
        painter.text(
            rect.center() - egui::vec2(0.0, 10.0 * scale),
            Align2::CENTER_CENTER,
            &view.gear,
            FontId::proportional(64.0 * scale),
            text_color,
        );
        painter.text(
            rect.center_bottom() - egui::vec2(0.0, 14.0 * scale),
            Align2::CENTER_CENTER,
            &view.caption,
            FontId::proportional(13.0 * scale),
            DIMMED,
        );

        let dot = match (&status.link, view.freshness) {
            (thinkrider_ble::LinkState::Connected { .. }, Freshness::Live) => DOT_LIVE,
            (thinkrider_ble::LinkState::Disconnected { .. }, _) => DOT_DOWN,
            _ => DOT_BUSY,
        };
        painter.circle_filled(
            rect.right_top() + egui::vec2(-12.0, 12.0) * scale,
            4.0 * scale,
            dot,
        );
    }
}

/// Repaints the window on every status change and closes it on shutdown.
pub(crate) async fn wake_on_change(
    ctx: egui::Context,
    mut status: watch::Receiver<TrainerStatus>,
    shutdown: CancellationToken,
) {
    loop {
        tokio::select! {
            () = shutdown.cancelled() => break,
            changed = status.changed() => {
                if changed.is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        }
    }
    ctx.send_viewport_cmd(ViewportCommand::Close);
}
