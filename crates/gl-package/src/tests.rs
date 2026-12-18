use super::*;
use std::path::PathBuf;

#[test]
fn formats() {
    assert_eq!(format_of(Path::new("a/x.mdd")), Some(Format { family: Family::Document, template: false }));
    // the names of the earlier builds are still read
    assert_eq!(format_of(Path::new("a/x.mdt")), Some(Format { family: Family::Document, template: false }));
    assert_eq!(format_of(Path::new("a/x.mtt")), Some(Format { family: Family::Document, template: true }));
    assert_eq!(format_of(Path::new("x.MTS")), Some(Format { family: Family::Spreadsheet, template: true }));
    assert_eq!(format_of(Path::new("x.mdp")).map(|f| f.family), Some(Family::Presentation));
    assert!(format_of(Path::new("x.md")).is_none());
    for f in Family::ALL {
        for t in [false, true] {
            assert_eq!(format_of_ext(f.ext(t)), Some(Format { family: f, template: t }));
        }
    }
    assert_eq!(markdown_name(Path::new("/a/Budget 2026.mds")), "Budget 2026.md");
}

fn tree(dir: &Path) {
    std::fs::create_dir_all(dir.join("picture")).unwrap();
    std::fs::create_dir_all(dir.join("media/sub")).unwrap();
    std::fs::create_dir_all(dir.join("other")).unwrap();
    std::fs::write(dir.join("picture/a.png"), [1u8, 2, 3]).unwrap();
    std::fs::write(dir.join("media/sub/s.mp3"), [9u8; 100]).unwrap();
    std::fs::write(dir.join("other/data.csv"), "a,b\n1,2\n").unwrap();
    std::fs::write(dir.join("ignored.txt"), "not packed").unwrap();
}

#[test]
fn pack_and_unpack_round_trip() {
    let t = tempfile::tempdir().unwrap();
    let work = t.path().join("work");
    tree(&work);
    let dest = t.path().join("Report.mdd");
    pack(&work, "Report.md", "# Hello\n\n![a](picture/a.png)\n", &dest).unwrap();
    assert!(is_zip_file(&dest));
    let r = read_text(&dest).unwrap();
    assert_eq!(r.md_name, "Report.md");
    assert!(r.text.starts_with("# Hello"));
    let out = t.path().join("out");
    let o = unpack(&dest, &out).unwrap();
    assert_eq!(o.text, r.text);
    assert_eq!(std::fs::read(out.join("picture/a.png")).unwrap(), vec![1, 2, 3]);
    assert_eq!(std::fs::read(out.join("media/sub/s.mp3")).unwrap().len(), 100);
    assert_eq!(std::fs::read_to_string(out.join("other/data.csv")).unwrap(), "a,b\n1,2\n");
    assert_eq!(std::fs::read_to_string(out.join("Report.md")).unwrap(), r.text);
    assert!(!out.join("ignored.txt").exists());
    // no temp file is left next to the package
    let left: Vec<_> =
        std::fs::read_dir(t.path()).unwrap().filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(left.iter().all(|n| !n.ends_with(".tmp")), "{left:?}");
}

#[test]
fn repacking_replaces_the_file() {
    let t = tempfile::tempdir().unwrap();
    let work = t.path().join("w");
    std::fs::create_dir_all(&work).unwrap();
    let dest = t.path().join("x.mdp");
    pack(&work, "x.md", "one", &dest).unwrap();
    pack(&work, "x.md", "two", &dest).unwrap();
    assert_eq!(read_text(&dest).unwrap().text, "two");
}

#[test]
fn plain_files_are_not_zip() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("old.mdd");
    std::fs::write(&p, "# old\n").unwrap();
    assert!(!is_zip_file(&p));
    assert!(read_text(&p).is_err());
    assert!(!is_zip_file(&t.path().join("missing.mdd")));
}

#[test]
fn unsafe_entries_are_not_unpacked() {
    use std::io::Write;
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("evil.mdd");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    z.start_file("evil.md", o).unwrap();
    z.write_all(b"# x").unwrap();
    for name in ["../escape.txt", "picture/../../escape2.txt", "/abs.txt", "other\\win.txt", "elsewhere/file.txt", "picture/ok.png"] {
        z.start_file(name, o).unwrap();
        z.write_all(b"x").unwrap();
    }
    z.finish().unwrap();
    let out = t.path().join("out");
    unpack(&p, &out).unwrap();
    assert!(out.join("picture/ok.png").exists());
    assert!(!t.path().join("escape.txt").exists());
    assert!(!t.path().join("escape2.txt").exists());
    assert!(!out.join("elsewhere").exists());
    assert!(!out.join("abs.txt").exists());
}

#[test]
fn a_zip_without_markdown_is_refused() {
    use std::io::Write;
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("empty.mdd");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
    z.start_file("picture/a.png", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(b"x").unwrap();
    z.finish().unwrap();
    assert!(read_text(&p).is_err());
    assert!(unpack(&p, &t.path().join("o")).is_err());
}

#[test]
fn template_folders() {
    let loc = Locations {
        home: Some(PathBuf::from("/Users/kris")),
        xdg_data: None,
        public: Some(PathBuf::from(r"D:\Users\Public")),
        app_data: Some(PathBuf::from(r"C:\Users\kris\AppData\Roaming")),
    };
    assert_eq!(system_templates_dir(Os::MacOs, &loc, "nl-NL"), PathBuf::from("/Users/Shared/Glyphra/Templates/nl-NL"));
    assert_eq!(
        user_templates_dir(Os::MacOs, &loc, "en").unwrap(),
        PathBuf::from("/Users/kris/Library/Application Support/Glyphra/Templates/en")
    );
    assert_eq!(system_templates_dir(Os::Linux, &loc, "de-DE"), PathBuf::from("/usr/local/share/glyphra/templates/de-DE"));
    assert_eq!(user_templates_dir(Os::Linux, &loc, "en").unwrap(), PathBuf::from("/Users/kris/.local/share/glyphra/templates/en"));
    let xdg = Locations { xdg_data: Some(PathBuf::from("/data")), ..loc.clone() };
    assert_eq!(user_templates_dir(Os::Linux, &xdg, "en").unwrap(), PathBuf::from("/data/glyphra/templates/en"));
    assert!(system_templates_dir(Os::Windows, &loc, "en").ends_with("Glyphra/Templates/en"));
    assert!(user_templates_dir(Os::Windows, &loc, "fr-FR").unwrap().ends_with("Glyphra/Templates/fr-FR"));
    // a language code cannot leave the folder
    assert_eq!(system_templates_dir(Os::Linux, &loc, "../x"), PathBuf::from("/usr/local/share/glyphra/templates/x"));
    assert!(user_templates_dir(Os::Linux, &Locations::default(), "en").is_none());
}

#[test]
fn recovery_names() {
    let f = Path::new("/home/k/Documents/Glyphra");
    assert_eq!(recovery_new(f, Family::Document, |_| false).unwrap(), f.join(".Untitled Document 01.mdd"));
    assert_eq!(recovery_new(f, Family::Spreadsheet, |_| false).unwrap(), f.join(".Untitled Spreadsheet 01.mds"));
    assert_eq!(
        recovery_new(f, Family::Presentation, |p| p.ends_with(".Untitled Presentation 01.mdp")).unwrap(),
        f.join(".Untitled Presentation 02.mdp")
    );
    assert!(recovery_new(f, Family::Document, |_| true).is_none());
    assert_eq!(
        recovery_new(f, Family::Document, |p| !p.ends_with(".Untitled Document 99.mdd")).unwrap(),
        f.join(".Untitled Document 99.mdd")
    );
    assert_eq!(recovery_for(Path::new("/a/b/Plan.md"), Family::Document), PathBuf::from("/a/b/.Plan.mdd"));
    assert_eq!(recovery_for(Path::new("/a/b/Budget.md"), Family::Spreadsheet), PathBuf::from("/a/b/.Budget.mds"));
    assert_eq!(recovery_for(Path::new("/a/b/Talk.mdp"), Family::Presentation), PathBuf::from("/a/b/.Talk.mdp"));
    assert_eq!(recovery_for(Path::new("/a/b/Memo.mtd"), Family::Document), PathBuf::from("/a/b/.Memo.mtd"));
}

#[test]
fn a_note_travels_with_the_package() {
    let t = tempfile::tempdir().unwrap();
    let w = t.path().join("w");
    std::fs::create_dir_all(&w).unwrap();
    let a = t.path().join("a.mtd");
    pack_with(&w, "a.md", "x", &a, Some(BUILTIN_NOTE)).unwrap();
    assert_eq!(comment_of(&a).as_deref(), Some(BUILTIN_NOTE));
    let b = t.path().join("b.mtd");
    pack(&w, "b.md", "x", &b).unwrap();
    assert_eq!(comment_of(&b), None);
}
