//! Loopback-only workspace. Mutations require a session token and an exact preview.
use crate::{
    bundles, dashboard,
    discovery::{self, Root},
    manager, marketplace,
    registry::Registry,
    sources,
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    time::Duration,
};

pub struct Config {
    pub cwd: PathBuf,
    pub skills_dir: PathBuf,
    pub roots: Vec<Root>,
    pub db: PathBuf,
    pub scope: String,
    pub measurements: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Task {
    prompt: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BundleRequest {
    selection: String,
    action: String,
    approval: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceRequest {
    alias: String,
    approval: Option<String>,
}

fn action(s: &str) -> Result<bundles::Action> {
    match s {
        "install" => Ok(bundles::Action::Install),
        "uninstall" => Ok(bundles::Action::Uninstall),
        _ => anyhow::bail!("invalid bundle action"),
    }
}

fn local_skills(config: &Config) -> Result<discovery::Discovery> {
    let mut roots = config.roots.clone();
    if config.skills_dir.is_dir() && !roots.iter().any(|r| r.path == config.skills_dir) {
        roots.push(Root {
            path: config.skills_dir.clone(),
            scope: "workspace".into(),
            explicit: true,
        });
    }
    discovery::discover(&roots)
}

fn catalog() -> Result<Value> {
    let mut entries = Vec::new();
    for skill in bundles::catalog()? {
        let document =
            std::str::from_utf8(bundles::skill_document(&skill.name)?)?.replace("\r\n", "\n");
        let front = document
            .strip_prefix("---\n")
            .and_then(|s| s.split_once("\n---"))
            .context("invalid bundled metadata")?
            .0;
        #[derive(Deserialize)]
        struct Metadata {
            description: String,
        }
        let metadata: Metadata = serde_norway::from_str(front)?;
        entries.push(
            json!({"name":skill.name,"pack":skill.pack,"license":skill.license,
            "source":skill.source,"description":metadata.description}),
        );
    }
    Ok(json!(entries))
}

fn api(config: &Config, path: &str, body: &[u8]) -> Result<Value> {
    match path {
        "/api/overview" => {
            let discovery = local_skills(config)?;
            let conflicts = manager::conflicts(&discovery.skills, &Default::default())?;
            let plan = bundles::plan(bundles::Action::Install, "all", &config.skills_dir)?;
            Ok(
                json!({"project":manager::detect(&config.cwd)?, "skills":discovery.skills,
                "warnings":discovery.warnings, "conflicts":conflicts, "destination":config.skills_dir,
                "bundle_plan":plan, "presets":bundles::presets()}),
            )
        }
        "/api/catalog" => catalog(),
        "/api/recommend" => {
            let task: Task = serde_json::from_slice(body)?;
            ensure!(!task.prompt.trim().is_empty(), "enter a task");
            Ok(serde_json::to_value(manager::recommend(
                &task.prompt,
                &config.cwd,
                &local_skills(config)?.skills,
            )?)?)
        }
        "/api/bundle/preview" | "/api/bundle/apply" => {
            let request: BundleRequest = serde_json::from_slice(body)?;
            let action = action(&request.action)?;
            if path.ends_with("/apply") {
                let approval = request.approval.as_deref().context("approval required")?;
                bundles::execute(action, &request.selection, &config.skills_dir, approval)?;
                Ok(json!({"applied":true}))
            } else {
                ensure!(request.approval.is_none(), "unexpected approval");
                Ok(serde_json::to_value(bundles::plan(
                    action,
                    &request.selection,
                    &config.skills_dir,
                )?)?)
            }
        }
        "/api/sources" => Ok(serde_json::to_value(sources::load(&sources::state_dir(
            None,
        )?)?)?),
        "/api/source/check" | "/api/source/apply" => {
            let request: SourceRequest = serde_json::from_slice(body)?;
            let source = sources::get(&sources::state_dir(None)?, &request.alias)?;
            if path.ends_with("/check") {
                ensure!(request.approval.is_none(), "unexpected approval");
            } else {
                ensure!(request.approval.is_some(), "approval required");
            }
            Ok(serde_json::to_value(sources::manage(
                &source,
                &config.skills_dir,
                request.approval.as_deref(),
            )?)?)
        }
        "/api/analytics" => {
            let stats = if config.db.exists() {
                Some(Registry::read_only(&config.db)?.stats(&config.scope)?)
            } else {
                None
            };
            Ok(
                json!({"measurements":dashboard::load(config.measurements.as_deref())?, "local_evidence":stats}),
            )
        }
        "/api/marketplace" => marketplace::search(""),
        _ => anyhow::bail!("unknown endpoint"),
    }
}

struct Request {
    method: String,
    path: String,
    host: String,
    origin: Option<String>,
    authorization: Option<String>,
    content_type: Option<String>,
    body: Vec<u8>,
}

fn read_request(stream: &TcpStream) -> Result<Request> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut lines = Vec::new();
    let mut total = 0;
    loop {
        let mut line = Vec::new();
        let count = (&mut reader).take(8193).read_until(b'\n', &mut line)?;
        total += count;
        ensure!(
            count > 0 && count <= 8192 && total <= 16384,
            "invalid request headers"
        );
        if line == b"\r\n" {
            break;
        }
        lines.push(
            String::from_utf8(line)?
                .trim_end_matches(['\r', '\n'])
                .to_owned(),
        );
    }
    let first = lines.first().context("missing request line")?;
    let parts: Vec<_> = first.split_whitespace().collect();
    ensure!(
        parts.len() == 3 && parts[2] == "HTTP/1.1" && parts[1].starts_with("/"),
        "invalid request line"
    );
    let method = parts[0].to_owned();
    let path = parts[1].to_owned();
    let mut headers = std::collections::BTreeMap::new();
    for line in &lines[1..] {
        let (key, value) = line.split_once(':').context("invalid header")?;
        ensure!(
            headers
                .insert(key.to_ascii_lowercase(), value.trim().to_owned())
                .is_none(),
            "duplicate header"
        );
    }
    ensure!(
        !headers.contains_key("transfer-encoding"),
        "unsupported transfer encoding"
    );
    let len: usize = headers
        .get("content-length")
        .map(|v| v.parse())
        .transpose()?
        .unwrap_or(0);
    ensure!(len <= 65536, "request body too large");
    let mut body = vec![0; len];
    reader.read_exact(&mut body)?;
    Ok(Request {
        method,
        path,
        host: headers.remove("host").context("missing host")?,
        origin: headers.remove("origin"),
        authorization: headers.remove("authorization"),
        content_type: headers.remove("content-type"),
        body,
    })
}

fn respond(stream: &mut TcpStream, code: u16, content_type: &str, body: &[u8]) -> Result<()> {
    let reason = match code {
        200 => "OK",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Bad Request",
    };
    write!(
        stream,
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    Ok(())
}

fn handle(mut stream: TcpStream, config: &Config, authority: &str, token: &str) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let request = match read_request(&stream) {
        Ok(request) => request,
        Err(_) => return respond(&mut stream, 400, "text/plain", b"Invalid request"),
    };
    let origin = format!("http://{authority}");
    if request.host != authority || request.origin.as_ref().is_some_and(|o| o != &origin) {
        return respond(&mut stream, 403, "text/plain", b"Forbidden");
    }
    if request.method == "GET" {
        let asset = match request.path.as_str() {
            "/" => Some((
                "text/html; charset=utf-8",
                include_str!("../web/index.html").replace("__TOKEN__", token),
            )),
            "/app.css" => Some((
                "text/css; charset=utf-8",
                include_str!("../web/app.css").to_owned(),
            )),
            "/app.js" => Some((
                "text/javascript; charset=utf-8",
                include_str!("../web/app.js").to_owned(),
            )),
            _ => None,
        };
        if let Some((kind, body)) = asset {
            return respond(&mut stream, 200, kind, body.as_bytes());
        }
    }
    if !request.path.starts_with("/api/") {
        return respond(&mut stream, 404, "text/plain", b"Not found");
    }
    if request.authorization.as_deref() != Some(&format!("Bearer {token}"))
        || (request.method == "POST"
            && (request.origin.as_deref() != Some(&origin)
                || request.content_type.as_deref() != Some("application/json")))
    {
        return respond(&mut stream, 403, "text/plain", b"Forbidden");
    }
    let read_only = matches!(
        request.path.as_str(),
        "/api/overview" | "/api/catalog" | "/api/sources" | "/api/analytics" | "/api/marketplace"
    );
    if (read_only && request.method != "GET") || (!read_only && request.method != "POST") {
        return respond(&mut stream, 403, "text/plain", b"Forbidden");
    }
    match api(config, &request.path, &request.body) {
        Ok(value) => respond(
            &mut stream,
            200,
            "application/json",
            &serde_json::to_vec(&value)?,
        ),
        Err(error) => respond(
            &mut stream,
            400,
            "application/json",
            &serde_json::to_vec(&json!({"error":error.to_string()}))?,
        ),
    }
}

pub fn serve(config: Config, port: u16) -> Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port)).context("bind local workspace")?;
    let authority = listener.local_addr()?.to_string();
    let connection = rusqlite::Connection::open_in_memory()?;
    let token: String =
        connection.query_row("SELECT lower(hex(randomblob(32)))", [], |r| r.get(0))?;
    println!("PilotSkill workspace at http://{authority}/");
    println!("Press Ctrl+C to stop.");
    std::io::stdout().flush()?;
    for stream in listener.incoming().flatten() {
        let _ = handle(stream, &config, &authority, &token);
    }
    Ok(())
}
