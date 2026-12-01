#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod layout;
mod state;
mod theme;

use eframe::egui;
use state::{AppState, DarkVariant, ThemeMode};
use std::time::{Duration, Instant};

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ngx-inspector v0.1.0 — NVIDIA Profile Inspector & NGX Studio")
            .with_inner_size([1400.0, 880.0])
            .with_min_inner_size([860.0, 580.0]),
        ..Default::default()
    };

    eframe::run_native(
        "ngx_inspector",
        native_options,
        Box::new(|cc| Ok(Box::new(NgxInspectorApp::new(cc)))),
    )
}

pub struct NgxInspectorApp {
    state: AppState,
    applied_dpi: f32,
    applied_theme: ThemeMode,
    applied_dark_variant: DarkVariant,
    last_telemetry_poll: Instant,
}

impl NgxInspectorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let state = AppState::default();
        theme::apply_visuals(&cc.egui_ctx, state.theme, state.dark_variant);
        let initial_ppp = state
            .dpi_scale
            .resolve_pixels_per_point(cc.egui_ctx.native_pixels_per_point(), 1920.0);
        cc.egui_ctx.set_pixels_per_point(initial_ppp);

        Self {
            applied_dpi: initial_ppp,
            applied_theme: state.theme,
            applied_dark_variant: state.dark_variant,
            state,
            last_telemetry_poll: Instant::now(),
        }
    }
}

impl eframe::App for NgxInspectorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.applied_theme != self.state.theme
            || self.applied_dark_variant != self.state.dark_variant
        {
            theme::apply_visuals(ctx, self.state.theme, self.state.dark_variant);
            self.applied_theme = self.state.theme;
            self.applied_dark_variant = self.state.dark_variant;
        }

        let target_ppp = self.state.dpi_scale.resolve_pixels_per_point(
            ctx.native_pixels_per_point(),
            ctx.screen_rect().width(),
        );
        if (self.applied_dpi - target_ppp).abs() > f32::EPSILON {
            ctx.set_pixels_per_point(target_ppp);
            self.applied_dpi = target_ppp;
        }

        if self.last_telemetry_poll.elapsed() >= Duration::from_millis(1200) {
            self.state.sample_gpu_telemetry();
            self.last_telemetry_poll = Instant::now();
        }
        if self.state.active_nav == state::MainNav::Monitor {
            ctx.request_repaint_after(Duration::from_millis(1200));
        }

        layout::render_workspace(ctx, &mut self.state);
    }
}
