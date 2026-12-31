#[cfg(windows)]
pub fn get_now_playing_text() -> Option<String> {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };

    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .get()
        .ok()?;
    let mut chosen = None;
    if let Ok(sessions) = mgr.GetSessions() {
        for s in sessions {
            if let Ok(pb) = s.GetPlaybackInfo() {
                if let Ok(st) = pb.PlaybackStatus() {
                    if st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing {
                        chosen = Some(s);
                        break;
                    }
                }
            }
        }
    }
    let session = chosen.or_else(|| mgr.GetCurrentSession().ok())?;
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let title = props.Title().ok()?.to_string();
    let artist = props.Artist().ok().map(|s| s.to_string()).unwrap_or_default();
    let t = title.trim();
    let a = artist.trim();
    if t.is_empty() && a.is_empty() {
        return None;
    }
    let combined = if a.is_empty() {
        t.to_string()
    } else if t.is_empty() {
        a.to_string()
    } else {
        format!("{a} - {t}")
    };
    Some(sanitize_oled_ascii(&combined))
}

#[cfg(not(windows))]
pub fn get_now_playing_text() -> Option<String> {
    None
}

fn sanitize_oled_ascii(s: &str) -> String {
    let mut out = String::with_capacity(61);
    for c in s.chars() {
        let mapped = match c {
            '\u{2013}' | '\u{2014}' => '-',
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201C}' | '\u{201D}' => '"',
            c if c.is_ascii() && (c as u8) >= 0x20 && (c as u8) <= 0x7E => c,
            _ => ' ',
        };
        if out.len() >= 60 {
            break;
        }
        out.push(mapped);
    }
    out.trim().to_string()
}
