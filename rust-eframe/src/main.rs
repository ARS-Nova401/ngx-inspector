mod layout;
mod state;
mod theme;

use eframe::egui;
use state::AppState;

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ngx-inspector v0.1.0 — NVIDIA Profile Inspector & NGX Studio")
            .with_inner_size([1400.0, 880.0])
            .with_min_inner_size([860.0, 580.0])
            .with_transparent(true),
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
    applied_theme: state::ThemeMode,
}

impl NgxInspectorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let state = AppState::default();
        theme::apply_visuals(&cc.egui_ctx, state.theme);
        let initial_ppp = state
            .dpi_scale
            .resolve_pixels_per_point(cc.egui_ctx.native_pixels_per_point(), 1920.0);
        cc.egui_ctx.set_pixels_per_point(initial_ppp);

        Self {
            applied_dpi: initial_ppp,
            applied_theme: state.theme,
            state,
        }
    }
}

impl eframe::App for NgxInspectorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.applied_theme != self.state.theme {
            theme::apply_visuals(ctx, self.state.theme);
            self.applied_theme = self.state.theme;
        }

        let target_ppp = self.state.dpi_scale.resolve_pixels_per_point(
            ctx.native_pixels_per_point(),
            ctx.screen_rect().width(),
        );
        if (self.applied_dpi - target_ppp).abs() > f32::EPSILON {
            ctx.set_pixels_per_point(target_ppp);
            self.applied_dpi = target_ppp;
        }

        layout::render_workspace(ctx, &mut self.state);
    }
}
