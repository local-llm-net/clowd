use iced::Color;

/// Color palette for the dark theme
#[derive(Debug, Clone, Copy)]
pub struct ColorPalette {
    pub bg_primary: Color,
    pub bg_secondary: Color,
    pub bg_tertiary: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub accent: Color,
    pub border: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub info: Color,
}

/// Dark theme color palette (matching original Slint theme)
pub const DARK_PALETTE: ColorPalette = ColorPalette {
    bg_primary: Color::from_rgb(0.059, 0.059, 0.059),     // #0f0f0f
    bg_secondary: Color::from_rgb(0.090, 0.090, 0.090),   // #171717
    bg_tertiary: Color::from_rgb(0.149, 0.149, 0.149),    // #262626
    text_primary: Color::from_rgb(0.980, 0.980, 0.980),   // #fafafa
    text_secondary: Color::from_rgb(0.631, 0.631, 0.667), // #a1a1aa
    accent: Color::from_rgb(0.231, 0.510, 0.965),         // #3b82f6
    border: Color::from_rgb(0.153, 0.153, 0.165),         // #27272a
    success: Color::from_rgb(0.133, 0.773, 0.369),        // #22c55e
    warning: Color::from_rgb(0.918, 0.702, 0.031),        // #eab308
    error: Color::from_rgb(0.937, 0.267, 0.267),          // #ef4444
    info: Color::from_rgb(0.4, 0.6, 0.9),                 // Blue tone for semantic search
};

/// Get the current theme palette
pub fn palette() -> &'static ColorPalette {
    &DARK_PALETTE
}
