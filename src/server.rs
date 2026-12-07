use include_dir::{include_dir, Dir};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;
use tiny_http::{Header, Method, Request, Response, Server};

use crate::anna_cli;
use crate::installer::{get_install_status, install_all};
use crate::state::{BookProgress, StateManager, APP_NAME, APP_VERSION};
use crate::zlib_cli;

static FRONTEND_DIR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/frontend");

const SUPPORTED_EXTS: &[&str] = &["epub", "pdf", "mobi", "azw3", "azw", "fb2", "cbz", "cbr"];

#[derive(Debug, Serialize)]
struct LibraryBook {
    id: String,
    name: String,
    filename: String,
    ext: String,
    size: u64,
    mtime: u64,
    url: String,
    progress: f64,
    cfi: String,
}

#[derive(Debug, Clone, Serialize)]
struct DownloadJob {
    id: u64,
    book_id: String,
    title: String,
    source: String,
    status: String, // "downloading" | "done" | "error"
    message: String,
}

#[derive(Default)]
struct DownloadManager {
    next_id: AtomicU64,
    jobs: Mutex<Vec<DownloadJob>>,
}

impl DownloadManager {
    fn add_job(&self, book_id: String, title: String, source: String, message: String) -> DownloadJob {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        let job = DownloadJob {
            id,
            book_id,
            title,
            source,
            status: "downloading".to_string(),
            message,
        };
        let mut guard = self.jobs.lock().unwrap();
        guard.push(job.clone());
        if guard.len() > 25 {
            let drain = guard.len() - 25;
            guard.drain(0..drain);
        }
        job
    }

    fn update_message(&self, id: u64, message: String) {
        let mut guard = self.jobs.lock().unwrap();
        if let Some(j) = guard.iter_mut().find(|x| x.id == id) {
            j.message = message;
        }
    }

    fn finish_job(&self, id: u64, ok: bool, message: String) {
        let mut guard = self.jobs.lock().unwrap();
        if let Some(j) = guard.iter_mut().find(|x| x.id == id) {
            j.status = if ok { "done" } else { "error" }.to_string();
            j.message = message;
        }
    }

    fn list(&self) -> Vec<DownloadJob> {
        self.jobs.lock().unwrap().clone()
    }
}

pub fn start_server(state: Arc<StateManager>) -> Result<u16, String> {
    let server = Server::http("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = server
        .server_addr()
        .to_ip()
        .map(|a| a.port())
        .ok_or_else(|| "Failed to read bound port".to_string())?;
    let downloads = Arc::new(DownloadManager::default());

    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let st = Arc::clone(&state);
            let dl = Arc::clone(&downloads);
            std::thread::spawn(move || {
                handle_request(req, &st, &dl);
            });
        }
    });

    Ok(port)
}

fn handle_request(mut req: Request, state: &StateManager, downloads: &Arc<DownloadManager>) {
    let raw_url = req.url().to_string();
    let (path, query_str) = raw_url
        .split_once('?')
        .map(|(p, q)| (p.to_string(), q.to_string()))
        .unwrap_or((raw_url, String::new()));

    let qs = parse_query(&query_str);
    let method = req.method().clone();

    match (method, path.as_str()) {
        (Method::Get, "/api/health") => {
            respond_json(req, 200, &json!({"ok": true, "app": APP_NAME, "version": APP_VERSION}));
        }
        (Method::Get, "/api/zlib/status") => {
            respond_json(req, 200, &zlib_cli::status());
        }
        (Method::Get, "/api/anna/status") => {
            respond_json(req, 200, &anna_cli::status());
        }
        (Method::Get, "/api/downloads/jobs") => {
            respond_json(req, 200, &json!({"ok": true, "jobs": downloads.list()}));
        }
        (Method::Get, "/api/catalog/search") => {
            let q = qs.get("q").cloned().unwrap_or_default();
            if q.is_empty() {
                respond_json(
                    req,
                    200,
                    &json!({
                        "ok": false,
                        "stderr": crate::i18n::tr("Missing query", "缺少搜索关键词"),
                        "books": []
                    }),
                );
                return;
            }
            let count = qs.get("count").cloned().unwrap_or_else(|| "20".into());
            let page = qs.get("page").cloned().unwrap_or_else(|| "1".into());
            let ext = qs.get("ext").cloned().unwrap_or_default();
            let langs = qs.get("language").cloned().unwrap_or_default();
            let order = qs.get("order").cloned().unwrap_or_default();
            let from_year = qs.get("from_year").cloned().unwrap_or_default();
            let to_year = qs.get("to_year").cloned().unwrap_or_default();
            let exact = qs.get("exact").map(|s| s == "true").unwrap_or(false);

            let (zlib_res, anna_res) = std::thread::scope(|s| {
                let h_zlib = s.spawn(|| {
                    let mut args = vec!["search".into(), q.clone(), "--count".into(), count.clone(), "--page".into(), page.clone()];
                    if !ext.is_empty() {
                        args.push("--ext".into());
                        args.push(ext.clone());
                    }
                    if !langs.is_empty() {
                        for lang in langs.split(',').map(|l| l.trim()).filter(|l| !l.is_empty()) {
                            args.push("--language".into());
                            args.push(lang.to_string());
                        }
                    }
                    if !order.is_empty() {
                        args.push("--order".into());
                        args.push(order.clone());
                    }
                    if !from_year.is_empty() {
                        args.push("--from-year".into());
                        args.push(from_year.clone());
                    }
                    if !to_year.is_empty() {
                        args.push("--to-year".into());
                        args.push(to_year.clone());
                    }
                    if exact {
                        args.push("--exact".into());
                    }
                    zlib_cli::run_json(&args, None)
                });

                let h_anna = s.spawn(|| {
                    let mut args = vec!["search".into(), q.clone(), "--limit".into(), count.clone(), "--page".into(), page.clone()];
                    if !ext.is_empty() {
                        args.push("--ext".into());
                        args.push(ext.clone());
                    }
                    if !langs.is_empty() {
                        for lang in langs.split(',').map(|l| l.trim()).filter(|l| !l.is_empty()) {
                            args.push("--lang".into());
                            args.push(anna_cli::map_language_code(lang).to_string());
                        }
                    }
                    if order == "filesizeA" {
                        args.push("--sort".into());
                        args.push("smallest".into());
                    } else if order == "filesize" {
                        args.push("--sort".into());
                        args.push("largest".into());
                    } else if order == "date" || order == "year" {
                        args.push("--sort".into());
                        args.push("newest".into());
                    }
                    anna_cli::run_json(&args, None)
                });

                (h_zlib.join().unwrap(), h_anna.join().unwrap())
            });

            let mut combined: Vec<Value> = Vec::new();
            let mut zlib_books: Vec<Value> = Vec::new();
            if let Some(arr) = zlib_res
                .data
                .as_ref()
                .and_then(|d| d.get("books").or(Some(d)))
                .and_then(|v| v.as_array())
            {
                for item in arr {
                    let mut obj = item.clone();
                    if let Some(m) = obj.as_object_mut() {
                        m.insert("source".into(), json!("zlib"));
                    }
                    zlib_books.push(obj);
                }
            }

            let mut anna_books: Vec<Value> = Vec::new();
            if let Some(arr) = anna_res.data.as_ref().and_then(|d| d.as_array()) {
                for item in arr {
                    let mut obj = item.clone();
                    if let Some(m) = obj.as_object_mut() {
                        m.insert("source".into(), json!("anna"));
                    }
                    anna_books.push(obj);
                }
            }

            // Interleave Z-Library and Anna's Archive results so both appear right away
            let max_len = zlib_books.len().max(anna_books.len());
            for i in 0..max_len {
                if let Some(b) = zlib_books.get(i) {
                    combined.push(b.clone());
                }
                if let Some(b) = anna_books.get(i) {
                    combined.push(b.clone());
                }
            }

            respond_json(
                req,
                200,
                &json!({
                    "ok": zlib_res.ok || anna_res.ok,
                    "books": combined,
                    "zlib": {
                        "ok": zlib_res.ok,
                        "count": zlib_books.len(),
                        "error": if zlib_res.ok { "" } else { &zlib_res.stderr },
                    },
                    "anna": {
                        "ok": anna_res.ok,
                        "count": anna_books.len(),
                        "error": if anna_res.ok { "" } else { &anna_res.stderr },
                    }
                }),
            );
        }
        (Method::Get, "/api/zlib/profile") => {
            respond_json(req, 200, &zlib_cli::run_json(&["profile".into()], None));
        }
        (Method::Get, "/api/zlib/config") => {
            respond_json(req, 200, &zlib_cli::run_json(&["config".into()], None));
        }
        (Method::Get, "/api/zlib/search") => {
            let q = qs.get("q").cloned().unwrap_or_default();
            if q.is_empty() {
                respond_json(
                    req,
                    200,
                    &json!({
                        "ok": false,
                        "stderr": crate::i18n::tr("Missing query", "缺少搜索关键词"),
                        "data": []
                    }),
                );
                return;
            }
            let count = qs.get("count").cloned().unwrap_or_else(|| "24".into());
            let page = qs.get("page").cloned().unwrap_or_else(|| "1".into());
            let mut args = vec!["search".into(), q, "--count".into(), count, "--page".into(), page];
            if let Some(ext) = qs.get("ext").filter(|s| !s.is_empty()) {
                args.push("--ext".into());
                args.push(ext.clone());
            }
            if let Some(langs) = qs.get("language").filter(|s| !s.is_empty()) {
                for lang in langs.split(',').map(|l| l.trim()).filter(|l| !l.is_empty()) {
                    args.push("--language".into());
                    args.push(lang.to_string());
                }
            }
            if let Some(order) = qs.get("order").filter(|s| !s.is_empty()) {
                args.push("--order".into());
                args.push(order.clone());
            }
            if let Some(fy) = qs.get("from_year").filter(|s| !s.is_empty()) {
                args.push("--from-year".into());
                args.push(fy.clone());
            }
            if let Some(ty) = qs.get("to_year").filter(|s| !s.is_empty()) {
                args.push("--to-year".into());
                args.push(ty.clone());
            }
            if qs.get("exact").map(|s| s == "true").unwrap_or(false) {
                args.push("--exact".into());
            }
            respond_json(req, 200, &zlib_cli::run_json(&args, None));
        }
        (Method::Get, "/api/zlib/browse") => {
            let category = qs
                .get("category")
                .cloned()
                .unwrap_or_else(|| "most-popular".into());
            let valid = ["favorites", "recommended", "most-popular", "history"];
            if !valid.contains(&category.as_str()) {
                respond_json(
                    req,
                    400,
                    &json!({"ok": false, "stderr": crate::i18n::tr("Invalid category", "无效的分类")}),
                );
                return;
            }
            let mut args = vec![category.clone()];
            if category == "favorites" || category == "history" {
                let page = qs.get("page").cloned().unwrap_or_else(|| "1".into());
                args.push("--page".into());
                args.push(page);
            }
            respond_json(req, 200, &zlib_cli::run_json(&args, None));
        }
        (Method::Get, "/api/library") => {
            let st = state.get();
            let lib_dir = state.get_library_dir();
            let books = scan_library(&lib_dir, &st.progress);
            respond_json(
                req,
                200,
                &json!({"ok": true, "library_dir": lib_dir.to_string_lossy(), "books": books}),
            );
        }
        (Method::Get, "/api/state") => {
            respond_json(req, 200, &json!({"ok": true, "state": state.get()}));
        }
        (Method::Get, "/api/installer/status") => {
            respond_json(req, 200, &json!({"ok": true, "installer": get_install_status()}));
        }
        (Method::Get, p) if p.starts_with("/api/books/") => {
            let encoded = &p["/api/books/".len()..];
            let rel = percent_decode(encoded);
            let lib_dir = state.get_library_dir();
            let target = lib_dir.join(&rel);
            if let (Ok(canon_lib), Ok(canon_target)) = (lib_dir.canonicalize(), target.canonicalize()) {
                if canon_target.starts_with(&canon_lib) && canon_target.is_file() {
                    if let Ok(bytes) = fs::read(&canon_target) {
                        let mime = mime_for_path(&canon_target);
                        respond_bytes(req, 200, mime, bytes);
                        return;
                    }
                }
            }
            respond_text(req, 404, crate::i18n::tr("Book not found", "未找到该图书"));
        }
        (Method::Post, "/api/zlib/install") => {
            let _ = read_json_body(&mut req);
            respond_json(req, 200, &zlib_cli::install_zlib());
        }
        (Method::Post, "/api/anna/install") => {
            let _ = read_json_body(&mut req);
            respond_json(req, 200, &anna_cli::install_anna());
        }
        (Method::Post, "/api/anna/doctor") => {
            let _ = read_json_body(&mut req);
            respond_json(req, 200, &anna_cli::run_json(&["doctor".into()], None));
        }
        (Method::Post, "/api/anna/download") => {
            let body = read_json_body(&mut req);
            let md5 = body.get("id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let title = body.get("title").and_then(|v| v.as_str()).unwrap_or("Book").trim().to_string();
            let format = body.get("format").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            if md5.is_empty() {
                respond_json(
                    req,
                    400,
                    &json!({
                        "ok": false,
                        "stderr": crate::i18n::tr("Missing book md5/id", "缺少图书 MD5/ID")
                    }),
                );
                return;
            }
            let lib_dir = state.get_library_dir();
            let job = downloads.add_job(
                md5.clone(),
                title.clone(),
                "anna".to_string(),
                crate::i18n::tr(
                    "Grabbing \"{title}\" from Anna's Archive — it will be ready in a while...",
                    "正在从安娜的档案获取《{title}》——稍后即可就绪…",
                )
                .replace("{title}", &title),
            );
            let job_id = job.id;
            let dl_mgr = Arc::clone(downloads);
            std::thread::spawn(move || {
                let res = anna_cli::download_with_fallback(&md5, &title, &format, &lib_dir, |msg| {
                    dl_mgr.update_message(job_id, msg);
                });
                match res {
                    Ok(saved_path) => {
                        let fname = saved_path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&title);
                        dl_mgr.finish_job(
                            job_id,
                            true,
                            crate::i18n::tr(
                                "\"{fname}\" from Anna's Archive is ready in your Library!",
                                "《{fname}》已从安娜的档案下载完成，保存在你的书库中！",
                            )
                            .replace("{fname}", fname),
                        );
                    }
                    Err(err) => {
                        dl_mgr.finish_job(
                            job_id,
                            false,
                            crate::i18n::tr(
                                "Anna's Archive failed for \"{title}\": {err}",
                                "安娜的档案下载《{title}》失败：{err}",
                            )
                            .replace("{title}", &title)
                            .replace("{err}", &err),
                        );
                    }
                }
            });
            respond_json(req, 200, &json!({"ok": true, "job": job}));
        }
        (Method::Post, "/api/library/upload") => {
            let raw_name = qs.get("filename").cloned().unwrap_or_else(|| "book.epub".into());
            let clean_name = Path::new(&raw_name)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("book.epub")
                .to_string();
            let ext_lower = Path::new(&clean_name)
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            if !SUPPORTED_EXTS.contains(&ext_lower.as_str()) {
                respond_json(
                    req,
                    400,
                    &json!({
                        "ok": false,
                        "error": crate::i18n::tr("Unsupported e-book format", "不支持的电子书格式")
                    }),
                );
                return;
            }
            let mut bytes = Vec::new();
            if let Err(e) = req.as_reader().read_to_end(&mut bytes) {
                respond_json(req, 500, &json!({"ok": false, "error": e.to_string()}));
                return;
            }
            let lib_dir = state.get_library_dir();
            let dst = lib_dir.join(&clean_name);
            match fs::write(&dst, bytes) {
                Ok(_) => respond_json(req, 200, &json!({"ok": true, "filename": clean_name})),
                Err(e) => respond_json(req, 500, &json!({"ok": false, "error": e.to_string()})),
            }
        }
        (Method::Post, "/api/zlib/doctor") => {
            let body = read_json_body(&mut req);
            let mut args = vec!["doctor".into()];
            if let Some(proxy) = body.get("proxy").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                args.push("--proxy".into());
                args.push(proxy.to_string());
            }
            respond_json(req, 200, &zlib_cli::run_json(&args, None));
        }
        (Method::Post, "/api/zlib/domain") => {
            let body = read_json_body(&mut req);
            let domain = body.get("domain").and_then(|v| v.as_str()).unwrap_or("").trim();
            respond_json(
                req,
                200,
                &zlib_cli::run_raw(&["config".into(), "network".into(), "--domain".into(), domain.into()], None),
            );
        }
        (Method::Post, "/api/zlib/login") => {
            let body = read_json_body(&mut req);
            let mut args = vec!["login".into()];
            if let Some(d) = body.get("domain").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                args.push("--domain".into());
                args.push(d.trim().to_string());
            }
            if let Some(c) = body.get("cookies").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                args.push("--cookies".into());
                args.push(c.trim().to_string());
            } else {
                if let Some(e) = body.get("email").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                    args.push("--email".into());
                    args.push(e.trim().to_string());
                }
                if let Some(p) = body.get("password").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                    args.push("--password".into());
                    args.push(p.to_string());
                }
            }
            respond_json(req, 200, &zlib_cli::run_raw(&args, None));
        }
        (Method::Post, "/api/zlib/logout") => {
            let _ = read_json_body(&mut req);
            respond_json(req, 200, &zlib_cli::run_raw(&["logout".into()], None));
        }
        (Method::Post, "/api/zlib/download") => {
            let body = read_json_body(&mut req);
            let book_id = body.get("id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            if book_id.is_empty() {
                respond_json(
                    req,
                    400,
                    &json!({"ok": false, "stderr": crate::i18n::tr("Missing book id", "缺少图书 ID")}),
                );
                return;
            }
            let lib_dir = state.get_library_dir();
            let mut args = vec![
                "download".into(),
                book_id,
                "--dir".into(),
                lib_dir.to_string_lossy().to_string(),
            ];
            if body.get("send_to_kindle").and_then(|v| v.as_bool()).unwrap_or(false) {
                args.push("--send-to-kindle".into());
            }
            if body.get("no_embed").and_then(|v| v.as_bool()).unwrap_or(false) {
                args.push("--no-embed".into());
            }
            respond_json(req, 200, &zlib_cli::run_json(&args, Some(&lib_dir)));
        }
        (Method::Post, "/api/zlib/terminal") => {
            let body = read_json_body(&mut req);
            let cmd = body.get("command").and_then(|v| v.as_str()).unwrap_or("");
            let lib_dir = state.get_library_dir();
            respond_json(req, 200, &zlib_cli::run_terminal_command(cmd, Some(&lib_dir)));
        }
        (Method::Post, "/api/library/import") => {
            let _ = read_json_body(&mut req);
            let picked = rfd::FileDialog::new()
                .add_filter("E-Books", SUPPORTED_EXTS)
                .pick_files();
            let lib_dir = state.get_library_dir();
            let mut imported = Vec::new();
            if let Some(files) = picked {
                for src in files {
                    if let Some(name) = src.file_name() {
                        let dst = lib_dir.join(name);
                        if src != dst && fs::copy(&src, &dst).is_ok() {
                            imported.push(name.to_string_lossy().to_string());
                        }
                    }
                }
            }
            respond_json(req, 200, &json!({"ok": true, "imported": imported}));
        }
        (Method::Post, "/api/library/choose-dir") => {
            let _ = read_json_body(&mut req);
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                let new_dir = state.set_library_dir(&folder.to_string_lossy());
                respond_json(req, 200, &json!({"ok": true, "library_dir": new_dir.to_string_lossy()}));
            } else {
                let cur = state.get_library_dir();
                respond_json(req, 200, &json!({"ok": true, "library_dir": cur.to_string_lossy()}));
            }
        }
        (Method::Post, "/api/library/open-folder") => {
            let _ = read_json_body(&mut req);
            let lib_dir = state.get_library_dir();
            #[cfg(windows)]
            {
                let _ = zlib_cli::new_hidden_command("explorer").arg(&lib_dir).spawn();
            }
            #[cfg(target_os = "macos")]
            {
                let _ = std::process::Command::new("open").arg(&lib_dir).spawn();
            }
            #[cfg(target_os = "linux")]
            {
                if std::process::Command::new("xdg-open").arg(&lib_dir).spawn().is_err() {
                    let _ = std::process::Command::new("gio")
                        .arg("open")
                        .arg(&lib_dir)
                        .spawn();
                }
            }
            respond_json(req, 200, &json!({"ok": true}));
        }
        (Method::Post, "/api/library/delete") => {
            let body = read_json_body(&mut req);
            let book_id = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let lib_dir = state.get_library_dir();
            let target = lib_dir.join(book_id);
            if let (Ok(canon_lib), Ok(canon_target)) = (lib_dir.canonicalize(), target.canonicalize()) {
                if canon_target.starts_with(&canon_lib) && canon_target.is_file() {
                    if fs::remove_file(&canon_target).is_ok() {
                        respond_json(req, 200, &json!({"ok": true}));
                        return;
                    }
                }
            }
            respond_json(
                req,
                404,
                &json!({"ok": false, "error": crate::i18n::tr("Book not found", "未找到该图书")}),
            );
        }
        (Method::Post, "/api/state/reader") => {
            let body = read_json_body(&mut req);
            let prefs = state.update_reader(body);
            respond_json(req, 200, &json!({"ok": true, "reader": prefs}));
        }
        (Method::Post, "/api/state/language") => {
            let body = read_json_body(&mut req);
            let language = body.get("language").and_then(|v| v.as_str()).unwrap_or("en");
            let prefs = state.set_language(language);
            respond_json(req, 200, &json!({"ok": true, "language": prefs.language, "reader": prefs}));
        }
        (Method::Post, "/api/state/languages") => {
            let body = read_json_body(&mut req);
            let langs = body
                .get("languages")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let saved = state.update_preferred_languages(langs);
            respond_json(req, 200, &json!({"ok": true, "preferred_languages": saved}));
        }
        (Method::Post, "/api/state/progress") => {
            let body = read_json_body(&mut req);
            let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let cfi = body.get("cfi").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let fraction = body.get("fraction").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let title = body.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
            state.update_progress(id, cfi, fraction, title);
            respond_json(req, 200, &json!({"ok": true}));
        }
        (Method::Post, "/api/installer/run") => {
            let body = read_json_body(&mut req);
            let install_zlib = body.get("install_zlib").and_then(|v| v.as_bool()).unwrap_or(true);
            let create_shortcut = body.get("create_shortcut").and_then(|v| v.as_bool()).unwrap_or(true);
            let report = install_all(install_zlib, create_shortcut);
            respond_json(req, 200, &report);
        }
        (Method::Get, p) => {
            let rel = if p == "/" { "index.html" } else { p.trim_start_matches('/') };
            if let Some(file) = FRONTEND_DIR.get_file(rel) {
                let mime = mime_for_path(Path::new(rel));
                respond_bytes(req, 200, mime, file.contents().to_vec());
            } else {
                respond_text(req, 404, "Not found");
            }
        }
        _ => {
            respond_text(req, 404, "Not found");
        }
    }
}

fn scan_library(dir: &Path, progress: &HashMap<String, BookProgress>) -> Vec<LibraryBook> {
    anna_cli::repair_extensionless_books(dir);
    let mut books = Vec::new();
    collect_books(dir, dir, progress, &mut books);
    books.sort_by(|a, b| b.mtime.cmp(&a.mtime));
    books
}

fn collect_books(
    root: &Path,
    cur: &Path,
    progress: &HashMap<String, BookProgress>,
    out: &mut Vec<LibraryBook>,
) {
    let Ok(entries) = fs::read_dir(cur) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_books(root, &path, progress, out);
            continue;
        }
        let ext_lower = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if !SUPPORTED_EXTS.contains(&ext_lower.as_str()) {
            continue;
        }
        let Ok(rel_path) = path.strip_prefix(root) else {
            continue;
        };
        let rel = rel_path.to_string_lossy().replace('\\', "/");
        let meta = entry.metadata().ok();
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let mtime = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let prog = progress.get(&rel);
        out.push(LibraryBook {
            id: rel.clone(),
            name: path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Untitled")
                .to_string(),
            filename: path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("book")
                .to_string(),
            ext: ext_lower.to_ascii_uppercase(),
            size,
            mtime,
            url: format!("/api/books/{}", percent_encode(&rel)),
            progress: prog.map(|p| p.fraction).unwrap_or(0.0),
            cfi: prog.map(|p| p.cfi.clone()).unwrap_or_default(),
        });
    }
}

fn read_json_body(req: &mut Request) -> Value {
    let mut buf = String::new();
    let _ = req.as_reader().read_to_string(&mut buf);
    serde_json::from_str(&buf).unwrap_or(Value::Object(Default::default()))
}

fn respond_json<T: Serialize>(req: Request, status: u16, payload: &T) {
    let body = serde_json::to_vec(payload).unwrap_or_else(|_| b"{}".to_vec());
    let mut resp = Response::from_data(body).with_status_code(status);
    if let Ok(h) = Header::from_bytes("Content-Type", "application/json; charset=utf-8") {
        resp.add_header(h);
    }
    if let Ok(h) = Header::from_bytes("Cache-Control", "no-store") {
        resp.add_header(h);
    }
    let _ = req.respond(resp);
}

fn respond_bytes(req: Request, status: u16, mime: &str, bytes: Vec<u8>) {
    let mut resp = Response::from_data(bytes).with_status_code(status);
    if let Ok(h) = Header::from_bytes("Content-Type", mime) {
        resp.add_header(h);
    }
    if let Ok(h) = Header::from_bytes("Access-Control-Allow-Origin", "*") {
        resp.add_header(h);
    }
    let _ = req.respond(resp);
}

fn respond_text(req: Request, status: u16, text: &str) {
    let resp = Response::from_string(text).with_status_code(status);
    let _ = req.respond(resp);
}

fn mime_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("epub") => "application/epub+zip",
        Some("pdf") => "application/pdf",
        _ => "application/octet-stream",
    }
}

fn parse_query(q: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in q.split('&').filter(|s| !s.is_empty()) {
        if let Some((k, v)) = pair.split_once('=') {
            map.insert(percent_decode(k), percent_decode(v));
        } else {
            map.insert(percent_decode(pair), String::new());
        }
    }
    map
}

fn percent_decode(input: &str) -> String {
    let mut out = Vec::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
            out.push(bytes[i]);
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}