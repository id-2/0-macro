use super::*;

const MANIFEST: &str = r#"{
    "schema": 1, "version": "1", "project": "rox-local", "composeFiles": ["compose.yml", "/abs/more.yml"],
    "envFiles": ["values.env"],
    "gateway": { "image": "caddy:2", "network": "services", "httpsPort": 8443, "appDirectory": "app" }
}"#;

fn bundle() -> Bundle {
    Bundle::parse(MANIFEST).unwrap()
}

#[test]
fn reads_the_list_of_containers() {
    let answer = r#"{"Service":"postgres","State":"running","Health":"healthy","ExitCode":0}
{"Service":"redis","State":"running","Health":"","ExitCode":0}
{"Service":"kafka","State":"exited","Health":"","ExitCode":137}
{"Service":"search","State":"restarting","Health":"","ExitCode":1}
{"Service":"minio","State":"created","Health":"","ExitCode":0}
{"Service":"vault","State":"created","Health":"","ExitCode":128}
{"Service":"db","State":"paused","Health":"","ExitCode":0}
"#;
    let expected = [
        ("postgres", Probe::Healthy),
        ("redis", Probe::Running),
        ("kafka", Probe::Exited(137)),
        ("search", Probe::Restarting),
        ("minio", Probe::Starting),
        ("vault", Probe::Exited(128)),
        ("db", Probe::Unhealthy),
    ];
    let expected = expected.map(|(name, probe)| (name.to_owned(), probe));
    assert_eq!(containers(answer).unwrap(), BTreeMap::from(expected));
    assert_eq!(containers("").unwrap(), BTreeMap::new());
    assert!(containers("not json").is_err());
}

#[test]
fn every_command_names_the_installations_own_project() {
    let compose = Compose::new(Files::new("/home".into()));
    let arguments = compose.arguments(&bundle(), &["stop", "kafka"]);
    let expected = [
        "compose",
        "-p",
        "rox-local",
        "--project-directory",
        "/home/local/bundle/",
        "-f",
        "/home/local/bundle/compose.yml",
        "-f",
        "/abs/more.yml",
        "-f",
        "/home/local/gateway/compose.json",
        "--env-file",
        "/home/local/bundle/values.env",
        "stop",
        "kafka",
    ];
    assert_eq!(arguments, expected);
}

#[test]
fn the_gateway_listens_on_this_computer_only() {
    let files = Files::new("/home".into());
    let file = gateway_file(&bundle().gateway, &files, "one");
    let service = &file["services"][gateway::CONTAINER];
    assert_eq!(
        service["ports"],
        json!(["127.0.0.1:8443:443", "127.0.0.1:80:80"])
    );
    assert_eq!(service["volumes"][3]["source"], "/home/local/bundle/app");
    let mounts = service["volumes"].as_array().unwrap();
    let binds = mounts.iter().filter(|mount| mount["type"] == "bind");
    assert!(binds.into_iter().all(|mount| mount["read_only"] == true));
    // A new configuration replaces the container, an equal one does not.
    assert_eq!(file, gateway_file(&bundle().gateway, &files, "one"));
    assert_ne!(file, gateway_file(&bundle().gateway, &files, "two"));
}

#[test]
fn what_the_gateway_mounts_exists_before_its_first_start() {
    let home = tempfile::tempdir().unwrap();
    let files = Files::new(home.path().to_owned());
    Compose::new(files.clone())
        .write_gateway(&bundle())
        .unwrap();
    assert!(files.status_directory().is_dir());
    assert!(files.gateway_directory().join(CADDYFILE).is_file());
}

#[test]
fn workers_do_not_wait_for_the_internet_to_start() {
    let files = Files::new("/home".into());
    let file = gateway_file(&bundle().gateway, &files, "one");
    for name in ["sync_service", "ai_editing_worker"] {
        let values = &file["services"][name]["environment"];
        assert_eq!(values["WRANGLER_HIDE_BANNER"], "true", "{name}");
    }
}

#[cfg(unix)]
#[test]
fn an_error_keeps_the_end_of_the_message() {
    use std::os::unix::process::ExitStatusExt as _;
    let lines: Vec<String> = (0..20).map(|line| format!("line {line}\n\n")).collect();
    let output = Output {
        status: std::process::ExitStatus::from_raw(256),
        stdout: Vec::new(),
        stderr: lines.concat().into_bytes(),
    };
    let message = message(&output);
    assert_eq!(message.lines().count(), MESSAGE_LINES);
    assert!(message.ends_with("line 19"));
}
