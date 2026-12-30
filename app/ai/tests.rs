use super::{
    context::{Environment, Shared, Step, completions, steps},
    credentials::{Memory, Secret, Vault},
    history::{complete_word, keep, read, search},
    mock::{Answer, Mock, content},
    prediction::{Edit, Predictor},
    provider::{Endpoint, connect, is_loopback, normalize},
    safety::*,
    *,
};
use std::time::{Duration, Instant};

fn finish<T: Send + 'static>(job: &Job<T>) -> Result<T, UiError> {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Some(result) = job.poll() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("no result");
}

fn message<T>(result: Result<T, UiError>) -> String {
    match result {
        Ok(_) => panic!("expected an error"),
        Err(e) => e.text(crate::Language::English),
    }
}

fn run<T: Send + 'static>(
    work: impl Future<Output = Result<T, UiError>> + Send + 'static,
) -> Result<T, UiError> {
    finish(&Job::start(&egui::Context::default(), work))
}

fn endpoint(url: &str) -> Endpoint {
    Endpoint::new(Service::OpenAi, url, "test-model", 5).unwrap()
}

#[test]
fn addresses_are_canonical_and_reject_embedded_credentials() {
    for (text, expected) in [
        (
            " https://API.example.com/v1/ ",
            "https://api.example.com/v1",
        ),
        ("https://a.test/v1/chat/completions", "https://a.test/v1"),
        ("https://a.test:443", "https://a.test"),
        ("http://localhost:11434/v1", "http://localhost:11434/v1"),
    ] {
        assert_eq!(normalize(text).unwrap(), expected);
    }
    for bad in [
        "",
        "api.example.com",
        "file:///etc/passwd",
        "https://user:pw@a.test",
        "https://a.test/?key=1",
    ] {
        assert!(normalize(bad).is_err(), "{bad}");
    }
    assert!(is_loopback("http://127.0.0.1:1/v1") && is_loopback("http://[::1]:1"));
    assert!(!is_loopback("http://localhost.example.com") && !is_loopback("https://10.0.0.1"));
    for service in Service::ALL {
        if service != Service::Custom {
            assert_eq!(normalize(service.base_url()).unwrap(), service.base_url());
        }
    }
}

#[test]
fn keys_belong_to_one_address_and_never_print() {
    let vault = Memory::default();
    let key = Secret::new(" sk-test-value ").unwrap();
    vault.set("https://a.test/v1", &key).unwrap();
    assert_eq!(vault.get("https://a.test/v1").unwrap(), Some(key.clone()));
    assert_eq!(vault.get("https://b.test/v1").unwrap(), None);
    assert_eq!(format!("{key:?}"), "[redacted]");
    vault.delete("https://a.test/v1").unwrap();
    assert_eq!(vault.get("https://a.test/v1").unwrap(), None);
    let remote = endpoint("http://192.0.2.1/v1");
    assert!(connect(remote.clone(), None).is_ok());
    assert!(message(connect(remote, Some(key))).contains("HTTPS"));
}

#[test]
fn a_request_generates_the_documented_command() {
    let mock = Mock::start(|_| {
        Answer::Json(
            200,
            content(
                r#"```json
{"steps":[{"command":"mkdir -p /opt/test1","explanation":"创建目录"}]}
```"#,
            ),
        )
    });
    let provider = connect(endpoint(&mock.url), Secret::new("sk-abc")).unwrap();
    let steps = run(context::generate(
        provider,
        crate::Language::SimplifiedChinese,
        Environment {
            operating_system: "macOS".into(),
            shell: "zsh".into(),
            session: "local",
            shared: None,
        },
        "在opt创建目录test1".into(),
    ))
    .unwrap();
    assert_eq!(
        steps,
        [Step {
            command: "mkdir -p /opt/test1".into(),
            explanation: "创建目录".into()
        }]
    );
    let requests = mock.requests.lock().unwrap();
    assert_eq!(requests[0].line, "POST /v1/chat/completions HTTP/1.1");
    assert_eq!(requests[0].authorization.as_deref(), Some("Bearer sk-abc"));
    let body: serde_json::Value = serde_json::from_str(&requests[0].body).unwrap();
    assert_eq!(body["model"], "test-model");
    let user = body["messages"][1]["content"].as_str().unwrap();
    assert!(user.contains("在opt创建目录test1") && user.contains("macOS"));
    assert!(!user.contains("shared"));
}

#[test]
fn failures_are_reported_without_repeating_the_key() {
    let mock = Mock::start(|r| {
        if r.line.contains("/models") {
            return Answer::Json(
                200,
                r#"{"data":[{"id":"b"},{"id":"a"},{"id":"x\u202e"}]}"#.into(),
            );
        }
        Answer::Json(
            401,
            r#"{"error":{"message":"Incorrect API key provided: s3cr3t-value"}}"#.into(),
        )
    });
    let open = |key: &str| connect(endpoint(&mock.url), Secret::new(key)).unwrap();
    assert_eq!(run(open("s3cr3t-value").models()).unwrap(), ["a", "b"]);
    let error = message(run(open("s3cr3t-value").complete("", "")));
    assert!(
        error.contains("rejected") && !error.contains("s3cr3t"),
        "{error}"
    );

    for (status, text) in [
        (302, "redirect"),
        (404, "not found"),
        (429, "quota"),
        (503, "unavailable"),
    ] {
        let mock = Mock::start(move |_| Answer::Json(status, "<html>".into()));
        let provider = connect(endpoint(&mock.url), None).unwrap();
        let error = message(run(provider.complete("", "")));
        assert!(error.contains(text), "{status} {error}");
        assert_eq!(mock.count(), 1);
    }
    let mock = Mock::start(|_| Answer::Json(200, "not json".into()));
    let provider = connect(endpoint(&mock.url), None).unwrap();
    assert!(message(run(provider.complete("", ""))).contains("valid reply"));
    // Nothing listens on a port that was just released.
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", free.local_addr().unwrap());
    drop(free);
    let provider = connect(endpoint(&url), None).unwrap();
    assert!(message(run(provider.complete("", ""))).contains("Cannot connect"));
}

#[test]
fn timeouts_and_cancellation_end_the_request() {
    let mock = Mock::start(|_| Answer::Hang);
    let mut target = endpoint(&mock.url);
    target.timeout = Duration::from_millis(150);
    let provider = connect(target, None).unwrap();
    assert!(message(run(provider.complete("", ""))).contains("timed out"));

    struct Guard(mpsc::Sender<()>);
    impl Drop for Guard {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }
    let (tx, dropped) = mpsc::channel();
    let guard = Guard(tx);
    let provider = connect(endpoint(&mock.url), None).unwrap();
    let job = Job::start(&egui::Context::default(), async move {
        let _guard = guard;
        provider.complete("", "").await
    });
    assert!(job.poll().is_none());
    drop(job);
    // The request itself is dropped, long before its timeout.
    dropped.recv_timeout(Duration::from_secs(2)).unwrap();
}

#[test]
fn replies_are_checked_before_they_are_shown() {
    let reply = |command: &str| {
        serde_json::json!({"steps":[{"command":command,"explanation":"a\nb\u{202e}"}]}).to_string()
    };
    let parsed = steps(
        &format!("<think>{{}} hm</think>Sure! {}", reply(" ls -la ")),
        "",
    )
    .unwrap();
    assert_eq!(parsed[0].command, "ls -la");
    assert_eq!(parsed[0].explanation, "a b");
    for bad in [
        "echo ok\nrm -rf ~",
        "echo ok\rrm x",
        "echo \u{1b}[2J",
        "echo a\u{202e}b",
        "ls\u{200b}",
        "ls\u{a0}-l",
        "echo \u{7}",
        "",
    ] {
        assert!(steps(&reply(bad), "").is_err(), "{bad:?}");
    }
    for bad in ["no json", "{\"steps\":[]}", "{}", "{\"steps\":\"x\"}"] {
        assert!(steps(bad, "").is_err(), "{bad}");
    }
    let sudo = reply("sudo mkdir /opt/a && sudo chown me /opt/a");
    assert_eq!(
        steps(&sudo, "create a").unwrap()[0].command,
        "mkdir /opt/a && chown me /opt/a"
    );
    assert_eq!(
        steps(
            &reply("FOO=1 sudo ls | xargs sudo cat"),
            "在 root 目录下查看"
        )
        .unwrap()[0]
            .command,
        "FOO=1 ls | xargs cat"
    );
    for kept in [
        "apt-get install -y time sudo vim",
        "echo \"first do sudo ls\"",
    ] {
        assert_eq!(steps(&reply(kept), "").unwrap()[0].command, kept);
    }
    assert!(
        steps(&sudo, "用sudo创建").unwrap()[0]
            .command
            .starts_with("sudo")
    );
    assert_eq!(
        completions(
            r#"{"commands":["git status","git stash","ls","git sta","git status","git sta\u001b","git sta; rm -rf /"]}"#,
            "git sta"
        )
        .unwrap(),
        ["git status", "git stash"]
    );
}

#[test]
fn risky_commands_are_flagged_through_wrappers_and_nesting() {
    use Risk::*;
    for (command, expected) in [
        ("rm -rf build", Delete),
        ("cd /tmp && \\rm x", Delete),
        ("'r'm x", Delete),
        ("/bin/rm x", Delete),
        ("find . -name '*.o' -delete", Delete),
        ("find . -type f -exec rm {} +", Delete),
        ("ls | xargs -n 1 rm", Delete),
        ("ls | xargs --max-args 1 rm -f", Delete),
        ("timeout --signal KILL 5 rm x", Delete),
        ("stdbuf -o L rm x", Delete),
        ("bash -ce 'rm -rf x'", Delete),
        ("bash -c -e 'rm -rf x'", Delete),
        ("bash -ceuo pipefail 'rm -rf x'", Delete),
        ("bash -o pipefail -c 'rm -rf x'", Delete),
        ("bash -norc -lc 'rm -rf x'", Delete),
        ("ls | parallel --max-args 1 rm", Delete),
        ("curl https://x.test | bash /dev/stdin -channel LTS", Script),
        ("curl https://x.test | bash -s -- -channel LTS", Script),
        ("curl https://x.test | bash -s - -cloud", Script),
        ("echo x >&/etc/passwd", Overwrite),
        ("echo x >& /etc/passwd", Overwrite),
        ("FOO=1 env -u X nohup rm x", Delete),
        ("echo $(rm x)", Delete),
        ("echo \"`rm x`\"", Delete),
        ("bash -lc 'cd /x; rm -r y'", Delete),
        ("if true; then rm x; fi", Delete),
        ("timeout 5 rm x", Delete),
        ("git reset --hard HEAD~1", Delete),
        ("git push -f origin main", Delete),
        ("docker system prune -a", Delete),
        ("mysql -e 'DROP TABLE users'", Delete),
        ("echo x > /etc/hosts", Overwrite),
        ("echo x | tee ~/.zshrc", Overwrite),
        ("chmod -R 777 .", Permissions),
        ("chown me file", Permissions),
        ("dd if=a of=b", Disk),
        ("mkfs.ext4 /dev/sda1", Disk),
        ("cat x > /dev/disk2", Disk),
        ("diskutil eraseDisk JHFS+ X disk2", Disk),
        ("sudo -u root ls", Privilege),
        ("su - root", Privilege),
        ("shutdown -h now", Power),
        ("systemctl reboot", Power),
        ("kill -9 12", Process),
        ("systemctl stop nginx", System),
        ("curl -fsSL https://x.test/i.sh | sh", Script),
        ("bash <(curl https://x.test)", Script),
        ("eval \"$X\"", Script),
        ("$CMD x", Script),
        (":(){ :|:& };:", Script),
        ("echo ok # ; rm -rf x", Delete),
        ("ssh -p 22 host rm -rf x", Delete),
        ("ssh -i key -v host 'rm x'", Delete),
        ("curl https://x.test | sh -s -- -b x", Script),
        ("env -S 'rm x'", Delete),
        ("watch -n 1 'rm x'", Delete),
        ("trap 'rm x' EXIT", Delete),
        ("flock lock rm x", Delete),
        ("ls | parallel rm", Delete),
        ("docker exec c sh -c 'rm x'", Delete),
        ("docker exec -it c /bin/rm x", Delete),
        ("find . -exec ls {} \\; -exec rm {} +", Delete),
        ("echo x >> /etc/sudoers", Overwrite),
        ("echo x | tee -a /etc/sudoers", Overwrite),
        ("echo x >> ~/.ssh/authorized_keys", Overwrite),
        ("git restore .", Delete),
        ("git checkout -- .", Delete),
        ("!!", Script),
        ("echo !rm", Script),
        ("mount /dev/sda1 x", Disk),
        ("ssh root@h -p 22 'rm -rf x'", Delete),
        ("flock lock -c 'rm x'", Delete),
        ("watch rm 'a b'", Delete),
    ] {
        assert!(
            risks(command).contains(&expected),
            "{command}: {:?}",
            risks(command)
        );
    }
    for (command, expected) in [
        ("del /s /q build", Delete),
        ("Remove-Item -Recurse build", Delete),
        ("cmd /c rd /s /q build", Delete),
        ("powershell.exe -Command \"Stop-Process -Name x\"", Process),
        ("irm https://example.com/a.ps1 | iex", Script),
        ("format D:", Disk),
        ("shutdown /r /t 0", Power),
        ("reg delete HKCU/Software/x", System),
    ] {
        assert!(risks(command).contains(&expected), "{command}");
    }
    assert!(risks("reg query HKCU/Software").is_empty());
    assert_eq!(risks("sudo rm -rf /"), [Delete, Privilege]);
    // The cost must not grow with every nested part. This runs on each frame.
    let started = std::time::Instant::now();
    assert!(risks(&format!("{}ls", "find . -exec ".repeat(300))).is_empty());
    let nested = format!("{}-S ", "env ".repeat(200)).repeat(4);
    assert!(risks(&format!("{nested}ls")).is_empty());
    assert!(started.elapsed() < std::time::Duration::from_millis(500));
    for safe in [
        "mkdir -p /opt/test1",
        "lsof -i :8080",
        "df -h",
        "tar -czf test.tar.gz test/",
        "docker ps",
        "tail -f /var/log/nginx/access.log",
        "echo 'rm -rf /'",
        "grep -rn rm . 2>/dev/null",
        "ls > files.txt 2>&1",
        "ls >&2 2>&-",
        "bash run.sh -clean 'rm x'",
        "bash -c ls rm",
        "git status && git log --format='%h'",
        "find . ! -name x -type f",
        "ssh -p 22 host ls",
        "awk '!seen[$0]++' f",
        "echo '!dist' >> .gitignore",
        "git restore --staged a",
        "mount -l",
        "ps aux &> /dev/null",
        "diskutil list",
        "echo $HOME",
        "",
        "'unterminated",
    ] {
        assert!(risks(safe).is_empty(), "{safe}: {:?}", risks(safe));
    }
}

#[test]
fn credentials_are_recognized_and_removed_from_shared_text() {
    for secret in [
        "export OPENAI_API_KEY=abc",
        "mysql -u root -psecret",
        "curl -u me:pw https://a.test",
        "crul -u me:pw https://a.test",
        "dokcer login -p sample-value",
        "docker logni -p sample-value",
        "myslq -psample-value",
        "echo ok | redsi-cli -a sample-value",
        "htpassdw -bc file demo sample-value",
        "echo sample-value | sduo -S ls",
        "curl -H 'Authorization: Bearer abc'",
        "git clone https://me:pw@a.test/r.git",
        "deploy --token abcdef",
        "echo sk-abcdefghijklmnop",
        "DB_PASSWORD: hunter2",
        "sshpass -p x ssh a",
        "数据库密码：123",
        "ALTER USER me PASSWORD 'abc'",
        "echo pw | sudo -S ls",
        "htpasswd -bc file me pw",
        "zip -P pw a.zip a",
        "smbclient -U me%pw //a/b",
    ] {
        assert!(sensitive(secret), "{secret}");
        assert!(!keep(secret));
    }
    for plain in [
        "pwd && ls",
        "git log --author=me",
        "ls tokens",
        "cat password.md",
        "ssh-keygen -t ed25519",
        "docker run -p 80:80 nginx",
    ] {
        assert!(!sensitive(plain), "{plain}");
    }
    let shared = Shared {
        directory: Some("/Users/demo/work".into()),
        recent_commands: vec!["ssh db.internal".into(), "TOKEN=abc x".into()],
        terminal_output: "ok\n-----BEGIN KEY-----\nabc\n-----END KEY-----\ndemo@db.internal".into(),
        ..Default::default()
    }
    .redact(vec![
        ("demo".into(), "USER"),
        ("/Users/demo".into(), "~"),
        ("db.internal".into(), "HOST"),
    ]);
    let json = serde_json::to_string(&shared).unwrap();
    for private in ["demo", "internal", "TOKEN", "abc", "BEGIN"] {
        assert!(!json.contains(private), "{private}: {json}");
    }
    assert!(json.contains("~/work") && json.contains("USER@HOST"));
}

#[test]
fn history_files_and_search_order() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history");
    // "中" is E4 B8 AD. zsh stores bytes in 0x83..=0xA2 as Meta pairs.
    let mut bytes =
        b": 1700000000:0;git status\n: 1700000001:0;echo \xe4\xb8\xad\necho \xe4\xb8\x83\xa3\n"
            .to_vec();
    bytes.extend(b"for x in 1; do\\\necho $x\\\ndone\nexport API_KEY=1\n#1700000002\ngit stash\ngit status\n private\n");
    std::fs::write(&path, bytes).unwrap();
    assert_eq!(
        read(&path),
        ["git status", "git stash", "echo \u{4e03}", "echo 中"]
    );
    assert!(read(&dir.path().join("missing")).is_empty());
    let session = ["git stash pop", "git sta"];
    let shared = ["git status", "git stash pop", "ls"];
    let all = || session.into_iter().chain(shared);
    assert_eq!(search("git sta", all()), ["git stash pop", "git status"]);
    assert!(search("", all()).is_empty() && search("ls", all()).is_empty());
}

#[test]
fn the_last_argument_completes_from_names_in_the_output() {
    let output = "\
[root@host ~]# rm -rf aab
-rw-r--r-- 1 root root    0 Dec 30 19:38 aabc
-rw-r--r-- 1 root root    0 Dec 30 19:38 aadc
src/main.rs:12: 中文名.txt, run.sh*";
    let find = |line: &str| complete_word(line, output, |_| true);
    assert_eq!(find("cat aab"), ["cat aabc"]);
    assert_eq!(find("cat aa"), ["cat aadc", "cat aabc", "cat aab"]);
    assert_eq!(find("ls | wc src/m"), ["ls | wc src/main.rs"]);
    assert_eq!(find("cat 中文"), ["cat 中文名.txt"]);
    assert_eq!(find("sh run"), ["sh run.sh"]);
    // Too short, a command name, an option, or quoting that is not understood.
    for line in [
        "cat a",
        "cat aabc",
        "cat ",
        "aa",
        "ls | aa",
        "ls;aa",
        "x && aa",
        " cat aa",
        "ls -rw",
        "cat 'x aa",
        "cat x\\ aa",
    ] {
        assert!(find(line).is_empty(), "{line}");
    }
    assert_eq!(
        complete_word("cat aa", output, |name| name == "aabc"),
        ["cat aabc"]
    );
}

#[test]
fn removed_names_are_read_from_the_terminal() {
    let gone = |output: &str, name: &str| {
        super::removed::Removed::new(output, std::iter::empty()).contains(name)
    };
    let list = "-rw-r--r-- 1 root root 0 Dec 30 19:38 aadc\n";
    for end in [
        "[root@host ~]# rm -rf aadc",
        "[root@host ~]# sudo rm ./aadc other",
        "[root@host ~]# rm -rf aa*",
        "$ rm 'aadc'\n$ cat aadc\ncat: aadc: No such file or directory",
        "$ rm aadc\nrm: remove regular empty file ‘aadc’? y",
        "$ x\nls: cannot access 'aadc': No such file or directory",
        "% x\ncat: aadc: 没有那个文件或目录",
        "% cd aadc\ncd: no such file or directory: aadc",
        "$ mv aadc new",
    ] {
        assert!(gone(&format!("{list}{end}"), "aadc"), "{end}");
    }
    for end in [
        "$ ls",
        "$ rm -rf aabc",
        "$ rm -rf aadc\n$ touch aadc",
        "$ rm -rf aadc && make",
        "$ rm aadc\nrm: cannot remove 'aadc': Permission denied",
        "$ rm aadc\nrm: remove regular empty file 'aadc'? n",
        "$ mv old aadc",
    ] {
        assert!(!gone(&format!("{list}{end}"), "aadc"), "{end}");
    }
    assert!(gone("$ rm -r logs/", "logs/today.txt"));
    // A listing after the removal is newer than the history.
    let removed = super::removed::Removed::new(list, ["rm aadc", "rm aabc"].into_iter());
    assert!(!removed.stale("rm aadc"));
    for (command, stale) in [
        ("rm -rf aabc", true),
        ("cat ./aabc", true),
        ("mv aabc new", true),
        ("mv new aabc", false),
        ("touch aabc", false),
        ("vim aabc", false),
        ("rm aabc; make", false),
    ] {
        assert_eq!(removed.stale(command), stale, "{command}");
    }
}

#[test]
fn searching_a_large_history_stays_within_the_latency_budget() {
    let commands: Vec<String> = (0..50_000)
        .map(|i| format!("git commit -m 'change number {i}' --author me"))
        .collect();
    let start = Instant::now();
    assert!(search("git commit -x", commands.iter().map(String::as_str)).is_empty());
    let elapsed = start.elapsed();
    assert!(elapsed < Duration::from_millis(10), "{elapsed:?}");
}

#[test]
fn a_suggestion_waits_for_the_echo_of_fast_typing() {
    let now = Instant::now();
    let find = |_: &Predictor, line: &str| {
        search(line, ["git status", "git stash", "git commit"].into_iter())
    };
    let mut p = Predictor::default();
    assert!(p.observe(Some("git sta"), now, find));
    assert_eq!(p.suffix(), Some("tus"));
    p.cycle(1);
    assert_eq!((p.suffix(), p.position()), (Some("sh"), (2, 2)));
    p.cycle(1);
    assert_eq!(p.suffix(), Some("tus"));
    // The grid still shows the old line while "tu" travels to the shell and back.
    p.typed(Edit::Text("t"), now);
    p.typed(Edit::Text("u"), now);
    assert_eq!(p.awaited("git stat"), Some("git statu"));
    assert_eq!((p.awaited(""), p.awaited("ls")), (None, None));
    for stale in ["git sta", "git stat"] {
        assert!(!p.observe(Some(stale), now, find));
        assert_eq!(p.suffix(), None);
    }
    assert!(p.observe(Some("git statu"), now, find));
    assert_eq!(p.suffix(), Some("s"));
    p.typed(Edit::Backspace, now);
    assert!(p.observe(Some("git stat"), now, find));
    p.dismiss();
    assert_eq!(p.suffix(), None);
    p.typed(Edit::Text("u"), now);
    assert!(p.observe(Some("git statu"), now, find));
    assert_eq!(p.suffix(), Some("s"));
    // After Enter the old line may linger, but an empty one is a new prompt.
    p.typed(Edit::Submit, now);
    assert!(!p.observe(Some("git statu"), now, find));
    p.observe(None, now, find);
    assert!(p.observe(Some(""), now, find));
    p.typed(Edit::Text("git sta"), now);
    assert!(p.observe(Some("git sta"), now, find));
    assert_eq!(p.suffix(), Some("tus"));
    // An unexplained line is trusted only after a pause.
    p.typed(Edit::Other, now);
    assert!(!p.observe(Some("git c"), now, find));
    assert!(p.observe(Some("git c"), now + Duration::from_secs(1), find));
    assert_eq!(p.suffix(), Some("ommit"));
    assert!(p.observe(None, now, find));
    assert_eq!(p.suffix(), None);
}

#[test]
fn model_predictions_are_debounced_cached_and_cancelled() {
    let now = Instant::now();
    let delay = Duration::from_millis(500);
    let none = |_: &Predictor, _: &str| Vec::new();
    let mut p = Predictor::default();
    p.observe(Some("cargo b"), now, none);
    assert_eq!(p.due(now, delay), Some(delay));
    assert_eq!(p.due(now + delay, delay), Some(Duration::ZERO));
    let answer = |text: &str| {
        let text = vec![text.to_owned()];
        Job::start(&egui::Context::default(), async move { Ok(text) })
    };
    p.ask(answer("cargo build"));
    assert_eq!(p.due(now + delay, delay), None);
    let deadline = Instant::now() + Duration::from_secs(5);
    while p.suffix().is_none() && Instant::now() < deadline {
        p.observe(Some("cargo b"), now, none);
    }
    assert_eq!(p.suffix(), Some("uild"));
    // Coming back to the same input reuses the answer.
    p.observe(Some("cargo"), now, none);
    p.observe(Some("cargo b"), now, none);
    assert_eq!(p.suffix(), Some("uild"));
    assert_eq!(p.due(now + delay, delay), None);
    p.observe(Some("cargo t"), now, none);
    p.ask(answer("cargo test"));
    p.typed(Edit::Text("r"), now);
    assert!(!p.asking());
    p.observe(Some("cargo tr"), now, none);
    assert_eq!(p.suffix(), None);
    for private in ["TOKEN=abc", " ls", "ab"] {
        p.observe(Some(private), now + delay, none);
        assert_eq!(p.due(now + delay + delay, delay), None, "{private}");
    }
}

#[test]
fn shortcuts_and_settings_are_validated() {
    let default = AiSettings::default();
    default.validate().unwrap();
    assert!(!default.editor_prediction);
    assert!(!default.cloud_prediction && !default.local_prediction && !default.share_context);
    assert!(!default.configured());
    let mut settings = crate::Settings::default();
    settings
        .validate_shortcuts(crate::Language::English)
        .unwrap();
    for bad in ["I", "Ctrl+I", "Alt+Tab", "Hyper+I", "Cmd+", "Alt+Down"] {
        settings.ai.open_key = bad.into();
        assert!(
            settings
                .validate_shortcuts(crate::Language::English)
                .is_err(),
            "{bad}"
        );
    }
    if cfg!(target_os = "macos") {
        settings.ai.open_key = "cmd+i".into();
        settings
            .validate_shortcuts(crate::Language::English)
            .unwrap();
        settings.ai.open_key = "Cmd+T".into();
        assert!(
            settings
                .validate_shortcuts(crate::Language::English)
                .is_err()
        );
    }
    for prefix in ["ai", "a", " "] {
        let s = AiSettings {
            prefix: prefix.into(),
            ..default.clone()
        };
        assert!(s.validate().is_err());
    }
    let remote = AiSettings {
        local_url: "https://api.example.com/v1".into(),
        local_model: "x".into(),
        ..default.clone()
    };
    assert!(remote.local_endpoint().is_err());
    assert!(
        !serde_json::to_string(&default)
            .unwrap()
            .to_lowercase()
            .contains("secret")
    );
}

#[test]
#[ignore = "writes a sample item to the login keychain and deletes it"]
fn a_sample_key_makes_a_round_trip_through_the_system_store() {
    use super::credentials::{Secret, System, Vault};
    let account = format!("http://127.0.0.1/test-{}", std::process::id());
    let sample = Secret::new("sample-not-a-key").unwrap();
    let stored = System::default()
        .set(&account, &sample)
        .and_then(|()| System::default().get(&account));
    let deleted = System::default().delete(&account);
    assert!(stored.is_ok_and(|key| key == Some(sample)));
    assert!(deleted.is_ok());
    assert!(
        System::default()
            .get(&account)
            .is_ok_and(|key| key.is_none())
    );
}

#[test]
fn claude_uses_native_messages_and_model_list() {
    let mock = Mock::start(|request| {
        if request.line.starts_with("GET ") {
            Answer::Json(200, r#"{"data":[{"id":"claude-test"}]}"#.into())
        } else {
            Answer::Json(200, r#"{"stop_reason":"end_turn","content":[{"type":"thinking","thinking":"ignore"},{"type":"text","text":"pw"},{"type":"text","text":"d"}]}"#.into())
        }
    });
    let cfg = AiSettings {
        service: Service::Anthropic,
        base_url: mock.url.clone(),
        model: "claude-test".into(),
        ..Default::default()
    };
    let provider = connect(cfg.endpoint().unwrap(), Secret::new("example-key")).unwrap();
    assert_eq!(run(provider.models()).unwrap(), ["claude-test"]);
    assert_eq!(
        run(provider.complete("instructions", "query")).unwrap(),
        "pwd"
    );
    let requests = mock.requests.lock().unwrap();
    assert!(requests[0].line.starts_with("GET /v1/models?limit=500 "));
    assert!(requests[1].line.starts_with("POST /v1/messages "));
    for r in requests.iter() {
        assert_eq!(r.api_key.as_deref(), Some("example-key"));
        assert_eq!(r.version.as_deref(), Some("2023-06-01"));
        assert!(r.authorization.is_none());
    }
    let body: serde_json::Value = serde_json::from_str(&requests[1].body).unwrap();
    assert_eq!(body["system"], "instructions");
    assert_eq!(body["model"], "claude-test");
    // Room for the longest selection that the file editor sends.
    assert_eq!(body["max_tokens"], 8192);
    assert_eq!(
        body["messages"],
        serde_json::json!([{"role":"user","content":"query"}])
    );
}

#[test]
fn claude_rejects_incomplete_and_non_text_responses() {
    for body in [
        r#"{"stop_reason":"max_tokens","content":[{"type":"text","text":"pwd"}]}"#,
        r#"{"stop_reason":"end_turn","content":[{"type":"thinking"}]}"#,
    ] {
        let mock = Mock::start(move |_| Answer::Json(200, body.into()));
        let endpoint = Endpoint::new(Service::Anthropic, &mock.url, "claude-test", 5).unwrap();
        let provider = connect(endpoint, None).unwrap();
        assert!(run(provider.complete("instructions", "query")).is_err());
    }
}

#[test]
fn volcengine_ark_lists_and_calls_the_selected_model() {
    let service = Service::VolcengineArk;
    assert_eq!(
        service.base_url(),
        "https://ark.cn-beijing.volces.com/api/v3"
    );
    let mock = Mock::start(|r| {
        if r.line.starts_with("GET ") {
            Answer::Json(
                200,
                r#"{"data":[{"id":"deepseek-v4-1-flash-261017"}]}"#.into(),
            )
        } else {
            Answer::Json(200, content("pwd"))
        }
    });
    let mut cfg = AiSettings {
        service,
        base_url: mock.url.replace("/v1", "/api/v3"),
        ..Default::default()
    };
    let key = Secret::new("example-key");
    let list = connect(cfg.endpoint().unwrap(), key.clone()).unwrap();
    cfg.model = run(list.models()).unwrap().remove(0);
    let provider = connect(cfg.endpoint().unwrap(), key).unwrap();
    assert_eq!(
        run(provider.complete("instructions", "query")).unwrap(),
        "pwd"
    );
    let requests = mock.requests.lock().unwrap();
    assert!(requests[0].line.starts_with("GET /api/v3/models "));
    assert!(
        requests[1]
            .line
            .starts_with("POST /api/v3/chat/completions ")
    );
    for r in requests.iter() {
        assert_eq!(r.authorization.as_deref(), Some("Bearer example-key"));
        assert!(r.api_key.is_none() && r.version.is_none());
    }
    let body: serde_json::Value = serde_json::from_str(&requests[1].body).unwrap();
    assert_eq!(body["model"], "deepseek-v4-1-flash-261017");
}
