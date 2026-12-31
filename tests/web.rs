use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    process::{Child, Command, Stdio},
};
struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn request(
    host: &str,
    path: &str,
    token: &str,
    origin: Option<&str>,
    body: Option<&str>,
    host_header: &str,
) -> (u16, String) {
    let mut stream = TcpStream::connect(host).unwrap();
    let method = if body.is_some() { "POST" } else { "GET" };
    let mut headers = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host_header}\r\nAuthorization: Bearer {token}\r\n"
    );
    if let Some(origin) = origin {
        headers.push_str(&format!("Origin: {origin}\r\n"));
    }
    if let Some(body) = body {
        headers.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            body.len()
        ));
    }
    headers.push_str("\r\n");
    stream.write_all(headers.as_bytes()).unwrap();
    if let Some(body) = body {
        stream.write_all(body.as_bytes()).unwrap();
    }
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let (head, body) = response.split_once("\r\n\r\n").unwrap();
    (
        head.split_whitespace().nth(1).unwrap().parse().unwrap(),
        body.to_owned(),
    )
}
#[test]
fn local_workspace_requires_review_and_rejects_foreign_requests() {
    let temp = tempfile::tempdir().unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_pilotskill"))
        .args([
            "--cwd",
            temp.path().to_str().unwrap(),
            "--no-default-roots",
            "--db",
            temp.path().join("db").to_str().unwrap(),
            "web",
            "--port",
            "0",
        ])
        .env("PILOTSKILL_STATE_DIR", temp.path().join("state"))
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let mut server = Server(child);
    let mut line = String::new();
    BufReader::new(server.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let host = line
        .trim()
        .strip_prefix("PilotSkill workspace at http://")
        .unwrap()
        .trim_end_matches('/');
    let origin = format!("http://{host}");
    let (status, html) = request(host, "/", "", None, None, host);
    assert_eq!(status, 200);
    let token = html
        .split("name=\"pilotskill-token\" content=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    assert_eq!(request(host, "/api/overview", "", None, None, host).0, 403);
    assert_eq!(
        request(host, "/api/overview", token, None, None, "evil.example").0,
        403
    );
    assert_eq!(
        request(
            host,
            "/api/overview",
            token,
            Some("https://evil.example"),
            None,
            host
        )
        .0,
        403
    );
    let plan_request = r#"{"selection":"tdd","action":"install"}"#;
    assert_eq!(
        request(
            host,
            "/api/bundle/preview",
            token,
            None,
            Some(plan_request),
            host
        )
        .0,
        403
    );
    let (status, catalog) = request(host, "/api/catalog", token, None, None, host);
    assert_eq!(status, 200, "{catalog}");
    assert!(
        !serde_json::from_str::<Value>(&catalog)
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
    let (status, plan) = request(
        host,
        "/api/bundle/preview",
        token,
        Some(&origin),
        Some(plan_request),
        host,
    );
    assert_eq!(status, 200, "{plan}");
    let plan: Value = serde_json::from_str(&plan).unwrap();
    assert!(!temp.path().join(".agents").exists());
    let apply =
        serde_json::json!({"selection":"tdd","action":"install","approval":plan["approval"]})
            .to_string();
    assert_eq!(
        request(
            host,
            "/api/bundle/apply",
            token,
            Some(&origin),
            Some(&apply),
            host
        )
        .0,
        200
    );
    assert!(temp.path().join(".agents/skills/tdd/SKILL.md").is_file());
    let (status, analytics) = request(host, "/api/analytics", token, None, None, host);
    assert_eq!(status, 200, "{analytics}");
    assert!(!temp.path().join("db").exists());
}
