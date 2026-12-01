use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Vec2, Visuals,
};

#[derive(Clone, Copy)]
pub struct Palette {
    pub background: Color32,
    pub nav: Color32,
    pub surface: Color32,
    pub field: Color32,
    pub stroke: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub warning: Color32,
}

impl Palette {
    pub fn new(light: bool, dark_variant: u8, accent: [u8; 3]) -> Self {
        let c = Color32::from_rgb;
        let [r, g, b] = accent;
        let accent = c(r, g, b);
        if light {
            return Self {
                background: c(239, 244, 249),
                nav: c(253, 254, 255),
                surface: c(255, 255, 255),
                field: c(229, 236, 245),
                stroke: c(202, 214, 228),
                text: c(18, 30, 46),
                muted: c(75, 93, 115),
                accent,
                warning: c(143, 80, 0),
            };
        }
        let (bg, nav, surface, field) = match dark_variant {
            1 => (c(15, 17, 20), c(22, 24, 29), c(24, 27, 32), c(30, 33, 40)),
            2 => (Color32::BLACK, c(5, 6, 7), c(8, 10, 12), c(15, 18, 20)),
            _ => (c(15, 21, 31), c(17, 24, 36), c(18, 26, 38), c(16, 24, 42)),
        };
        Self {
            background: bg,
            nav,
            surface,
            field,
            stroke: if dark_variant == 2 {
                c(34, 40, 45)
            } else {
                c(36, 49, 68)
            },
            text: c(236, 243, 250),
            muted: c(148, 167, 191),
            accent,
            warning: c(255, 185, 69),
        }
    }

    pub fn mix(base: Color32, upper: Color32, amount: f32) -> Color32 {
        let lerp = |a: u8, b: u8| egui::lerp(f32::from(a)..=f32::from(b), amount).round() as u8;
        Color32::from_rgb(
            lerp(base.r(), upper.r()),
            lerp(base.g(), upper.g()),
            lerp(base.b(), upper.b()),
        )
    }

    pub fn accent_text(self) -> Color32 {
        if self.background.r() < 128 {
            self.accent
        } else {
            let [r, g, b, _] = self.accent.to_array();
            Color32::from_rgb(r / 2, g / 2, b / 2)
        }
    }
}

pub fn fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let folder = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
        .join("Fonts");
    let family = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
    if let Ok(bytes) = std::fs::read(folder.join("segoeui.ttf")) {
        fonts
            .font_data
            .insert("segoe".into(), egui::FontData::from_owned(bytes).into());
        family.insert(0, "segoe".into());
    }
    let mut heading = family.clone();
    if let Ok(bytes) = std::fs::read(folder.join("seguisb.ttf")) {
        fonts.font_data.insert(
            "segoe-semibold".into(),
            egui::FontData::from_owned(bytes).into(),
        );
        heading.insert(0, "segoe-semibold".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("heading".into()), heading);
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context, palette: Palette, light: bool) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(13.0, 8.0);
    style.spacing.interact_size.y = 35.0;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(24.0, FontFamily::Proportional),
    );
    let mut v = if light {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    v.override_text_color = Some(palette.text);
    v.panel_fill = palette.background;
    v.window_fill = palette.surface;
    v.window_stroke = Stroke::new(1.0_f32, palette.stroke);
    v.window_corner_radius = CornerRadius::same(16);
    v.extreme_bg_color = palette.field;
    v.selection.bg_fill = palette.accent.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0_f32, palette.accent_text());
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::same(7);
        widget.bg_stroke = Stroke::new(1.0_f32, palette.stroke);
        widget.fg_stroke = Stroke::new(1.0_f32, palette.text);
        widget.bg_fill = palette.field;
        widget.weak_bg_fill = palette.field;
    }
    v.widgets.hovered.weak_bg_fill = palette.stroke;
    v.widgets.active.weak_bg_fill = palette.stroke;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, palette.accent_text());
    v.hyperlink_color = palette.accent_text();
    v.warn_fg_color = palette.warning;
    style.visuals = v;
    ctx.set_style(style);
}

pub fn native(frame: &eframe::Frame, light: bool, backdrop: bool) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = frame.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return false;
    };
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attribute: u32, value: *const u32, size: u32) -> i32;
        fn DwmExtendFrameIntoClientArea(hwnd: isize, margins: *const [i32; 4]) -> i32;
    }
    let hwnd = handle.hwnd.get();
    let dark = u32::from(!light);
    let kind = if backdrop { 2 } else { 1 };
    let rounded = 2_u32;
    let margins = [if backdrop { -1 } else { 0 }; 4];
    unsafe {
        DwmSetWindowAttribute(hwnd, 20, &dark, 4);
        DwmSetWindowAttribute(hwnd, 33, &rounded, 4);
        let result = DwmSetWindowAttribute(hwnd, 38, &kind, 4);
        if result >= 0 {
            DwmExtendFrameIntoClientArea(hwnd, &margins);
        }
        result >= 0
    }
}
