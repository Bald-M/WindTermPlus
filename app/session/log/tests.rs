use super::*;
use std::fs;

fn options(dir: &Path) -> LogOptions {
    LogOptions {
        mode: LogMode::Printable,
        file: dir.join("%n.log").to_string_lossy().into_owned(),
        pattern: "[%Y] %v!".into(),
        ..Default::default()
    }
}

#[test]
fn no_log_is_opened_until_enabled_and_names_stay_inside_the_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let opts = LogOptions {
        mode: LogMode::Off,
        ..options(tmp.path())
    };
    assert!(Writer::open(&opts, "a/b").unwrap().is_none());
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
    let mut opts = options(tmp.path());
    opts.file = tmp.path().join("%n_%%n.log").to_string_lossy().into_owned();
    let mut log = Writer::open(&opts, "../a/b").unwrap().unwrap();
    log.push(b"example\n").unwrap();
    let files: Vec<_> = fs::read_dir(tmp.path()).unwrap().collect();
    assert_eq!(files.len(), 1);
    assert!(
        files[0]
            .as_ref()
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with("_%n.log")
    );
}

#[test]
fn printable_filters_fragmented_escapes_and_preserves_unicode_across_reads() {
    let tmp = tempfile::tempdir().unwrap();
    let opts = options(tmp.path());
    {
        let mut log = Writer::open(&opts, "demo").unwrap().unwrap();
        for &b in "A\x1b[31m中\x1b[0m\x1b]2;private\x07\r\nnext\tline\npartial".as_bytes() {
            log.push(&[b]).unwrap();
        }
    }
    let year = chrono::Local::now().format("%Y").to_string();
    assert_eq!(
        fs::read_to_string(tmp.path().join("demo.log")).unwrap(),
        format!("[{year}] A中!\n[{year}] next\tline!\n[{year}] partial!")
    );
}

#[test]
fn raw_output_respects_create_append_overwrite_and_total_size_limit() {
    let tmp = tempfile::tempdir().unwrap();
    let mut opts = options(tmp.path());
    opts.mode = LogMode::All;
    let path = tmp.path().join("demo.log");
    let data = b"\x1b[31mred\x1b[0m\x00\xff";
    Writer::open(&opts, "demo")
        .unwrap()
        .unwrap()
        .push(data)
        .unwrap();
    assert!(Writer::open(&opts, "demo").is_err());
    assert_eq!(fs::read(&path).unwrap(), data);
    opts.existing = LogExisting::Append;
    opts.max_mib = 1;
    let mut log = Writer::open(&opts, "demo").unwrap().unwrap();
    assert!(log.push(&vec![42; 1024 * 1024]).unwrap());
    drop(log);
    let bytes = fs::read(&path).unwrap();
    assert_eq!(bytes.len(), 1024 * 1024);
    assert!(bytes.starts_with(data));
    opts.existing = LogExisting::Overwrite;
    Writer::open(&opts, "demo")
        .unwrap()
        .unwrap()
        .push(b"new")
        .unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"new");
}

#[test]
fn invalid_template_does_not_overwrite_an_existing_file() {
    let tmp = tempfile::tempdir().unwrap();
    let mut opts = options(tmp.path());
    let file = tmp.path().join("demo.log");
    fs::write(&file, "keep").unwrap();
    opts.existing = LogExisting::Overwrite;
    for pattern in ["%Q %v", "%#z %v", "no substitution", "%%v", "%v %v"] {
        opts.pattern = pattern.into();
        assert!(Writer::open(&opts, "demo").is_err(), "{pattern}");
        assert_eq!(fs::read_to_string(&file).unwrap(), "keep");
    }
}

#[cfg(unix)]
#[test]
fn log_writes_do_not_follow_symlinks_or_hardlinks() {
    let tmp = tempfile::tempdir().unwrap();
    let mut opts = options(tmp.path());
    opts.existing = LogExisting::Overwrite;
    let path = tmp.path().join("preserve.txt");
    fs::write(&path, "keep").unwrap();
    std::os::unix::fs::symlink(&path, tmp.path().join("link.log")).unwrap();
    fs::hard_link(&path, tmp.path().join("hard.log")).unwrap();
    assert!(Writer::open(&opts, "link").is_err());
    assert!(Writer::open(&opts, "hard").is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "keep");
}

#[test]
fn overwrite_waits_for_the_first_loggable_output() {
    let tmp = tempfile::tempdir().unwrap();
    let mut opts = options(tmp.path());
    let path = tmp.path().join("demo.log");
    fs::write(&path, "keep this session").unwrap();
    opts.existing = LogExisting::Overwrite;
    // A failed PTY start or a stream of only control sequences has no output.
    drop(Writer::open(&opts, "demo").unwrap());
    assert_eq!(fs::read_to_string(&path).unwrap(), "keep this session");
    let mut log = Writer::open(&opts, "demo").unwrap().unwrap();
    log.push(b"\x1b[2J").unwrap();
    drop(log);
    assert_eq!(fs::read_to_string(&path).unwrap(), "keep this session");
}

#[test]
fn explicitly_selected_log_names_preserve_percent_signs_and_spaces() {
    let tmp = tempfile::tempdir().unwrap();
    let mut opts = options(tmp.path());
    opts.existing = LogExisting::Overwrite;
    let chosen = tmp.path().join("100%n-%Y.log");
    let expanded = tmp
        .path()
        .join(format!("100name-{}.log", Local::now().format("%Y")));
    fs::write(&expanded, "untouched").unwrap();
    opts.file = LogOptions::picked_path(&chosen);
    let mut writer = Writer::open(&opts, "name").unwrap().unwrap();
    writer.push(b"line").unwrap();
    drop(writer);
    assert_eq!(fs::read_to_string(expanded).unwrap(), "untouched");
    assert!(fs::read_to_string(chosen).unwrap().ends_with("line!"));
    opts.file = tmp
        .path()
        .join("trailing space.log ")
        .to_string_lossy()
        .into_owned();
    assert_eq!(opts.path("name").unwrap(), PathBuf::from(&opts.file));
    opts.file = "  ".into();
    assert!(opts.validate().is_err());
}

#[test]
fn simultaneous_default_log_names_never_overwrite_or_block_the_next_shell() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("Shell_2026-01-01_00-00-00.log");
    let opts = LogOptions {
        mode: LogMode::All,
        ..Default::default()
    };
    let mut first = opts.open_output(&path).unwrap();
    first.write_all(b"first").unwrap();
    let mut second = opts.open_output(&path).unwrap();
    second.write_all(b"second").unwrap();
    let next = opts.open_output(&path).unwrap();
    drop((first, second, next));
    assert_eq!(fs::read(&path).unwrap(), b"first");
    assert_eq!(
        fs::read(tmp.path().join("Shell_2026-01-01_00-00-00-1.log")).unwrap(),
        b"second"
    );
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 3);
    let custom = LogOptions {
        file: path.to_string_lossy().into_owned(),
        ..opts
    };
    assert_eq!(
        custom.open_output(&path).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
}

#[test]
fn exiting_drains_unterminated_lines_from_active_and_just_closed_panes() {
    let ctx = egui::Context::default();
    let tmp = tempfile::tempdir().unwrap();
    let opts = LogOptions {
        pattern: "[%v]".into(),
        ..options(tmp.path())
    };
    let mut writers = Writers::default();
    let (active, _) = writers.start(&opts, "active", &ctx).unwrap().unwrap();
    let (closed, _) = writers.start(&opts, "closed", &ctx).unwrap().unwrap();
    for _ in 0..30 {
        assert!(active.record(b"row\n"));
        assert!(closed.record(b"row\n"));
    }
    assert!(active.record(b"tail"));
    assert!(closed.record(b"tail"));
    drop(closed);
    writers.finish();
    assert!(!active.record(b"late"));
    for name in ["active.log", "closed.log"] {
        assert_eq!(
            fs::read_to_string(tmp.path().join(name)).unwrap(),
            "[row]\n".repeat(30) + "[tail]"
        );
    }
}
