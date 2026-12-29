use super::*;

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
        s.upload(&local, &path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), payload);
        fs::write(&local, "changed").unwrap();
        assert!(s.upload(&local, &path).is_err());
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
        s.upload(&source, &remote).unwrap();
        s.download(&remote, &download).unwrap();
        for path in [remote, download] {
            assert_eq!(path.metadata().unwrap().permissions().mode() & 0o077, 0);
        }
    });
}
