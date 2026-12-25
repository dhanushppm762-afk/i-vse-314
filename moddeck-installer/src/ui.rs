//! The three screens. Everything here is in logical pixels of a 960 x 640 window.
use crate::film::Film;
use crate::font::{Fonts, Style, Weight};
use crate::gfx::{Canvas, Color, Mask, Rect, Scaler};
use crate::install::{drive_of, Install, FAIL_AT};
use crate::{jpeg, shapes, win};

pub const WIDTH: f32 = 960.0;
pub const HEIGHT: f32 = 640.0;
const BAR: f32 = 44.0;

// site.css
const INK: Color = Color(0xfaf9ffff);
const MUTED: Color = Color(0xb0aebdff);
const ACCENT: Color = Color(0xc9b4ffff);
const MARK: Color = Color(0xd4c3ffff);
const ON_LIGHT: Color = Color(0x101018ff);
const PRIMARY_HOVER: Color = Color(0xe6dbffff);
const PRIMARY_GLOW: Color = Color(0xbaa0ffff);
const PANEL: Color = Color(0x0d0b13e6);
const PANEL_LINE: Color = Color(0xc4b2ff2e);
const GLASS_LINE: Color = Color(0xefdeff36);
const FOCUS: Color = Color(0xded0ffff);
const HALO: Color = Color(0xb29affff);
const TICK_ON: Color = Color(0xc1a8ffff);
const TICK_OFF: Color = Color(0xffffff1c);
const TICK_GLOW: Color = Color(0xa07affff);
const WARNING: Color = Color(0xffb08aff);

const FILM: Rect = Rect::new(28.0, 50.0, 904.0, 468.0);
const FIELD: Rect = Rect::new(190.0, 292.0, 580.0, 58.0);
const TICKS: usize = 50;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Welcome,
    Folder,
    Progress,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Id {
    Minimize,
    Close,
    Start,
    Field,
    Browse,
    Back,
    Install,
    TryAgain,
    Dismiss,
}

/// Something only the window can do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Minimize,
    Close,
    Browse,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Cursor {
    Arrow,
    Hand,
    Text,
}

pub enum Key {
    Left,
    Right,
    Home,
    End,
    Backspace,
    Delete,
    Tab,
    Enter,
    Space,
    SelectAll,
    Copy,
    Cut,
    Paste,
}

pub struct Ui {
    scale: f32,
    canvas: Canvas,
    backdrop: Vec<u32>,
    space: (Vec<u32>, usize, usize),
    /// Glows behind the logo, the folder form and the film.
    glows: [Mask; 3],
    fonts: Fonts,
    film: Film,
    screen: Screen,
    leaving: Option<Screen>,
    /// Seconds since launch and since the current screen appeared.
    time: f32,
    entered: f32,
    mouse: (f32, f32),
    pressed: Option<Id>,
    focus: Option<Id>,
    keyboard: bool,
    hover: [f32; 9],
    path: Vec<char>,
    caret: usize,
    anchor: usize,
    scroll: f32,
    typed_at: f32,
    free: Option<u64>,
    install: Option<Install>,
    shown_progress: f32,
    /// When progress first reached the failure point, so the error can follow after a beat.
    reached_at: Option<f32>,
}

/// The site's cubic-bezier(.2, .75, .25, 1), close enough to the eye.
fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}

fn style(weight: Weight, size: f32, tracking: f32) -> Style {
    Style { weight, size, tracking, tabular: false }
}

impl Ui {
    pub fn new(scale: f32) -> Ui {
        let (w, h) = (1920, 1280);
        let mut space = vec![0xff060609; w * h];
        jpeg::decode(include_bytes!("../assets/space.jpg"), &mut space, w, (w, h));
        let mut ui = Ui {
            scale,
            canvas: Canvas::new(1, 1),
            backdrop: Vec::new(),
            space: (space, w, h),
            glows: [(); 3].map(|_| Mask::fill(&[])),
            fonts: Fonts::new(win::system_font()),
            film: Film::new(),
            screen: Screen::Welcome,
            leaving: None,
            time: 0.0,
            entered: 0.0,
            mouse: (-1.0, -1.0),
            pressed: None,
            focus: None,
            keyboard: false,
            hover: [0.0; 9],
            path: Vec::new(),
            caret: 0,
            anchor: 0,
            scroll: 0.0,
            typed_at: 0.0,
            free: None,
            install: None,
            shown_progress: 0.0,
            reached_at: None,
        };
        ui.set_path(&win::default_folder());
        ui.set_scale(scale);
        ui
    }

    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
        let (w, h) = ((WIDTH * scale).round() as usize, (HEIGHT * scale).round() as usize);
        self.canvas = Canvas::new(w, h);
        self.backdrop = vec![0; w * h];
        let (space, sw, sh) = &self.space;
        Scaler::new((*sw, *sh), (w, h)).update(space, &mut self.backdrop, (0, 0, *sw, *sh));
        let film = self.film_rect();
        self.film.resize((film.2, film.3));
        let frame = Rect::new(film.0 as f32, film.1 as f32, film.2 as f32, film.3 as f32);
        let halo = |y: f32, rx: f32, ry: f32| self.canvas.halo_mask(WIDTH / 2.0 * scale, y * scale, rx * scale, ry * scale, -0.45);
        self.glows = [halo(278.0, 430.0, 250.0), halo(330.0, 480.0, 270.0), self.canvas.glow_mask(frame, 20.0 * scale, 44.0 * scale)];
    }

    pub fn pixels(&self) -> (&[u32], usize, usize) {
        (&self.canvas.px, self.canvas.w, self.canvas.h)
    }

    pub fn folder(&self) -> String {
        self.path.iter().collect()
    }

    pub fn set_path(&mut self, path: &str) {
        self.path = path.chars().collect();
        self.caret = self.path.len();
        self.anchor = self.caret;
        self.path_changed();
    }

    fn path_changed(&mut self) {
        self.typed_at = self.time;
        self.free = drive_of(&self.folder()).and_then(|d| win::free_space(&d));
    }

    // ---- Controls -------------------------------------------------------------------

    fn controls(&self) -> Vec<(Id, Rect)> {
        let mut all = vec![
            (Id::Minimize, Rect::new(WIDTH - 92.0, 0.0, 46.0, BAR)),
            (Id::Close, Rect::new(WIDTH - 46.0, 0.0, 46.0, BAR)),
        ];
        match self.screen {
            Screen::Welcome => all.push((Id::Start, Rect::new(WIDTH / 2.0 - 84.0, 366.0, 168.0, 58.0))),
            Screen::Folder => all.extend([
                (Id::Field, Rect::new(FIELD.x, FIELD.y, FIELD.w - 112.0, FIELD.h)),
                (Id::Browse, Rect::new(FIELD.x + FIELD.w - 104.0, FIELD.y + 8.0, 96.0, 42.0)),
                (Id::Back, Rect::new(FIELD.x + FIELD.w - 258.0, 424.0, 100.0, 54.0)),
                (Id::Install, Rect::new(FIELD.x + FIELD.w - 146.0, 424.0, 146.0, 54.0)),
            ]),
            Screen::Progress => {}
            Screen::Failed => all.extend([
                (Id::Dismiss, Rect::new(WIDTH / 2.0 - 8.0 - 118.0, 440.0, 118.0, 54.0)),
                (Id::TryAgain, Rect::new(WIDTH / 2.0 + 8.0, 440.0, 150.0, 54.0)),
            ]),
        }
        all
    }

    fn enabled(&self, id: Id) -> bool {
        id != Id::Install || self.free.is_some()
    }

    fn hit(&self, x: f32, y: f32) -> Option<Id> {
        self.controls().into_iter().find(|(id, r)| r.contains(x, y) && self.enabled(*id)).map(|(id, _)| id)
    }

    /// Empty parts of the title bar move the window.
    pub fn is_drag_area(&self, x: f32, y: f32) -> bool {
        y < BAR && self.hit(x, y).is_none()
    }

    pub fn cursor(&self) -> Cursor {
        match self.hit(self.mouse.0, self.mouse.1) {
            Some(Id::Field) => Cursor::Text,
            Some(Id::Minimize | Id::Close) | None => Cursor::Arrow,
            Some(_) => Cursor::Hand,
        }
    }

    fn go(&mut self, screen: Screen) {
        self.leaving = Some(self.screen);
        self.screen = screen;
        self.entered = self.time;
        self.focus = None;
        self.pressed = None;
        if screen == Screen::Folder {
            self.path_changed();
        }
        if screen == Screen::Progress {
            self.install = Some(Install::start(&self.folder()));
            self.shown_progress = 0.0;
            self.reached_at = None;
            self.film.show(0);
        }
    }

    fn activate(&mut self, id: Id) -> Option<Action> {
        if !self.enabled(id) {
            return None;
        }
        match id {
            Id::Minimize => return Some(Action::Minimize),
            Id::Close | Id::Dismiss => return Some(Action::Close),
            Id::Browse => return Some(Action::Browse),
            Id::Start => self.go(Screen::Folder),
            Id::Back => self.go(Screen::Welcome),
            Id::Install => self.go(Screen::Progress),
            Id::TryAgain => self.go(Screen::Folder),
            Id::Field => {}
        }
        None
    }

    pub fn mouse_move(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
        if self.pressed == Some(Id::Field) {
            self.caret = self.char_at(x);
            self.typed_at = self.time;
        }
    }

    pub fn mouse_down(&mut self, x: f32, y: f32, shift: bool, double: bool) {
        self.mouse = (x, y);
        self.keyboard = false;
        self.pressed = self.hit(x, y);
        self.focus = self.pressed.filter(|id| *id == Id::Field);
        if self.focus.is_some() {
            self.caret = self.char_at(x);
            if double {
                (self.anchor, self.caret) = (0, self.path.len());
                self.pressed = None;
            } else if !shift {
                self.anchor = self.caret;
            }
            self.typed_at = self.time;
        }
    }

    pub fn mouse_up(&mut self, x: f32, y: f32) -> Option<Action> {
        let pressed = self.pressed.take()?;
        (self.hit(x, y) == Some(pressed)).then(|| self.activate(pressed))?
    }

    // ---- Keyboard and the path field ------------------------------------------------

    pub fn key(&mut self, key: Key, shift: bool) -> Option<Action> {
        let editing = self.focus == Some(Id::Field);
        match key {
            Key::Tab => {
                let order: Vec<Id> = self.controls().into_iter().map(|c| c.0).filter(|&id| self.enabled(id)).skip(2).collect();
                if order.is_empty() {
                    return None;
                }
                let n = order.len();
                let at = order.iter().position(|&id| Some(id) == self.focus);
                self.focus = Some(order[match (at, shift) {
                    (Some(i), false) => (i + 1) % n,
                    (Some(i), true) => (i + n - 1) % n,
                    (None, false) => 0,
                    (None, true) => n - 1,
                }]);
                self.keyboard = true;
                if self.focus == Some(Id::Field) {
                    (self.anchor, self.caret) = (0, self.path.len());
                }
            }
            Key::Enter => {
                let default = match self.screen {
                    Screen::Welcome => Id::Start,
                    Screen::Folder => Id::Install,
                    Screen::Progress => return None,
                    Screen::Failed => Id::TryAgain,
                };
                return self.activate(self.focus.filter(|&id| id != Id::Field).unwrap_or(default));
            }
            Key::Space => {
                let id = self.focus.filter(|&id| id != Id::Field)?;
                return self.activate(id);
            }
            _ if !editing => {}
            Key::Left | Key::Right | Key::Home | Key::End => {
                let (low, high) = self.selection();
                let to = match key {
                    Key::Left if low != high && !shift => low,
                    Key::Right if low != high && !shift => high,
                    Key::Left => self.caret.saturating_sub(1),
                    Key::Right => (self.caret + 1).min(self.path.len()),
                    Key::Home => 0,
                    _ => self.path.len(),
                };
                self.caret = to;
                if !shift {
                    self.anchor = to;
                }
                self.typed_at = self.time;
            }
            Key::Backspace | Key::Delete => {
                if self.caret == self.anchor {
                    self.anchor = match key {
                        Key::Backspace => self.caret.saturating_sub(1),
                        _ => (self.caret + 1).min(self.path.len()),
                    };
                }
                self.insert("");
            }
            Key::SelectAll => (self.anchor, self.caret) = (0, self.path.len()),
            Key::Copy | Key::Cut => {
                let (low, high) = self.selection();
                if low != high {
                    win::set_clipboard(&self.path[low..high].iter().collect::<String>());
                    if matches!(key, Key::Cut) {
                        self.insert("");
                    }
                }
            }
            Key::Paste => {
                let text = win::clipboard().unwrap_or_default();
                // Explorer's "Copy as path" adds quotes.
                self.insert(text.trim().trim_matches('"'));
            }
        }
        None
    }

    pub fn character(&mut self, c: char) {
        if self.focus == Some(Id::Field) && c >= ' ' && c != '\u{7f}' {
            self.insert(c.encode_utf8(&mut [0; 4]));
        }
    }

    fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    fn insert(&mut self, text: &str) {
        let (low, high) = self.selection();
        let room = 240usize.saturating_sub(self.path.len() - (high - low));
        let new: Vec<char> = text.chars().filter(|c| *c >= ' ').take(room).collect();
        self.caret = low + new.len();
        self.anchor = self.caret;
        self.path.splice(low..high, new);
        self.path_changed();
    }

    fn field_style(&self) -> Style {
        style(Weight::Regular, 16.5 * self.scale, -0.01)
    }

    /// Logical x offset of the caret before character `i`.
    fn offset(&self, i: usize) -> f32 {
        self.fonts.width(self.field_style(), &self.path[..i].iter().collect::<String>()) / self.scale
    }

    fn char_at(&self, x: f32) -> usize {
        let x = x - FIELD.x - 54.0 + self.scroll;
        (0..=self.path.len()).min_by(|&a, &b| (self.offset(a) - x).abs().total_cmp(&(self.offset(b) - x).abs())).unwrap_or(0)
    }

    // ---- Animation ------------------------------------------------------------------

    pub fn tick(&mut self, dt: f32) {
        self.time += dt;
        let over = self.hit(self.mouse.0, self.mouse.1);
        for (id, _) in self.controls() {
            let on = over == Some(id) && self.pressed.map_or(true, |p| p == id);
            let h = &mut self.hover[id as usize];
            *h += (on as u8 as f32 - *h) * (1.0 - (-dt * 13.0).exp());
        }
        if self.time - self.entered > 0.8 {
            self.leaving = None;
        }
        if self.screen == Screen::Progress {
            self.film.advance(dt);
            if let Some(install) = &self.install {
                let real = install.progress();
                self.shown_progress += (real - self.shown_progress) * (1.0 - (-dt * 8.0).exp());
                if real >= FAIL_AT && self.reached_at.is_none() {
                    self.reached_at = Some(self.time);
                }
                if let Some(at) = self.reached_at {
                    self.shown_progress = self.shown_progress.max(FAIL_AT);
                    // Hold at 70% for a beat so the stall is felt, then the error appears.
                    if self.time - at > 1.2 {
                        self.go(Screen::Failed);
                    }
                }
            }
        }
        if self.screen == Screen::Folder {
            let room = FIELD.w - 112.0 - 54.0 - 12.0;
            let (at, all) = (self.offset(self.caret), self.offset(self.path.len()));
            self.scroll = self.scroll.min(at).max(at - room).min((all - room).max(0.0));
        }
        self.draw();
    }

    // ---- Drawing --------------------------------------------------------------------

    fn film_rect(&self) -> (usize, usize, usize, usize) {
        let p = |v: f32| (v * self.scale).round() as usize;
        (p(FILM.x), p(FILM.y), p(FILM.w), p(FILM.h))
    }

    fn rect(&self, r: Rect) -> Rect {
        let s = self.scale;
        let (x, y) = ((r.x * s).round(), (r.y * s).round());
        Rect::new(x, y, ((r.x + r.w) * s).round() - x, ((r.y + r.h) * s).round() - y)
    }

    fn text(&mut self, st: Style, x: f32, y: f32, color: Color, text: &str) -> f32 {
        let s = self.scale;
        let st = Style { size: st.size * s, ..st };
        self.fonts.draw(&mut self.canvas, st, x * s, y * s, color, text) / s
    }

    fn width(&self, st: Style, text: &str) -> f32 {
        self.fonts.width(Style { size: st.size * self.scale, ..st }, text) / self.scale
    }

    /// The mark, `height` logical pixels tall. `intro` runs 0..1 and slides the bars in.
    fn mark(&mut self, x: f32, y: f32, height: f32, intro: f32) {
        let k = height / 28.1 * self.scale;
        for (i, bar) in shapes::MARK.iter().enumerate() {
            let t = ease((intro - i as f32 * 0.14) / 0.72);
            let (dx, dy) = (-7.0 * (1.0 - t), 16.0 * (1.0 - t));
            let points = bar.iter().map(|p| ((p.0 + dx) * k + x * self.scale, (p.1 - 3.6 + dy) * k + y * self.scale)).collect();
            self.canvas.mask(&Mask::fill(&[points]), 0, 0, MARK.fade(t));
        }
    }

    fn draw(&mut self) {
        self.canvas.px.copy_from_slice(&self.backdrop);
        self.canvas.alpha = 1.0;
        let since = self.time - self.entered;
        if self.screen != Screen::Progress || self.leaving.is_some() {
            self.dust();
        }
        if let Some(old) = self.leaving {
            self.canvas.alpha = (1.0 - since / 0.2).max(0.0);
            if self.canvas.alpha > 0.0 {
                self.draw_screen(old, 0.0);
            }
            let t = (since - 0.14) / 0.6;
            self.canvas.alpha = ease(t);
            if t > 0.0 {
                self.draw_screen(self.screen, 20.0 * (1.0 - ease(t)));
            }
        } else {
            self.draw_screen(self.screen, 0.0);
        }
        self.canvas.alpha = 1.0;
        self.title_bar();
        if !win::ROUNDED.load(std::sync::atomic::Ordering::Relaxed) {
            let all = Rect::new(0.0, 0.0, self.canvas.w as f32, self.canvas.h as f32);
            self.canvas.outline(all, 0.0, 1.0, Color(0xefdeff24));
        }
    }

    fn title_bar(&mut self) {
        let s = self.scale;
        let brand = match (self.screen, self.leaving) {
            (Screen::Welcome, None) => 0.0,
            (Screen::Welcome, _) => 1.0 - ease((self.time - self.entered) / 0.3),
            (_, Some(Screen::Welcome)) => ease((self.time - self.entered - 0.14) / 0.6),
            _ => 1.0,
        };
        if brand > 0.0 {
            self.canvas.alpha = brand;
            self.mark(28.0, 17.0, 14.0, 9.0);
            self.text(style(Weight::Bold, 18.0, -0.05), 55.5, 30.0, INK, "Moddeck");
            self.canvas.alpha = 1.0;
        }
        let (min, close) = (self.hover[Id::Minimize as usize], self.hover[Id::Close as usize]);
        let r = self.rect(Rect::new(WIDTH - 92.0, 0.0, 46.0, BAR));
        self.canvas.rounded(r, 0.0, Color(0xffffff1c).fade(min));
        let r = self.rect(Rect::new(WIDTH - 46.0, 0.0, 46.0, BAR));
        self.canvas.rounded(r, 0.0, Color(0xc42b1cff).fade(close));
        let icon = |c: &mut Canvas, lines, x: f32, h: f32| {
            c.stroke(lines, (x - 8.0) * s, (BAR / 2.0 - 8.0) * s, s * 16.0 / 24.0, 1.15 * s, MUTED.mix(Color(0xffffffff), h))
        };
        icon(&mut self.canvas, shapes::MINIMIZE, WIDTH - 69.0, min);
        icon(&mut self.canvas, shapes::CLOSE, WIDTH - 23.0, close);
    }

    /// Slow specks of light, as in the site's first section.
    fn dust(&mut self) {
        let s = self.scale;
        for i in 0..34 {
            let rnd = |k: f32| ((i as f32 + 1.0) * k).fract();
            let phase = self.time / 9.0 + rnd(0.618);
            let swing = (phase * std::f32::consts::TAU).sin();
            let (x, y) = (rnd(0.7548777) * WIDTH + swing * 6.0, rnd(0.5698403) * HEIGHT + swing * 11.0);
            let a = 0.08 + 0.55 * (0.5 + 0.5 * (phase * std::f32::consts::TAU * 1.5 + i as f32).sin()).powi(2);
            let r = Rect::new((x - 0.75) * s, (y - 0.75) * s, 1.5 * s, 1.5 * s);
            self.canvas.glow(r, 0.75 * s, 5.0 * s, Color(0xc3b3ff66).fade(a));
            self.canvas.rounded(r, 0.75 * s, Color(0xdfd5ffff).fade(a));
        }
    }

    fn draw_screen(&mut self, screen: Screen, dy: f32) {
        match screen {
            Screen::Welcome => self.welcome(dy),
            Screen::Folder => self.folder_screen(dy),
            Screen::Progress => self.progress_screen(dy),
            Screen::Failed => self.failed(dy),
        }
    }

    fn welcome(&mut self, dy: f32) {
        // The intro plays once, right after launch.
        let intro = self.time / 1.1;
        let breath = 0.17 + 0.03 * (self.time * 0.9).sin();
        self.canvas.mask(&self.glows[0], 0, 0, HALO.fade(breath * ease(self.time / 1.6)));
        let st = style(Weight::Bold, 78.0, -0.052);
        let name = self.width(st, "Moddeck");
        let (mark, gap) = (76.0, 20.0);
        let x = (WIDTH - mark - gap - name) / 2.0;
        self.mark(x, 252.0 + dy, 52.0, intro);
        let t = ease((intro - 0.28) / 0.72);
        self.text(st, x + mark + gap + 12.0 * (1.0 - t), 304.0 + dy, INK.fade(t), "Moddeck");
        let alpha = self.canvas.alpha;
        let t = ease((intro - 0.5) / 0.7);
        self.canvas.alpha = alpha * t;
        self.button(Id::Start, dy + 14.0 * (1.0 - t), "Install", true);
        self.canvas.alpha = alpha;
    }

    fn folder_screen(&mut self, dy: f32) {
        let s = self.scale;
        self.canvas.mask(&self.glows[1], 0, 0, HALO.fade(0.1));
        self.text(style(Weight::Medium, 42.0, -0.045), FIELD.x - 1.5, 214.0 + dy, INK, "Choose where to install");
        self.text(style(Weight::Regular, 17.5, -0.014), FIELD.x, 254.0 + dy, MUTED, "Moddeck will be installed in the following folder.");

        let ok = self.free.is_some();
        let focused = self.focus == Some(Id::Field);
        let field = self.rect(Rect::new(FIELD.x, FIELD.y + dy, FIELD.w, FIELD.h));
        self.canvas.rounded(field, 18.0 * s, PANEL);
        let line = if !ok {
            WARNING.fade(0.6)
        } else if focused {
            ACCENT.fade(0.75)
        } else {
            PANEL_LINE.mix(Color(0xc4b2ff5c), self.hover[Id::Field as usize])
        };
        self.canvas.outline(field, 18.0 * s, s.max(1.0), line);
        self.canvas.stroke(shapes::FOLDER, (FIELD.x + 20.0) * s, (FIELD.y + dy + 18.0) * s, s * 22.0 / 24.0, 1.6 * s, ACCENT);

        let text_x = FIELD.x + 54.0;
        let clip = Rect::new((text_x - 1.0) * s, field.y, (FIELD.w - 112.0 - 54.0 - 8.0) * s, field.h);
        self.canvas.clip(Some(clip));
        let left = text_x - self.scroll;
        let (low, high) = self.selection();
        if focused && low != high {
            let (a, b) = (self.offset(low), self.offset(high));
            let r = self.rect(Rect::new(left + a, FIELD.y + dy + 16.0, b - a, 26.0));
            self.canvas.rounded(r, 4.0 * s, Color(0xba9af870));
        }
        let path = self.folder();
        let st = Style { size: 16.5, ..self.field_style() };
        self.text(st, left, FIELD.y + dy + 34.8, INK, &path);
        if focused && (self.time - self.typed_at) % 1.06 < 0.53 {
            let r = Rect::new(((left + self.offset(self.caret)) * s).round(), (FIELD.y + dy + 18.0) * s, (1.5 * s).round().max(1.0), 22.0 * s);
            self.canvas.rounded(r, 0.0, ACCENT);
        }
        self.canvas.clip(None);
        self.button(Id::Browse, dy, "Browse", false);

        let small = style(Weight::Regular, 14.5, -0.008);
        match (self.free, drive_of(&path)) {
            (Some(bytes), Some(drive)) => {
                let note = format!("{} free on {}", size_label(bytes), &drive[..2]);
                self.text(small, FIELD.x + 2.0, 379.0 + dy, MUTED, &note)
            }
            (_, Some(drive)) => {
                let note = format!("Drive {} isn’t available. Choose another folder.", &drive[..2]);
                self.text(small, FIELD.x + 2.0, 379.0 + dy, WARNING, &note)
            }
            _ => self.text(small, FIELD.x + 2.0, 379.0 + dy, WARNING, r"Enter a full path, such as C:\Program Files\Moddeck."),
        };
        self.button(Id::Back, dy, "Back", false);
        self.button(Id::Install, dy, "Install", true);
    }

    fn progress_screen(&mut self, dy: f32) {
        let s = self.scale;
        let (x, y, w, h) = self.film_rect();
        let y = y + (dy * s).round() as usize;
        let radius = 20.0 * s;
        let frame = Rect::new(x as f32, y as f32, w as f32, h as f32);
        self.canvas.mask(&self.glows[2], 0, (dy * s).round() as i32, Color(0x7b5cff30));
        let (under, picture, t) = self.film.layers();
        if let Some(under) = under {
            self.canvas.image(under, x, y, w, h, radius, 1.0);
        }
        self.canvas.image(picture, x, y, w, h, radius, t);
        self.canvas.outline(frame, radius, s.max(1.0), Color(0xffffff24));

        self.text(style(Weight::Medium, 24.0, -0.036), FILM.x, 552.0 + dy, INK, "Installing Moddeck");

        // Caption of the clip that is playing. Copied from the site.
        const CAPTIONS: [(&str, &str); 8] = [
            ("Desktop app", "Use all seven mods right inside Moddeck."),
            ("Imagemodd", "Turn a rough sketch into a detailed print."),
            ("Voicemodd", "Run a series of PC actions with one voice command."),
            ("Designmodd", "Turn a written brief into an editable layout."),
            ("Videomodd", "Bring a scene to life with natural motion and light."),
            ("Writemodd", "Give a generic draft your own voice."),
            ("Codemodd", "Build more features with fewer lines of code."),
            ("Learnmodd", "Study with illustrated quizzes and instant feedback."),
        ];
        let (name, about) = CAPTIONS[self.film.clip % CAPTIONS.len()];
        let small = style(Weight::Medium, 14.5, -0.01);
        let used = self.text(small, FILM.x + 0.5, 575.0 + dy, ACCENT.fade(t), name);
        self.text(Style { weight: Weight::Regular, ..small }, FILM.x + used + 9.0, 575.0 + dy, MUTED.fade(t), about);

        let st = Style { tabular: true, ..style(Weight::Medium, 34.0, -0.04) };
        let value = format!("{}%", (self.shown_progress * 100.0).floor().min(99.0));
        let width = self.width(st, &value);
        self.text(st, FILM.x + FILM.w - width - 1.0, 571.0 + dy, INK, &value);
        self.ticks(dy);
    }

    /// The progress bar: the site's launch meter in a single row.
    fn ticks(&mut self, dy: f32) {
        let s = self.scale;
        let gap = 6.0;
        let w = (FILM.w - gap * (TICKS - 1) as f32) / TICKS as f32;
        let filled = self.shown_progress * TICKS as f32;
        // A highlight runs along the filled part.
        let wave = (self.time * 0.42).fract() * (filled + 12.0) - 4.0;
        for i in 0..TICKS {
            let r = Rect::new((FILM.x + i as f32 * (w + gap)) * s, (594.0 + dy) * s, w * s, 20.0 * s);
            let on = ease(filled - i as f32) * if filled > i as f32 { 1.0 } else { 0.0 };
            let near = (1.0 - (i as f32 - wave).abs() / 4.0).clamp(0.0, 1.0);
            let shine = near * near * on;
            self.canvas.rounded(r, 4.0 * s, TICK_OFF);
            if on > 0.0 {
                self.canvas.glow(r, 4.0 * s, 11.0 * s, TICK_GLOW.fade(on * (0.42 + 0.35 * shine)));
                self.canvas.rounded(r, 4.0 * s, TICK_ON.mix(Color(0xf4eeffff), shine).fade(on));
            }
        }
    }

    fn centered(&mut self, st: Style, y: f32, color: Color, text: &str) {
        let x = (WIDTH - self.width(st, text)) / 2.0;
        self.text(st, x, y, color, text);
    }

    /// The error screen, shown when the install stops at 70%.
    fn failed(&mut self, dy: f32) {
        let s = self.scale;
        let red = Color(0xf05a4dff);
        self.canvas.mask(&self.glows[0], 0, 0, red.fade(0.05));
        let d = 84.0;
        let icon = self.rect(Rect::new(WIDTH / 2.0 - d / 2.0, 150.0 + dy, d, d));
        self.canvas.glow(icon, icon.h / 2.0, 26.0 * s, red.fade(0.45));
        self.canvas.rounded(icon, icon.h / 2.0, red);
        self.canvas.outline(icon, icon.h / 2.0, s.max(1.0), Color(0xffffff3a));
        let sc = s * 40.0 / 24.0;
        let gx = WIDTH / 2.0 * s - 12.0 * sc;
        let gy = (150.0 + dy + d / 2.0) * s - 12.0 * sc;
        self.canvas.stroke(shapes::CLOSE, gx, gy, sc, 3.2 * s, Color(0xffffffff));
        self.centered(style(Weight::Medium, 31.0, -0.04), 286.0 + dy, INK, "Installation failed");
        self.centered(style(Weight::Regular, 17.0, -0.015), 320.0 + dy, MUTED, "Moddeck could not be installed.");
        self.centered(style(Weight::Regular, 17.0, -0.015), 346.0 + dy, MUTED, "Some files could not be written to the folder you chose.");
        self.centered(style(Weight::Regular, 14.0, 0.0), 384.0 + dy, Color(0x8c899bff), "Error code: 0x80070643");
        self.button(Id::Dismiss, dy, "Close", false);
        self.button(Id::TryAgain, dy, "Try again", true);
    }

    fn button(&mut self, id: Id, dy: f32, label: &str, primary: bool) {
        let s = self.scale;
        // While a screen fades out its buttons are no longer in `controls`.
        let current = self.screen;
        let owner = match id {
            Id::Start => Screen::Welcome,
            Id::TryAgain | Id::Dismiss => Screen::Failed,
            _ => Screen::Folder,
        };
        self.screen = owner;
        let place = self.controls().into_iter().find(|c| c.0 == id);
        self.screen = current;
        let Some((_, r)) = place else { return };
        let hover = self.hover[id as usize];
        let down = self.pressed == Some(id) && self.hit(self.mouse.0, self.mouse.1) == Some(id);
        let shrink = if down { r.h * 0.03 } else { 0.0 };
        let r = Rect::new(r.x, r.y + dy - 2.0 * hover * (!down) as u8 as f32, r.w, r.h).grow(-shrink);
        let pill = Rect::new(r.x * s, r.y * s, r.w * s, r.h * s);
        let radius = pill.h / 2.0;
        let alpha = self.canvas.alpha;
        if !self.enabled(id) {
            self.canvas.alpha *= 0.4;
        }
        let color = if primary {
            self.canvas.glow(pill, radius, 30.0 * s, PRIMARY_GLOW.fade(0.07 + 0.3 * hover));
            self.canvas.rounded(pill, radius, INK.mix(PRIMARY_HOVER, hover));
            ON_LIGHT
        } else {
            self.canvas.rounded(pill, radius, Color(0xffffff0c).mix(Color(0xffffff1e), hover));
            self.canvas.outline(pill, radius, s.max(1.0), GLASS_LINE.mix(Color(0xf2e7ff7d), hover));
            INK
        };
        if self.keyboard && self.focus == Some(id) {
            self.canvas.outline(pill.grow(5.0 * s), radius + 5.0 * s, 2.0 * s, FOCUS);
        }
        let size = if id == Id::Browse { 15.0 } else { 17.5 };
        let st = style(Weight::Medium, size, -0.02);
        let icon = if id == Id::Start { 30.0 } else { 0.0 };
        let x = r.x + (r.w - self.width(st, label) - icon) / 2.0;
        if icon > 0.0 {
            self.canvas.stroke(shapes::DOWNLOAD, x * s, (r.y + r.h / 2.0 - 10.5) * s, s * 21.0 / 24.0, 1.8 * s, color);
        }
        self.text(st, x + icon, r.y + r.h / 2.0 + size * 0.34, color, label);
        self.canvas.alpha = alpha;
    }
}


fn size_label(bytes: u64) -> String {
    let gb = bytes as f64 / (1u64 << 30) as f64;
    match gb {
        g if g >= 1024.0 => format!("{:.2} TB", g / 1024.0),
        g if g >= 100.0 => format!("{g:.0} GB"),
        g if g >= 1.0 => format!("{g:.1} GB"),
        g => format!("{:.0} MB", g * 1024.0),
    }
}
