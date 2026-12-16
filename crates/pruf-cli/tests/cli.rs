use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

fn cli(dir: &Path, args: &[&str], code: i32) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_pruf"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(code),
        "{args:?} stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn eval_reports_and_exit_codes() {
    let dir = std::env::temp_dir().join(format!("pruf-eval-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            r#"{"message":{"content":"<ok> & yes"}}"#,
            "application/json",
        ))
        .expect(2)
        .mount(&server)
        .await;
    let config = dir.join("promptfooconfig.yaml");
    let yaml = r#"
description: check
unknownOption: true
providers:
  - id: ollama:test
    config: {apiBaseUrl: URL}
prompts: ["Hello {{user}}"]
tests:
  - vars: {user: Ada}
    assert: [{type: contains, value: ok}]
"#
    .replace("URL", &server.uri());
    fs::write(&config, &yaml).unwrap();
    let output = cli(
        &dir,
        &[
            "eval",
            "-j",
            "2",
            "-o",
            "run.json",
            "-o",
            "run.xml",
            "-o",
            "run.html",
            "--cache-path",
            "test.redb",
        ],
        0,
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknownOption"));
    assert!(String::from_utf8_lossy(&output.stdout).contains("ollama:test"));
    let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap();
    let report = pruf_core::report::json::parse(&read("run.json")).unwrap();
    assert_eq!(report.results[0].prompt, "Hello Ada");
    assert_eq!(report.stats.passed, 1);
    assert!(read("run.xml").contains("<testcase"));
    assert!(read("run.html").contains("<table"));
    fs::write(&config, yaml.replace("value: ok", "value: missing")).unwrap();
    cli(
        &dir,
        &[
            "eval",
            "--config",
            "promptfooconfig.yaml",
            "-o",
            "fail.json",
            "--cache-path",
            "test.redb",
        ],
        1,
    );
    let cached = pruf_core::report::json::parse(&read("fail.json")).unwrap();
    assert_eq!((cached.stats.failed, cached.stats.cached), (1, 1));
    let failed = cli(&dir, &["eval", "--no-cache", "--cache-path", "off.redb"], 1);
    assert!(String::from_utf8_lossy(&failed.stderr).contains("missing"));
    assert!(!dir.join("off.redb").exists());
    cli(&dir, &["eval", "-c", "missing.yaml"], 2);
    cli(&dir, &["eval", "-j", "0"], 2);
    cli(&dir, &["eval", "--no-cache", "-o", "unsupported.csv"], 2);
    assert!(!dir.join("unsupported.csv").exists());
    fs::write(&config, yaml.replace("ollama:test", "unsupported:test")).unwrap();
    let error = cli(&dir, &["eval", "--no-cache"], 2);
    assert!(String::from_utf8_lossy(&error.stderr).contains("unsupported:test"));
    cli(&dir, &["eval", "--no-cache", "--fail-on-error"], 2);
    fs::remove_dir_all(dir).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn view_and_cache_commands() {
    let dir = std::env::temp_dir().join(format!("pruf-commands-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw(r#"{"message":{"content":"answer"}}"#, "application/json"),
        )
        .expect(1)
        .mount(&server)
        .await;
    fs::write(
        dir.join("promptfooconfig.yaml"),
        format!(
            "providers: [{{id: 'ollama:test', config: {{apiBaseUrl: '{}'}}}}]\nprompts: [hi]",
            server.uri()
        ),
    )
    .unwrap();
    cli(
        &dir,
        &["eval", "--cache-path", "data.redb", "-o", "out.json"],
        0,
    );
    for file in ["out.json", "out.html"] {
        let result = cli(&dir, &["view", file], 0);
        assert!(String::from_utf8_lossy(&result.stdout).contains("out.html"));
        assert!(
            fs::read_to_string(dir.join("out.html"))
                .unwrap()
                .contains("<table")
        );
    }
    cli(&dir, &["view", "missing.html"], 2);
    let result = cli(&dir, &["cache", "stats", "--cache-path", "data.redb"], 0);
    assert!(String::from_utf8_lossy(&result.stdout).contains('1'));
    cli(&dir, &["cache", "clear", "--cache-path", "data.redb"], 0);
    assert_eq!(
        pruf_core::cache::CacheStore::open(&dir.join("data.redb"))
            .unwrap()
            .stats()
            .unwrap()
            .entries,
        0
    );
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn benchmark_harness_is_executable_and_syntax_valid() {
    use std::os::unix::fs::PermissionsExt;
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/bench-hyperfine.sh");
    assert_ne!(
        fs::metadata(&script).unwrap().permissions().mode() & 0o111,
        0
    );
    assert!(
        Command::new("bash")
            .arg("-n")
            .arg(&script)
            .status()
            .unwrap()
            .success()
    );
    let source = fs::read_to_string(script).unwrap();
    for token in [
        "hyperfine",
        "promptfoo",
        "--version",
        "--no-cache",
        "-j 16",
        "/usr/bin/time",
        "127.0.0.1",
    ] {
        assert!(source.contains(token), "{token}");
    }
}
