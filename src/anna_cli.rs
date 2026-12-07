use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::zlib_cli::{new_hidden_command, CmdResult};

const SUPPORTED_EXTS: &[&str] = &["epub", "pdf", "mobi", "azw3", "azw", "fb2", "cbz", "cbr"];

#[derive(Debug, Serialize)]
pub struct AnnaStatus {
    pub installed: bool,
    pub path: Option<String>,
    pub version: Option<String>,
}

pub fn find_anna_executable() -> Option<PathBuf> {
    if let Ok(p) = which::which("anna") {
        return Some(p);
    }

    #[cfg(windows)]
    {
        if let Some(local_app) = dirs::data_local_dir() {
            let candidate = local_app.join("Programs\\anna\\anna.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    #[cfg(not(windows))]
    {
        if let Some(home) = dirs::home_dir() {
            let candidate = home.join(".local/bin/anna");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        for candidate in ["/usr/local/bin/anna", "/usr/bin/anna"] {
            let p = PathBuf::from(candidate);
            if p.is_file() {
                return Some(p);
            }
        }
    }

    None
}

fn run_process(program: &str, args: &[String], cwd: Option<&Path>) -> CmdResult {
    let mut cmd = new_hidden_command(program);
    cmd.args(args);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    match cmd.output() {
        Ok(out) => CmdResult {
            ok: out.status.success(),
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).trim().to_string(),
            stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
            data: None,
        },
        Err(e) => CmdResult {
            ok: false,
            code: -1,
            stdout: String::new(),
            stderr: e.to_string(),
            data: None,
        },
    }
}

fn parse_json_output(raw: &str) -> Option<Value> {
    if raw.is_empty() {
        return None;
    }
    if let Ok(v) = serde_json::from_str::<Value>(raw) {
        return Some(v);
    }
    for (start_ch, end_ch) in [('[', ']'), ('{', '}')] {
        if let (Some(s), Some(e)) = (raw.find(start_ch), raw.rfind(end_ch)) {
            if e > s {
                if let Ok(v) = serde_json::from_str::<Value>(&raw[s..=e]) {
                    return Some(v);
                }
            }
        }
    }
    None
}

pub fn status() -> AnnaStatus {
    match find_anna_executable() {
        None => AnnaStatus {
            installed: false,
            path: None,
            version: None,
        },
        Some(exe) => {
            let exe_str = exe.to_string_lossy().to_string();
            let ver = run_process(&exe_str, &["--version".to_string()], None);
            let version_text = if !ver.stdout.is_empty() {
                ver.stdout
            } else if !ver.stderr.is_empty() {
                ver.stderr
            } else {
                "installed".to_string()
            };
            AnnaStatus {
                installed: true,
                path: Some(exe_str),
                version: Some(version_text),
            }
        }
    }
}

pub fn run_raw(args: &[String], cwd: Option<&Path>) -> CmdResult {
    let Some(exe) = find_anna_executable() else {
        return CmdResult {
            ok: false,
            code: 127,
            stdout: String::new(),
            stderr: crate::i18n::tr(
                "anna CLI is not installed. Click 'Install Anna CLI' in Setup.",
                "尚未安装 anna 命令行工具。请在「设置」页面点击「安装 / 检查命令行工具」。",
            )
            .to_string(),
            data: None,
        };
    };
    run_process(&exe.to_string_lossy(), args, cwd)
}

pub fn run_json(args: &[String], cwd: Option<&Path>) -> CmdResult {
    let mut full = args.to_vec();
    full.push("--json".to_string());
    let mut res = run_raw(&full, cwd);
    res.data = parse_json_output(&res.stdout);
    res
}

pub fn install_anna() -> CmdResult {
    #[cfg(windows)]
    {
        let ps = "$env:ANNA_VERSION='v0.2.0rc5'; \
            $raw = (Invoke-WebRequest -UseBasicParsing 'https://github.com/meurz/annas-archive-cli/releases/download/v0.2.0rc5/install.ps1').Content; \
            $script = if ($raw -is [byte[]]) { [System.Text.Encoding]::UTF8.GetString($raw) } else { [string]$raw }; \
            & ([scriptblock]::Create($script))";
        return run_process(
            "powershell",
            &[
                "-NoProfile".into(),
                "-ExecutionPolicy".into(),
                "Bypass".into(),
                "-Command".into(),
                ps.into(),
            ],
            None,
        );
    }

    #[cfg(not(windows))]
    {
        if which::which("curl").is_err() {
            return CmdResult {
                ok: false,
                code: 127,
                stdout: String::new(),
                stderr: "curl is required to install anna CLI. Install curl or download anna from https://github.com/meurz/annas-archive-cli/releases".to_string(),
                data: None,
            };
        }
        let sh_cmd = "curl -fsSL https://github.com/meurz/annas-archive-cli/releases/download/v0.2.0rc5/install.sh | ANNA_VERSION=v0.2.0rc5 sh";
        let res = run_process("sh", &["-c".into(), sh_cmd.into()], None);
        if res.ok {
            return res;
        }

        // On Linux with glibc >= 2.41 (e.g. Arch/CachyOS/Fedora 42+), PyInstaller's bundled
        // libpython can fail with "cannot enable executable stack". Fall back to the pure-Python wheel.
        #[cfg(target_os = "linux")]
        {
            const WHEEL_URL: &str = "https://github.com/meurz/annas-archive-cli/releases/download/v0.2.0rc5/annas_archive_cli-0.2.0rc5-py3-none-any.whl";
            if let Ok(uv) = which::which("uv") {
                let fallback = run_process(
                    &uv.to_string_lossy(),
                    &["tool".into(), "install".into(), "--force".into(), WHEEL_URL.into()],
                    None,
                );
                if fallback.ok {
                    return fallback;
                }
            }
            if let Ok(pipx) = which::which("pipx") {
                let fallback = run_process(
                    &pipx.to_string_lossy(),
                    &["install".into(), "--force".into(), WHEEL_URL.into()],
                    None,
                );
                if fallback.ok {
                    return fallback;
                }
            }
            if which::which("python3").is_ok() {
                let venv_cmd = format!(
                    "venv=\"${{XDG_DATA_HOME:-$HOME/.local/share}}/Fazelib/anna-venv\" && \
                     python3 -m venv \"$venv\" && \
                     \"$venv/bin/pip\" install --quiet --upgrade '{WHEEL_URL}' && \
                     mkdir -p \"$HOME/.local/bin\" && \
                     ln -sf \"$venv/bin/anna\" \"$HOME/.local/bin/anna\" && \
                     \"$HOME/.local/bin/anna\" --version"
                );
                let fallback = run_process("sh", &["-c".into(), venv_cmd], None);
                if fallback.ok {
                    return fallback;
                }
            }
        }

        return res;
    }
}

pub fn map_language_code(lang: &str) -> &str {
    match lang.trim().to_ascii_lowercase().as_str() {
        "english" | "en" => "en",
        "greek" | "el" => "el",
        "spanish" | "es" => "es",
        "french" | "fr" => "fr",
        "german" | "de" => "de",
        "italian" | "it" => "it",
        "russian" | "ru" => "ru",
        "chinese" | "zh" => "zh",
        "japanese" | "ja" => "ja",
        "portuguese" | "pt" => "pt",
        "arabic" | "ar" => "ar",
        "dutch" | "nl" => "nl",
        _ => lang.trim(),
    }
}

fn detect_extension(path: &Path, expected_ext: &str) -> String {
    let mut buf = [0u8; 128];
    if let Ok(mut f) = fs::File::open(path) {
        if let Ok(n) = f.read(&mut buf) {
            let slice = &buf[..n];
            if slice.starts_with(b"%PDF-") {
                return "pdf".to_string();
            }
            if slice.starts_with(&[0x50, 0x4B, 0x03, 0x04]) {
                let exp = expected_ext.trim().to_ascii_lowercase();
                if exp == "cbz" {
                    return "cbz".to_string();
                }
                return "epub".to_string();
            }
            if n >= 68 && &slice[60..68] == b"BOOKMOBI" {
                let exp = expected_ext.trim().to_ascii_lowercase();
                if exp == "azw3" || exp == "azw" {
                    return exp;
                }
                return "mobi".to_string();
            }
            if slice.starts_with(b"<?xml") || slice.starts_with(b"<FictionBook") {
                return "fb2".to_string();
            }
        }
    }
    let exp = expected_ext.trim().trim_start_matches('.').to_ascii_lowercase();
    if SUPPORTED_EXTS.contains(&exp.as_str()) {
        exp
    } else {
        "pdf".to_string()
    }
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    let truncated: String = trimmed.chars().take(120).collect();
    if truncated.is_empty() {
        "book".to_string()
    } else {
        truncated.trim().to_string()
    }
}

fn ensure_book_extension(downloaded_path: &Path, title: &str, expected_ext: &str) -> PathBuf {
    let current_ext = downloaded_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    if SUPPORTED_EXTS.contains(&current_ext.as_str()) {
        return downloaded_path.to_path_buf();
    }

    let real_ext = detect_extension(downloaded_path, expected_ext);
    let parent = downloaded_path.parent().unwrap_or_else(|| Path::new("."));
    let base_stem = sanitize_filename(if !title.trim().is_empty() {
        title
    } else {
        downloaded_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("book")
    });

    let mut candidate = parent.join(format!("{base_stem}.{real_ext}"));
    let mut counter = 2;
    while candidate.exists() && candidate != downloaded_path {
        candidate = parent.join(format!("{base_stem} ({counter}).{real_ext}"));
        counter += 1;
    }

    if fs::rename(downloaded_path, &candidate).is_ok() {
        candidate
    } else {
        downloaded_path.to_path_buf()
    }
}

pub fn repair_extensionless_books(lib_dir: &Path) {
    let Ok(entries) = fs::read_dir(lib_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if name.starts_with('.') {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if SUPPORTED_EXTS.contains(&ext.as_str()) {
            continue;
        }
        // Only auto-rename if magic bytes positively identify a known e-book format
        let mut buf = [0u8; 128];
        let Ok(mut f) = fs::File::open(&path) else {
            continue;
        };
        let Ok(n) = f.read(&mut buf) else {
            continue;
        };
        let slice = &buf[..n];
        let detected = if slice.starts_with(b"%PDF-") {
            Some("pdf")
        } else if slice.starts_with(&[0x50, 0x4B, 0x03, 0x04]) {
            Some("epub")
        } else if n >= 68 && &slice[60..68] == b"BOOKMOBI" {
            Some("mobi")
        } else {
            None
        };
        if let Some(real_ext) = detected {
            let stem = sanitize_filename(name);
            let mut candidate = lib_dir.join(format!("{stem}.{real_ext}"));
            let mut counter = 2;
            while candidate.exists() && candidate != path {
                candidate = lib_dir.join(format!("{stem} ({counter}).{real_ext}"));
                counter += 1;
            }
            let _ = fs::rename(&path, &candidate);
        }
    }
}

fn unique_output_path(lib_dir: &Path, title: &str, ext: &str) -> PathBuf {
    let stem = sanitize_filename(title);
    let clean_ext = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    let mut candidate = lib_dir.join(format!("{stem}.{clean_ext}"));
    let mut counter = 2;
    while candidate.exists() {
        candidate = lib_dir.join(format!("{stem} ({counter}).{clean_ext}"));
        counter += 1;
    }
    candidate
}

fn cleanup_stale_parts(lib_dir: &Path) {
    if let Ok(entries) = fs::read_dir(lib_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if s.starts_with(".anna-") && s.ends_with(".part") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

pub fn download_with_fallback<F>(
    md5: &str,
    title: &str,
    expected_ext: &str,
    lib_dir: &Path,
    mut on_status: F,
) -> Result<PathBuf, String>
where
    F: FnMut(String),
{
    let _ = fs::create_dir_all(lib_dir);

    // 1. Inspect available sources with `anna links <md5> --json`
    let links_res = run_json(&["links".into(), md5.to_string()], Some(lib_dir));
    let mut source_indices: Vec<(usize, String)> = Vec::new();
    if let Some(arr) = links_res.data.as_ref().and_then(|d| d.as_array()) {
        for item in arr {
            let idx = item.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let label = item
                .get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("Mirror")
                .to_string();
            let kind = item
                .get("kind")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            // Skip fast/member-only links that require paid account
            if idx > 0 && !kind.contains("fast") {
                source_indices.push((idx, label));
            }
        }
    }

    let clean_exp = expected_ext.trim().trim_start_matches('.').to_ascii_lowercase();
    let use_output_flag = SUPPORTED_EXTS.contains(&clean_exp.as_str());

    let build_dl_args = |source_idx: Option<usize>| -> Vec<String> {
        let mut args = vec!["download".into(), md5.to_string()];
        if let Some(idx) = source_idx {
            args.push("--source".into());
            args.push(idx.to_string());
        }
        if use_output_flag {
            let out_path = unique_output_path(lib_dir, title, &clean_exp);
            args.push("-o".into());
            args.push(out_path.to_string_lossy().to_string());
        } else {
            args.push("-d".into());
            args.push(lib_dir.to_string_lossy().to_string());
        }
        args.push("--max-wait".into());
        args.push("120".into());
        args
    };

    let mut last_err = String::new();

    if source_indices.is_empty() {
        on_status(
            crate::i18n::tr(
                "Grabbing \"{title}\" from Anna's Archive — it will be ready in a while...",
                "正在从安娜的档案获取《{title}》——稍后即可就绪…",
            )
            .replace("{title}", title),
        );
        let args = build_dl_args(None);
        let res = run_json(&args, Some(lib_dir));
        if res.ok {
            repair_extensionless_books(lib_dir);
            if let Some(p) = res
                .data
                .as_ref()
                .and_then(|d| d.get("path"))
                .and_then(|v| v.as_str())
            {
                let pb = Path::new(p);
                let abs = if pb.is_absolute() { pb.to_path_buf() } else { lib_dir.join(pb) };
                return Ok(ensure_book_extension(&abs, title, expected_ext));
            }
            return Ok(unique_output_path(lib_dir, title, &clean_exp));
        }
        cleanup_stale_parts(lib_dir);
        last_err = if !res.stdout.is_empty() {
            res.stdout
        } else {
            res.stderr
        };
        return Err(if last_err.is_empty() {
            crate::i18n::tr("Anna's Archive download failed", "安娜的档案下载失败").to_string()
        } else {
            last_err
        });
    }

    let max_tries = source_indices.len().min(5);
    for (attempt, (idx, label)) in source_indices.into_iter().take(max_tries).enumerate() {
        on_status(
            crate::i18n::tr(
                "Grabbing \"{title}\" from Anna's Archive (source {}/{max_tries}: {label}) — it will be ready in a while...",
                "正在从安娜的档案获取《{title}》（镜像源 {}/{max_tries}：{label}）——稍后即可就绪…",
            )
            .replace("{title}", title)
            .replace("{max_tries}", &max_tries.to_string())
            .replace("{label}", &label)
            .replace("{}", &(attempt + 1).to_string()),
        );
        let args = build_dl_args(Some(idx));
        let res = run_json(&args, Some(lib_dir));
        if res.ok {
            repair_extensionless_books(lib_dir);
            if let Some(p) = res
                .data
                .as_ref()
                .and_then(|d| d.get("path"))
                .and_then(|v| v.as_str())
            {
                let pb = Path::new(p);
                let abs = if pb.is_absolute() { pb.to_path_buf() } else { lib_dir.join(pb) };
                return Ok(ensure_book_extension(&abs, title, expected_ext));
            }
            return Ok(unique_output_path(lib_dir, title, &clean_exp));
        }
        cleanup_stale_parts(lib_dir);
        last_err = if !res.stdout.is_empty() {
            res.stdout
        } else {
            res.stderr
        };
    }

    Err(if last_err.is_empty() {
        crate::i18n::tr("All Anna's Archive sources failed", "安娜的档案所有镜像源均下载失败")
            .to_string()
    } else {
        last_err
    })
}