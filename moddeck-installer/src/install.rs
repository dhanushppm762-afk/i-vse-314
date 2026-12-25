//! PLACEHOLDER. Nothing here touches the disk or the registry: "installation" is a timer.
//! To make it real, start the work in `Install::start` (on a thread) and report the
//! actual fraction from `progress`. The interface needs nothing else.
use std::time::Instant;

pub struct Install {
    started: Instant,
    seconds: f32,
}

impl Install {
    /// `folder` is the one the user chose. `seconds` is how long the fake progress takes.
    pub fn start(folder: &str, seconds: f32) -> Install {
        let _ = folder;
        Install { started: Instant::now(), seconds }
    }

    /// 0.0 to 1.0, where 1.0 means finished.
    pub fn progress(&self) -> f32 {
        curve(self.started.elapsed().as_secs_f32() / self.seconds)
    }
}

/// Speeds up and slows down a little, like real copying does, but never goes back.
fn curve(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t + 0.024 * (t * std::f32::consts::TAU * 4.0).sin()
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
    fn progress_only_moves_forward() {
        let values: Vec<f32> = (0..=1000).map(|i| curve(i as f32 / 1000.0)).collect();
        assert!(values.windows(2).all(|v| v[1] >= v[0]));
        assert!(values[0] == 0.0 && values[999] < 1.0 && curve(5.0) > 0.99999);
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
