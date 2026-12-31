//! mdcraft's editor API (on top of MarkDown Live's preview routes).
//!
//! | Route | What |
//! |---|---|
//! | `GET  /api/app` | version, platform, folders, preferences, recent files |
//! | `POST /api/doc` | `{path, text}`: the editor's text (renders the preview) |
//! | `GET  /api/file?path=` | read a text file |
//! | `POST /api/file/save` | `{path, text}`: write a text file (atomic) |
//! | `GET  /api/dir?path=&filter=` | list a folder (`md`, `image`, `all`) |
//! | `GET/POST /api/recent…` | recent documents (`/api/recent/remove`, `/api/recent/pin`) |
//! | `GET/POST /api/prefs` | preferences (`{"ui": …, "render": …}`) |
//! | `GET  /api/templates`, `/api/template?id=`, `/api/template/preview?id=` | templates |
//! | `POST /api/picture` | `{doc, src}`: the path to write for a picture in `doc` |
//! | `POST /api/autosave`, `GET /api/autosave/list`, `POST /api/autosave/discard` | document recovery |

use crate::app::App;
use crate::http::{json_resp, read_json};
use crate::markdown::{self, Ctx};
use crate::prefs;
use crate::util::{self, norm_path};
use crate::web::Request;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Text files larger than this are refused (the editor would choke on them anyway).
const MAX_TEXT: u64 = 32 * 1024 * 1024;

fn q<'a>(qs: &'a [(String, String)], k: &str) -> Option<&'a str> {
    qs.iter().find(|(a, _)| a == k).map(|(_, b)| b.as_str())
}

fn err(code: u16, msg: impl Into<String>) -> crate::web::Response {
    json_resp(code, &json!({"error": msg.into()}))
}

/// Identifies one version of a file on disk (size and modification time), so the editor can
/// tell when another application changed the document it has open.
pub fn file_stamp(p: &Path) -> Option<String> {
    let m = std::fs::metadata(p).ok().filter(|m| m.is_file())?;
    let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    Some(format!("{}:{t}", m.len()))
}

/// A three-way merge of the editor's text (`ours`) and the file on disk (`theirs`), both
/// changed from `base` (the text last loaded or saved). Returns the merged text and the
/// number of conflicts, which are marked in the text like git does.
pub fn merge_texts(base: &str, ours: &str, theirs: &str) -> (String, usize) {
    let mut opts = diffy::MergeOptions::new();
    opts.set_conflict_style(diffy::ConflictStyle::Merge);
    match opts.merge(base, ours, theirs) {
        Ok(text) => (text, 0),
        Err(text) => {
            let mut n = 0;
            let out: Vec<String> = text
                .split_inclusive('\n')
                .map(|l| {
                    let (body, nl) = l.strip_suffix('\n').map(|b| (b, "\n")).unwrap_or((l, ""));
                    match body {
                        "<<<<<<< ours" => {
                            n += 1;
                            format!("<<<<<<< Your changes{nl}")
                        }
                        ">>>>>>> theirs" => format!(">>>>>>> Changed on disk{nl}"),
                        _ => l.to_string(),
                    }
                })
                .collect();
            (out.concat(), n)
        }
    }
}

fn expand(p: &str) -> PathBuf {
    let p = p.trim();
    if let Some(rest) = p.strip_prefix("~/") {
        if let Some(h) = util::home_dir() {
            return h.join(rest);
        }
    }
    if p == "~" {
        if let Some(h) = util::home_dir() {
            return h;
        }
    }
    PathBuf::from(p)
}

/// Handles `/api/…` routes added by mdcraft. Returns the request back when the route isn't ours.
/// The pages waiting to be printed, by key.
pub static PRINT_PAGES: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, String>>> =
    std::sync::LazyLock::new(Default::default);

pub fn handle(app: &Arc<App>, req: Request, path: &str, qs: &[(String, String)]) -> Result<std::io::Result<()>, Request> {
    let r = match (req.method.as_str(), path) {
        ("GET", "/api/app") => {
            let v = json!({
                "name": "mdcraft",
                "version": env!("CARGO_PKG_VERSION"),
                "mode": if app.mode == crate::app::Mode::Desktop { "desktop" } else { "browser" },
                "platform": std::env::consts::OS,
                "home": util::home_dir().map(|h| h.to_string_lossy().to_string()),
                "documents": util::documents_dir().to_string_lossy(),
                "separator": std::path::MAIN_SEPARATOR.to_string(),
                "author": prefs::author(),
                "prefs": prefs::load(),
                "recent": prefs::recent(),
                "templatesDir": crate::user_templates::dir().to_string_lossy(),
                "sharedDocumentsDir": util::shared_documents_dir().map(|p| p.to_string_lossy().to_string()),
                "systemTemplatesDir": crate::user_templates::system_dir().to_string_lossy(),
                "startup": app.startup.lock().map(|s| {
                    // under the same lock, so the window knows whether a file it adds later is seen
                    app.startup_read.store(true, std::sync::atomic::Ordering::SeqCst);
                    s.clone()
                }).unwrap_or(Value::Null),
            });
            req.respond(json_resp(200, &v))
        }
        ("POST", "/api/doc") => {
            let body = read_json(&req);
            let (Some(p), Some(text)) = (body.get("path").and_then(|v| v.as_str()), body.get("text").and_then(|v| v.as_str())) else {
                return Ok(req.respond(err(400, "path and text required")));
            };
            app.set_document(expand(p), text.to_string());
            req.respond(json_resp(200, &json!({"ok": true})))
        }
        ("GET", "/api/file") => {
            let Some(p) = q(qs, "path") else { return Ok(req.respond(err(400, "path required"))) };
            let p = norm_path(&expand(p));
            match std::fs::metadata(&p) {
                Ok(m) if m.is_file() && m.len() > MAX_TEXT => {
                    req.respond(err(413, format!("{} is too large to edit ({} MB)", p.display(), m.len() / 1_048_576)))
                }
                Ok(m) if m.is_file() && crate::package::is_package(&p) => {
                    // a package: the Markdown comes out of the zip, the rest into the work folder
                    let unpack = q(qs, "recent") != Some("0");
                    match crate::package::open(&p, unpack) {
                        Ok(text) => {
                            if unpack {
                                prefs::add_recent(&p);
                            }
                            req.respond(json_resp(
                                200,
                                &json!({"path": p.to_string_lossy(), "text": text, "name": file_name(&p), "stamp": file_stamp(&p), "package": true}),
                            ))
                        }
                        Err(e) => req.respond(err(400, e)),
                    }
                }
                Ok(m) if m.is_file() => match std::fs::read(&p) {
                    Ok(bytes) => {
                        let legacy = crate::package::is_package_ext(&p)
                            || p.extension().map(|e| e.eq_ignore_ascii_case(gl_package::LEGACY_DOCUMENT)).unwrap_or(false);
                        let text = String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
                        let text = text.strip_prefix('\u{feff}').map(|s| s.to_string()).unwrap_or(text);
                        // `recent=0`: a check for changes made elsewhere, not the user opening it.
                        if q(qs, "recent") != Some("0") {
                            prefs::add_recent(&p);
                        }
                        req.respond(json_resp(
                            200,
                            &json!({"path": p.to_string_lossy(), "text": text, "name": file_name(&p), "stamp": file_stamp(&p), "legacy": legacy}),
                        ))
                    }
                    Err(e) => req.respond(err(500, format!("cannot read {}: {e}", p.display()))),
                },
                Ok(_) => req.respond(err(400, format!("{} is a folder", p.display()))),
                Err(e) => req.respond(err(404, format!("cannot open {}: {e}", p.display()))),
            }
        }
        ("POST", "/api/print/stash") => {
            // the page to print (see print.js): kept for the print window to load
            let body = read_json(&req);
            let Some(html) = body.get("html").and_then(|v| v.as_str()) else {
                return Ok(req.respond(err(400, "html required")));
            };
            let key = util::random_token();
            if let Ok(mut m) = PRINT_PAGES.lock() {
                if m.len() >= 4 {
                    m.clear();
                }
                m.insert(key.clone(), html.to_string());
            }
            req.respond(json_resp(200, &json!({"ok": true, "page": format!("/print/{key}")})))
        }
        ("POST", "/api/export/file") => {
            let body = read_json(&req);
            let (Some(fmt), Some(p), Some(text)) = (
                body.get("format").and_then(|v| v.as_str()),
                body.get("path").and_then(|v| v.as_str()),
                body.get("text").and_then(|v| v.as_str()),
            ) else {
                return Ok(req.respond(err(400, "format, path and text required")));
            };
            let p = expand(p);
            if p.is_dir() {
                return Ok(req.respond(err(400, format!("{} is a folder", p.display()))));
            }
            let title = body.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let base = body.get("base").and_then(|v| v.as_str()).filter(|b| !b.is_empty()).map(expand);
            match crate::export::export(fmt, text, title, base.as_deref()) {
                Ok(bytes) => match prefs::write_atomic(&p, &bytes) {
                    Ok(()) => req.respond(json_resp(200, &json!({"ok": true, "path": p.to_string_lossy(), "name": file_name(&p)}))),
                    Err(e) => req.respond(err(500, format!("cannot save {}: {e}", p.display()))),
                },
                Err(e) => req.respond(err(422, e)),
            }
        }
        ("POST", "/api/file/save") => {
            let body = read_json(&req);
            let (Some(p), Some(text)) = (body.get("path").and_then(|v| v.as_str()), body.get("text").and_then(|v| v.as_str())) else {
                return Ok(req.respond(err(400, "path and text required")));
            };
            let p = expand(p);
            if p.is_dir() {
                return Ok(req.respond(err(400, format!("{} is a folder", p.display()))));
            }
            let recent = body.get("recent").and_then(|v| v.as_bool()).unwrap_or(true);
            // one of the six formats is a package; `from` is where the document was before (its
            // files are brought along), `text` comes back when links were changed to point inside
            let from = body.get("from").and_then(|v| v.as_str()).map(|f| norm_path(&expand(f)));
            let saved = if crate::package::is_package_ext(&p) {
                crate::package::save(&p, text, from.as_deref())
            } else {
                // a plain file: what lived in a package's work folder is copied next to it
                let changed = crate::package::localize_plain(text, &p, from.as_deref());
                let out = changed.as_deref().unwrap_or(text);
                prefs::write_atomic(&p, out.as_bytes()).map(|()| changed).map_err(|e| format!("cannot save {}: {e}", p.display()))
            };
            match saved {
                Ok(changed) => {
                    let p = norm_path(&p);
                    if p.starts_with(crate::user_templates::system_dir()) {
                        crate::util::shared_template_saved(&p);
                    } else if recent {
                        prefs::add_recent(&p);
                    }
                    req.respond(json_resp(
                        200,
                        &json!({"ok": true, "path": p.to_string_lossy(), "name": file_name(&p), "stamp": file_stamp(&p), "text": changed}),
                    ))
                }
                Err(e) => req.respond(err(500, e)),
            }
        }
        ("GET", "/api/tools") => {
            let t = crate::diagrams::detected_tools(&app.settings());
            let s = |p: &Option<std::path::PathBuf>| p.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            req.respond(json_resp(200, &json!({"java": s(&t[0]), "plantumlJar": s(&t[1]), "plantuml": s(&t[2]), "python": s(&t[3])})))
        }
        ("GET", "/api/fonts") => req.respond(json_resp(200, &json!({"fonts": crate::fonts::families()}))),
        ("GET", "/api/file/stat") => {
            let Some(p) = q(qs, "path") else { return Ok(req.respond(err(400, "path required"))) };
            let p = norm_path(&expand(p));
            let stamp = file_stamp(&p);
            req.respond(json_resp(200, &json!({"exists": stamp.is_some(), "stamp": stamp})))
        }
        ("POST", "/api/merge") => {
            let body = read_json(&req);
            let get = |k: &str| body.get(k).and_then(|v| v.as_str());
            let (Some(base), Some(ours), Some(theirs)) = (get("base"), get("ours"), get("theirs")) else {
                return Ok(req.respond(err(400, "base, ours and theirs required")));
            };
            let (text, conflicts) = merge_texts(base, ours, theirs);
            req.respond(json_resp(200, &json!({"text": text, "conflicts": conflicts})))
        }
        ("GET", "/api/dir") => {
            let dir = q(qs, "path").filter(|s| !s.trim().is_empty()).map(expand).unwrap_or_else(util::documents_dir);
            let filter = q(qs, "filter").unwrap_or("md");
            req.respond(match list_dir(&dir, filter) {
                Ok(v) => json_resp(200, &v),
                Err(e) => err(404, e),
            })
        }
        ("GET", "/api/recent") => req.respond(json_resp(200, &json!(prefs::recent()))),
        ("POST", "/api/recent/remove") => {
            let body = read_json(&req);
            prefs::remove_recent(body.get("path").and_then(|v| v.as_str()));
            req.respond(json_resp(200, &json!(prefs::recent())))
        }
        ("POST", "/api/recent/pin") => {
            let body = read_json(&req);
            if let Some(p) = body.get("path").and_then(|v| v.as_str()) {
                prefs::pin_recent(p, body.get("pinned").and_then(|v| v.as_bool()).unwrap_or(true));
            }
            req.respond(json_resp(200, &json!(prefs::recent())))
        }
        ("GET", "/api/slide-types") => req.respond(json_resp(200, &crate::slide_types::list())),
        ("POST", "/api/slide-types") => match crate::slide_types::save(&read_json(&req)) {
            Ok(id) => req.respond(json_resp(200, &json!({ "id": id }))),
            Err(e) => req.respond(err(400, e)),
        },
        ("POST", "/api/slide-types/delete") => {
            let body = read_json(&req);
            match crate::slide_types::delete(body.get("id").and_then(|v| v.as_str()).unwrap_or("")) {
                Ok(()) => req.respond(json_resp(200, &json!({ "ok": true }))),
                Err(e) => req.respond(err(400, e)),
            }
        }
        ("GET", "/api/prefs") => req.respond(json_resp(200, &prefs::load())),
        ("POST", "/api/prefs") => {
            let body = read_json(&req);
            match prefs::update(&body) {
                Ok(v) => {
                    if body.get("render").is_some() {
                        app.set_settings(prefs::render_settings());
                    }
                    req.respond(json_resp(200, &v))
                }
                Err(e) => req.respond(err(500, e)),
            }
        }
        ("GET", "/api/templates") => {
            let list: Vec<Value> = match q(qs, "q").filter(|s| !s.trim().is_empty()) {
                Some(query) => gl_templates::search(query).into_iter().map(|t| json!(t)).collect(),
                None => gl_templates::all().iter().map(|t| json!(t)).collect(),
            };
            req.respond(json_resp(200, &json!(list)))
        }
        ("GET", "/api/template") => {
            let Some(t) = q(qs, "id").and_then(gl_templates::get) else { return Ok(req.respond(err(404, "no such template"))) };
            let text = gl_templates::instantiate(t, &template_vars());
            req.respond(json_resp(200, &json!({"id": t.id, "name": t.name, "kind": t.kind, "text": text})))
        }
        ("GET", "/api/template/preview") => {
            let Some(t) = q(qs, "id").and_then(gl_templates::get) else { return Ok(req.respond(err(404, "no such template"))) };
            let v = template_preview(app, t);
            req.respond(json_resp(200, &v).header("Cache-Control", "max-age=60"))
        }
        // ---------------------------------------------------------------- custom templates
        ("GET", "/api/user-templates") => {
            let dir = crate::user_templates::dir();
            req.respond(json_resp(
                200,
                &json!({"dir": dir.to_string_lossy(), "systemDir": crate::user_templates::system_dir().to_string_lossy(), "templates": crate::user_templates::list(), "shared": crate::user_templates::shared_list()}),
            ))
        }
        ("GET", "/api/user-template") => {
            let Some(p) = q(qs, "path").map(|p| norm_path(&expand(p))) else { return Ok(req.respond(err(400, "path required"))) };
            match crate::user_templates::instantiate(&p, &template_vars()) {
                Ok(text) => {
                    let t = crate::user_templates::describe(&p);
                    req.respond(json_resp(200, &json!({"path": p.to_string_lossy(), "name": t.as_ref().map(|t| t.name.clone()), "kind": t.map(|t| t.kind), "text": text})))
                }
                Err(e) => req.respond(err(404, e)),
            }
        }
        ("GET", "/api/user-template/preview") => {
            let Some(p) = q(qs, "path").map(|p| norm_path(&expand(p))) else { return Ok(req.respond(err(400, "path required"))) };
            match crate::user_templates::instantiate(&p, &template_vars()) {
                Ok(text) => {
                    let settings = app.settings();
                    let mut ctx = Ctx::new(&settings, p.clone(), vec![]);
                    ctx.sourcepos = false;
                    ctx.allow_scripts = false;
                    let r = markdown::render(&text, &ctx);
                    let meta: serde_json::Map<String, Value> = r.meta.into_iter().map(|(k, v)| (k, Value::String(v))).collect();
                    req.respond(json_resp(200, &json!({"html": r.html, "slides": r.slides, "meta": meta, "title": r.title})))
                }
                Err(e) => req.respond(err(404, e)),
            }
        }
        ("POST", "/api/user-template/rename") => {
            let body = read_json(&req);
            let (Some(p), Some(name)) = (body.get("path").and_then(|v| v.as_str()), body.get("name").and_then(|v| v.as_str())) else {
                return Ok(req.respond(err(400, "path and name required")));
            };
            if expand(p).starts_with(crate::user_templates::system_dir()) {
                return Ok(req.respond(err(400, "shared templates are changed by opening them: File › Open › Shared templates")));
            }
            match crate::user_templates::rename_in(&crate::user_templates::dir(), &expand(p), name) {
                Ok(to) => req.respond(json_resp(200, &json!({"path": to.to_string_lossy()}))),
                Err(e) => req.respond(err(400, e)),
            }
        }
        ("POST", "/api/user-template/delete") => {
            let body = read_json(&req);
            let Some(p) = body.get("path").and_then(|v| v.as_str()) else { return Ok(req.respond(err(400, "path required"))) };
            if expand(p).starts_with(crate::user_templates::system_dir()) {
                return Ok(req.respond(err(400, "shared templates are changed by opening them: File › Open › Shared templates")));
            }
            let Some(trash) = crate::user_templates::trash_dir() else { return Ok(req.respond(err(500, "no Trash folder"))) };
            match crate::user_templates::delete_in(&crate::user_templates::dir(), &expand(p), &trash) {
                Ok(to) => req.respond(json_resp(200, &json!({"trash": to.to_string_lossy()}))),
                Err(e) => req.respond(err(400, e)),
            }
        }
        ("GET", "/api/datetime") => req.respond(json_resp(200, &json!({ "formats": crate::util::date_formats() }))),
        ("GET", "/api/emoji-preview") => {
            // :shortcode: → glyph, through the renderer's own shortcode table
            let names = q(qs, "names").unwrap_or("");
            let settings = app.settings();
            let opts = markdown::options(&settings, false);
            let mut map = serde_json::Map::new();
            for n in names.split(',').filter(|n| !n.is_empty() && n.len() < 40).take(400) {
                let html = comrak::markdown_to_html(&format!(":{n}:"), &opts);
                let glyph = html.trim().trim_start_matches("<p>").trim_end_matches("</p>").trim().to_string();
                if !glyph.contains(':') {
                    map.insert(n.to_string(), Value::String(glyph));
                }
            }
            req.respond(json_resp(200, &Value::Object(map)).header("Cache-Control", "max-age=3600"))
        }
        ("POST", "/api/picture") => {
            let body = read_json(&req);
            let (Some(doc), Some(src)) = (body.get("doc").and_then(|v| v.as_str()), body.get("src").and_then(|v| v.as_str())) else {
                return Ok(req.respond(err(400, "doc and src required")));
            };
            let copy = body.get("copy").and_then(|v| v.as_bool()).unwrap_or(true);
            let file = body.get("kind").and_then(|v| v.as_str()) == Some("file");
            req.respond(match asset_path(app, &expand(doc), &expand(src), copy, file) {
                Ok(v) => json_resp(200, &v),
                Err(e) => err(400, e),
            })
        }
        ("POST", "/api/clipboard-image") => {
            let body = read_json(&req);
            let doc = body.get("doc").and_then(|v| v.as_str()).unwrap_or("");
            req.respond(match clipboard_image(app, &expand(doc)) {
                Ok(v) => json_resp(200, &v),
                Err(e) => err(400, e),
            })
        }
        ("POST", "/api/autosave") => {
            // the recovery copy: a hidden package (`.name.mdd`) next to the document, or
            // `.Untitled Document 01.mdd` in the documents folder
            let body = read_json(&req);
            let Some(key) = body.get("key").and_then(|v| v.as_str()).map(autosave_key).filter(|k| !k.is_empty()) else {
                return Ok(req.respond(err(400, "key required")));
            };
            let res = match body.get("text").and_then(|t| t.as_str()) {
                None => {
                    crate::package::recovery_remove(&key);
                    Ok(())
                }
                Some(text) => {
                    let doc = expand(body.get("path").and_then(|v| v.as_str()).unwrap_or(""));
                    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    let family = crate::package::family_of(body.get("family").and_then(|v| v.as_str()).unwrap_or(""));
                    let pristine = body.get("pristine").and_then(|v| v.as_bool()).unwrap_or(false);
                    crate::package::recovery_save_with(&key, &doc, name, text, family, &util::documents_dir(), pristine).map(|_| ())
                }
            };
            req.respond(match res {
                Ok(()) => json_resp(200, &json!({"ok": true})),
                Err(e) => err(500, format!("autosave failed: {e}")),
            })
        }
        ("GET", "/api/autosave/list") => {
            // Recoverable documents: recovery copies left by editors that are no longer running.
            req.respond(json_resp(200, &json!(crate::package::recovery_list(&recovery_dirs(), &process_alive))))
        }
        ("GET", "/api/autosave/for") => {
            let Some(p) = q(qs, "path").map(|p| norm_path(&expand(p))) else { return Ok(req.respond(err(400, "path required"))) };
            req.respond(json_resp(200, &crate::package::recovery_of(&p, &process_alive).unwrap_or(Value::Null)))
        }
        ("GET", "/api/autosave/get") => {
            let into = q(qs, "into").map(|p| norm_path(&expand(p)));
            match q(qs, "key").map(|k| crate::package::recovery_get(k, into.as_deref())) {
                Some(Ok(v)) => req.respond(json_resp(200, &v)),
                _ => req.respond(err(404, "no such autosave")),
            }
        }
        ("POST", "/api/autosave/discard") => {
            let body = read_json(&req);
            if let Some(key) = body.get("key").and_then(|v| v.as_str()) {
                crate::package::recovery_discard(key);
            }
            req.respond(json_resp(200, &json!({"ok": true})))
        }
        _ => return Err(req),
    };
    Ok(r)
}

/// Where recovery copies are looked for: the documents folder and the folders of recent files.
fn recovery_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![util::documents_dir()];
    for r in prefs::recent() {
        if let Some(d) = r["path"].as_str().and_then(|p| Path::new(p).parent()) {
            if !dirs.iter().any(|x| x == d) && dirs.len() < 60 {
                dirs.push(d.to_path_buf());
            }
        }
    }
    dirs
}

/// Only `[A-Za-z0-9_-]`, so a key can never leave the autosave folder.
fn autosave_key(k: &str) -> String {
    k.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(64).collect()
}

/// Whether another mdcraft process with this id still runs (its autosaves aren't orphans).
fn process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    // every editor tab of Glyphra runs inside the one process
    if pid == std::process::id() {
        return true;
    }
    #[cfg(target_os = "linux")]
    {
        let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
        comm.trim().starts_with("mdcraft") || comm.trim().starts_with("glyphra")
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        std::process::Command::new("kill")
            .arg("-0")
            .arg(pid.to_string())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        false
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

pub fn template_vars() -> gl_templates::Vars {
    let (year, month, day) = prefs::today();
    gl_templates::Vars { author: prefs::author(), year, month, day }
}

/// The template rendered (cached): HTML for the gallery thumbnail and the theme.
fn template_preview(app: &Arc<App>, t: &gl_templates::Template) -> Value {
    static CACHE: OnceLock<Mutex<HashMap<String, Value>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(v) = cache.lock().ok().and_then(|c| c.get(t.id).cloned()) {
        return v;
    }
    let text = gl_templates::instantiate(t, &template_vars());
    let settings = app.settings();
    let file = util::documents_dir().join(format!("{}.md", t.id));
    let mut ctx = Ctx::new(&settings, file, vec![]);
    ctx.sourcepos = false;
    ctx.allow_scripts = false;
    let r = markdown::render(&text, &ctx);
    let meta: serde_json::Map<String, Value> = r.meta.into_iter().map(|(k, v)| (k, Value::String(v))).collect();
    let v = json!({"id": t.id, "html": r.html, "slides": r.slides, "meta": meta, "title": r.title});
    if let Ok(mut c) = cache.lock() {
        c.insert(t.id.to_string(), v.clone());
    }
    v
}

const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "gif", "svg", "webp", "avif", "bmp", "tif", "tiff", "heic", "heif", "ico"];
const MEDIA_EXT: &[&str] = &["mp4", "webm", "mkv", "mov", "avi", "m4v", "ogv", "mp3", "wav", "ogg", "m4a", "flac", "opus"];
const MD_EXT: &[&str] = &["md", "markdown", "mdown", "mkd", "txt", "mdx", "mdd", "mds", "mdt", "mdp", "mtd", "mtt", "mts", "mtp"];
const DATA_EXT: &[&str] = &["csv", "tsv", "json", "pdb", "sdf", "mol", "cif", "py", "puml", "mmd", "dot"];

fn list_dir(dir: &Path, filter: &str) -> Result<Value, String> {
    let mut dir = norm_path(dir);
    // a folder that is not there (or not readable) shows the nearest folder above it that is,
    // else the home folder, so the file dialogs are never empty
    let mut note: Option<String> = None;
    let rd = loop {
        match std::fs::read_dir(&dir) {
            Ok(rd) => break rd,
            Err(e) => {
                note.get_or_insert_with(|| format!("Cannot open {}: {e}", dir.display()));
                let next = dir.parent().map(Path::to_path_buf).filter(|p| p != &dir && !p.as_os_str().is_empty());
                match next.or_else(|| util::home_dir().filter(|h| h != &dir)) {
                    Some(n) => dir = n,
                    None => return Err(note.unwrap_or_default()),
                }
            }
        }
    };
    let mut entries: Vec<Value> = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        let is_dir = meta.is_dir();
        let ext = markdown::ext_of(&name);
        let keep = is_dir
            || match filter {
                f if f.starts_with("ext:") => f[4..].split(',').any(|x| x == ext),
                "image" => IMAGE_EXT.contains(&ext.as_str()) || MEDIA_EXT.contains(&ext.as_str()),
                "data" => DATA_EXT.contains(&ext.as_str()) || MD_EXT.contains(&ext.as_str()),
                "all" => true,
                _ => MD_EXT.contains(&ext.as_str()),
            };
        if !keep {
            continue;
        }
        let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        let ctime = meta.created().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(mtime);
        entries.push(
            json!({"name": name, "path": e.path().to_string_lossy(), "dir": is_dir, "size": meta.len(), "mtime": mtime, "ctime": ctime}),
        );
    }
    entries.sort_by(|a, b| {
        let (da, db) = (a["dir"].as_bool().unwrap_or(false), b["dir"].as_bool().unwrap_or(false));
        db.cmp(&da).then_with(|| a["name"].as_str().unwrap_or("").to_lowercase().cmp(&b["name"].as_str().unwrap_or("").to_lowercase()))
    });
    entries.truncate(5000);
    let parent = dir.parent().map(|p| p.to_string_lossy().to_string());
    let mut places = vec![];
    if let Some(h) = util::home_dir() {
        places.push(json!({"name": "Home", "path": h.to_string_lossy()}));
        for (label, sub) in [("Documents", "Documents"), ("Desktop", "Desktop"), ("Downloads", "Downloads"), ("Pictures", "Pictures")] {
            let p = h.join(sub);
            if p.is_dir() {
                places.push(json!({"name": label, "path": p.to_string_lossy()}));
            }
        }
    }
    Ok(json!({"path": dir.to_string_lossy(), "parent": parent, "entries": entries, "places": places, "note": note}))
}

/// Relative path from `base` (a folder) to `target`, with `/` separators.
pub fn relative_path(base: &Path, target: &Path) -> Option<String> {
    let b: Vec<_> = base.components().collect();
    let t: Vec<_> = target.components().collect();
    let common = b.iter().zip(t.iter()).take_while(|(x, y)| x == y).count();
    if common == 0 {
        return None; // nothing in common
    }
    let ups = b.len() - common;
    if ups > 2 {
        return None; // far away: absolute is clearer
    }
    let mut parts: Vec<String> = std::iter::repeat_n("..".to_string(), ups).collect();
    parts.extend(t[common..].iter().map(|c| c.as_os_str().to_string_lossy().to_string()));
    Some(parts.join("/"))
}

/// What to write in the Markdown for a picture: a path relative to the document when
/// the document is saved (pictures from elsewhere are copied into `images/` next to it,
/// the way Word keeps pictures with the document), else the absolute path.
fn picture_path(app: &Arc<App>, doc: &Path, src: &Path, copy: bool) -> Result<Value, String> {
    asset_path(app, doc, src, copy, false)
}

/// Like [`picture_path`]; `file` is a file that is linked (Include file): it goes in `other/` of a package,
/// else in `files/` next to the document.
fn asset_path(app: &Arc<App>, doc: &Path, src: &Path, copy: bool, file: bool) -> Result<Value, String> {
    let src = norm_path(src);
    if !src.is_file() {
        return Err(format!("{} is not a file", src.display()));
    }
    let doc_saved = doc.is_file();
    let Some(doc_dir) = crate::package::doc_dir(doc).filter(|_| doc_saved).map(|d| norm_path(&d)) else {
        if let Some(d) = src.parent() {
            app.add_root(d.to_path_buf());
        }
        return Ok(json!({"path": src.to_string_lossy().replace('\\', "/"), "copied": false}));
    };
    if src.starts_with(&doc_dir) || !copy {
        if let Some(rel) = relative_path(&doc_dir, &src) {
            return Ok(json!({"path": rel, "copied": false}));
        }
        if let Some(d) = src.parent() {
            app.add_root(d.to_path_buf());
        }
        return Ok(json!({"path": src.to_string_lossy().replace('\\', "/"), "copied": false}));
    }
    // a package keeps its pictures in `picture/`, a plain Markdown file in `images/`
    let package = crate::package::is_package_ext(doc);
    let images = doc_dir.join(match (file, package) {
        (true, true) => "other",
        (true, false) => "files",
        (false, true) => "picture",
        (false, false) => "images",
    });
    std::fs::create_dir_all(&images).map_err(|e| format!("cannot create {}: {e}", images.display()))?;
    let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "picture".into());
    let mut target = images.join(&name);
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s.to_string(), format!(".{e}")),
        None => (name.clone(), String::new()),
    };
    let mut n = 2;
    while target.exists() && std::fs::read(&target).ok() != std::fs::read(&src).ok() {
        target = images.join(format!("{stem}-{n}{ext}"));
        n += 1;
    }
    if !target.exists() {
        std::fs::copy(&src, &target).map_err(|e| format!("cannot copy the picture: {e}"))?;
    }
    let rel = relative_path(&doc_dir, &target).unwrap_or_else(|| target.to_string_lossy().to_string());
    Ok(json!({"path": rel, "copied": true}))
}

/// "2026-12-25 14.21.07" for a Unix time (UTC), the way the pictures from the clipboard are named.
fn stamp(secs: u64) -> String {
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // civil date from days since 1970-01-01 (Howard Hinnant's algorithm)
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}.{:02}.{:02}", rem / 3_600, rem % 3_600 / 60, rem % 60)
}

/// The image on the clipboard as a .png file in the pictures folder of the document (like a picture
/// from a file); a document that is not saved yet keeps it in a temporary folder until it is saved.
fn clipboard_image(app: &Arc<App>, doc: &Path) -> Result<Value, String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("cannot reach the clipboard: {e}"))?;
    let img = cb.get_image().map_err(|_| "There is no image on the clipboard.".to_string())?;
    let mut bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut bytes, img.width as u32, img.height as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(&img.bytes).map_err(|e| e.to_string())?;
    }
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("glyphra-clipboard-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("Image {}.png", stamp(secs)));
    std::fs::write(&file, &bytes).map_err(|e| e.to_string())?;
    picture_path(app, doc, &file, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stamps() {
        assert_eq!(stamp(0), "1970-01-01 00.00.00");
        assert_eq!(stamp(1_782_397_267), "2026-06-25 14.21.07");
    }
    #[test]
    fn relative() {
        assert_eq!(relative_path(Path::new("/a/b"), Path::new("/a/b/img/x.png")).as_deref(), Some("img/x.png"));
        assert_eq!(relative_path(Path::new("/a/b"), Path::new("/a/c/x.png")).as_deref(), Some("../c/x.png"));
        assert_eq!(relative_path(Path::new("/a/b/c/d"), Path::new("/x/y.png")), None);
    }

    #[test]
    fn merges_edits_from_both_sides() {
        let base = "# Title\n\nOne\n\nTwo\n\nThree\n";
        let ours = "# Title\n\nOne, edited here\n\nTwo\n\nThree\n";
        let theirs = "# Title\n\nOne\n\nTwo\n\nThree, edited elsewhere\n";
        let (text, conflicts) = merge_texts(base, ours, theirs);
        assert_eq!(conflicts, 0);
        assert_eq!(text, "# Title\n\nOne, edited here\n\nTwo\n\nThree, edited elsewhere\n");
    }

    #[test]
    fn marks_conflicts() {
        let (text, conflicts) = merge_texts("a\nb\nc\n", "a\nmine\nc\n", "a\ntheirs\nc\n");
        assert_eq!(conflicts, 1);
        assert_eq!(text, "a\n<<<<<<< Your changes\nmine\n=======\ntheirs\n>>>>>>> Changed on disk\nc\n");
    }

    #[test]
    fn stamps_change_with_the_file() {
        let dir = std::env::temp_dir().join(format!("mdcraft-stamp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.md");
        assert_eq!(file_stamp(&f), None);
        std::fs::write(&f, "one").unwrap();
        let a = file_stamp(&f).unwrap();
        std::fs::write(&f, "three").unwrap();
        assert_ne!(file_stamp(&f).unwrap(), a);
        assert_eq!(file_stamp(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod list_dir_tests {
    use super::*;

    #[test]
    fn a_missing_folder_shows_the_nearest_folder_above_it() {
        let root = std::env::temp_dir().join(format!("gl-listdir-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Sub")).unwrap();
        let v = list_dir(&root.join("nope").join("deeper"), "md").unwrap();
        // (Windows shows the temp folder as 8.3 "RUNNER~1" in one spelling and "runneradmin" with \\?\ in the other)
        let got = std::fs::canonicalize(v["path"].as_str().unwrap()).unwrap();
        assert_eq!(got, std::fs::canonicalize(&root).unwrap());
        assert!(v["note"].as_str().unwrap().contains("Cannot open"));
        assert!(v["entries"].as_array().unwrap().iter().any(|e| e["name"] == "Sub"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
