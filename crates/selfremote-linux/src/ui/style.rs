//! The two palettes of the Self design, the same as in the programs for Windows.
use iced::font::{Family, Weight};
use iced::widget::{button, container, toggler};
use iced::{Background, Border, Color, Font};

const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub card: Color, pub control: Color, pub control_hover: Color, pub control_pressed: Color, pub control_border: Color, pub divider: Color,
    pub toggle_off: Color, pub neutral: Color, pub text: Color, pub text_dim: Color, pub on_accent: Color, pub accent: Color,
    pub accent_hover: Color, pub accent_pressed: Color, pub accent_text: Color, pub accent_soft: Color, pub wordmark: Color,
    pub online: Color, pub danger: Color, pub danger_soft: Color, pub danger_hover: Color, pub danger_border: Color,
}

pub const DARK: Palette = Palette {
    card: rgb(0x0D1117), control: rgb(0x1C2333), control_hover: rgb(0x252E42), control_pressed: rgb(0x2D384F), control_border: rgb(0x2F3944),
    divider: rgb(0x1A2129), toggle_off: rgb(0x3A4654), neutral: rgb(0x6B7D8B), text: rgb(0xEEF4F7), text_dim: rgb(0x8A9CAA),
    on_accent: rgb(0x05110D), accent: rgb(0x33A78C), accent_hover: rgb(0x43D3AD), accent_pressed: rgb(0x2A8E77), accent_text: rgb(0x43D3AD),
    accent_soft: rgb(0x122627), wordmark: rgb(0xBCD9E9), online: rgb(0x3FB950), danger: rgb(0xFF6F68), danger_soft: rgb(0x22141A),
    danger_hover: rgb(0x331A20), danger_border: rgb(0x5E2B30),
};

pub const LIGHT: Palette = Palette {
    card: rgb(0xFFFFFF), control: rgb(0xF1F4F8), control_hover: rgb(0xE6EBF2), control_pressed: rgb(0xD9E0EA), control_border: rgb(0xC2CBD6),
    divider: rgb(0xD6DDE6), toggle_off: rgb(0xB8C2CE), neutral: rgb(0x8A97A5), text: rgb(0x1A2230), text_dim: rgb(0x56616F),
    on_accent: rgb(0x05110D), accent: rgb(0x0A9D8C), accent_hover: rgb(0x12B09E), accent_pressed: rgb(0x088878), accent_text: rgb(0x08776A),
    accent_soft: rgb(0xE3F4F1), wordmark: rgb(0x4F7389), online: rgb(0x1A7F37), danger: rgb(0xCF2F26), danger_soft: rgb(0xFDEFEE),
    danger_hover: rgb(0xFADEDC), danger_border: rgb(0xEDB3AF),
};

pub const NORMAL: Font = Font { family: Family::Name("Exo 2"), ..Font::DEFAULT };
pub const SEMIBOLD: Font = Font { weight: Weight::Semibold, ..NORMAL };
pub const MONO: Font = Font { family: Family::Name("IBM Plex Mono"), ..Font::DEFAULT };
pub const MONO_MEDIUM: Font = Font { weight: Weight::Medium, ..MONO };
pub const WORDMARK: Font = Font { family: Family::Name("Self Wordmark"), weight: Weight::Bold, ..Font::DEFAULT };

pub fn fonts() -> [&'static [u8]; 5] {
    macro_rules! font { ($name:literal) => { include_bytes!(concat!("../../../../apps/windows/Admin/Resources/Fonts/", $name)).as_slice() } }
    [font!("Exo2-Regular.ttf"), font!("Exo2-SemiBold.ttf"), font!("IBMPlexMono-Regular.ttf"), font!("IBMPlexMono-Medium.ttf"),
        font!("SelfWordmark-Bold.ttf")]
}

#[derive(Clone, Copy, PartialEq)]
pub enum Look { Plain, Main, End, Frame, Link, Choice { is_chosen: bool } }

/// `has_focus`: reached with the Tab key.
pub fn button_style(p: Palette, look: Look, has_focus: bool, status: button::Status) -> button::Style {
    let is_over = matches!(status, button::Status::Hovered);
    let is_down = matches!(status, button::Status::Pressed);
    let none = Color::TRANSPARENT;
    let (back, line, text) = match look {
        Look::Plain => (if is_down { p.control_pressed } else { p.control }, if is_over { p.accent } else { p.control_border }, p.text),
        Look::Main => (if is_down { p.accent_pressed } else if is_over { p.accent_hover } else { p.accent }, none, p.on_accent),
        Look::End => (if is_down { p.danger_hover } else if is_over { p.danger_soft } else { none }, if is_over { p.danger } else { p.danger_border }, p.danger),
        Look::Frame => (if is_over || is_down { p.control_hover } else { none }, none, p.text_dim),
        Look::Link => (none, none, p.accent_text),
        Look::Choice { is_chosen: true } => (p.accent_soft, p.accent, p.accent_text),
        Look::Choice { .. } => (none, if is_over { p.accent } else { p.control_border }, p.text_dim),
    };
    let radius = if matches!(look, Look::Choice { .. }) { 8.0 } else { 6.0 };
    let border = if has_focus {
        Border { color: if look == Look::Main { p.text } else { p.accent }, width: 2.0, radius: radius.into() }
    } else {
        Border { color: line, width: 1.0, radius: radius.into() }
    };
    let fade = if matches!(status, button::Status::Disabled) { 0.45 } else { 1.0 };
    button::Style { background: Some(Background::Color(back.scale_alpha(fade))), text_color: text.scale_alpha(fade), border, ..Default::default() }
}

pub fn switch_style(p: Palette, status: toggler::Status) -> toggler::Style {
    let (toggler::Status::Active { is_toggled } | toggler::Status::Hovered { is_toggled } | toggler::Status::Disabled { is_toggled }) = status;
    toggler::Style {
        background: Background::Color(if is_toggled { p.accent } else { p.toggle_off }), background_border_width: 0.0, background_border_color: Color::TRANSPARENT,
        foreground: Background::Color(Color::WHITE), foreground_border_width: 0.0, foreground_border_color: Color::TRANSPARENT,
        text_color: None, border_radius: None, padding_ratio: 0.17,
    }
}

pub fn frame_style(p: Palette, is_live: bool) -> container::Style {
    container::Style {
        background: Some(p.card.into()), text_color: Some(p.text),
        border: Border { color: if is_live { p.accent } else { p.control_border }, width: 1.0, radius: 0.0.into() }, ..Default::default()
    }
}
