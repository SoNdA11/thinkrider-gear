use eframe::egui::{self, Vec2, vec2};

use crate::Anchor;

/// Window size at scale 1.0, in logical points.
const BASE_SIZE: Vec2 = vec2(150.0, 110.0);

/// How the overlay window looks and behaves.
#[derive(Debug, Clone)]
pub struct OverlayConfig {
    pub anchor: Anchor,
    /// Distance from the screen edges, in points.
    pub margin: f32,
    /// Size multiplier (1.0 = 150×110 points).
    pub scale: f32,
    /// Background opacity, 0.0–1.0. Text stays opaque.
    pub background_opacity: f32,
    /// Let clicks pass through to the game. Turn off to drag the window
    /// or close it with Esc / right-click.
    pub click_through: bool,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            anchor: Anchor::default(),
            margin: 24.0,
            scale: 1.0,
            background_opacity: 0.55,
            click_through: true,
        }
    }
}

impl OverlayConfig {
    #[must_use]
    pub fn window_size(&self) -> Vec2 {
        BASE_SIZE * self.scale
    }

    pub(crate) fn viewport(&self) -> egui::ViewportBuilder {
        egui::ViewportBuilder::default()
            .with_title("thinkrider-gear")
            .with_inner_size(self.window_size())
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_mouse_passthrough(self.click_through)
            .with_taskbar(false)
    }
}
