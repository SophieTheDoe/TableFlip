//! The settings menu over the game: toggled with F10, driven by a pad's
//! d-pad or left stick, A and B and the shoulders, or by the keyboard's
//! arrows, Enter, Escape, Tab and the page keys (`crate::modules::gameinput`
//! gives the buttons held at each of its polls). While it is open, and
//! until everything is let go after it closes, the title is given no pad
//! or keyboard input. Drawn by `victory_gpu::overlay`.

use std::time::{Duration, Instant};

use victory_game::settings::{Target, When, size_of};
use victory_gpu::overlay::{self, Band, Panel, Row, Span, Tone};

use super::{Pick, QUEUED, State, file, save, state};

/// The menu's actions, as bits of what is held.
pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;
pub const CONFIRM: u32 = 0x10;
pub const BACK: u32 = 0x20;
pub const PREV_PAGE: u32 = 0x40;
pub const NEXT_PAGE: u32 = 0x80;
pub const TOGGLE: u32 = 0x100;
pub const RESET: u32 = 0x200;
pub const RESET_ALL: u32 = 0x400;

const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
/// A direction held repeats after this, then this often.
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(90);

const COLUMNS: u16 = 76;
/// Options shown at once; the list scrolls past them.
const VISIBLE: usize = 14;
const LABEL_AT: u16 = 2;
const VALUE_AT: u16 = 34;
const WHEN_AT: u16 = 60;
/// Rows of the selected option's description.
const ABOUT_ROWS: usize = 2;
/// Rows of when its change takes effect.
const EFFECT_ROWS: usize = 2;

#[derive(Default)]
pub(super) struct Menu {
    open: bool,
    page: usize,
    /// Per tab: the option the cursor is on and the first one shown.
    cursor: Vec<usize>,
    top: Vec<usize>,
    /// While a value is being chosen: its index in the option's picks
    /// (0 the default).
    edit: Option<usize>,
    /// Asking whether to reset the tab's options to their defaults.
    ask_reset: bool,
    /// What was held at the last poll.
    held: u32,
    /// The direction repeating and when it repeats next.
    repeat: Option<(u32, Instant)>,
    /// Closed, and the title gets nothing until all is let go.
    swallow: bool,
    /// The last input came from a pad: its buttons are shown at the foot.
    pad: bool,
    /// A line for the next panel (a refused change).
    note: Option<String>,
}

/// The tabs, by their options' keys: the tested ones first, then the
/// untested grouped by what they are, and last the ones whose effect on
/// this host is not known even well enough to place. Options keep the
/// file's order inside their tab; any option no tab names lands in
/// "Untested".
const TESTED_TABS: &[(&str, &[&str])] = &[
    (
        "Display",
        &[
            "resolution",
            "frame_rate",
            "sync_interval",
            "gamma",
            "vrs_enabled",
            "map_msaa",
        ],
    ),
    (
        "Upscaling",
        &[
            "upscaler",
            "upscaler_mode",
            "upscaler_sharpening",
            "scaling_mode",
            "taa",
            "texture_detail",
        ],
    ),
    (
        "Frames",
        &[
            "frame_generation",
            "frame_generator",
            "reflex",
            "motion_blur",
            "motion_blur_limit",
            "motion_blur_scale",
        ],
    ),
    (
        "Ray tracing",
        &[
            "bvh_quality",
            "rt_directional_shadows",
            "rt_local_shadows",
            "rt_lod_light_shadows",
            "rt_dynamic_shadows",
        ],
    ),
];

/// The untested options' tabs, grouped by what they are.
const GROUP_TABS: &[(&str, &[&str])] = &[
    (
        "Quality",
        &[
            "global_illumination_quality",
            "lighting_quality",
            "mirror_quality",
            "particle_quality",
            "reflection_quality",
            "subsurface_scatter_quality",
            "decal_quality",
            "deepsurface_quality",
            "fur_display_quality",
            "hair_gpu_memory_budget",
            "hair_simulation_quality",
            "tree_quality",
            "tree_tessellation_enabled",
            "tessellation",
            "timecycle_quality",
            "damage_models_enabled",
            "alpha_transmission",
            "ssro_sample_count",
            "lens_flares_screen_res_div_exponent",
            "imposter_quality",
            "vehicle_lod_bias",
            "vehicle_hd_count",
            "grass_lod",
            "small_cull_threshold",
            "desired_fps",
            "graphics_quality_preset",
            "sharpen_intensity",
            "async_compute_enabled",
            "transfer_queues_enabled",
        ],
    ),
    (
        "Shadows",
        &[
            "directional_shadow_quality",
            "local_shadow_quality",
            "directional_screen_space_shadow_quality",
            "world_height_shadow_quality",
            "shadow_alpha_shadow_quality",
            "shadow_alpha_tinted_shadows",
            "shadow_grass_shadows",
            "shadow_long_shadows",
            "shadow_particle_shadows",
            "shadow_soft_shadows",
        ],
    ),
    (
        "Textures",
        &[
            "texture_streaming_quality",
            "max_tex_upgrades_per_frame",
            "decoration_resolution_shift",
            "ped_max_texture_quality",
            "ped_prop_max_texture_quality",
            "pom_quality",
            "vehicle_max_texture_quality",
            "weapon_max_texture_quality",
            "tex_lod_scale_global",
            "tex_lod_scale_mat_high",
            "tex_lod_scale_mat_med",
            "tex_lod_scale_mat_low",
            "tex_lod_scale_buildings",
            "tex_lod_scale_objects",
            "tex_lod_scale_hd",
            "tex_lod_scale_orphan_hd",
            "tex_lod_scale_lod",
            "tex_lod_scale_slod1",
            "tex_lod_scale_slod2",
            "tex_lod_scale_slod3",
            "tex_lod_scale_slod4",
            "lod_scale",
            "manual_mip_bias",
            "texture_quality",
        ],
    ),
    (
        "Water and volumetrics",
        &[
            "water_quality",
            "water_lighting_quality",
            "water_reflection_res_x",
            "water_reflection_res_y",
            "water_reflection_ssr",
            "water_simulation_quality",
            "water_surface_wave_sim_quality",
            "water_tessellation_quality",
            "volumetrics_quality",
            "volumetrics_lighting_quality",
            "volumetrics_raymarch_resolution_unclamped",
        ],
    ),
];

/// The tab of the options whose effect on this host is not known.
const UNTESTED_TAB: &str = "Untested";

/// Pseudo-items appended to the Display tab's bottom — the painted
/// look's own rows, not title settings, so they are `usize` sentinels
/// no `s.opts` index can reach. With the painted look allowed
/// (`VICTORY_PAINTED_MENU` not 0) the Display tab ends with Background
/// transparency, then Theme (only while the fork ships more than one
/// theme — trim `THEMES` to one literal and the row disappears on its
/// own), then Menu style.
const SEE_ITEM: usize = usize::MAX - 2;
const THEME_ITEM: usize = usize::MAX;
const STYLE_ITEM: usize = usize::MAX - 1;
/// Items at or above this are look rows, not options.
const LOOK_AT: usize = SEE_ITEM;

/// A tab of the menu: its name and the options' indexes into the state's.
struct Tab {
    name: &'static str,
    /// Whether its options were read in the title's code.
    tested: bool,
    items: Vec<usize>,
}

/// The tabs with the options there are, every option in one of them.
fn tabs(s: &State) -> Vec<Tab> {
    let mut placed = vec![false; s.opts.len()];
    let mut tabs = Vec::new();
    for (tested, defs) in [(true, TESTED_TABS), (false, GROUP_TABS)] {
        for (name, keys) in defs {
            let items: Vec<usize> = (0..s.opts.len())
                .filter(|&o| keys.contains(&s.opts[o].def.key) && !placed[o])
                .collect();
            for &o in &items {
                placed[o] = true;
            }
            tabs.push(Tab {
                name,
                tested,
                items,
            });
        }
    }
    let rest: Vec<usize> = (0..s.opts.len()).filter(|&o| !placed[o]).collect();
    if !rest.is_empty() {
        tabs.push(Tab {
            name: UNTESTED_TAB,
            tested: false,
            items: rest,
        });
    }
    tabs.retain(|t| !t.items.is_empty());
    tabs
}

/// The options of tab `page`, by index into the state's: not one given
/// at the launch alone — plus, on the Display tab, the look's own rows
/// when the painted look is allowed at all. Background transparency and
/// Theme paint the painted look only, so they show only while it is
/// active; Menu style stays in both looks — it is the way back.
fn on_page(s: &State, page: usize) -> Vec<usize> {
    let ts = tabs(s);
    let mut items = ts.get(page).map_or_else(Vec::new, |t| t.items.clone());
    if painted_enabled() && ts.get(page).is_some_and(|t| t.name == "Display") {
        if super::lookpaint::painted() {
            items.push(SEE_ITEM);
            if super::lookpaint::theme_names().len() > 1 {
                items.push(THEME_ITEM);
            }
        }
        items.push(STYLE_ITEM);
    }
    items
}

/// Sizes the per-tab cursor state to the tabs there are.
fn ensure_tabs(s: &mut State) {
    let n = tabs(s).len();
    s.menu.cursor.resize(n, 0);
    s.menu.top.resize(n, 0);
    s.menu.page = s.menu.page.min(n.saturating_sub(1));
}

/// Where `pick` stands in an option's picks: the default first.
fn index(pick: Pick) -> usize {
    pick.map_or(0, |i| i + 1)
}

fn pick(index: usize) -> Pick {
    index.checked_sub(1)
}

/// Whether the last press came from a pad (the painted look shows its
/// buttons).
pub fn from_pad(pad: bool) {
    if let Some(s) = state().as_mut() {
        s.menu.pad = pad;
    }
}

/// The menu's share of a poll of the input: `held`, the actions held now,
/// and whether anything at all is pressed. True if the title is to get no
/// input from this poll.
pub fn input(held: u32, anything: bool) -> bool {
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return false;
    };
    let pressed = held & !s.menu.held;
    s.menu.held = held;
    if pressed & TOGGLE != 0 {
        if s.menu.open {
            close(s);
        } else {
            s.menu.open = true;
            s.menu.swallow = false;
            ensure_tabs(s);
            look_load(s);
            show(s);
        }
        return true;
    }
    if !s.menu.open {
        if s.menu.swallow && anything {
            return true;
        }
        s.menu.swallow = false;
        return false;
    }
    ensure_tabs(s);
    let now = Instant::now();
    let mut act = pressed;
    match s.menu.repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            s.menu.repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
        }
        Some((d, _)) if held & d == 0 => s.menu.repeat = None,
        Some((d, at)) if now >= at => {
            act |= d;
            s.menu.repeat = Some((d, now + REPEAT_EVERY));
        }
        _ => {}
    }
    if act != 0 {
        act_on(s, act);
        if s.menu.open {
            show(s);
        }
    }
    true
}

fn close(s: &mut State) {
    s.menu.open = false;
    s.menu.edit = None;
    s.menu.ask_reset = false;
    s.menu.repeat = None;
    s.menu.note = None;
    s.menu.swallow = true;
    overlay::hide();
}

/// Steps option `o` one pick on (`back` toward the default's side) or,
/// for `RESET`, back to the default; an option the launch environment
/// sets only gets a note.
fn step(s: &mut State, o: usize, back: bool, reset: bool) {
    let opt = &s.opts[o];
    if let Some((ref text, _)) = opt.env {
        s.menu.note = Some(format!("Set by the launch environment: {text}."));
        return;
    }
    if unused(s, opt.def.key) {
        s.menu.note = Some(unused_note(opt.def.key).to_owned());
        return;
    }
    if reset {
        change(s, o, None);
        return;
    }
    let count = opt.def.choices.len() + 1;
    let now = index(opt.wanted);
    let next = if back {
        (now + count - 1) % count
    } else {
        (now + 1) % count
    };
    change(s, o, pick(next));
}

/// The menu-look ini beside the settings file: `menu_look = painted|
/// classic`, `menu_theme = <name>` and `menu_see = <value>` — the look's
/// own choices, not the title's settings, so they live outside
/// `settings.ini`.
fn look_ini(s: &State) -> std::path::PathBuf {
    s.path.with_file_name("menu_look.ini")
}

/// Reads `menu_look.ini` into the painter's style/theme (missing keys or
/// file keep the defaults: painted, the first theme).
fn look_load(s: &State) {
    let Ok(text) = std::fs::read_to_string(look_ini(s)) else {
        return;
    };
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "menu_look" | "menu_style" => {
                super::lookpaint::set_painted(value.trim().eq_ignore_ascii_case("painted"))
            }
            "menu_theme" => {
                super::lookpaint::set_theme(value.trim());
            }
            "menu_see" => {
                super::lookpaint::set_see(value.trim());
            }
            _ => {}
        }
    }
}

/// Writes the look's current choices to `menu_look.ini`.
fn look_save(s: &State) {
    let text = format!(
        "menu_look = {}\nmenu_theme = {}\nmenu_see = {}\n",
        if super::lookpaint::painted() {
            "painted"
        } else {
            "classic"
        },
        super::lookpaint::theme_name(),
        super::lookpaint::see_name(),
    );
    let _ = std::fs::write(look_ini(s), text);
}

/// LEFT/RIGHT/CONFIRM step a look row (`item` picks which: the painted
/// look's theme, its background see-through, or the classic/painted
/// switch); RESET goes back to the first value. The choice is the
/// painter's, persisted to `menu_look.ini`.
fn step_look_row(s: &State, act: u32, item: usize) {
    if item == SEE_ITEM {
        let name = super::lookpaint::step_see(act & LEFT != 0, act & RESET != 0);
        println!("settings       menu: background -> {name}");
    } else if item == THEME_ITEM {
        let name = super::lookpaint::step_theme(act & LEFT != 0, act & RESET != 0);
        println!("settings       menu: theme -> {name}");
    } else {
        let on = !super::lookpaint::painted();
        super::lookpaint::set_painted(on);
        println!(
            "settings       menu: menu style -> {}",
            if on { "painted" } else { "classic" }
        );
    }
    look_save(s);
}

fn act_on(s: &mut State, act: u32) {
    let n_tabs = tabs(s).len();
    let page = s.menu.page.min(n_tabs.saturating_sub(1));
    let list = on_page(s, page);
    let at = s
        .menu
        .cursor
        .get(page)
        .copied()
        .unwrap_or(0)
        .min(list.len().saturating_sub(1));
    // Reset the tab? Yes or no, nothing else.
    if s.menu.ask_reset {
        s.menu.note = None;
        if act & CONFIRM != 0 {
            for &o in &list {
                if o < LOOK_AT && s.opts[o].env.is_none() {
                    change(s, o, None);
                }
            }
            s.menu.ask_reset = false;
        } else if act & BACK != 0 {
            s.menu.ask_reset = false;
        }
        return;
    }
    let Some(&o) = list.get(at) else { return };
    s.menu.note = None;
    // Choosing from the row's list: up and down move, Enter takes, back
    // leaves.
    if let Some(e) = s.menu.edit {
        let n = s.opts[o].def.choices.len() + 1;
        if act & UP != 0 {
            s.menu.edit = Some((e + n - 1) % n);
        } else if act & DOWN != 0 {
            s.menu.edit = Some((e + 1) % n);
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            change(s, o, pick(e));
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
        return;
    }
    if act & UP != 0 {
        if let Some(c) = s.menu.cursor.get_mut(page) {
            *c = (at + list.len() - 1) % list.len();
        }
    } else if act & DOWN != 0 {
        if let Some(c) = s.menu.cursor.get_mut(page) {
            *c = (at + 1) % list.len();
        }
    } else if act & PREV_PAGE != 0 {
        s.menu.page = (page + n_tabs - 1) % n_tabs;
    } else if act & NEXT_PAGE != 0 {
        s.menu.page = (page + 1) % n_tabs;
    } else if act & RESET_ALL != 0 {
        s.menu.ask_reset = true;
    } else if act & CONFIRM != 0
        && o < LOOK_AT
        && s.opts[o].env.is_none()
        && !unused(s, s.opts[o].def.key)
        && s.opts[o].def.choices.len() + 1 > 2
    {
        s.menu.edit = Some(index(s.opts[o].wanted));
    } else if act & (LEFT | RIGHT | CONFIRM | RESET) != 0 {
        if o >= LOOK_AT {
            step_look_row(s, act, o);
        } else {
            step(s, o, act & LEFT != 0, act & RESET != 0);
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }
    // The cursor's row stays in view.
    let page = s.menu.page.min(n_tabs.saturating_sub(1));
    let Some(&at) = s.menu.cursor.get(page) else {
        return;
    };
    let Some(top) = s.menu.top.get_mut(page) else {
        return;
    };
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

/// The file's value of option `o` becomes `to`: written to the file at
/// once, and given to the title at once or at the next start.
fn change(s: &mut State, o: usize, to: Pick) {
    let opt = &mut s.opts[o];
    if opt.env.is_none() && opt.wanted == to {
        return;
    }
    let was = opt
        .env
        .as_ref()
        .map_or_else(|| opt.text(opt.wanted), |(t, _)| t.clone());
    let def = opt.def;
    opt.env = None;
    opt.wanted = to;
    let text = to.map_or("default", |i| def.choices[i].text);
    s.file.set(def.key, text, def.page);
    let saved = match save(&s.path, &s.file.text()) {
        Ok(()) => format!("written to {}", s.path.display()),
        Err(e) => format!("not written to {} ({e})", s.path.display()),
    };
    let opt = &mut s.opts[o];
    let when = match opt.when(s.live) {
        w @ (When::Now | When::Reset) if !def.target.in_block() => {
            opt.running = to;
            super::ours(def.target, to.map(|i| def.choices[i].value));
            if w == When::Now {
                "at once, by the layer"
            } else {
                "at the title's frame reset, which the layer asks for"
            }
            .to_owned()
        }
        w @ (When::Now | When::Reset) => {
            opt.queued = Some(to);
            QUEUED.store(true, std::sync::atomic::Ordering::Release);
            if w == When::Now {
                "at once"
            } else {
                "at once, by the title's frame reset"
            }
            .to_owned()
        }
        When::Start(why) => format!("at the next start ({why})"),
    };
    println!(
        "settings       menu: {} {} -> {}, {when}; {saved}",
        def.key,
        was,
        opt.text(to)
    );
}

/// Words of `text` in lines of at most `width` characters.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("one line at least");
        if !line.is_empty() && line.len() + 1 + word.len() > width {
            lines.push(word.to_owned());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span {
        column,
        text: text.into(),
        tone,
    }
}

fn row(band: Band, spans: Vec<Span>) -> Row {
    Row { band, spans }
}

fn rule() -> Row {
    row(Band::Rule, Vec::new())
}

fn when_text(when: When) -> (&'static str, Tone) {
    match when {
        When::Now => ("now", Tone::Now),
        When::Reset => ("now, resets", Tone::Now),
        When::Start(_) => ("next start", Tone::Later),
    }
}

/// The panel for the menu as it stands, shown from the next present.
fn show(s: &State) {
    let ts = tabs(s);
    let page = s.menu.page.min(ts.len().saturating_sub(1));
    let list = on_page(s, page);
    let at = s
        .menu
        .cursor
        .get(page)
        .copied()
        .unwrap_or(0)
        .min(list.len().saturating_sub(1));
    let top = s.menu.top.get(page).copied().unwrap_or(0);
    let mut rows = Vec::new();
    let mut title = vec![
        span(1, "OCEAN DRIVE", Tone::Value),
        span(14, "Settings", Tone::Heading),
    ];
    let mut column = 30;
    for (i, t) in ts.iter().enumerate() {
        let tone = if i == page { Tone::Value } else { Tone::Dim };
        let text = if i == page {
            format!("[{name}]", name = t.name)
        } else {
            format!(" {} ", t.name)
        };
        let width = text.len() as u16 + 2;
        if column + width > COLUMNS {
            title.push(span(column, "…", Tone::Dim));
            break;
        }
        title.push(span(column, text, tone));
        column += width;
    }
    rows.push(row(Band::Title, title));
    let about_page = if ts.get(page).is_some_and(|t| t.tested) {
        "Read in the title's code."
    } else {
        "Read by the title; their effect on this host is not known."
    };
    rows.push(row(
        Band::Plain,
        vec![
            span(1, about_page, Tone::Dim),
            span(WHEN_AT + 6, format!("{}/{}", at + 1, list.len()), Tone::Dim),
        ],
    ));
    rows.push(rule());
    for slot in 0..VISIBLE {
        let Some(&o) = list.get(top + slot) else {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        };
        if o >= LOOK_AT {
            // A look row (Theme / Menu style): a plain value row.
            let selected = top + slot == at;
            let (label, value) = look_row(o);
            rows.push(row(
                if selected {
                    Band::Selected
                } else {
                    Band::Plain
                },
                vec![
                    span(
                        LABEL_AT,
                        label,
                        if selected { Tone::Heading } else { Tone::Text },
                    ),
                    span(VALUE_AT, value, Tone::Value),
                    span(WHEN_AT, "now", Tone::Now),
                ],
            ));
            continue;
        }
        let opt = &s.opts[o];
        let selected = top + slot == at;
        let label_tone = if selected { Tone::Heading } else { Tone::Text };
        let mut spans = vec![span(LABEL_AT, opt.def.label, label_tone)];
        match (s.menu.edit.filter(|_| selected), &opt.env) {
            (Some(e), _) => {
                spans.push(span(
                    VALUE_AT,
                    format!("< {} >", opt.text(pick(e))),
                    Tone::Value,
                ));
                let (w, t) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, t));
            }
            (None, Some((text, _))) => {
                spans.push(span(VALUE_AT, text.clone(), Tone::Fixed));
                spans.push(span(WHEN_AT, "environment", Tone::Fixed));
            }
            (None, None) => {
                spans.push(span(VALUE_AT, opt.text(opt.wanted), Tone::Value));
                let (w, t) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, t));
            }
        }
        rows.push(row(
            if selected {
                Band::Selected
            } else {
                Band::Plain
            },
            spans,
        ));
    }
    rows.push(rule());
    let sel = list.get(at).copied();
    let selected = sel.filter(|&o| o < LOOK_AT).map(|o| &s.opts[o]);
    let mut about = match sel {
        Some(SEE_ITEM) => wrap(
            "How much of the game shows through the painted menu's background.",
            (COLUMNS - 2) as usize,
        ),
        Some(THEME_ITEM) => wrap("The painted menu's colours.", (COLUMNS - 2) as usize),
        Some(STYLE_ITEM) => wrap(
            "The fork's own menu, or the painted look.",
            (COLUMNS - 2) as usize,
        ),
        _ => selected.map_or_else(Vec::new, |o| wrap(o.def.about, (COLUMNS - 2) as usize)),
    };
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }
    let (effect, effect_tone, state_line) = match sel {
        Some(o) if o >= LOOK_AT => ("Takes effect at once.".to_owned(), Tone::Now, String::new()),
        _ => match selected {
            Some(o) => match (&o.env, o.def.env) {
                (Some((text, _)), Some(var)) => (
                    format!("Started at {var}={text}; press Enter to change."),
                    Tone::Fixed,
                    super::ours_status(o.def.target),
                ),
                _ => {
                    let when = o.when(s.live);
                    let tone = if matches!(when, When::Now | When::Reset) {
                        Tone::Now
                    } else {
                        Tone::Later
                    };
                    let running =
                        if o.wanted != o.running && !matches!(when, When::Now | When::Reset) {
                            format!("This run: {}.", o.text(o.running))
                        } else {
                            super::ours_status(o.def.target)
                        };
                    (file::when(when), tone, running)
                }
            },
            None => (String::new(), Tone::Dim, String::new()),
        },
    };
    let mut effect = wrap(&effect, (COLUMNS - 2) as usize);
    effect.resize(EFFECT_ROWS, String::new());
    for line in effect.into_iter().take(EFFECT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, effect_tone)]));
    }
    let line = s.menu.note.clone().unwrap_or(state_line);
    rows.push(row(Band::Plain, vec![span(1, line, Tone::Later)]));
    if s.manager.is_none() && selected.is_some_and(|o| o.def.target.in_block()) {
        let last = rows.len() - 1;
        rows[last] = row(
            Band::Plain,
            vec![span(
                1,
                "No hooks for this build: the title's settings are not changed.",
                Tone::Fixed,
            )],
        );
    }
    rows.push(rule());
    let hints = if s.menu.ask_reset {
        "A/Enter yes   B/Esc no"
    } else if s.menu.edit.is_some() {
        "Up/Down choose   A/Enter set   B/Esc cancel"
    } else {
        "Up/Down move   Left/Right value   Q/E or LB/RB tabs   A/Enter edit   X/Space reset   Y/F reset tab   B/Esc close   F10 hide"
    };
    rows.push(row(Band::Plain, vec![span(1, hints, Tone::Dim)]));
    let panel = Panel {
        columns: COLUMNS,
        rows,
    };
    if painted_enabled() && super::lookpaint::painted() && !list.is_empty() {
        super::lookpaint::show(&painted_view(s, &list, at), panel);
    } else {
        overlay::show(panel);
    }
}

/// A look row's label and current value, for the classic panel.
fn look_row(o: usize) -> (&'static str, String) {
    match o {
        SEE_ITEM => (
            "Background transparency",
            super::lookpaint::see_name().to_owned(),
        ),
        THEME_ITEM => ("Theme", super::lookpaint::theme_name().to_owned()),
        _ => (
            "Menu style",
            if super::lookpaint::painted() {
                "Painted"
            } else {
                "Classic"
            }
            .to_owned(),
        ),
    }
}

/// Future OceanDrive builds use the painted F10 menu by default.
/// Set VICTORY_PAINTED_MENU=0 to force the classic panel.
fn painted_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| painted_menu_setting(std::env::var_os("VICTORY_PAINTED_MENU").as_deref()))
}

fn painted_menu_setting(value: Option<&std::ffi::OsStr>) -> bool {
    value != Some(std::ffi::OsStr::new("0"))
}

#[cfg(test)]
mod painted_default_tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn ocean_drive_defaults_to_painted_unless_classic_is_requested() {
        assert!(painted_menu_setting(None));
        assert!(painted_menu_setting(Some(OsStr::new("1"))));
        assert!(!painted_menu_setting(Some(OsStr::new("0"))));
    }
}

/// The option's value as a number: the environment's first, else the
/// file's pick.
fn value_of(o: &super::Opt) -> Option<f64> {
    o.env
        .as_ref()
        .map(|e| e.1)
        .or_else(|| o.wanted.map(|i| o.def.choices[i].value))
}

/// Whether DLSS or FSR upscales (the default is the layer's).
fn upscaler_on(s: &State) -> bool {
    s.opts
        .iter()
        .find(|o| o.def.key == "upscaler")
        .and_then(value_of)
        .is_none_or(|v| v != 0.0)
}

/// Whether the option does nothing as the others stand: the title's own
/// render scale while DLSS or FSR upscales, the upscaler's mode while
/// neither does.
fn unused(s: &State, key: &str) -> bool {
    match key {
        "scaling_mode" => upscaler_on(s),
        "upscaler_mode" => !upscaler_on(s),
        _ => false,
    }
}

/// Why an [`unused`] option cannot be changed.
fn unused_note(key: &str) -> &'static str {
    match key {
        "scaling_mode" => "Not used: DLSS or FSR is on and its mode sets the render size.",
        _ => "Only used with DLSS or FSR on; the render scale sets the size otherwise.",
    }
}

/// The output size the render sizes are figured from: the resolution
/// option's value (the environment's or the file's), else the title's
/// own as its settings block carries it, else 1080p.
fn menu_output_size(s: &State) -> (u32, u32) {
    let res = s
        .opts
        .iter()
        .find(|o| matches!(o.def.target, Target::OutputSize { .. }));
    res.and_then(value_of)
        .map(size_of)
        .or_else(|| res.and_then(|o| o.title).map(size_of))
        .unwrap_or((1920, 1080))
}

/// A choice's text with the render size it makes, for the rows whose
/// value is a part of the output (larp's `with_size`).
fn with_size(s: &State, o: &super::Opt, pick: Pick, text: String) -> String {
    let (w, h) = menu_output_size(s);
    let size = match o.def.key {
        "scaling_mode" => {
            let i = match pick {
                Some(i) => Some(i),
                None => o.title.map(|v| v as usize),
            };
            i.and_then(|i| o.def.choices.get(i)).and_then(|c| {
                let (a, b) = c.text.split_once('/')?;
                let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
                Some((
                    (w as f64 * a / b).round() as u32,
                    (h as f64 * a / b).round() as u32,
                ))
            })
        }
        "upscaler_mode" => {
            let r = match &o.env {
                Some((_, v)) => *v,
                None => pick.map_or(0.5, |i| o.def.choices[i].value),
            };
            let side = |x: u32| (((x as f64 * r) / 16.0).round() as u32 * 16).max(16);
            Some((side(w), side(h)))
        }
        _ => None,
    };
    match size {
        Some((a, b)) => format!("{text} · {a} × {b}"),
        None => text,
    }
}

fn painted_view(s: &State, list: &[usize], at: usize) -> super::lookpaint::View {
    use super::lookpaint::{Control, Line, View};
    let choices = |o: &super::Opt| {
        std::iter::once(with_size(s, o, None, o.text(None)))
            .chain(
                o.def
                    .choices
                    .iter()
                    .enumerate()
                    .map(|(i, c)| with_size(s, o, Some(i), c.text.to_owned())),
            )
            .collect::<Vec<_>>()
    };
    let ts = tabs(s);
    let page = s.menu.page.min(ts.len().saturating_sub(1));
    let mut lines = vec![Line::Heading(
        ts.get(page).map_or("Settings", |t| t.name).to_owned() + " settings",
    )];
    lines.extend(list.iter().enumerate().map(|(i, &id)| {
        if id == SEE_ITEM {
            return Line::Row {
                label: "Background transparency".into(),
                value: super::lookpaint::see_name().into(),
                values: super::lookpaint::SEE_NAMES
                    .iter()
                    .map(|n| n.to_string())
                    .collect(),
                control: Control::Choice,
                dim: false,
                pending: false,
            };
        }
        if id == THEME_ITEM {
            return Line::Row {
                label: "Theme".into(),
                value: super::lookpaint::theme_name().into(),
                values: super::lookpaint::theme_names(),
                control: Control::Choice,
                dim: false,
                pending: false,
            };
        }
        if id == STYLE_ITEM {
            return Line::Row {
                label: "Menu style".into(),
                value: if super::lookpaint::painted() {
                    "Painted"
                } else {
                    "Classic"
                }
                .into(),
                values: vec!["Painted".into(), "Classic".into()],
                control: Control::Choice,
                dim: false,
                pending: false,
            };
        }
        let o = &s.opts[id];
        let effective = if i == at {
            s.menu.edit.map(pick).unwrap_or(o.wanted)
        } else {
            o.wanted
        };
        let text = o
            .env
            .as_ref()
            .map_or_else(|| o.text(effective), |(t, _)| t.clone());
        let control = if text.eq_ignore_ascii_case("on") {
            Control::Switch(true)
        } else if text.eq_ignore_ascii_case("off") {
            Control::Switch(false)
        } else {
            Control::Choice
        };
        Line::Row {
            label: o.def.label.into(),
            value: text,
            values: choices(o),
            control,
            dim: o.env.is_some() || unused(s, o.def.key),
            pending: o.wanted != o.running && !matches!(o.when(s.live), When::Now | When::Reset),
        }
    }));
    let sel = list[at];
    let (help_title, help_text, options, notes) = if sel == SEE_ITEM {
        (
            "Background transparency".to_owned(),
            "How much of the game shows through the menu's background.".to_owned(),
            super::lookpaint::SEE_NAMES
                .iter()
                .enumerate()
                .map(|(i, n)| (n.to_string(), i == super::lookpaint::see_index()))
                .collect(),
            vec!["Takes effect at once.".to_owned()],
        )
    } else if sel == THEME_ITEM {
        (
            "Theme".to_owned(),
            "The painted menu's colours.".to_owned(),
            super::lookpaint::theme_names()
                .into_iter()
                .enumerate()
                .map(|(i, n)| (n, i == super::lookpaint::theme_index()))
                .collect(),
            vec!["Takes effect at once.".to_owned()],
        )
    } else if sel == STYLE_ITEM {
        let on = super::lookpaint::painted();
        (
            "Menu style".to_owned(),
            "The fork's own menu, or the painted look.".to_owned(),
            vec![("Painted".to_owned(), on), ("Classic".to_owned(), !on)],
            vec!["Takes effect at once.".to_owned()],
        )
    } else {
        let selected = &s.opts[sel];
        let info = if let Some((ref text, _)) = selected.env {
            format!("Set by the launch environment: {text}.")
        } else if s.manager.is_none() && selected.def.target.in_block() {
            "No hooks for this build: the title's settings are not changed.".into()
        } else {
            file::when(selected.when(s.live)).to_owned()
        };
        let mut notes = vec![info];
        if matches!(selected.def.key, "scaling_mode" | "upscaler_mode") {
            let (w, h) = menu_output_size(s);
            notes.push(format!(
                "Output: {w} × {h}. Each value shows the render size it gives."
            ));
            if unused(s, selected.def.key) {
                notes.push(unused_note(selected.def.key).to_owned());
            }
        }
        (
            selected.def.label.to_owned(),
            selected.def.about.to_owned(),
            choices(selected)
                .into_iter()
                .enumerate()
                .map(|(i, text)| (text, i == index(selected.wanted)))
                .collect(),
            notes,
        )
    };
    let words = View::english_words();
    View {
        chinese: false,
        title: "OCEAN DRIVE".into(),
        tabs: ts.iter().map(|t| t.name.to_owned()).collect(),
        tab: page,
        lines,
        picked: at + 1,
        help_title,
        help_text,
        options,
        choosing: s.menu.edit,
        notes,
        foot_note: s.menu.note.clone(),
        pad: s.menu.pad,
        ask_reset: s.menu.ask_reset,
        see: super::lookpaint::see_percent(),
        text: 1.0,
        words,
    }
}
