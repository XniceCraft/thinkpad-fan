use gpui_kit::{Global, Hsla};

mod palette {
    use gpui_kit::{Hsla, hsla};

    pub fn white() -> Hsla {
        hsla(0.0, 0.0, 1.0, 1.0)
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

    pub fn zinc_700() -> Hsla {
        hsla(240.0 / 360.0, 0.05, 0.26, 1.0)
    }

    pub fn zinc_900() -> Hsla {
        hsla(240.0 / 360.0, 0.06, 0.10, 1.0)
    }

    pub fn amber_700() -> Hsla {
        hsla(26.0 / 360.0, 0.90, 0.37, 1.0)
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
    pub bar: Hsla,
    pub bar_muted: Hsla,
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
        selected: palette::zinc_900(),
        selected_foreground: palette::white(),
        accent: palette::amber_700(),
        bar: palette::zinc_700(),
        bar_muted: palette::zinc_200(),
        ring: palette::zinc_400(),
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
    pub bar: Hsla,
    pub bar_muted: Hsla,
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
            bar: semantic.bar,
            bar_muted: semantic.bar_muted,
        }
    }
}

impl Global for AppTokens {}

const SCALE: f32 = 0.773;

fn scaled(value: f32) -> f32 {
    value * SCALE
}

pub mod space {
    use gpui_kit::{Pixels, px};

    use super::scaled;

    pub fn none() -> Pixels {
        px(0.0)
    }

    pub fn xxs() -> Pixels {
        px(scaled(2.0))
    }

    pub fn xs() -> Pixels {
        px(scaled(4.0))
    }

    pub fn sm() -> Pixels {
        px(scaled(6.0))
    }

    pub fn md() -> Pixels {
        px(scaled(8.0))
    }

    pub fn lg() -> Pixels {
        px(scaled(12.0))
    }

    pub fn xl() -> Pixels {
        px(scaled(16.0))
    }

    pub fn xxl() -> Pixels {
        px(scaled(20.0))
    }
}

pub mod radius {
    use gpui_kit::{Pixels, px};

    use super::scaled;

    pub fn sm() -> Pixels {
        px(scaled(6.0))
    }

    pub fn md() -> Pixels {
        px(scaled(8.0))
    }

    pub fn lg() -> Pixels {
        px(scaled(12.0))
    }

    pub fn card() -> Pixels {
        px(scaled(14.0))
    }

    pub fn full() -> Pixels {
        px(scaled(999.0))
    }
}

pub mod font_size {
    use gpui_kit::{Rems, rems};

    use super::scaled;

    pub fn xs() -> Rems {
        rems(scaled(0.6875))
    }

    pub fn sm() -> Rems {
        rems(scaled(0.75))
    }

    pub fn md() -> Rems {
        rems(scaled(0.8125))
    }

    pub fn lg() -> Rems {
        rems(scaled(0.9375))
    }

    pub fn xl() -> Rems {
        rems(scaled(1.125))
    }

    pub fn xxl() -> Rems {
        rems(scaled(1.5))
    }

    pub fn display() -> Rems {
        rems(scaled(4.0))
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

    use super::scaled;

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
        size(px(296.0), px(368.0))
    }

    pub fn window_min_size() -> Size<Pixels> {
        size(px(280.0), px(340.0))
    }

    pub fn title_bar() -> Pixels {
        px(scaled(44.0))
    }

    pub fn icon_button() -> Pixels {
        px(scaled(28.0))
    }

    pub fn badge_height() -> Pixels {
        px(scaled(22.0))
    }

    pub fn hairline() -> Pixels {
        px(1.0)
    }

    pub fn left_column() -> Pixels {
        px(scaled(380.0))
    }

    pub fn segmented() -> Pixels {
        px(scaled(34.0))
    }

    pub fn control_small() -> Pixels {
        px(scaled(30.0))
    }

    pub fn control() -> Pixels {
        px(scaled(40.0))
    }

    pub fn manual_input_width() -> Pixels {
        px(scaled(72.0))
    }

    pub fn mode_button() -> Pixels {
        px(scaled(60.0))
    }

    pub fn fan_level_column() -> Pixels {
        px(scaled(186.0))
    }

    pub fn level_bar_width() -> Pixels {
        px(scaled(14.0))
    }

    pub fn level_bar_height() -> Pixels {
        px(scaled(5.0))
    }

    pub fn log_row() -> Pixels {
        px(scaled(30.0))
    }

    pub fn log_time_column() -> Pixels {
        px(scaled(62.0))
    }

    pub fn table_row() -> Pixels {
        px(scaled(38.0))
    }

    pub fn sensor_index_column() -> Pixels {
        px(scaled(36.0))
    }

    pub fn sensor_temp_column() -> Pixels {
        px(scaled(52.0))
    }
}
