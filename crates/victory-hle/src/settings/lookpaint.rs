// SPDX-License-Identifier: GPL-3.0-or-later
// SophieTheDoe/larp-menu-look, from Larpcity 1a56107 and 151bcaf.
//! larp-look — the Larpcity/larp F10 settings menu's painted look, as a
//! fork-agnostic module. Drop this file into a fork's `larp-hle` crate
//! (e.g. `crates/larp-hle/src/settings/lookpaint.rs`, `mod lookpaint;` in
//! `settings.rs` or `lib.rs`), give it a [`View`] built from the fork's own
//! menu state, and call [`show`] — the picture is painted with GDI and
//! copied through the existing opaque overlay by `victory_gpu::overlay::show_painted_menu`.
//!
//! Adapted from larpcity/larp `crates/larp-hle/src/settings/look.rs`
//! (GPL-3.0-or-later), keeping only what the painter needs: the `View`
//! snapshot, the GDI `Canvas`, and `paint`. Everything that reads the
//! title's settings, the menu's items, extra start options, sharing,
//! console picking, i18n and mouse state stays on the fork's side — the
//! fork fills a `View` and this file draws it. Forks may reorder rows,
//! rename tabs or add their own rows freely: a `View` is just data.
//!
//! OceanDrive keeps the classic F10 panel as a fallback and uses its existing opaque copy path.
//!
//! `View` fields the fork supplies:
//! - `chinese`: CJK text is being shown (font fallback + no uppercasing).
//! - `title`, `tabs`, `tab`: the menu's name, its tab labels, the shown one.
//! - `lines`: the shown tab's rows — `Line::Heading` section titles and
//!   `Line::Row` entries (label, current value, all values for "n / m",
//!   a switch or a choice control, dim = unavailable, pending = restart).
//! - `picked`: index into `lines` of the cursor's row.
//! - `help_title`/`help_text`: the right pane for the picked row.
//! - `options`: `(label, current)` pairs listed under the help (may be empty).
//! - `choosing`: while picking from `options`, which one the cursor is on.
//! - `notes`: warning/help lines; a `\t` splits a pink warning from plain text.
//! - `foot_note`: a note at the foot (e.g. "takes effect at next start").
//! - `pad`: last input was a gamepad (button prompts vs key names).
//! - `ask_reset`: show the "reset the tab?" overlay instead of the menu.
//! - `see`: background see-through, 0 (solid) to 100 (invisible).
//! - `text`: text scale (1.0 = the 1920x1080 reference's size).
//! - `words`: the look's own labels (see [`Words`]).

use std::collections::HashMap;
use std::ffi::c_void;

// ------------------------------------------------------------- the view

/// A row of a tab: a section heading or one setting.
#[derive(Clone, Debug)]
pub enum Line {
    Heading(String),
    Row {
        label: String,
        /// The value shown at the row's right.
        value: String,
        /// Every value the row can take, in order — the "n / m" count and
        /// the value list under the help read it.
        values: Vec<String>,
        control: Control,
        /// Drawn dimmed (unavailable / fixed by the environment).
        dim: bool,
        /// A pink dot marks it: the change waits for a restart.
        pending: bool,
    },
}

/// A row's control at the right of the list.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Control {
    /// Off or on, as a switch.
    Switch(bool),
    /// One of a list: the value, its place ("2 / 5") and both arrows.
    Choice,
}

/// The look's own words, all supplied by the fork (localized or not).
#[derive(Clone, Debug)]
pub struct Words {
    /// The heading over the `options` list (e.g. "OPTIONS").
    pub options: String,
    /// The five foot buttons, right to left: `(word, key)`.
    /// Keys: 'Y' reset all, 'X' reset, 'T' switch tab, 'A' select, 'B' back.
    pub buttons: [(String, char); 5],
    /// The reset-confirmation overlay's words.
    pub reset_title: String,
    pub reset_text: String,
    pub yes: String,
    pub no: String,
    /// The switch control's on/off words.
    pub on: String,
    pub off: String,
}

/// What the picture shows — a snapshot, so the painter (at the present)
/// needs nothing of the menu's state. See the module docs for each field.
#[derive(Clone, Debug)]
pub struct View {
    pub chinese: bool,
    pub title: String,
    pub tabs: Vec<String>,
    pub tab: usize,
    pub lines: Vec<Line>,
    pub picked: usize,
    pub help_title: String,
    pub help_text: String,
    pub options: Vec<(String, bool)>,
    /// The option the cursor is on while a value is chosen from the list.
    pub choosing: Option<usize>,
    pub notes: Vec<String>,
    pub foot_note: Option<String>,
    pub pad: bool,
    pub ask_reset: bool,
    pub see: u8,
    pub text: f32,
    pub words: Words,
}

/// A [`View`] for forks that want the defaults: English words, no
/// transparency tricks beyond `see`, keyboard prompts.
impl View {
    /// English [`Words`] with the reference's foot buttons.
    pub fn english_words() -> Words {
        Words {
            options: "OPTIONS".into(),
            buttons: [
                ("RESET ALL".into(), 'Y'),
                ("RESET".into(), 'X'),
                ("TAB".into(), 'T'),
                ("SELECT".into(), 'A'),
                ("BACK".into(), 'B'),
            ],
            reset_title: "RESET?".into(),
            reset_text: "Every option of this tab goes back to its default.".into(),
            yes: "YES".into(),
            no: "NO".into(),
            on: "ON".into(),
            off: "OFF".into(),
        }
    }
}

/// Shows `view` in the new look from the next present on.
/// False if it cannot be painted (the caller can show its classic panel).
pub(super) fn show(view: &View, fallback: victory_gpu::overlay::Panel) {
    let v = view.clone();
    victory_gpu::overlay::show_painted_menu(fallback, move |w, h| paint(&v, w, h));
}

// ------------------------------------------------------------- theming
//
// Every colour the painter uses lives on [`Theme`]; [`theme`] is the
// active one. `THEMES` ships three presets — `plum` (this look's
// original palette), `graphite` and `midnight` (from
// SophieTheDoe/larp-menu-look) — as templates: keep the ones the fork
// likes, trim to one literal for a single-theme fork (the menu's Theme
// row disappears on its own), or write new literals.

type Rgb = (u8, u8, u8);

/// Every colour the painter uses. Fields are named for what they draw.
#[derive(Clone, Debug)]
pub struct Theme {
    /// The theme's key in `menu_look.ini` and its name in the picker.
    pub name: &'static str,
    /// The full-screen gradient's corners: top-left, top-right,
    /// bottom-left, bottom-right.
    pub background: [Rgb; 4],
    /// The accent: the help rule, the pending dot, notes' warning, the
    /// foot note, the on switch's track, the options cursor's bar, the
    /// reset overlay's gradient start.
    pub accent: Rgb,
    /// The picked row's gradient, left to right.
    pub selection: [Rgb; 2],
    /// The options list's current value.
    pub current: Rgb,
    /// Text and marks drawn on the selection/accent: picked row's
    /// letters, the key boxes' letters.
    pub on_selection: Rgb,
    /// Ordinary text and marks: titles, rows, help, buttons, the
    /// separators and boxes drawn translucent.
    pub text: Rgb,
    /// Dimmed rows and the quieter parts of the counter.
    pub text_dim: Rgb,
    /// The choice arrows ("<" ">") of rows that are not picked or dim.
    pub arrow: Rgb,
    /// The list's scroll bar thumb.
    pub scrollbar: Rgb,
    /// The tab strip's idle blocks (drawn translucent).
    pub tab: Rgb,
    /// The idle tabs' letters.
    pub tab_text: Rgb,
    /// The shown tab's block.
    pub tab_active: Rgb,
    /// The shown tab's letters (usually [`Self::on_selection`]).
    pub tab_active_text: Rgb,
    /// The active tab's underline and the picked row's left bar.
    pub alert: Rgb,
    /// The switch's track when off, unpicked and picked.
    pub switch_off: Rgb,
    pub switch_off_picked: Rgb,
    /// The switch's knob.
    pub knob: Rgb,
    /// The "reset the tab?" overlay's ground (its line fades accent → it).
    pub reset_background: Rgb,
}

/// The shipped presets, in picker order. `plum` is the original OceanDrive
/// look and the default (index 0).
pub const THEMES: &[Theme] = &[
    Theme {
        name: "plum",
        background: [(33, 27, 42), (50, 39, 61), (17, 16, 22), (33, 27, 42)],
        accent: (255, 82, 142),
        selection: [(248, 237, 244), (191, 176, 194)],
        current: (248, 237, 244),
        on_selection: (17, 16, 22),
        text: (248, 237, 244),
        text_dim: (191, 176, 194),
        arrow: (248, 237, 244),
        scrollbar: (200, 41, 66),
        tab: (248, 237, 244),
        tab_text: (248, 237, 244),
        tab_active: (248, 237, 244),
        tab_active_text: (17, 16, 22),
        alert: (200, 41, 66),
        switch_off: (0x8F, 0x7B, 0x96),
        switch_off_picked: (0xB9, 0xA6, 0xBE),
        knob: (248, 237, 244),
        reset_background: (0x72, 0x3A, 0x60),
    },
    Theme {
        name: "graphite",
        background: [
            (0x26, 0x28, 0x2E),
            (0x33, 0x36, 0x3E),
            (0x1C, 0x1E, 0x23),
            (0x29, 0x2B, 0x32),
        ],
        accent: (0xF4, 0x5D, 0x8C),
        selection: [(0xF0, 0xF2, 0xF6), (0xC8, 0xCD, 0xD8)],
        current: (0xF0, 0xF2, 0xF6),
        on_selection: (0x1A, 0x1C, 0x22),
        text: (0xFF, 0xFF, 0xFF),
        text_dim: (0x9A, 0xA1, 0xAD),
        arrow: (0xF4, 0x5D, 0x8C),
        scrollbar: (0xE8, 0xEA, 0xF0),
        tab: (0xE8, 0xEA, 0xF0),
        tab_text: (0xFF, 0xFF, 0xFF),
        tab_active: (0xF4, 0x5D, 0x8C),
        tab_active_text: (0x22, 0x10, 0x16),
        alert: (0xE0, 0x4B, 0x55),
        switch_off: (0x5A, 0x60, 0x6C),
        switch_off_picked: (0x8A, 0x90, 0x9C),
        knob: (0xF5, 0xF7, 0xFA),
        reset_background: (0x12, 0x14, 0x18),
    },
    Theme {
        name: "midnight",
        background: [
            (0x0E, 0x14, 0x2A),
            (0x1C, 0x2A, 0x52),
            (0x0A, 0x10, 0x20),
            (0x14, 0x20, 0x40),
        ],
        accent: (0x5E, 0xC8, 0xFF),
        selection: [(0xDC, 0xE9, 0xF5), (0xA9, 0xC4, 0xDE)],
        current: (0xDC, 0xE9, 0xF5),
        on_selection: (0x0B, 0x18, 0x2E),
        text: (0xFF, 0xFF, 0xFF),
        text_dim: (0x8F, 0xA3, 0xBC),
        arrow: (0x5E, 0xC8, 0xFF),
        scrollbar: (0xC9, 0xD6, 0xE8),
        tab: (0xC9, 0xD6, 0xE8),
        tab_text: (0xFF, 0xFF, 0xFF),
        tab_active: (0x5E, 0xC8, 0xFF),
        tab_active_text: (0x0B, 0x18, 0x2E),
        alert: (0xFF, 0x6B, 0x7A),
        switch_off: (0x3A, 0x4A, 0x66),
        switch_off_picked: (0x6A, 0x80, 0xA0),
        knob: (0xEA, 0xF2, 0xFA),
        reset_background: (0x08, 0x0C, 0x18),
    },
];

/// The active theme's index (`u8::MAX` until read/changed).
static CURRENT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(u8::MAX);

/// Whether the painted look is selected (the "Menu style" row flips it;
/// `menu_look.ini`'s `menu_look` persists it). Default: painted.
static PAINTED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(u8::MAX);

/// The active theme (index 0 until [`set_theme`] or the ini picks one).
pub fn theme() -> &'static Theme {
    use std::sync::atomic::Ordering;
    let i = CURRENT.load(Ordering::Relaxed);
    &THEMES[usize::from(if i == u8::MAX { 0 } else { i }).min(THEMES.len() - 1)]
}

/// The active theme's name (for a "Theme" row's value).
pub fn theme_name() -> &'static str {
    theme().name
}

/// Every theme's name, in picker order.
pub fn theme_names() -> Vec<String> {
    THEMES.iter().map(|t| t.name.to_owned()).collect()
}

/// The active theme's place in [`theme_names`]' order — a picker row's `at`.
pub fn theme_index() -> usize {
    let i = CURRENT.load(std::sync::atomic::Ordering::Relaxed);
    usize::from(if i == u8::MAX { 0 } else { i }).min(THEMES.len() - 1)
}

/// Selects the theme by name (case-insensitive); false if no theme has it.
pub fn set_theme(name: &str) -> bool {
    use std::sync::atomic::Ordering;
    if let Some(i) = THEMES
        .iter()
        .position(|t| t.name.eq_ignore_ascii_case(name.trim()))
    {
        CURRENT.store(i as u8, Ordering::Relaxed);
        true
    } else {
        false
    }
}

/// Steps the theme `back` one place (wrapping) or, for `reset`, back to
/// the first; its name.
pub fn step_theme(back: bool, reset: bool) -> &'static str {
    use std::sync::atomic::Ordering;
    let i = CURRENT.load(Ordering::Relaxed);
    let i = usize::from(if i == u8::MAX { 0 } else { i }).min(THEMES.len() - 1);
    let next = if reset {
        0
    } else if back {
        (i + THEMES.len() - 1) % THEMES.len()
    } else {
        (i + 1) % THEMES.len()
    };
    CURRENT.store(next as u8, Ordering::Relaxed);
    THEMES[next].name
}

/// Whether the painted look is selected.
pub fn painted() -> bool {
    use std::sync::atomic::Ordering;
    PAINTED.load(Ordering::Relaxed) != 0
}

/// The "Background transparency" row's values, in order: opaque (the
/// shipped look), half see-through, and the game fully showing through.
pub const SEE_NAMES: [&str; 3] = ["Default", "50%", "Clear"];

/// Each value's `View.see` percent.
const SEE_PERCENTS: [u8; 3] = [0, 50, 100];

/// The row's place, 0 until read/changed.
static SEE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(u8::MAX);

/// The background see-through percent for the `View` (0 = solid).
pub fn see_percent() -> u8 {
    use std::sync::atomic::Ordering;
    let i = SEE.load(Ordering::Relaxed);
    SEE_PERCENTS[usize::from(if i == u8::MAX { 0 } else { i }).min(SEE_NAMES.len() - 1)]
}

/// The row's current value name.
pub fn see_name() -> &'static str {
    SEE_NAMES[see_index()]
}

/// The row's place in [`SEE_NAMES`]' order.
pub fn see_index() -> usize {
    use std::sync::atomic::Ordering;
    let i = SEE.load(Ordering::Relaxed);
    usize::from(if i == u8::MAX { 0 } else { i }).min(SEE_NAMES.len() - 1)
}

/// Selects the row's value by name (case-insensitive); false if none has it.
pub fn set_see(name: &str) -> bool {
    use std::sync::atomic::Ordering;
    if let Some(i) = SEE_NAMES
        .iter()
        .position(|n| n.eq_ignore_ascii_case(name.trim()))
    {
        SEE.store(i as u8, Ordering::Relaxed);
        return true;
    }
    // The ini may hold the bare percent instead of the label.
    if let Ok(p) = name.trim().parse::<u8>() {
        if let Some(i) = SEE_PERCENTS.iter().position(|&v| v == p) {
            SEE.store(i as u8, Ordering::Relaxed);
            return true;
        }
    }
    false
}

/// Steps the row `back` one place (wrapping) or, for `reset`, back to
/// "Default"; its name.
pub fn step_see(back: bool, reset: bool) -> &'static str {
    use std::sync::atomic::Ordering;
    let i = see_index();
    let next = if reset {
        0
    } else if back {
        (i + SEE_NAMES.len() - 1) % SEE_NAMES.len()
    } else {
        (i + 1) % SEE_NAMES.len()
    };
    SEE.store(next as u8, Ordering::Relaxed);
    SEE_NAMES[next]
}

/// Selects the look: `true` = painted menu, `false` = the classic panel.
pub fn set_painted(on: bool) {
    use std::sync::atomic::Ordering;
    PAINTED.store(u8::from(on), Ordering::Relaxed);
}

const TITLE_FACE: &str = "Bahnschrift SemiBold Condensed";
const HEAD_FACE: &str = "Bahnschrift SemiBold Condensed";
const BODY_FACE: &str = "Verdana";
const CHINESE_FACE: &str = "Microsoft YaHei UI";

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

#[repr(C)]
struct GdiSize {
    cx: i32,
    cy: i32,
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateDIBSection(
        hdc: *mut c_void,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, object: *mut c_void) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> *mut c_void;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn TextOutW(hdc: *mut c_void, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    fn GetTextExtentPoint32W(
        hdc: *mut c_void,
        text: *const u16,
        count: i32,
        size: *mut GdiSize,
    ) -> i32;
    fn GdiFlush() -> i32;
}

const TRANSPARENT: i32 = 1;
const ANTIALIASED_QUALITY: u32 = 4;
const DEFAULT_CHARSET: u32 = 1;

type Font = (&'static str, u32, i32);

/// A DIB section to paint on: shapes into its pixels, text with GDI as it
/// comes (GDI leaves the alpha byte of the pixels it touched at 0, which
/// [`Canvas::finish`] makes solid).
struct Canvas {
    dc: *mut c_void,
    bitmap: *mut c_void,
    old: *mut c_void,
    bits: *mut u8,
    w: i32,
    h: i32,
    fonts: HashMap<Font, *mut c_void>,
    chinese: bool,
}

impl Canvas {
    fn new(w: u32, h: u32, chinese: bool) -> Option<Canvas> {
        let info = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width: w as i32,
                height: -(h as i32),
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                x_pels_per_meter: 0,
                y_pels_per_meter: 0,
                clr_used: 0,
                clr_important: 0,
            },
            colors: [0],
        };
        // SAFETY: a DC and a DIB section of our own, released in `drop`.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            SetBkMode(dc, TRANSPARENT);
            Some(Canvas {
                dc,
                bitmap,
                old,
                bits: bits.cast(),
                w: w as i32,
                h: h as i32,
                fonts: HashMap::new(),
                chinese,
            })
        }
    }

    fn px(&mut self) -> &mut [u8] {
        // SAFETY: the DIB section's pixels, 4 bytes each, ours while the canvas lives; GDI's
        // drawing so far is finished first.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize)
        }
    }

    fn font(&mut self, (face, px, weight): Font) -> *mut c_void {
        let face = if self.chinese { CHINESE_FACE } else { face };
        *self.fonts.entry((face, px, weight)).or_insert_with(|| {
            let name: Vec<u16> = face.encode_utf16().chain([0]).collect();
            // SAFETY: a font of our own, deleted in `drop`.
            unsafe {
                CreateFontW(
                    -(px as i32),
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    0,
                    0,
                    ANTIALIASED_QUALITY,
                    0,
                    name.as_ptr(),
                )
            }
        })
    }

    fn width(&mut self, text: &str, font: Font) -> f32 {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = GdiSize { cx: 0, cy: 0 };
        // SAFETY: our DC and font; the text and size are ours.
        unsafe {
            SelectObject(self.dc, f);
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut size);
        }
        size.cx as f32
    }

    /// Text at `x` with its middle at `mid`.
    fn text(&mut self, x: f32, mid: f32, text: &str, font: Font, (r, g, b): Rgb) {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let top = mid - font.1 as f32 * if font.0 == BODY_FACE { 0.70 } else { 0.62 };
        // SAFETY: our DC and font; the text is ours.
        unsafe {
            SelectObject(self.dc, f);
            SetTextColor(
                self.dc,
                u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16,
            );
            TextOutW(
                self.dc,
                x.round() as i32,
                top.round() as i32,
                wide.as_ptr(),
                wide.len() as i32,
            );
        }
    }

    fn text_right(&mut self, right: f32, mid: f32, text: &str, font: Font, rgb: Rgb) {
        let w = self.width(text, font);
        self.text(right - w, mid, text, font, rgb);
    }

    /// `text` cut with "…" to fit `room`.
    fn fitted(&mut self, text: &str, font: Font, room: f32) -> String {
        if self.width(text, font) <= room {
            return text.to_owned();
        }
        let chars: Vec<char> = text.chars().collect();
        for n in (0..chars.len()).rev() {
            let cut = chars[..n].iter().collect::<String>().trim_end().to_owned() + "…";
            if self.width(&cut, font) <= room {
                return cut;
            }
        }
        String::new()
    }

    /// `text` broken into lines no wider than `room`.
    fn wrap(&mut self, text: &str, font: Font, room: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        let cjk = text.chars().any(|c| char_width(c) > 1);
        let pieces: Vec<String> = if cjk {
            text.chars().map(String::from).collect()
        } else {
            text.split_whitespace().map(|w| format!("{w} ")).collect()
        };
        for p in pieces {
            let next = format!("{line}{p}");
            if !line.is_empty() && self.width(next.trim_end(), font) > room {
                lines.push(line.trim_end().to_owned());
                line = p;
            } else {
                line = next;
            }
        }
        if !line.trim().is_empty() {
            lines.push(line.trim_end().to_owned());
        }
        lines
    }

    /// `rgb` over pixel `(x, y)` by `a`; `solid`: the pixel becomes as solid as that much of it.
    fn put(px: &mut [u8], w: i32, h: i32, x: i32, y: i32, (r, g, b): Rgb, a: f32, solid: bool) {
        if x < 0 || y < 0 || x >= w || y >= h || a <= 0.0 {
            return;
        }
        let a = a.min(1.0);
        let i = (y * w + x) as usize * 4;
        let p = &mut px[i..i + 4];
        p[0] = mix(p[0], b, a);
        p[1] = mix(p[1], g, a);
        p[2] = mix(p[2], r, a);
        if solid {
            let old = if p[3] == 0 { 255.0 } else { f32::from(p[3]) };
            p[3] = (old + (255.0 - old) * a).round().clamp(1.0, 255.0) as u8;
        }
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: Rgb, a: f32, solid: bool) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            let cy = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
                let cx = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
                Self::put(px, w, h, x, y, rgb, a * cx * cy, solid);
            }
        }
    }

    fn gradient(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, left: Rgb, right: Rgb) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        let span = (x1 - x0).max(1.0);
        for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
            let t = ((x as f32 + 0.5 - x0) / span).clamp(0.0, 1.0);
            let cx = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
            let c = mix_rgb(left, right, t);
            for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
                let cy = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
                Self::put(px, w, h, x, y, c, cx * cy, true);
            }
        }
    }

    fn outline(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, rgb: Rgb, a: f32) {
        self.rect(x0, y0, x1, y0 + t, rgb, a, true);
        self.rect(x0, y1 - t, x1, y1, rgb, a, true);
        self.rect(x0, y0 + t, x0 + t, y1 - t, rgb, a, true);
        self.rect(x1 - t, y0 + t, x1, y1 - t, rgb, a, true);
    }

    /// A shape by its signed distance (negative inside) over its box, smoothed at the edge.
    fn shape(
        &mut self,
        (x0, y0, x1, y1): (f32, f32, f32, f32),
        rgb: Rgb,
        a: f32,
        solid: bool,
        d: impl Fn(f32, f32) -> f32,
    ) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32 - 1).max(0)..(y1.ceil() as i32 + 1).min(h) {
            for x in (x0.floor() as i32 - 1).max(0)..(x1.ceil() as i32 + 1).min(w) {
                let cover = (0.5 - d(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                if cover > 0.0 {
                    Self::put(px, w, h, x, y, rgb, a * cover, solid);
                }
            }
        }
    }

    fn capsule(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: Rgb) {
        let r = h / 2.0;
        let (ax, bx, cy) = (x + r, x + w - r, y + r);
        self.shape((x, y, x + w, y + h), rgb, 1.0, true, |px, py| {
            let qx = px.clamp(ax, bx);
            ((px - qx).powi(2) + (py - cy).powi(2)).sqrt() - r
        });
    }

    fn disc(&mut self, cx: f32, cy: f32, r: f32, rgb: Rgb) {
        self.shape(
            (cx - r, cy - r, cx + r, cy + r),
            rgb,
            1.0,
            true,
            |px, py| ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r,
        );
    }

    fn ring(&mut self, cx: f32, cy: f32, r: f32, t: f32, rgb: Rgb) {
        self.shape(
            (cx - r - t, cy - r - t, cx + r + t, cy + r + t),
            rgb,
            1.0,
            true,
            |px, py| (((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r).abs() - t / 2.0,
        );
    }

    fn line(&mut self, (ax, ay): (f32, f32), (bx, by): (f32, f32), t: f32, rgb: Rgb) {
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        let r = t / 2.0;
        let b = (
            ax.min(bx) - r,
            ay.min(by) - r,
            ax.max(bx) + r,
            ay.max(by) + r,
        );
        self.shape(b, rgb, 1.0, true, |px, py| {
            let s = (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0);
            ((px - ax - s * dx).powi(2) + (py - ay - s * dy).powi(2)).sqrt() - r
        });
    }

    /// A chevron pointing left or right, its middle at `(x, y)`, `h` high.
    fn chevron(&mut self, x: f32, y: f32, h: f32, right: bool, rgb: Rgb) {
        let w = h * 0.45 * if right { 1.0 } else { -1.0 };
        let t = (h * 0.13).max(1.4);
        self.line((x - w / 2.0, y - h / 2.0), (x + w / 2.0, y), t, rgb);
        self.line((x + w / 2.0, y), (x - w / 2.0, y + h / 2.0), t, rgb);
    }

    /// The picture as RGBA: GDI's letters (alpha left at 0) made solid.
    fn finish(mut self) -> Vec<[u8; 4]> {
        self.px()
            .chunks_exact(4)
            .map(|p| [p[2], p[1], p[0], if p[3] == 0 { 255 } else { p[3] }])
            .collect()
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: objects created by `new` and `font`, deselected before deletion.
        unsafe {
            SelectObject(self.dc, self.old);
            for &f in self.fonts.values() {
                DeleteObject(f);
            }
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn mix(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    (mix(a.0, b.0, t), mix(a.1, b.1, t), mix(a.2, b.2, t))
}

/// The reference's measures scaled into the picture: `k` reference pixels to one, and the
/// 16:9 area's corner.
#[derive(Clone, Copy)]
struct Geo {
    k: f32,
    ox: f32,
    oy: f32,
    /// The text's own scale.
    text: f32,
}

impl Geo {
    fn x(&self, v: f32) -> f32 {
        self.ox + v * self.k
    }
    fn y(&self, v: f32) -> f32 {
        self.oy + v * self.k
    }
    fn s(&self, v: f32) -> f32 {
        v * self.k
    }
    fn px(&self, v: f32) -> u32 {
        (v * self.k * self.text).round().max(8.0) as u32
    }
}

/// A row's control at the right of the list, its middle at `mid`.
#[allow(clippy::too_many_arguments)]
#[allow(non_snake_case)] // theme colour locals keep the palette names
fn draw_control(
    c: &mut Canvas,
    geo: Geo,
    control: Control,
    value: &str,
    values: &[String],
    mid: f32,
    arrow_right: f32,
    picked: bool,
    dim: bool,
    font: Font,
    label_end: f32,
    yes_no: (&str, &str),
) {
    let th = theme();
    let (INK, DIM, WHITE, PINK) = (th.on_selection, th.text_dim, th.text, th.accent);
    let ink = if picked {
        INK
    } else if dim {
        DIM
    } else {
        WHITE
    };
    let arrow = if picked {
        INK
    } else if dim {
        DIM
    } else {
        th.arrow
    };
    let chevron_h = geo.s(17.0);
    match control {
        Control::Switch(on) => {
            // The word, then the switch at the right.
            let (x, wd, ht) = (geo.x(875.0), geo.s(61.0), geo.s(28.0));
            let track = if on {
                PINK
            } else if picked {
                th.switch_off_picked
            } else {
                th.switch_off
            };
            c.capsule(x, mid - ht / 2.0, wd, ht, track);
            let r = ht / 2.0 - geo.s(3.0);
            let cx = if on { x + wd - ht / 2.0 } else { x + ht / 2.0 };
            c.disc(cx, mid, r, th.knob);
            c.text_right(
                geo.x(855.0),
                mid,
                if on { yes_no.0 } else { yes_no.1 },
                font,
                ink,
            );
        }
        Control::Choice => {
            // As Darner's: the value, its place in the list ("1 / 4"), then both arrows at the right.
            let left = geo.x(arrow_right - 36.0);
            let right = geo.x(arrow_right);
            let at = values.iter().position(|v| v == value);
            let mut end = geo.x(855.0);
            if let (Some(i), true) = (at, values.len() > 1) {
                let count = format!("{}  /  {}", i + 1, values.len());
                c.text_right(end, mid, &count, font, ink);
                end -= c.width(&count, font) + geo.s(26.0);
            }
            let room = (end - label_end - geo.s(40.0)).max(geo.s(200.0));
            let shown = c.fitted(value, font, room);
            c.text_right(end, mid, &shown, font, ink);
            if values.len() > 1 {
                c.chevron(left, mid, chevron_h, false, arrow);
                c.chevron(right, mid, chevron_h, true, arrow);
            }
        }
    }
}

/// A button's word and its key at the foot, ending at `right`. Where it begins.
#[allow(clippy::too_many_arguments)]
#[allow(non_snake_case)] // theme colour locals keep the palette names
fn foot_button(
    c: &mut Canvas,
    geo: Geo,
    right: f32,
    mid: f32,
    word: &str,
    key: char,
    pad: bool,
    px: u32,
) -> f32 {
    let WHITE = theme().text;
    let r = geo.s(17.0) * geo.text;
    let gap = geo.s(14.0) * geo.text;
    let key_font = (HEAD_FACE, geo.px(19.0), 400);
    let boxed = |c: &mut Canvas, k: &str| {
        let kw = c.width(k, key_font);
        let key_w = kw + geo.s(22.0);
        c.outline(
            right - key_w,
            mid - r,
            right,
            mid + r,
            geo.s(2.0).max(1.0),
            WHITE,
            1.0,
        );
        c.text(right - key_w + geo.s(11.0), mid, k, key_font, WHITE);
        key_w
    };
    let key_w = if key == 'T' {
        boxed(c, if pad { "LB / RB" } else { "Q / E" })
    } else if pad {
        let cx = right - r;
        c.ring(cx, mid, r - geo.s(1.0), geo.s(2.2), WHITE);
        let k = key.to_string();
        let kf = (HEAD_FACE, geo.px(22.0), 400);
        let kw = c.width(&k, kf);
        c.text(cx - kw / 2.0, mid, &k, kf, WHITE);
        2.0 * r
    } else {
        boxed(
            c,
            match key {
                'A' => "ENTER",
                'X' => "SPACE",
                'Y' => "F",
                _ => "ESC",
            },
        )
    };
    let font = (HEAD_FACE, px, 400);
    let ww = c.width(word, font);
    let x = right - key_w - gap - ww;
    c.text(x, mid, word, font, WHITE);
    x
}

/// The picture of `v` for an output `w` x `h`.
#[allow(non_snake_case)] // theme colour locals keep the palette names
fn paint(v: &View, w: u32, h: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    if w < 64 || h < 36 {
        return None;
    }
    let mut c = Canvas::new(w, h, v.chinese)?;
    let th = theme();
    let (PLUM_TL, PLUM_TR, PLUM_BL, PLUM_BR) = (
        th.background[0],
        th.background[1],
        th.background[2],
        th.background[3],
    );
    let (WHITE, INK, DIM, PINK, RED_ACCENT, IVORY, LILAC) = (
        th.text,
        th.on_selection,
        th.text_dim,
        th.accent,
        th.alert,
        th.selection[0],
        th.selection[1],
    );
    let k = (w as f32 / 1920.0).min(h as f32 / 1080.0);
    let geo = Geo {
        k,
        ox: (w as f32 - 1920.0 * k) / 2.0,
        oy: (h as f32 - 1080.0 * k) / 2.0,
        text: v.text,
    };
    // The background: the plum gradient (darkest bottom left, lightest top right), see-through.
    {
        // Never 0: `finish` reads alpha 0 as "GDI left it" and makes the
        // pixel solid, which would turn a fully clear background opaque.
        // 1/255 is see-through for all intents.
        let alpha = ((255.0 * (1.0 - f32::from(v.see) / 100.0)).round() as u8).max(1);
        let (fw, fh) = ((w.max(2) - 1) as f32, (h.max(2) - 1) as f32);
        let px = c.px();
        for y in 0..h as usize {
            let t = y as f32 / fh;
            let (l, r) = (mix_rgb(PLUM_TL, PLUM_BL, t), mix_rgb(PLUM_TR, PLUM_BR, t));
            for x in 0..w as usize {
                let col = mix_rgb(l, r, x as f32 / fw);
                let i = (y * w as usize + x) * 4;
                px[i..i + 4].copy_from_slice(&[col.2, col.1, col.0, alpha]);
            }
        }
    }
    let line_t = geo.s(1.5).max(1.0);
    let tab_font = (TITLE_FACE, geo.px(27.0), 400);
    let heading_font = (HEAD_FACE, geo.px(35.0), 400);
    let label_font = (BODY_FACE, geo.px(24.0), 400);
    let help_font = (BODY_FACE, geo.px(25.0), 400);
    let help_strong = (BODY_FACE, geo.px(25.0), 600);

    // The title and the tabs.
    c.text(
        geo.x(33.0),
        geo.y(45.0),
        &v.title,
        (TITLE_FACE, geo.px(37.0), 400),
        WHITE,
    );
    // As Darner's tab bar: a narrow strip over the list's width, each tab a light see-through
    // block as wide as its name, slanted at both sides, the tab shown white with dark letters.
    // What does not fit is hidden, faded out where it begins; the strip slides so the tab shown
    // is in sight. The keys that turn the tabs at both ends.
    let (ty0, ty1) = (geo.y(77.0), geo.y(112.0));
    let tmid = (ty0 + ty1) / 2.0;
    let (key_l, key_r) = if v.pad { ("LB", "RB") } else { ("Q", "E") };
    let (room0, room1) = (geo.x(76.0), geo.x(985.0));
    let (pad_x, gap, slant, fade) = (geo.s(15.0), geo.s(6.0), geo.s(6.0), geo.s(56.0));
    let widths: Vec<f32> = v
        .tabs
        .iter()
        .map(|n| c.width(n, tab_font) + 2.0 * pad_x)
        .collect();
    let mut starts = Vec::with_capacity(widths.len());
    let mut x = 0.0;
    for wd in &widths {
        starts.push(x);
        x += wd + gap;
    }
    let row_len = x - gap;
    let room = room1 - room0;
    let shown_end =
        starts[v.tab] + widths[v.tab] + if v.tab + 1 < widths.len() { fade } else { 0.0 };
    let shift = (shown_end - room).max(0.0).min((row_len - room).max(0.0));
    // The strip's ground before the tabs: what hidden parts and the fade go back to.
    let (sx0, sx1) = (0u32, ((room1 + slant * 2.0 + geo.s(400.0)) as u32).min(w));
    let (sy0, sy1) = (
        (ty0.floor() as u32).saturating_sub(1),
        (ty1.ceil() as u32 + 1).min(h),
    );
    let ground: Vec<[u8; 4]> = {
        let bits = c.px();
        (sy0..sy1)
            .flat_map(|y| (sx0..sx1).map(move |x| (x, y)))
            .map(|(x, y)| {
                let i = ((y * w + x) * 4) as usize;
                [bits[i], bits[i + 1], bits[i + 2], bits[i + 3]]
            })
            .collect()
    };
    for (i, name) in v.tabs.iter().enumerate() {
        let x0 = room0 + starts[i] - shift;
        let x1 = x0 + widths[i];
        if x1 <= room0 - slant || x0 >= room1 + slant {
            continue;
        }
        let active = i == v.tab;
        let (hh, s) = (ty1 - ty0, slant);
        // Both sides lean as "/": the bottom further left than the top.
        c.shape(
            (x0 - s, ty0, x1 + s, ty1),
            if active { th.tab_active } else { th.tab },
            if active { 1.0 } else { 0.16 },
            !active,
            |px, py| {
                let off = s * ((py - ty0) / hh - 0.5);
                (x0 - off - px)
                    .max(px - (x1 - off))
                    .max(ty0 - py)
                    .max(py - ty1)
            },
        );
        if active {
            let inset = geo.s(16.0).max(s * 0.6);
            c.rect(
                x0 + inset,
                ty1 - geo.s(5.0),
                x1 - inset,
                ty1 - geo.s(2.0),
                RED_ACCENT,
                1.0,
                true,
            );
        }
        let tw = c.width(name, tab_font);
        c.text(
            x0 + (widths[i] - tw) / 2.0,
            tmid,
            name,
            tab_font,
            if active {
                th.tab_active_text
            } else {
                th.tab_text
            },
        );
    }
    // Past the ends: the ground again; just inside an end with more hidden past it, a fade to it.
    let (hidden_l, hidden_r) = (shift > 0.5, row_len - shift > room + 0.5);
    {
        let out = c.px();
        for y in sy0..sy1 {
            for x in sx0..sx1 {
                let fx = x as f32 + 0.5;
                let back = if fx < room0 || fx > room1 {
                    1.0
                } else if hidden_r && fx > room1 - fade {
                    (fx - (room1 - fade)) / fade
                } else if hidden_l && fx < room0 + fade {
                    ((room0 + fade) - fx) / fade
                } else {
                    0.0
                };
                if back > 0.0 {
                    let g = ground[((y - sy0) * (sx1 - sx0) + (x - sx0)) as usize];
                    let (i, k) = (((y * w + x) * 4) as usize, back.min(1.0));
                    for b in 0..3 {
                        out[i + b] =
                            (f32::from(out[i + b]) * (1.0 - k) + f32::from(g[b]) * k).round() as u8;
                    }
                    // GDI's letters leave the alpha at 0: the ground's is kept.
                    out[i + 3] = g[3].max(out[i + 3]);
                }
            }
        }
    }
    let right_key = (room0 + row_len.min(room) + geo.s(35.0)).min(room1 + geo.s(35.0));
    for (kname, kx) in [(key_l, geo.x(48.0)), (key_r, right_key)] {
        let kf = (HEAD_FACE, geo.px(19.0), 700);
        let kw = c.width(kname, kf);
        let (bw, bh) = ((kw + geo.s(12.0)).max(geo.s(30.0)), geo.s(22.0));
        c.rect(
            kx - bw / 2.0,
            tmid - bh / 2.0,
            kx + bw / 2.0,
            tmid + bh / 2.0,
            th.tab_active,
            1.0,
            true,
        );
        c.text(kx - kw / 2.0, tmid, kname, kf, th.tab_active_text);
    }

    // The list: rows always 68 high (the list scrolls), a heading 68 high with 30 before it.
    // The foot is far enough below for ten rows plus the counter under them.
    let (top, bottom): (f32, f32) = (171.0, 918.0);
    let mut ys: Vec<(f32, f32)> = Vec::with_capacity(v.lines.len());
    let mut y = top;
    for (i, l) in v.lines.iter().enumerate() {
        if matches!(l, Line::Heading(_)) && i > 0 {
            y += 30.0;
        }
        ys.push((y, y + 68.0));
        y += 68.0;
    }
    let content_end = y;
    let mut scroll: f32 = 0.0;
    if let Some(&(_, end)) = ys.get(v.picked) {
        let at = v.picked;
        let first = if at > 0 && matches!(v.lines[at - 1], Line::Heading(_)) {
            at - 1
        } else {
            at
        };
        if end > bottom {
            scroll = end - bottom;
        }
        if ys[first].0 - scroll < top {
            scroll = ys[first].0 - top;
        }
    }
    scroll = scroll.clamp(0.0, (content_end - bottom).max(0.0));
    let (lx0, lx1): (f32, f32) = (33.0, 970.0);
    let arrow_right = 925.0;
    let yes_no = (v.words.on.as_str(), v.words.off.as_str());
    let mut counter = (0, 0);
    for (i, (l, &(y0, y1))) in v.lines.iter().zip(&ys).enumerate() {
        if matches!(l, Line::Row { .. }) {
            counter.1 += 1;
            if i == v.picked {
                counter.0 = counter.1;
            }
        }
        let (y0, y1) = (y0 - scroll, y1 - scroll);
        if y0 < top - 0.5 || y1 > bottom + 0.5 {
            continue;
        }
        // A heading is not left at the foot without its first row.
        if matches!(l, Line::Heading(_))
            && ys
                .get(i + 1)
                .is_some_and(|&(_, next)| next - scroll > bottom + 0.5)
        {
            continue;
        }
        let mid = geo.y((y0 + y1) / 2.0);
        match l {
            Line::Heading(title) => {
                c.text(geo.x(lx0), geo.y(y0 + 35.0), title, heading_font, WHITE)
            }
            Line::Row {
                label,
                value,
                values,
                control,
                dim,
                pending,
            } => {
                let picked = i == v.picked;
                let ink = if picked {
                    INK
                } else if *dim {
                    DIM
                } else {
                    WHITE
                };
                if picked {
                    c.gradient(
                        geo.x(lx0),
                        geo.y(y0 + 2.0),
                        geo.x(lx1),
                        geo.y(y1 - 2.0),
                        IVORY,
                        LILAC,
                    );
                    c.rect(
                        geo.x(lx0),
                        geo.y(y0 + 2.0),
                        geo.x(lx0 + 4.0),
                        geo.y(y1 - 2.0),
                        RED_ACCENT,
                        1.0,
                        true,
                    );
                } else {
                    c.rect(
                        geo.x(lx0),
                        geo.y(y1) - line_t,
                        geo.x(950.0),
                        geo.y(y1),
                        WHITE,
                        0.18,
                        false,
                    );
                }
                if *pending {
                    c.disc(geo.x(lx0 + 7.0), mid, geo.s(3.5), PINK);
                }
                let label = c.fitted(label, label_font, geo.s(520.0));
                c.text(geo.x(lx0 + 16.0), mid, &label, label_font, ink);
                let label_end = geo.x(lx0 + 16.0) + c.width(&label, label_font);
                draw_control(
                    &mut c,
                    geo,
                    *control,
                    value,
                    values,
                    mid,
                    arrow_right,
                    picked,
                    *dim,
                    label_font,
                    label_end,
                    yes_no,
                );
            }
        }
    }
    // Where the row picked is in the list, under it at the left: "17 / 24".
    if counter.0 > 0 {
        let (cf, cy) = ((BODY_FACE, geo.px(23.0), 400), geo.y(947.0));
        let here = counter.0.to_string();
        let rest = format!("  /  {}", counter.1);
        c.text(geo.x(lx0), cy, &here, cf, WHITE);
        let hw = c.width(&here, cf);
        c.text(geo.x(lx0) + hw, cy, &rest, cf, DIM);
    }
    // More above or below: a thin red bar at the list's right, as long as the part shown.
    let total = content_end - top;
    if total > bottom - top + 0.5 {
        let (bx0, bx1) = (geo.x(978.0), geo.x(985.0));
        let shown = (bottom - top) / total;
        let t0 = top + (bottom - top) * (scroll / total);
        let t1 = (t0 + (bottom - top) * shown).min(bottom);
        c.rect(bx0, geo.y(t0), bx1, geo.y(t1), th.scrollbar, 1.0, true);
    }

    // The help on the right: the title level with the first heading, a pink line under it,
    // then the text 39 a line.
    let (hx0, hx1): (f32, f32) = (1182.0, 1869.0);
    let mut hy = top;
    c.text(
        geo.x(hx0),
        geo.y(hy + 35.0),
        &v.help_title,
        heading_font,
        WHITE,
    );
    c.rect(
        geo.x(hx0),
        geo.y(hy + 63.0),
        geo.x(hx1),
        geo.y(hy + 63.0) + line_t,
        PINK,
        0.9,
        true,
    );
    hy += 109.0;
    let step = 39.0;
    for l in c.wrap(&v.help_text, help_font, geo.s(hx1 - hx0)) {
        c.text(geo.x(hx0), geo.y(hy), &l, help_font, WHITE);
        hy += step;
    }
    if v.options.len() > 1 {
        hy += 18.0;
        c.text(geo.x(hx0), geo.y(hy), &v.words.options, help_strong, WHITE);
        hy += 40.0;
        for (n, (o, current)) in v.options.iter().enumerate() {
            if hy > 960.0 {
                break;
            }
            if v.choosing == Some(n) {
                c.rect(
                    geo.x(hx0),
                    geo.y(hy - 19.0),
                    geo.x(hx1),
                    geo.y(hy + 19.0),
                    WHITE,
                    0.25,
                    true,
                );
                c.rect(
                    geo.x(hx0),
                    geo.y(hy - 19.0),
                    geo.x(hx0 + 6.0),
                    geo.y(hy + 19.0),
                    PINK,
                    0.9,
                    true,
                );
            }
            c.text(
                geo.x(hx0 + 26.0),
                geo.y(hy),
                o,
                if *current { help_strong } else { help_font },
                if *current { th.current } else { WHITE },
            );
            hy += 38.0;
        }
    }
    if !v.notes.is_empty() {
        hy += 18.0;
        for note in &v.notes {
            // A line after a tab: plain help under the pink warning, in white.
            let (warn, plain) = note.split_once('\t').unwrap_or((note.as_str(), ""));
            for (part, ink, f) in [
                (warn, PINK, (BODY_FACE, geo.px(23.0), 400)),
                (plain, WHITE, help_font),
            ] {
                for l in c.wrap(part, f, geo.s(hx1 - hx0)) {
                    if hy > 990.0 {
                        break;
                    }
                    c.text(geo.x(hx0), geo.y(hy), &l, f, ink);
                    hy += step;
                }
            }
        }
    }

    // The foot: what the menu says, and the buttons.
    let foot_mid = geo.y(1036.0);
    let foot_px = geo.px(30.0);
    let mut right = geo.x(1884.0);
    for (word, key) in v
        .words
        .buttons
        .iter()
        .rev()
        .filter(|(word, _)| !word.is_empty())
    {
        right = foot_button(&mut c, geo, right, foot_mid, word, *key, v.pad, foot_px);
        right -= geo.s(36.0);
    }
    if let Some(note) = &v.foot_note {
        let f = (BODY_FACE, geo.px(24.0), 400);
        let beside = right - geo.x(33.0);
        let (mid, room) = if c.width(note, f) <= beside {
            (foot_mid, beside)
        } else {
            (geo.y(990.0), geo.s(1851.0))
        };
        let note = c.fitted(note, f, room);
        c.text(geo.x(33.0), mid, &note, f, PINK);
    }

    // Reset the tab? Over all of it.
    if v.ask_reset {
        c.rect(0.0, 0.0, w as f32, h as f32, th.reset_background, 1.0, true);
        let big = (HEAD_FACE, geo.px(80.0), 400);
        let mut yy = 448.0;
        for l in c.wrap(&v.words.reset_title, big, geo.s(900.0)) {
            c.text(geo.x(480.0), geo.y(yy), &l, big, WHITE);
            yy += 86.0;
        }
        let ly = yy - 86.0 + 53.0;
        c.gradient(
            geo.x(480.0),
            geo.y(ly),
            geo.x(1130.0),
            geo.y(ly) + geo.s(2.0).max(1.0),
            PINK,
            mix_rgb(PINK, th.reset_background, 0.8),
        );
        let mut ty = ly + 45.0;
        for l in c.wrap(&v.words.reset_text, help_font, geo.s(620.0)) {
            c.text(geo.x(480.0), geo.y(ty), &l, help_font, WHITE);
            ty += 39.0;
        }
        let mut right = geo.x(1884.0);
        right = foot_button(
            &mut c,
            geo,
            right,
            foot_mid,
            &v.words.no,
            'B',
            v.pad,
            foot_px,
        );
        right -= geo.s(36.0);
        foot_button(
            &mut c,
            geo,
            right,
            foot_mid,
            &v.words.yes,
            'A',
            v.pad,
            foot_px,
        );
    }
    Some((w, h, c.finish()))
}

/// Wide (2-cell) characters for line breaking: CJK ranges, as
/// `larp_core::i18n::char_width` in upstream larp (inlined so the module
/// needs no i18n dependency).
fn char_width(c: char) -> usize {
    let cp = c as u32;
    if matches!(
        cp,
        0x1100..=0x115F
            | 0x2E80..=0x303E
            | 0x3040..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x20000..=0x2FFFD
    ) {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(ask_reset: bool) -> View {
        let row = |label: &str, control| Line::Row {
            label: label.into(),
            value: "b".into(),
            values: vec!["a".into(), "b".into()],
            control,
            dim: false,
            pending: true,
        };
        View {
            chinese: false,
            title: "LARP SETTINGS".into(),
            tabs: (0..7).map(|i| format!("TAB NUMBER {i}")).collect(),
            tab: 5,
            lines: vec![
                Line::Heading("H".into()),
                row("one", Control::Choice),
                row("two", Control::Switch(true)),
            ],
            picked: 1,
            help_title: "T".into(),
            help_text: "some help text that wraps".into(),
            options: vec![("a".into(), true), ("b".into(), false)],
            choosing: None,
            notes: vec!["note\tplain".into()],
            foot_note: Some("pending".into()),
            pad: false,
            ask_reset,
            see: 20,
            text: 1.0,
            words: View::english_words(),
        }
    }

    #[test]
    fn paints() {
        for ask in [false, true] {
            let (w, h, px) = paint(&sample(ask), 1280, 720).expect("painted");
            assert_eq!(px.len(), (w * h) as usize);
            assert!(px.iter().any(|p| p[3] == 255));
        }
        // The background is see-through.
        let (_, _, px) = paint(&sample(false), 1280, 720).unwrap();
        assert!(px.iter().any(|p| p[3] == 204));
    }

    /// A picture of the look in `LARP_MENU_SHOT` (a .ppm file), to compare with Darner's.
    #[test]
    #[ignore = "writes a picture; run with LARP_MENU_SHOT"]
    fn look_picture() {
        let Some(path) = std::env::var_os("LARP_MENU_SHOT") else {
            return;
        };
        let (w, h, px) = paint(&sample(false), 1920, 1080).unwrap();
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        for p in px {
            ppm.extend_from_slice(&p[..3]);
        }
        std::fs::write(path, ppm).unwrap();
    }

    #[test]
    fn see_row_cycles_and_maps_to_percent() {
        // Relative assertions: SEE is global state.
        let before = see_index();
        assert_eq!(
            step_see(false, false),
            SEE_NAMES[(before + 1) % SEE_NAMES.len()]
        );
        assert_eq!(see_percent(), SEE_PERCENTS[see_index()]);
        assert_eq!(step_see(true, false), SEE_NAMES[before]);
        assert_eq!(step_see(false, true), "Default");
        assert_eq!(see_percent(), 0);
        assert!(set_see("Clear"));
        assert_eq!(see_percent(), 100);
        assert!(set_see("50"));
        assert_eq!(see_index(), 1);
        assert!(!set_see("bogus"));
    }
}

#[cfg(test)]
mod oceandrive_tests {
    use super::*;

    #[test]
    fn oceandrive_painter_emits_opaque_picture_and_keeps_accent() {
        let view = View {
            chinese: false,
            title: "OCEAN DRIVE".into(),
            tabs: vec!["Picture".into(), "Untested".into()],
            tab: 0,
            lines: vec![
                Line::Heading("Picture settings".into()),
                Line::Row {
                    label: "Texture quality".into(),
                    value: "Quarter".into(),
                    values: vec!["Quarter".into(), "Full".into()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
            ],
            picked: 1,
            help_title: String::new(),
            help_text: String::new(),
            options: vec![],
            choosing: None,
            notes: vec![],
            foot_note: None,
            pad: false,
            ask_reset: false,
            see: 0,
            text: 1.0,
            words: View::english_words(),
        };
        assert!(paint(&view, 32, 32).is_none());
        let (w, h, pixels) = paint(&view, 640, 360).expect("GDI opaque menu");
        assert_eq!((w, h, pixels.len()), (640, 360, 640 * 360));
        assert!(pixels.iter().all(|p| p[3] == 255));
        let th = theme();
        assert_eq!(th.accent, (255, 82, 142));
        let red = [th.alert.0, th.alert.1, th.alert.2, 255];
        let red_in = |y0: usize, y1: usize| pixels[y0 * w as usize..y1 * w as usize].contains(&red);
        assert!(red_in(0, 90), "active tab underline");
        assert!(red_in(90, h as usize), "selected row stripe");
        // Enough rows to scroll; within the 640x360 viewport the thumb
        // occupies x=326..328, independent of the selection stripe.
        let mut long = view.clone();
        long.lines.extend((0..24).map(|_| view.lines[1].clone()));
        let (_, _, scroll_pixels) = paint(&long, w, h).expect("scrollable GDI menu");
        assert!(
            (90..280).any(|y| scroll_pixels[y * w as usize + 327] == red),
            "red scrollbar thumb"
        );
    }
}
