use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Serialize)]
pub struct CmdResult {
    pub ok: bool,
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

#[derive(Debug, Serialize)]
pub struct ZlibStatus {
    pub installed: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub package_manager: String,
    pub package_manager_available: bool,
}

pub fn new_hidden_command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn find_zlib_executable() -> Option<PathBuf> {
    if let Ok(p) = which::which("zlib") {
        return Some(p);
    }

    #[cfg(windows)]
    {
        if let Some(local_app) = dirs::data_local_dir() {
            let link = local_app.join("Microsoft\\WinGet\\Links\\zlib.exe");
            if link.is_file() {
                return Some(link);
            }
            let packages = local_app.join("Microsoft\\WinGet\\Packages");
            if let Ok(entries) = std::fs::read_dir(&packages) {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    if name.to_string_lossy().starts_with("heartleo.zlib") {
                        let direct = entry.path().join("zlib.exe");
                        if direct.is_file() {
                            return Some(direct);
                        }
                        if let Ok(sub) = std::fs::read_dir(entry.path()) {
                            for s in sub.flatten() {
                                let nested = s.path().join("zlib.exe");
                                if nested.is_file() {
                                    return Some(nested);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        for candidate in ["/opt/homebrew/bin/zlib", "/usr/local/bin/zlib"] {
            let p = PathBuf::from(candidate);
            if p.is_file() {
                return Some(p);
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(home) = dirs::home_dir() {
            for rel in [".local/bin/zlib", ".cargo/bin/zlib"] {
                let p = home.join(rel);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        for candidate in [
            "/usr/local/bin/zlib",
            "/usr/bin/zlib",
            "/home/linuxbrew/.linuxbrew/bin/zlib",
        ] {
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
    for (start_ch, end_ch) in [('{', '}'), ('[', ']')] {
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

pub fn status() -> ZlibStatus {
    #[cfg(windows)]
    let (pm_name, pm_avail) = ("winget".to_string(), which::which("winget").is_ok());
    #[cfg(target_os = "macos")]
    let (pm_name, pm_avail) = ("brew".to_string(), which::which("brew").is_ok());
    #[cfg(target_os = "linux")]
    let (pm_name, pm_avail) = (
        "curl".to_string(),
        which::which("curl").is_ok() && which::which("sh").is_ok(),
    );
    #[cfg(all(not(windows), not(target_os = "macos"), not(target_os = "linux")))]
    let (pm_name, pm_avail) = ("sh".to_string(), false);

    match find_zlib_executable() {
        None => ZlibStatus {
            installed: false,
            path: None,
            version: None,
            package_manager: pm_name,
            package_manager_available: pm_avail,
        },
        Some(exe) => {
            let exe_str = exe.to_string_lossy().to_string();
            let ver = run_process(&exe_str, &["version".to_string()], None);
            let version_text = if !ver.stdout.is_empty() {
                ver.stdout
            } else if !ver.stderr.is_empty() {
                ver.stderr
            } else {
                "installed".to_string()
            };
            ZlibStatus {
                installed: true,
                path: Some(exe_str),
                version: Some(version_text),
                package_manager: pm_name,
                package_manager_available: pm_avail,
            }
        }
    }
}

pub fn run_raw(args: &[String], cwd: Option<&Path>) -> CmdResult {
    let Some(exe) = find_zlib_executable() else {
        return CmdResult {
            ok: false,
            code: 127,
            stdout: String::new(),
            stderr: crate::i18n::tr(
                "zlib CLI is not installed. Click 'Install / Check zlib' in Setup or install heartleo/zlib: `winget install --id heartleo.zlib --exact` (Windows), `brew install heartleo/tap/zlib-cli` (macOS), or `curl -fsSL https://raw.githubusercontent.com/heartleo/zlib/main/install.sh | ZLIB_INSTALL_DIR=\"$HOME/.local/bin\" sh` (Linux).",
                "尚未安装 zlib 命令行工具。请在「设置」页面点击「安装 / 检查命令行工具」，或手动安装 heartleo/zlib：Windows 用 `winget install --id heartleo.zlib --exact`，macOS 用 `brew install heartleo/tap/zlib-cli`，Linux 用 `curl -fsSL https://raw.githubusercontent.com/heartleo/zlib/main/install.sh | ZLIB_INSTALL_DIR=\"$HOME/.local/bin\" sh`。",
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

pub fn install_zlib() -> CmdResult {
    #[cfg(windows)]
    {
        if let Ok(winget) = which::which("winget") {
            let args: Vec<String> = [
                "install",
                "--id",
                "heartleo.zlib",
                "--exact",
                "--accept-source-agreements",
                "--accept-package-agreements",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect();
            return run_process(&winget.to_string_lossy(), &args, None);
        }
        return CmdResult {
            ok: false,
            code: 127,
            stdout: String::new(),
            stderr: crate::i18n::tr(
                "winget is not available. Download zlib from https://github.com/heartleo/zlib/releases/latest",
                "系统上没有可用的 winget。请从 https://github.com/heartleo/zlib/releases/latest 下载 zlib。",
            )
            .to_string(),
            data: None,
        };
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(brew) = which::which("brew") {
            let args = vec!["install".to_string(), "heartleo/tap/zlib-cli".to_string()];
            return run_process(&brew.to_string_lossy(), &args, None);
        }
        return CmdResult {
            ok: false,
            code: 127,
            stdout: String::new(),
            stderr: crate::i18n::tr(
                "Homebrew not found. Run: curl -fsSL https://raw.githubusercontent.com/heartleo/zlib/main/install.sh | sh",
                "未找到 Homebrew。请运行：curl -fsSL https://raw.githubusercontent.com/heartleo/zlib/main/install.sh | sh",
            )
            .to_string(),
            data: None,
        };
    }

    #[cfg(target_os = "linux")]
    {
        if which::which("curl").is_err() {
            return CmdResult {
                ok: false,
                code: 127,
                stdout: String::new(),
                stderr: crate::i18n::tr(
                    "curl is required to install zlib CLI. Install curl or download zlib from https://github.com/heartleo/zlib/releases/latest",
                    "安装 zlib 命令行需要 curl。请先安装 curl，或从 https://github.com/heartleo/zlib/releases/latest 下载 zlib。",
                )
                .to_string(),
                data: None,
            };
        }
        let sh_cmd = r#"mkdir -p "$HOME/.local/bin" && curl -fsSL https://raw.githubusercontent.com/heartleo/zlib/main/install.sh | ZLIB_INSTALL_DIR="$HOME/.local/bin" sh"#;
        return run_process("sh", &["-c".into(), sh_cmd.into()], None);
    }

    #[cfg(all(not(windows), not(target_os = "macos"), not(target_os = "linux")))]
    {
        CmdResult {
            ok: false,
            code: 1,
            stdout: String::new(),
            stderr: crate::i18n::tr(
                "Unsupported OS for automatic install.",
                "当前操作系统不支持自动安装。",
            )
            .to_string(),
            data: None,
        }
    }
}

pub fn run_terminal_command(command_line: &str, cwd: Option<&Path>) -> CmdResult {
    let trimmed = command_line.trim();
    if trimmed.is_empty() {
        return CmdResult {
            ok: false,
            code: 1,
            stdout: String::new(),
            stderr: crate::i18n::tr("Empty command.", "命令为空。").to_string(),
            data: None,
        };
    }
    if trimmed.eq_ignore_ascii_case("install-zlib") {
        return install_zlib();
    }
    if trimmed.eq_ignore_ascii_case("install-anna") {
        return crate::anna_cli::install_anna();
    }
    let mut tokens = split_shell_args(trimmed);
    if tokens
        .first()
        .map(|s| s.eq_ignore_ascii_case("anna") || s.eq_ignore_ascii_case("anna.exe"))
        .unwrap_or(false)
    {
        return crate::anna_cli::run_raw(&tokens[1..], cwd);
    }
    if tokens.first().map(|s| s.eq_ignore_ascii_case("zlib") || s.eq_ignore_ascii_case("zlib.exe")).unwrap_or(false) {
        tokens.remove(0);
    }
    if tokens.is_empty() {
        tokens.push("--help".to_string());
    }
    if tokens[0].eq_ignore_ascii_case("winget") || tokens[0].eq_ignore_ascii_case("brew") {
        let pm = &tokens[0];
        if let Ok(bin) = which::which(pm) {
            return run_process(&bin.to_string_lossy(), &tokens[1..], cwd);
        }
        return CmdResult {
            ok: false,
            code: 127,
            stdout: String::new(),
            stderr: crate::i18n::tr("{pm} not found on this system.", "系统上未找到 {pm}。")
                .replace("{pm}", pm),
            data: None,
        };
    }
    if tokens[0].eq_ignore_ascii_case("tui") {
        return CmdResult {
            ok: false,
            code: 1,
            stdout: String::new(),
            stderr: crate::i18n::tr(
                "`zlib tui` requires an interactive terminal window. Use Fazelib's Catalog & Terminal commands here instead.",
                "`zlib tui` 需要独立的交互式终端窗口。请改用 Fazelib 的「书城」与「终端」命令。",
            )
            .to_string(),
            data: None,
        };
    }
    run_raw(&tokens, cwd)
}

fn split_shell_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for ch in input.chars() {
        match (quote, ch) {
            (Some(q), c) if c == q => {
                quote = None;
            }
            (Some(_), c) => current.push(c),
            (None, '"' | '\'') => {
                quote = Some(ch);
            }
            (None, c) if c.is_whitespace() => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            (None, c) => current.push(c),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}