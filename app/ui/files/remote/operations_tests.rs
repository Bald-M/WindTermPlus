use super::{
    operations::{partial, publish_reserved},
    *,
};

fn server(test: impl FnOnce(&mut Client<std::process::ChildStdin, std::process::ChildStdout>)) {
    let mut server = std::process::Command::new("/usr/libexec/sftp-server")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut client =
        Client::new(server.stdin.take().unwrap(), server.stdout.take().unwrap()).unwrap();
    test(&mut client);
    drop(client);
    server.wait().unwrap();
}

#[test]
fn creates_moves_and_removes_only_the_requested_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("dir [1]");
    let file = tmp.path().join("new file '中文'");
    let link = dir.join("link");
    let moved = dir.join("moved");
    server(|s| {
        s.mkdir(&dir).unwrap();
        s.create(&file).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"");
        fs::write(&file, b"original").unwrap();
        assert!(s.create(&file).is_err());
        s.symlink(&file, &link).unwrap();
        assert_eq!(fs::read_link(&link).unwrap(), file);
        let props = s.properties(&link).unwrap();
        assert_eq!(props.target.as_deref(), Some(file.as_path()));
        assert_eq!(props.attrs.kind(), 0o120000);
        assert!(s.rename(&file, &link).is_err());
        s.rename(&file, &moved).unwrap();
        assert!(!file.exists());
        assert_eq!(fs::read(&moved).unwrap(), b"original");
        assert!(s.remove(&dir, false).is_err());
        assert!(dir.is_dir());
        fs::write(&file, "outside").unwrap();
        s.remove(&dir, true).unwrap();
        assert!(!dir.exists());
        assert_eq!(fs::read(&file).unwrap(), b"outside");
    });
}

#[test]
fn binary_transfers_do_not_overwrite_existing_files_or_follow_links() {
    let tmp = tempfile::tempdir().unwrap();
    let local = tmp.path().join("source");
    let remote = tmp.path().join("remote");
    let dest = tmp.path().join("destination");
    fs::create_dir(&remote).unwrap();
    let payload: Vec<_> = (0..=255).cycle().take(100_003).collect();
    fs::write(&local, &payload).unwrap();
    let path = remote.join("file [$] '名'");
    server(|s| {
        s.upload(&local, &partial(&path), &path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), payload);
        fs::write(&local, "changed").unwrap();
        assert!(s.upload(&local, &partial(&path), &path).is_err());
        s.download(&path, &dest).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), payload);
        fs::write(&dest, "keep").unwrap();
        assert!(s.download(&path, &dest).is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"keep");
        let folder = tmp.path().join("copy");
        fs::create_dir(remote.join("empty")).unwrap();
        fs::write(remote.join(".hidden"), "ok").unwrap();
        s.download(&remote, &folder).unwrap();
        assert!(folder.join("empty").is_dir());
        assert_eq!(fs::read(folder.join(".hidden")).unwrap(), b"ok");
        assert_eq!(
            fs::read(folder.join(path.file_name().unwrap())).unwrap(),
            payload
        );
        let link = remote.join("link");
        std::os::unix::fs::symlink(&local, &link).unwrap();
        let outside = tmp.path().join("outside");
        assert!(s.download(&link, &outside).is_err());
        assert!(s.download(&remote, &outside).is_err());
        assert!(!outside.exists());
    });
}

#[test]
fn upload_and_download_keep_new_content_private() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    let remote = dir.path().join("remote");
    let download = dir.path().join("download");
    fs::write(&source, "private").unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o600)).unwrap();
    server(|s| {
        s.upload(&source, &partial(&remote), &remote).unwrap();
        s.download(&remote, &download).unwrap();
        for path in [remote, download] {
            assert_eq!(path.metadata().unwrap().permissions().mode() & 0o077, 0);
        }
    });
}

#[test]
fn upload_refuses_a_local_link_instead_of_copying_its_target() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("private");
    let link = dir.path().join("link");
    let remote = dir.path().join("copy");
    fs::write(&source, "not selected").unwrap();
    std::os::unix::fs::symlink(source, &link).unwrap();
    server(|s| {
        assert!(s.upload(&link, &partial(&remote), &remote).is_err());
        assert!(!remote.exists());
    });
}

#[test]
fn permission_changes_require_an_unchanged_regular_file_or_directory() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("folder");
    let link = dir.path().join("alias");
    fs::create_dir(&folder).unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    std::os::unix::fs::symlink(&folder, &link).unwrap();
    server(|s| {
        let original = s.properties(&folder).unwrap().attrs.mode.unwrap();
        assert!(s.permissions(&link, original, 0o700).is_err());
        s.permissions(&folder, original, 0o710).unwrap();
        assert_eq!(
            s.properties(&folder).unwrap().attrs.mode.unwrap() & 0o777,
            0o710
        );
        assert!(s.permissions(&folder, original, 0o777).is_err());
    });
}

#[test]
fn nested_walk_bounds_retained_paths_before_deleting_children() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("root");
    let child = root.join("child");
    let content = child.join("inside");
    fs::create_dir_all(&child).unwrap();
    fs::write(&content, b"keep").unwrap();
    // Enough room for either single directory, but not both at once.
    let limit = content.as_os_str().len() + size_of::<(PathBuf, bool)>();
    server(|s| {
        assert_eq!(s.walk(&root, None, 0, limit).unwrap_err().kind(), INVALID);
        assert_eq!(fs::read(&content).unwrap(), b"keep");
        s.remove(&root, true).unwrap();
        assert!(!root.exists());
    });
}

#[test]
fn replacing_content_keeps_the_file_and_refuses_unexpected_changes() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config '中文'");
    let link = dir.path().join("link");
    let long = vec![b'x'; 200_000];
    fs::write(&file, &long).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();
    symlink(&file, &link).unwrap();
    let inode = file.metadata().unwrap().ino();
    server(|s| {
        assert_eq!(s.read(&link, 300_000).unwrap(), long);
        assert_eq!(s.read(&file, 70_000).unwrap(), &long[..70_000]);
        assert!(s.replace(&link, Some(&long), b"short").unwrap());
        assert_eq!(fs::read(&file).unwrap(), b"short");
        assert!(link.is_symlink());
        let meta = file.metadata().unwrap();
        assert_eq!((meta.ino(), meta.mode() & 0o777), (inode, 0o640));
        // Neither a different nor a longer file may be replaced silently.
        for current in ["other", "short and more"] {
            fs::write(&file, current).unwrap();
            assert!(!s.replace(&file, Some(b"short"), b"new").unwrap());
            assert_eq!(fs::read(&file).unwrap(), current.as_bytes());
        }
        assert!(s.replace(&file, None, &long).unwrap());
        assert_eq!(fs::read(&file).unwrap(), long);
        assert!(s.replace(&file, Some(&long), b"").unwrap());
        assert_eq!(s.read(&file, 10).unwrap(), b"");
        let kind = s.read(dir.path(), 10).unwrap_err().kind();
        assert_eq!(kind, io::ErrorKind::InvalidInput);
        assert!(s.replace(&dir.path().join("gone"), None, b"a").is_err());
        assert!(!dir.path().join("gone").exists());
    });
}

/// Also run on an exFAT volume, by setting TMPDIR, to cover its missing exclusive rename.
#[test]
fn downloads_are_published_once_and_never_replace_an_item() {
    let dir = tempfile::tempdir().unwrap();
    // macOS adds `._` files on exFAT, so keep the source on another volume.
    let source = tempfile::tempdir_in("/tmp").unwrap();
    let remote = source.path().to_path_buf();
    fs::write(remote.join("a"), "content").unwrap();
    server(|s| {
        for (source, name) in [(remote.join("a"), "file"), (remote.clone(), "folder")] {
            let dest = dir.path().join(name);
            s.download(&source, &dest).unwrap();
            assert!(s.download(&source, &dest).is_err());
        }
    });
    assert_eq!(fs::read(dir.path().join("file")).unwrap(), b"content");
    assert_eq!(fs::read(dir.path().join("folder/a")).unwrap(), b"content");
}

#[test]
fn publishing_without_an_exclusive_rename_keeps_existing_items() {
    let dir = tempfile::tempdir().unwrap();
    let [file, folder, taken] = ["file", "folder", "taken"].map(|n| dir.path().join(n));
    fs::write(&file, "new").unwrap();
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("inside"), "new").unwrap();
    fs::write(&taken, "keep").unwrap();
    for source in [&file, &folder] {
        let error = publish_reserved(source, &taken).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        let dest = source.with_extension("done");
        publish_reserved(source, &dest).unwrap();
        assert!(!source.exists());
    }
    assert_eq!(fs::read(&taken).unwrap(), b"keep");
    assert_eq!(fs::read(dir.path().join("file.done")).unwrap(), b"new");
    assert_eq!(
        fs::read(dir.path().join("folder.done/inside")).unwrap(),
        b"new"
    );
}

#[test]
fn a_file_that_grows_during_a_download_ends_at_its_first_size() {
    // LSTAT reports 5 bytes, and READ then returns 8.
    let mut replies = vec![0, 0, 0, 5, 2, 0, 0, 0, 3];
    let mut reply = |kind: u8, id: u32, body: &[u8]| {
        replies.extend((5 + body.len() as u32).to_be_bytes());
        replies.push(kind);
        replies.extend(id.to_be_bytes());
        replies.extend(body);
    };
    let mut attrs = 5u32.to_be_bytes().to_vec();
    attrs.extend(5u64.to_be_bytes());
    attrs.extend(0o100644u32.to_be_bytes());
    reply(105, 1, &attrs);
    reply(105, 2, &attrs);
    reply(HANDLE, 3, b"\0\0\0\x01h");
    reply(103, 4, b"\0\0\0\x0812345678");
    reply(STATUS, 5, &[0; 4]);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("log");
    let mut client = Client::new(io::sink(), &replies[..]).unwrap();
    client.download(Path::new("/log"), &dest).unwrap();
    assert_eq!(fs::read(dest).unwrap(), b"12345");
}
