// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "tkpch04/open-ks01";

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag: String,
    pub html_url: String,
    pub exe_url: Option<String>,
    pub ekf_url: Option<String>,
    pub notes: String,
}

#[derive(Debug, Clone)]
pub struct AppPrefs {
    pub hide_welcome: bool,
    pub visible_bands: usize,
    pub theme_mode: u8,
    pub theme_accent: u8,
    pub high_contrast: bool,
    pub custom_bg: Option<[u8; 3]>,
    pub custom_surface: Option<[u8; 3]>,
    pub custom_text: Option<[u8; 3]>,
    pub custom_accent: Option<[u8; 3]>,
    pub minimize_to_tray: bool,
    pub start_with_windows: bool,
    pub auto_open_on_connect: bool,
    pub backup_dir: String,
}

impl Default for AppPrefs {
    fn default() -> Self {
        Self {
            hide_welcome: false,
            visible_bands: 10,
            theme_mode: 0,
            theme_accent: 0,
            high_contrast: false,
            custom_bg: None,
            custom_surface: None,
            custom_text: None,
            custom_accent: None,
            minimize_to_tray: true,
            start_with_windows: false,
            auto_open_on_connect: true,
            backup_dir: String::new(),
        }
    }
}

fn parse_hex_rgb(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 { return None; }
    Some([
        u8::from_str_radix(&h[0..2], 16).ok()?,
        u8::from_str_radix(&h[2..4], 16).ok()?,
        u8::from_str_radix(&h[4..6], 16).ok()?,
    ])
}

fn fmt_hex_rgb(c: [u8; 3]) -> String {
    format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

impl AppPrefs {
    fn path() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let dir = PathBuf::from(appdata).join("OpenKS01");
            let _ = std::fs::create_dir_all(&dir);
            return dir.join("prefs.txt");
        }
        PathBuf::from("openks01_prefs.txt")
    }

    pub fn load() -> Self {
        let mut p = Self::default();
        let Ok(txt) = std::fs::read_to_string(Self::path()) else {
            return p;
        };
        for line in txt.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k.trim() {
                "hide_welcome" => p.hide_welcome = v.trim() == "1" || v.trim() == "true",
                "visible_bands" => {
                    if let Ok(n) = v.trim().parse::<usize>() {
                        if matches!(n, 3 | 5 | 7 | 10 | 16) {
                            p.visible_bands = n;
                        }
                    }
                }
                "theme_mode" => {
                    if let Ok(n) = v.trim().parse::<u8>() {
                        p.theme_mode = n.min(3);
                    }
                }
                "theme_accent" => {
                    if let Ok(n) = v.trim().parse::<u8>() {
                        p.theme_accent = n.min(5);
                    }
                }
                "high_contrast" => p.high_contrast = v.trim() == "1" || v.trim() == "true",
                "custom_bg" => p.custom_bg = parse_hex_rgb(v),
                "custom_surface" => p.custom_surface = parse_hex_rgb(v),
                "custom_text" => p.custom_text = parse_hex_rgb(v),
                "custom_accent" => p.custom_accent = parse_hex_rgb(v),
                "minimize_to_tray" => p.minimize_to_tray = v.trim() == "1" || v.trim() == "true",
                "start_with_windows" => p.start_with_windows = v.trim() == "1" || v.trim() == "true",
                "auto_open_on_connect" => p.auto_open_on_connect = v.trim() == "1" || v.trim() == "true",
                "backup_dir" => p.backup_dir = v.trim().to_string(),
                _ => {}
            }
        }
        p
    }

    pub fn save(&self) {
        let mut content = format!(
            "hide_welcome={}\nvisible_bands={}\ntheme_mode={}\ntheme_accent={}\nhigh_contrast={}\n",
            if self.hide_welcome { 1 } else { 0 },
            self.visible_bands,
            self.theme_mode,
            self.theme_accent,
            if self.high_contrast { 1 } else { 0 }
        );
        if let Some(c) = self.custom_bg { content.push_str(&format!("custom_bg={}\n", fmt_hex_rgb(c))); }
        if let Some(c) = self.custom_surface { content.push_str(&format!("custom_surface={}\n", fmt_hex_rgb(c))); }
        if let Some(c) = self.custom_text { content.push_str(&format!("custom_text={}\n", fmt_hex_rgb(c))); }
        if let Some(c) = self.custom_accent { content.push_str(&format!("custom_accent={}\n", fmt_hex_rgb(c))); }
        content.push_str(&format!(
            "minimize_to_tray={}\nstart_with_windows={}\nauto_open_on_connect={}\nbackup_dir={}\n",
            if self.minimize_to_tray { 1 } else { 0 },
            if self.start_with_windows { 1 } else { 0 },
            if self.auto_open_on_connect { 1 } else { 0 },
            self.backup_dir.trim()
        ));
        let _ = std::fs::write(Self::path(), content);
    }
}

pub fn parse_semver(s: &str) -> (u32, u32, u32) {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let mut it = clean
        .split(['.', '-', '+'])
        .filter_map(|p| p.parse::<u32>().ok());
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

pub fn is_newer_version(remote_tag: &str, current: &str) -> bool {
    parse_semver(remote_tag) > parse_semver(current)
}

pub fn parse_fw_ver_from_ekf_url(url: &str) -> Option<u8> {
    let fname = url.rsplit('/').next()?;
    let stem = fname.strip_suffix(".ekf")?;
    let idx = stem.rfind("_v")?;
    let digits: String = stem[idx + 2..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse::<u8>().ok().filter(|&v| v > 0)
}

fn parse_json_body_field(json: &str) -> String {
    let Some(pos) = json.find("\"body\":\"") else {
        return String::new();
    };
    let mut out = String::new();
    let mut chars = json[pos + 8..].chars();
    while let Some(c) = chars.next() {
        if c == '"' {
            break;
        }
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => {}
                Some('t') => out.push(' '),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('/') => out.push('/'),
                Some(other) => out.push(other),
                None => break,
            }
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

fn fetch_release_notes(tag: &str) -> String {
    let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/tags/{tag}");
    let mut cmd = Command::new("curl.exe");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.args([
        "-sSL",
        "-m",
        "6",
        "-H",
        "User-Agent: OpenKS01-Desktop",
        "-H",
        "Accept: application/vnd.github+json",
        &api_url,
    ]);
    cmd.output()
        .ok()
        .map(|o| parse_json_body_field(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

pub fn parse_release_tag_from_url(effective_url: &str, repo: &str) -> Option<String> {
    let prefix = format!("https://github.com/{repo}/releases/tag/");
    let rest = effective_url.trim().strip_prefix(&prefix)?;
    let tag = rest.split(['?', '#', '/']).next()?.trim();
    (!tag.is_empty()).then(|| tag.to_string())
}

pub fn parse_asset_from_expanded_html(html: &str, repo: &str, filename: &str) -> Option<String> {
    let needle = format!("/{repo}/releases/download/");
    let target = filename.to_ascii_lowercase();
    for part in html.split(&needle).skip(1) {
        let path = part.split(['"', '\'', '<', '>', ' ']).next()?;
        if path.to_ascii_lowercase().ends_with(&format!("/{target}")) {
            return Some(format!("https://github.com{needle}{path}"));
        }
    }
    None
}

pub fn parse_ekf_asset_from_expanded_html(html: &str, repo: &str) -> Option<String> {
    let needle = format!("/{repo}/releases/download/");
    let mut fallback: Option<String> = None;
    for part in html.split(&needle).skip(1) {
        let Some(path) = part.split(['"', '\'', '<', '>', ' ']).next() else { continue };
        let fname = path.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
        if !fname.ends_with(".ekf") || fname.contains("fault_test") {
            continue;
        }
        let url = format!("https://github.com{needle}{path}");
        if fname.starts_with("open_ks01_v") {
            return Some(url);
        }
        if fname == "open_ks01.ekf" && fallback.is_none() {
            fallback = Some(url);
        }
    }
    fallback
}

// Uses github.com redirect + expanded_assets HTML instead of api.github.com
// so shared CGNAT / unauthenticated IPs never hit the 60 req/hr API rate limit.
pub fn check_latest_release() -> Result<ReleaseInfo, String> {
    let latest_url = format!("https://github.com/{GITHUB_REPO}/releases/latest");
    let mut cmd = Command::new("curl.exe");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.args([
        "-sSLI",
        "-m",
        "10",
        "-H",
        "User-Agent: OpenKS01-Desktop",
        "-o",
        if cfg!(windows) { "NUL" } else { "/dev/null" },
        "-w",
        "%{url_effective}",
        &latest_url,
    ]);
    let out = cmd.output().map_err(|e| format!("Network check failed: {e}"))?;
    let eff = String::from_utf8_lossy(&out.stdout);
    let tag = parse_release_tag_from_url(&eff, GITHUB_REPO)
        .ok_or_else(|| "No published GitHub release found (or offline).".to_string())?;
    let html_url = format!("https://github.com/{GITHUB_REPO}/releases/tag/{tag}");

    let assets_url = format!("https://github.com/{GITHUB_REPO}/releases/expanded_assets/{tag}");
    let mut acmd = Command::new("curl.exe");
    #[cfg(windows)]
    acmd.creation_flags(CREATE_NO_WINDOW);
    acmd.args([
        "-sSL",
        "-m",
        "10",
        "-H",
        "User-Agent: OpenKS01-Desktop",
        &assets_url,
    ]);
    let assets_html = acmd
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let exe_url = parse_asset_from_expanded_html(&assets_html, GITHUB_REPO, "open-ks01-app.exe");
    let ekf_url = parse_ekf_asset_from_expanded_html(&assets_html, GITHUB_REPO);
    let notes = fetch_release_notes(&tag);

    Ok(ReleaseInfo {
        tag,
        html_url,
        exe_url,
        ekf_url,
        notes,
    })
}

fn validate_download_url(url: &str) -> Result<(), String> {
    let expected = format!("https://github.com/{GITHUB_REPO}/releases/download/");
    if !url.starts_with(&expected) {
        return Err("Refused untrusted download URL.".to_string());
    }
    Ok(())
}

fn curl_download(url: &str, dest: &Path) -> Result<(), String> {
    validate_download_url(url)?;
    let mut cmd = Command::new("curl.exe");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.args([
        "-fsSL",
        "-m",
        "120",
        "-H",
        "User-Agent: OpenKS01-Desktop",
        "-o",
        &dest.to_string_lossy(),
        url,
    ]);
    let out = cmd.output().map_err(|e| format!("Download failed: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Download error: {}", err.trim()));
    }
    Ok(())
}

pub fn download_firmware_ekf(tag: &str, url: &str) -> Result<PathBuf, String> {
    let safe_tag: String = tag
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(std::env::temp_dir);
    let dest = dir.join(format!("open_ks01_{safe_tag}.ekf"));
    curl_download(url, &dest)?;
    let bytes = std::fs::read(&dest).map_err(|e| format!("Read downloaded EKF failed: {e}"))?;
    crate::ekf::unpack_ekf(&bytes)?;
    Ok(dest)
}

pub fn download_and_launch_app_update(tag: &str, url: &str) -> Result<(), String> {
    let safe_tag: String = tag
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let stage = std::env::temp_dir().join(format!("openks01_update_{safe_tag}_{}.exe", std::process::id()));
    curl_download(url, &stage)?;

    let meta = std::fs::metadata(&stage).map_err(|e| format!("Verify failed: {e}"))?;
    if meta.len() < 500_000 {
        let _ = std::fs::remove_file(&stage);
        return Err("Downloaded executable looks truncated.".to_string());
    }
    let header = std::fs::read(&stage)
        .map_err(|e| format!("Read header failed: {e}"))?;
    if header.len() < 2 || &header[0..2] != b"MZ" {
        let _ = std::fs::remove_file(&stage);
        return Err("Downloaded file is not a valid Windows executable.".to_string());
    }

    let current_exe = std::env::current_exe().map_err(|e| format!("Cannot locate current exe: {e}"))?;
    let pid = std::process::id();
    let script_path = std::env::temp_dir().join(format!("openks01_apply_{pid}.ps1"));
    let src = stage.to_string_lossy().replace('\'', "''");
    let dst = current_exe.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$pidToWait = {pid}\r\n\
         for ($i = 0; $i -lt 40; $i++) {{\r\n\
           if (-not (Get-Process -Id $pidToWait -ErrorAction SilentlyContinue)) {{ break }}\r\n\
           Start-Sleep -Milliseconds 150\r\n\
         }}\r\n\
         Copy-Item -LiteralPath '{src}' -Destination '{dst}' -Force\r\n\
         Remove-Item -LiteralPath '{src}' -Force -ErrorAction SilentlyContinue\r\n\
         Start-Process -FilePath '{dst}'\r\n\
         Remove-Item -LiteralPath $MyInvocation.MyCommand.Path -Force -ErrorAction SilentlyContinue\r\n"
    );
    std::fs::write(&script_path, script).map_err(|e| format!("Write updater script failed: {e}"))?;

    let mut cmd = Command::new("powershell");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.args([
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
        &script_path.to_string_lossy(),
    ]);
    cmd.spawn().map_err(|e| format!("Failed to start updater helper: {e}"))?;
    Ok(())
}

pub fn open_url_in_browser(url: &str) {
    #[cfg(windows)]
    {
        let _ = Command::new("cmd")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/C", "start", "", url])
            .spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_and_url_parsing_work() {
        assert!(is_newer_version("v1.1.0", "1.0.1"));
        assert!(!is_newer_version("v1.0.1", "1.0.1"));
        assert!(!is_newer_version("v1.0.0", "1.0.1"));
        assert_eq!(
            parse_release_tag_from_url("https://github.com/tkpch04/open-ks01/releases/tag/v1.1.0", GITHUB_REPO),
            Some("v1.1.0".to_string())
        );
        let html = r#"<a href="/tkpch04/open-ks01/releases/download/v1.1.0/open-ks01-app.exe">exe</a>
                      <a href="/tkpch04/open-ks01/releases/download/v1.1.0/open_ks01.ekf">ekf</a>"#;
        assert_eq!(
            parse_asset_from_expanded_html(html, GITHUB_REPO, "open-ks01-app.exe"),
            Some("https://github.com/tkpch04/open-ks01/releases/download/v1.1.0/open-ks01-app.exe".to_string())
        );
        assert_eq!(
            parse_ekf_asset_from_expanded_html(html, GITHUB_REPO),
            Some("https://github.com/tkpch04/open-ks01/releases/download/v1.1.0/open_ks01.ekf".to_string())
        );
        let html_v49 = r#"<a href="/tkpch04/open-ks01/releases/download/v2.1.0/open_ks01_v49.ekf">ekf</a>
                          <a href="/tkpch04/open-ks01/releases/download/v2.1.0/open_ks01_v49_fault_test.ekf">test</a>"#;
        assert_eq!(
            parse_ekf_asset_from_expanded_html(html_v49, GITHUB_REPO),
            Some("https://github.com/tkpch04/open-ks01/releases/download/v2.1.0/open_ks01_v49.ekf".to_string())
        );
        assert_eq!(
            parse_fw_ver_from_ekf_url("https://github.com/tkpch04/open-ks01/releases/download/v2.3.0/open_ks01_v51.ekf"),
            Some(51)
        );
        assert_eq!(
            parse_fw_ver_from_ekf_url("https://github.com/tkpch04/open-ks01/releases/download/v2.0.0/open_ks01.ekf"),
            None
        );
        assert_eq!(
            parse_json_body_field("{\"tag_name\":\"v2.3.0\",\"body\":\"## Notes\\r\\n- Fix \\\"bug\\\"\\n- Done\"}"),
            "## Notes\n- Fix \"bug\"\n- Done"
        );
    }
}
