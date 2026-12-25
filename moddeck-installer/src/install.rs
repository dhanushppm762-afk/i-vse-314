//! PLACEHOLDER. Nothing here touches the disk or the registry. This build plays a
//! scripted "installation" that runs for about a hundred seconds — with a long pause
//! and a burst of speed, like a real one — and then fails at 70%, as a demo of the
//! error screen. To make it real, start the work on a thread in `Install::start`,
//! report the true fraction from `progress`, and drop `FAIL_AT`.
use std::time::Instant;

/// The installation stops with an error once progress reaches this point.
pub const FAIL_AT: f32 = 0.70;

/// (seconds, progress) along the scripted run. Linear between points, so the flat
/// stretches read as pauses and the steep ones as bursts. ~105 s to the failure.
const KEYS: [(f32, f32); 12] = [
    (0.0, 0.0),
    (5.0, 0.09),
    (15.0, 0.18),
    (24.0, 0.225),
    (34.0, 0.235), // a long, nearly-stalled stretch: "Preparing files"
    (50.0, 0.26),
    (56.0, 0.30),
    (61.0, 0.52), // a sudden burst
    (70.0, 0.58),
    (82.0, 0.63),
    (96.0, 0.685),
    (105.0, 0.70),
];

pub struct Install {
    started: Instant,
    speed: f32,
}

impl Install {
    pub fn start(folder: &str) -> Install {
        let _ = folder;
        // For previewing the flow quickly; left at 1 in normal use.
        let speed = std::env::var("MODDECK_SPEED").ok().and_then(|v| v.parse().ok()).filter(|v: &f32| *v > 0.0).unwrap_or(1.0);
        Install { started: Instant::now(), speed }
    }

    /// 0.0 to FAIL_AT. The interface stops the run once it reaches FAIL_AT.
    pub fn progress(&self) -> f32 {
        at(self.started.elapsed().as_secs_f32() * self.speed)
    }
}

fn at(t: f32) -> f32 {
    let last = KEYS.len() - 2;
    let seg = KEYS.windows(2).position(|w| t < w[1].0).unwrap_or(last);
    let (a, b) = (KEYS[seg], KEYS[seg + 1]);
    let k = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    (a.1 + (b.1 - a.1) * k).min(FAIL_AT)
}

/// The drive root ("C:\") if this is a full path to a folder the program could go into.
pub fn drive_of(path: &str) -> Option<String> {
    let mut chars = path.chars();
    let letter = chars.next().filter(char::is_ascii_alphabetic)?;
    let rest = chars.as_str().strip_prefix(':')?;
    let folders = rest.strip_prefix(['\\', '/'])?;
    let valid = |name: &str| !name.is_empty() && !name.ends_with(['.', ' ']) && !name.contains(|c: char| c < ' ' || r#"<>:"|?*"#.contains(c));
    let trimmed = folders.strip_suffix(['\\', '/']).unwrap_or(folders);
    trimmed.split(['\\', '/']).all(valid).then(|| format!("{}:\\", letter.to_ascii_uppercase()))
}

/// Picking "D:\Apps" means "D:\Apps\Moddeck", as in any Windows installer.
pub fn inside(folder: &str) -> String {
    let folder = folder.trim_end_matches('\\');
    match folder.rsplit('\\').next() {
        Some(last) if last.eq_ignore_ascii_case("Moddeck") => folder.to_string(),
        _ => format!("{folder}\\Moddeck"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_rises_steadily_to_the_failure_point() {
        let v: Vec<f32> = (0..=1300).map(|i| at(i as f32 * 0.1)).collect();
        assert!(v.windows(2).all(|w| w[1] >= w[0] - 1e-6), "never goes backward");
        assert_eq!(v[0], 0.0);
        assert!((at(105.0) - FAIL_AT).abs() < 1e-6 && at(300.0) == FAIL_AT, "caps at the failure point");
        assert!(at(10.0) < 0.2 && at(40.0) < 0.26 && at(61.0) > 0.5, "a slow stretch then a burst");
    }

    #[test]
    fn paths() {
        for good in [r"C:\Program Files\Moddeck", r"d:\Игры\Moddeck\", "E:/apps"] {
            assert!(drive_of(good).is_some(), "{good}");
        }
        for bad in ["", "Moddeck", r"C:\", "C:", r"C:Moddeck", r"C:\a\\b", r"C:\a?b", r"C:\a. ", r"\\server\share", r"1:\a"] {
            assert!(drive_of(bad).is_none(), "{bad}");
        }
        assert_eq!(drive_of(r"d:\x").unwrap(), r"D:\");
        assert_eq!(inside(r"D:\"), r"D:\Moddeck");
        assert_eq!(inside(r"D:\Apps"), r"D:\Apps\Moddeck");
        assert_eq!(inside(r"C:\moddeck"), r"C:\moddeck");
    }
}
