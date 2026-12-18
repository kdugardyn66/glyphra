#![allow(clippy::result_large_err)]
//! The editor's server with the new file types: save and open a package through HTTP, see its
//! picture in the page, templates, recovery copies and the older file types.

use gl_editor::{util, Mode};
use serde_json::{json, Value};
use std::path::Path;

struct Server {
    port: u16,
    token: String,
}

impl Server {
    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }
    fn get(&self, path: &str) -> Result<ureq::Response, ureq::Error> {
        ureq::get(&self.url(path)).set("Cookie", &format!("mlt={}", self.token)).call()
    }
    fn get_json(&self, path: &str) -> Value {
        serde_json::from_str(&self.get(path).unwrap().into_string().unwrap()).unwrap()
    }
    fn post(&self, path: &str, body: Value) -> Result<Value, ureq::Error> {
        let r = ureq::post(&self.url(path))
            .set("Cookie", &format!("mlt={}", self.token))
            .set("Content-Type", "application/json")
            .send_string(&body.to_string())?;
        Ok(serde_json::from_str(&r.into_string().unwrap()).unwrap_or(Value::Null))
    }
}

fn q(s: &str) -> String {
    s.replace('%', "%25").replace(' ', "%20").replace('&', "%26").replace('#', "%23")
}

fn p(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[test]
fn packages_work_through_the_editor_server() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().canonicalize().unwrap();
    util::set_config_dir(root.join("cfg"));
    util::set_template_dirs(root.join("tpl-user"), root.join("tpl-system"));
    util::set_documents_dir(root.join("Documents").join("Glyphra"));
    let app = gl_editor::start_on(Mode::Desktop, None).unwrap();
    let s = Server { port: app.port.load(std::sync::atomic::Ordering::SeqCst), token: app.token.clone() };

    let docs = root.join("Documents").join("Glyphra");
    std::fs::create_dir_all(root.join("elsewhere")).unwrap();
    std::fs::write(root.join("elsewhere/logo.png"), [137u8, 80, 78, 71, 13, 10, 26, 10, 0, 0]).unwrap();
    std::fs::write(root.join("elsewhere/notes.pdf"), b"%PDF-1.4").unwrap();

    // /api/app tells the page where templates are
    let info = s.get_json("/api/app");
    assert_eq!(info["templatesDir"], p(&root.join("tpl-user")));
    assert_eq!(info["systemTemplatesDir"], p(&root.join("tpl-system")));

    // first save of a new document: Save As a package; outside files are copied in
    let target = root.join("Report.mdd");
    // a link in Markdown: forward slashes, and no \\?\ prefix (which `canonicalize` gives on Windows)
    let link_root = p(&root).trim_start_matches(r"\\?\").replace('\\', "/");
    let text = format!("# Report\n\n![logo]({link_root}/elsewhere/logo.png)\n\n[notes]({link_root}/elsewhere/notes.pdf)\n");
    let saved =
        s.post("/api/file/save", json!({"path": p(&target), "text": text, "from": p(&docs.join("Untitled Document 01.mdd"))})).unwrap();
    assert_eq!(saved["ok"], true);
    let changed = saved["text"].as_str().unwrap();
    assert!(changed.contains("![logo](picture/logo.png)") && changed.contains("[notes](other/notes.pdf)"), "{changed}");
    // it is a zip with the folders
    assert!(gl_package::is_zip_file(&target));
    let z = std::fs::File::open(&target).unwrap();
    let names: Vec<String> = zip::ZipArchive::new(z).unwrap().file_names().map(String::from).collect();
    assert!(
        names.contains(&"Report.md".to_string())
            && names.contains(&"picture/logo.png".to_string())
            && names.contains(&"other/notes.pdf".to_string()),
        "{names:?}"
    );

    // open it: the text, flagged as a package
    let opened = s.get_json(&format!("/api/file?path={}", q(&p(&target))));
    assert_eq!(opened["package"], true);
    assert_eq!(opened["text"], changed);
    assert!(opened.get("legacy").is_none() || opened["legacy"].is_null());

    // the page shows the picture, and the server hands it out
    s.post("/api/doc", json!({"path": p(&target), "text": changed})).unwrap();
    let state = s.get_json("/api/state?since=0&visible=1").to_string();
    let at = state.find("/fs/").unwrap_or_else(|| panic!("no picture in the page: {state}"));
    let end = state[at..].find(['"', '\'', '\\']).map(|e| at + e).unwrap();
    let pic = &state[at..end];
    assert!(pic.contains("logo.png"), "{pic}");
    let got = s.get(pic).unwrap();
    assert_eq!(got.status(), 200);

    // saving again with nothing outside changes no text
    let again = s.post("/api/file/save", json!({"path": p(&target), "text": changed, "from": p(&target)})).unwrap();
    assert!(again["text"].is_null());

    // Save As a plain .md: the files of the package are copied next to it
    let plain = root.join("plain").join("Report.md");
    let r = s.post("/api/file/save", json!({"path": p(&plain), "text": changed, "from": p(&target)})).unwrap();
    let plain_text = r["text"].as_str().unwrap();
    assert!(plain_text.contains("![logo](images/logo.png)"), "{plain_text}");
    assert!(root.join("plain/images/logo.png").is_file());
    assert_eq!(std::fs::read_to_string(&plain).unwrap(), plain_text);

    // an older file opens as plain text and is flagged
    let old = root.join("Old.mdd");
    std::fs::write(&old, "# Old\n").unwrap();
    let legacy = s.get_json(&format!("/api/file?path={}", q(&p(&old))));
    assert_eq!((legacy["text"].as_str(), legacy["legacy"].as_bool()), (Some("# Old\n"), Some(true)));
    let deck = root.join("Deck.mds");
    std::fs::write(&deck, "# Deck\n\n<!-- slide -->\n\n## Two\n").unwrap();
    assert_eq!(s.get_json(&format!("/api/file?path={}", q(&p(&deck))))["legacy"], true);

    // a template: save into the user folder, listed, made into text with its picture shown
    let tpl = root.join("tpl-user").join("Letter.mtd");
    std::fs::create_dir_all(root.join("tpl-user")).unwrap();
    s.post("/api/file/save", json!({"path": p(&tpl), "text": changed, "from": p(&target)})).unwrap();
    let list = s.get_json("/api/user-templates");
    let names: Vec<(String, String, bool)> = list["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["name"].as_str().unwrap().into(), t["kind"].as_str().unwrap().into(), t["system"].as_bool().unwrap()))
        .collect();
    assert_eq!(names, vec![("Letter".to_string(), "document".to_string(), false)]);
    let made = s.get_json(&format!("/api/user-template?path={}", q(&p(&tpl))));
    let text = made["text"].as_str().unwrap();
    assert!(text.contains("/picture/logo.png)") && text.starts_with("# Report"), "{text}");
    // and a shared template cannot be deleted from here
    std::fs::create_dir_all(root.join("tpl-system")).unwrap();
    let sys = root.join("tpl-system").join("Shared.mts");
    s.post("/api/file/save", json!({"path": p(&sys), "text": "# Shared\n"})).unwrap();
    // a shared template is a standard template of the app, not one of "My templates"
    let list = s.get_json("/api/user-templates");
    assert!(!list["templates"].as_array().unwrap().iter().any(|t| t["name"] == "Shared"));
    assert!(s.post("/api/user-template/delete", json!({"path": p(&sys)})).is_err());
    assert!(sys.is_file());

    // a recovery copy: a new document is kept as a hidden package in the documents folder
    s.post("/api/autosave", json!({"key": "k1", "path": p(&docs.join("Untitled Document 01.mdd")), "name": "Untitled Document 01.mdd", "text": "# unsaved\n", "family": "document"})).unwrap();
    assert!(docs.join(".Untitled Document 01.mdd").is_file());
    // a document that exists: next to it
    s.post("/api/autosave", json!({"key": "k2", "path": p(&target), "name": "Report.mdd", "text": "# changed\n", "family": "document"}))
        .unwrap();
    assert!(root.join(".Report.mdd").is_file());
    // saving (autosave with no text) removes it
    s.post("/api/autosave", json!({"key": "k2", "text": null})).unwrap();
    assert!(!root.join(".Report.mdd").exists());
    s.post("/api/autosave", json!({"key": "k1", "text": null})).unwrap();
    app.shutdown();
}
