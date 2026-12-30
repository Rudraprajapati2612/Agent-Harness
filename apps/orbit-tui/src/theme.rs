use ratatui::prelude::*;
macro_rules! palette {($($key:ident=$hex:literal),*)=>{$(pub const $key:Color=Color::from_u32($hex);)*}}
palette!(
    BG = 0x101114,
    CODE = 0x191B20,
    INLINE = 0xE5B890,
    KEYWORD = 0xC4A7E7,
    REF = 0x72A8B2,
    SURFACE = 0x17191D,
    SELECT = 0x25313B,
    BRAND = 0xFF8A4C,
    AMBER = 0xFFB783,
    DEEP = 0xD96532,
    SHADE = 0x8F3B1B,
    CYAN = 0x67D5E8,
    PATH = 0xA5D8FF,
    TEXT = 0xE4E4E7,
    SECOND = 0xB0B5BF,
    MUTED = 0x9198A5,
    BORDER = 0x30343B,
    OK = 0x63D995,
    WARN = 0xEBCB72,
    FAIL = 0xF07878,
    ADD = 0x86EFAC,
    DEL = 0xFCA5A5,
    ADD_BG = 0x14251B,
    DEL_BG = 0x2B1919
);
pub const ACTIVE: Color = BRAND;
pub const PROMPT: Color = BRAND;
pub type Row = Line<'static>;
pub fn s(v: impl Into<String>, c: Color) -> Span<'static> {
    Span::styled(v.into(), Style::default().fg(c))
}
pub fn line(t: impl Into<String>, c: Color) -> Row {
    Line::from(s(t, c))
}
pub fn rule(w: usize) -> Row {
    line("─".repeat(w), BORDER)
}
pub fn pair(mut left: Row, right: Row, w: usize) -> Row {
    if let Some(n) = w.checked_sub(left.width() + right.width()) {
        left.push_span(" ".repeat(n));
        left.spans.extend(right.spans)
    }
    left
}
pub fn fallback(buf: &mut Buffer, mono: bool) {
    fn map(c: Color, mono: bool) -> Color {
        if mono {
            return Color::Reset;
        }
        match c {
            BG | CODE | SURFACE | ADD_BG | DEL_BG => Color::Black,
            SELECT | BORDER | MUTED => Color::DarkGray,
            BRAND | DEEP | SHADE => Color::Yellow,
            AMBER | WARN => Color::LightYellow,
            CYAN | PATH => Color::Cyan,
            OK | ADD => Color::Green,
            FAIL | DEL => Color::LightRed,
            _ => Color::White,
        }
    }
    for c in &mut buf.content {
        if mono && matches!(c.bg, SELECT | WARN | BRAND) {
            c.modifier.insert(Modifier::REVERSED)
        }
        c.fg = map(c.fg, mono);
        c.bg = map(c.bg, mono);
        if !mono {
            let glyph = match c.symbol() {
                "◎" => "o",
                "◆" => "*",
                "❯" | "▸" => ">",
                "▾" => "v",
                "✓" => "+",
                "✗" => "x",
                "◦" | "·" => ".",
                "⠋" | "⠙" | "⠹" | "⠸" | "⠼" | "⠴" | "⠦" | "⠧" | "⠇" | "⠏" => {
                    "*"
                }
                _ => continue,
            };
            c.set_symbol(glyph);
        }
    }
}
