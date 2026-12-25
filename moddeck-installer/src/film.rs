//! Plays the site's screencasts. The format (see tools/pack.py) stores each frame as
//! a handful of JPEG rectangles covering only what changed since the previous frame.
use crate::gfx::Scaler;
use crate::jpeg;

static FILM: &[u8] = include_bytes!("../assets/film.bin");
/// Seconds of cross-fade between clips.
const FADE: f32 = 0.45;

fn u16_at(at: usize) -> usize {
    u16::from_le_bytes([FILM[at], FILM[at + 1]]) as usize
}
fn u32_at(at: usize) -> usize {
    u16_at(at) | u16_at(at + 2) << 16
}

struct Clip {
    frames: usize,
    start: usize,
}

pub struct Film {
    pub size: (usize, usize),
    fps: f32,
    clips: Vec<Clip>,
    /// The clip on screen, its next frame to decode and where that frame is stored.
    pub clip: usize,
    next: usize,
    at: usize,
    time: f32,
    source: Vec<u32>,
    scaler: Option<Scaler>,
    target: (usize, usize),
    view: Vec<u32>,
    previous: Vec<u32>,
    fade: f32,
}

impl Film {
    pub fn new() -> Film {
        assert_eq!(&FILM[..4], b"MDF1");
        let size = (u16_at(4), u16_at(6));
        let count = u16_at(10);
        let mut start = 12 + count * 8;
        let clips: Vec<Clip> = (0..count)
            .map(|i| {
                let clip = Clip { frames: u32_at(12 + i * 8), start };
                start += u32_at(16 + i * 8);
                clip
            })
            .collect();
        Film {
            size,
            fps: u16_at(8) as f32,
            at: clips[0].start,
            clips,
            clip: 0,
            next: 0,
            time: 0.0,
            source: vec![0xff000000; size.0 * size.1],
            scaler: None,
            target: (0, 0),
            view: Vec::new(),
            previous: Vec::new(),
            fade: 1.0,
        }
    }

    /// Length of the whole playlist in seconds.
    pub fn duration(&self) -> f32 {
        self.clips.iter().map(|c| c.frames).sum::<usize>() as f32 / self.fps
    }

    #[cfg(test)]
    fn count(&self) -> usize {
        self.clips.len()
    }

    pub fn resize(&mut self, target: (usize, usize)) {
        if self.target != target {
            self.target = target;
            let mut scaler = Scaler::new(self.size, target);
            self.view = vec![0xff000000; target.0 * target.1];
            scaler.update(&self.source, &mut self.view, (0, 0, self.size.0, self.size.1));
            self.scaler = Some(scaler);
            self.fade = 1.0;
        }
    }

    pub fn show(&mut self, clip: usize) {
        self.previous.clone_from(&self.view);
        self.fade = 0.0;
        self.clip = clip % self.clips.len();
        self.next = 0;
        self.at = self.clips[self.clip].start;
        self.time = 0.0;
    }

    pub fn advance(&mut self, dt: f32) {
        self.time += dt;
        self.fade = (self.fade + dt / FADE).min(1.0);
        if self.time * self.fps >= self.clips[self.clip].frames as f32 {
            self.show(self.clip + 1);
        }
        while self.next < self.clips[self.clip].frames && self.next as f32 <= self.time * self.fps {
            self.decode_next();
        }
    }

    fn decode_next(&mut self) {
        let parts = u16_at(self.at);
        self.at += 2;
        for _ in 0..parts {
            let at = self.at;
            let area = (u16_at(at), u16_at(at + 2), u16_at(at + 4), u16_at(at + 6));
            let length = u32_at(at + 8);
            self.at = at + 12 + length;
            let offset = area.1 * self.size.0 + area.0;
            let decoded = jpeg::decode(&FILM[at + 12..self.at], &mut self.source[offset..], self.size.0, (area.2, area.3));
            if let (true, Some(scaler)) = (decoded, &mut self.scaler) {
                scaler.update(&self.source, &mut self.view, area);
            }
        }
        self.next += 1;
    }

    /// The current picture and, during a cross-fade, the previous one under it.
    pub fn layers(&self) -> (Option<&[u32]>, &[u32], f32) {
        let fading = self.fade < 1.0 && self.previous.len() == self.view.len();
        let t = self.fade * self.fade * (3.0 - 2.0 * self.fade);
        (fading.then_some(&self.previous[..]), &self.view, if fading { t } else { 1.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frame_of_the_film_decodes() {
        let _gdi = jpeg::start();
        let mut film = Film::new();
        film.resize((904, 468));
        for clip in 0..film.count() {
            film.show(clip);
            for _ in 0..film.clips[clip].frames {
                film.decode_next();
            }
            let end = film.clips.get(clip + 1).map_or(FILM.len(), |c| c.start);
            assert_eq!(film.at, end);
        }
        assert!((50.0..70.0).contains(&film.duration()));
    }
}
