use gpui_kit::{Global, Hsla};

mod palette {
    use gpui_kit::{Hsla, hsla};

    pub fn white() -> Hsla {
        hsla(0.0, 0.0, 1.0, 1.0)
    }

    pub fn zinc_50() -> Hsla {
        hsla(0.0, 0.0, 0.98, 1.0)
    }

    pub fn zinc_100() -> Hsla {
        hsla(240.0 / 360.0, 0.05, 0.96, 1.0)
    }

    pub fn zinc_200() -> Hsla {
        hsla(240.0 / 360.0, 0.06, 0.90, 1.0)
    }

    pub fn zinc_400() -> Hsla {
        hsla(240.0 / 360.0, 0.05, 0.65, 1.0)
    }

    pub fn zinc_500() -> Hsla {
        hsla(240.0 / 360.0, 0.04, 0.46, 1.0)
    }

    pub fn zinc_600() -> Hsla {
        hsla(240.0 / 360.0, 0.05, 0.34, 1.0)
    }

    pub fn zinc_800() -> Hsla {
        hsla(240.0 / 360.0, 0.04, 0.16, 1.0)
    }

    pub fn zinc_900() -> Hsla {
        hsla(240.0 / 360.0, 0.06, 0.10, 1.0)
    }

    pub fn zinc_950() -> Hsla {
        hsla(240.0 / 360.0, 0.10, 0.04, 1.0)
    }

    pub fn blue_600() -> Hsla {
        hsla(221.0 / 360.0, 0.83, 0.53, 1.0)
    }
}

pub struct Semantic {
    pub page: Hsla,
    pub surface: Hsla,
    pub foreground: Hsla,
    pub muted_foreground: Hsla,
    pub border: Hsla,
    pub divider: Hsla,
    pub track: Hsla,
    pub track_hover: Hsla,
    pub selected: Hsla,
    pub selected_foreground: Hsla,
    pub accent: Hsla,
    pub accent_subtle: Hsla,
    pub ring: Hsla,
}

pub fn light() -> Semantic {
    Semantic {
        page: palette::zinc_100(),
        surface: palette::white(),
        foreground: palette::zinc_900(),
        muted_foreground: palette::zinc_500(),
        border: palette::zinc_200(),
        divider: palette::zinc_100(),
        track: palette::zinc_100(),
        track_hover: palette::zinc_200(),
        selected: palette::blue_600(),
        selected_foreground: palette::white(),
        accent: palette::blue_600(),
        accent_subtle: palette::blue_600().opacity(0.1),
        ring: palette::zinc_400(),
    }
}

pub fn dark() -> Semantic {
    Semantic {
        page: palette::zinc_950(),
        surface: palette::zinc_900(),
        foreground: palette::zinc_50(),
        muted_foreground: palette::zinc_400(),
        border: palette::zinc_800(),
        divider: palette::zinc_800(),
        track: palette::zinc_900(),
        track_hover: palette::zinc_800(),
        selected: palette::blue_600(),
        selected_foreground: palette::white(),
        accent: palette::blue_600(),
        accent_subtle: palette::blue_600().opacity(0.1),
        ring: palette::zinc_600(),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AppTokens {
    pub page: Hsla,
    pub surface: Hsla,
    pub foreground: Hsla,
    pub muted_foreground: Hsla,
    pub border: Hsla,
    pub divider: Hsla,
    pub track: Hsla,
    pub track_hover: Hsla,
    pub selected: Hsla,
    pub selected_foreground: Hsla,
    pub accent: Hsla,
    pub accent_subtle: Hsla,
}

impl AppTokens {
    pub fn new(semantic: &Semantic) -> Self {
        Self {
            page: semantic.page,
            surface: semantic.surface,
            foreground: semantic.foreground,
            muted_foreground: semantic.muted_foreground,
            border: semantic.border,
            divider: semantic.divider,
            track: semantic.track,
            track_hover: semantic.track_hover,
            selected: semantic.selected,
            selected_foreground: semantic.selected_foreground,
            accent: semantic.accent,
            accent_subtle: semantic.accent_subtle,
        }
    }
}

impl Global for AppTokens {}

pub mod space {
    use gpui_kit::{Pixels, px};

    pub fn none() -> Pixels {
        px(0.0)
    }

    pub fn xxs() -> Pixels {
        px(2.0)
    }

    pub fn xs() -> Pixels {
        px(3.0)
    }

    pub fn sm() -> Pixels {
        px(4.0)
    }

    pub fn md() -> Pixels {
        px(6.0)
    }

    pub fn lg() -> Pixels {
        px(8.0)
    }

    pub fn xl() -> Pixels {
        px(12.0)
    }

    pub fn xxl() -> Pixels {
        px(16.0)
    }
}

pub mod radius {
    use gpui_kit::{Pixels, px};

    pub fn sm() -> Pixels {
        px(4.0)
    }

    pub fn md() -> Pixels {
        px(6.0)
    }

    pub fn lg() -> Pixels {
        px(8.0)
    }

    pub fn card() -> Pixels {
        px(10.0)
    }
}

pub mod font_size {
    use gpui_kit::{Rems, rems};

    pub fn xs() -> Rems {
        rems(0.6875)
    }

    pub fn sm() -> Rems {
        rems(0.75)
    }

    pub fn md() -> Rems {
        rems(0.875)
    }

    pub fn lg() -> Rems {
        rems(1.0)
    }

    pub fn xl() -> Rems {
        rems(1.125)
    }

    pub fn xxl() -> Rems {
        rems(1.5)
    }

    pub fn display() -> Rems {
        rems(3.0)
    }
}

pub mod font_weight {
    use gpui_kit::FontWeight;

    pub fn normal() -> FontWeight {
        FontWeight::NORMAL
    }

    pub fn medium() -> FontWeight {
        FontWeight::MEDIUM
    }

    pub fn semibold() -> FontWeight {
        FontWeight::SEMIBOLD
    }

    pub fn bold() -> FontWeight {
        FontWeight::BOLD
    }
}

pub mod size {
    use gpui_kit::{Bounds, Pixels, Size, point, px, size};

    pub fn window_bounds() -> Bounds<Pixels> {
        Bounds {
            origin: point(px(180.0), px(120.0)),
            size: window_size(),
        }
    }

    pub fn window_size() -> Size<Pixels> {
        size(px(680.0), px(430.0))
    }

    pub fn compact_size() -> Size<Pixels> {
        size(px(296.0), px(404.0))
    }

    pub fn window_min_size() -> Size<Pixels> {
        size(px(280.0), px(340.0))
    }

    pub fn title_bar() -> Pixels {
        px(40.0)
    }

    pub fn icon_button() -> Pixels {
        px(24.0)
    }

    pub fn hairline() -> Pixels {
        px(1.0)
    }

    pub fn left_column() -> Pixels {
        px(288.0)
    }

    pub fn segmented() -> Pixels {
        px(28.0)
    }

    pub fn control_small() -> Pixels {
        px(24.0)
    }

    pub fn control() -> Pixels {
        px(32.0)
    }

    pub fn stepper_value() -> Pixels {
        px(28.0)
    }

    pub fn log_row() -> Pixels {
        px(26.0)
    }

    pub fn log_time_column() -> Pixels {
        px(48.0)
    }

    pub fn table_row() -> Pixels {
        px(28.0)
    }

    pub fn sensor_index_column() -> Pixels {
        px(28.0)
    }

    pub fn sensor_temp_column() -> Pixels {
        px(44.0)
    }

    pub fn settings_dialog_width() -> Pixels {
        px(520.0)
    }

    pub fn eq_band_min_width() -> Pixels {
        px(32.0)
    }

    pub fn eq_slider_height() -> Pixels {
        px(100.0)
    }
}
