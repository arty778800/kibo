//! v0.8.26: Settings > Connectors (the page's commands) and running a connector tool for a chat
//! request: approval card, the MCP call, the step line and Recent activity.

use std::path::PathBuf;

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, Manager};

use crate::mcp::{self, Approval, Pair, Server, ServerInput, Target, Transport, Verdict};
use crate::tools::{Activity, Ask, Decision, ToolCtx};

// ---------------------------------------------------------------- the page

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairView {
    key: String,
    /// Empty for a secret: its value never leaves Credential Manager.
    value: String,
    secret: bool,
    /// A secret has a saved value.
    set: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolView {
    name: String,
    title: String,
    description: String,
    read_only: bool,
    enabled: bool,
    always: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerView {
    id: String,
    name: String,
    enabled: bool,
    transport: Transport,
    command: String,
    args: Vec<String>,
    env: Vec<PairView>,
    url: String,
    headers: Vec<PairView>,
    approval: Approval,
    status: mcp::Status,
    tools: Vec<ToolView>,
    /// "npx -y @x/server" or the URL.
    summary: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorsView {
    servers: Vec<ServerView>,
    cap: usize,
    offered: usize,
    dropped: usize,
}

fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_config_dir().map_err(|err| format!("Could not find Sidekix's config folder: {err}"))
}

fn pairs(id: &str, kind: &str, list: &[Pair]) -> Vec<PairView> {
    list.iter()
        .map(|p| PairView {
            key: p.key.clone(),
            value: if p.secret { String::new() } else { p.value.clone() },
            secret: p.secret,
            set: p.secret && mcp::secret_is_set(id, kind, &p.key),
        })
        .collect()
}

fn view(app: &AppHandle) -> Result<ConnectorsView, String> {
    let dir = config_dir(app)?;
    let (offered, dropped) = mcp::offer_counts(&dir);
    let servers = mcp::load_servers(&dir)
        .into_iter()
        .map(|s| {
            let tools = mcp::tools_of(&s.id)
                .into_iter()
                .map(|t| ToolView {
                    enabled: !s.disabled_tools.contains(&t.name),
                    always: s.always_tools.contains(&t.name),
                    name: t.name,
                    title: t.title,
                    description: t.description,
                    read_only: t.read_only,
                })
                .collect();
            let summary = match s.transport {
                Transport::Stdio => std::iter::once(s.command.clone()).chain(s.args.iter().cloned()).collect::<Vec<_>>().join(" "),
                Transport::Http => s.url.clone(),
            };
            ServerView {
                env: pairs(&s.id, "env", &s.env),
                headers: pairs(&s.id, "header", &s.headers),
                status: mcp::status_of(&s.id),
                tools,
                summary,
                id: s.id,
                name: s.name,
                enabled: s.enabled,
                transport: s.transport,
                command: s.command,
                args: s.args,
                url: s.url,
                approval: s.approval,
            }
        })
        .collect();
    Ok(ConnectorsView { servers, cap: mcp::MAX_TOOLS, offered, dropped })
}

fn start(server: Server) {
    mcp::mark_connecting(&server.id);
    tauri::async_runtime::spawn(async move { mcp::connect(&server).await });
}

fn stop(id: String) {
    tauri::async_runtime::spawn(async move { mcp::disconnect(&id).await });
}

#[tauri::command]
pub fn connectors_get(app: AppHandle) -> Result<ConnectorsView, String> {
    view(&app)
}

/// Add (no id) or edit a connector, then connect it if it's on.
#[tauri::command]
pub fn connectors_save(app: AppHandle, id: Option<String>, input: ServerInput) -> Result<ConnectorsView, String> {
    let dir = config_dir(&app)?;
    let server = mcp::apply_input(&dir, id.as_deref(), &input)?;
    if server.enabled { start(server) } else { stop(server.id) }
    view(&app)
}

#[tauri::command]
pub async fn connectors_remove(app: AppHandle, id: String) -> Result<ConnectorsView, String> {
    let dir = config_dir(&app)?;
    let mut servers = mcp::load_servers(&dir);
    if let Some(server) = servers.iter().find(|s| s.id == id) {
        mcp::forget_secrets(server);
    }
    servers.retain(|s| s.id != id);
    mcp::save_servers(&dir, &servers)?;
    mcp::forget(&id).await;
    view(&app)
}

/// v0.8.29: the "Add the browser" button (Playwright MCP in Edge, with Sidekix's own profile).
#[tauri::command]
pub fn connectors_add_browser(app: AppHandle) -> Result<ConnectorsView, String> {
    let dir = config_dir(&app)?;
    let existed = mcp::load_servers(&dir).iter().any(|s| s.id == mcp::PLAYWRIGHT_ID);
    let server = mcp::add_playwright(&dir)?;
    if !existed || server.enabled {
        start(server);
    }
    view(&app)
}

#[tauri::command]
pub fn connectors_set_enabled(app: AppHandle, id: String, enabled: bool) -> Result<ConnectorsView, String> {
    let server = mcp::update_server(&config_dir(&app)?, &id, |s| s.enabled = enabled)?;
    if enabled { start(server) } else { stop(id) }
    view(&app)
}

#[tauri::command]
pub fn connectors_reconnect(app: AppHandle, id: String) -> Result<ConnectorsView, String> {
    let server = mcp::load_servers(&config_dir(&app)?).into_iter().find(|s| s.id == id).ok_or("That connector is gone.")?;
    start(server);
    view(&app)
}

#[tauri::command]
pub fn connectors_set_tool(app: AppHandle, id: String, tool: String, enabled: bool) -> Result<ConnectorsView, String> {
    mcp::update_server(&config_dir(&app)?, &id, |s| {
        s.disabled_tools.retain(|t| *t != tool);
        if !enabled {
            s.disabled_tools.push(tool.clone());
        }
    })?;
    view(&app)
}

#[tauri::command]
pub fn connectors_set_approval(app: AppHandle, id: String, approval: Approval) -> Result<ConnectorsView, String> {
    mcp::update_server(&config_dir(&app)?, &id, |s| {
        s.approval = approval;
        // A new mode starts clean; per-tool "always" choices only make sense under "ask".
        if approval == Approval::Always {
            s.always_tools.clear();
        }
    })?;
    view(&app)
}

/// "Test connection" on the form: connect with what's typed, list tools, disconnect.
#[tauri::command]
pub async fn connectors_test(id: Option<String>, input: ServerInput) -> Result<String, String> {
    let (server, env, headers) = mcp::draft(id.as_deref(), &input)?;
    mcp::test(&server, &env, &headers).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    view: ConnectorsView,
    added: Vec<String>,
}

/// "Paste JSON": the `mcpServers` format from Claude Desktop or Cursor's mcp.json.
#[tauri::command]
pub fn connectors_import(app: AppHandle, text: String) -> Result<ImportResult, String> {
    let dir = config_dir(&app)?;
    let mut added = Vec::new();
    for input in mcp::parse_import(&text)? {
        let server = mcp::apply_input(&dir, None, &input)?;
        added.push(server.name.clone());
        if server.enabled {
            start(server);
        }
    }
    Ok(ImportResult { view: view(&app)?, added })
}

// ---------------------------------------------------------------- a chat request calls a tool

fn preview(args: &Map<String, Value>, cap: usize) -> String {
    let text = Value::Object(args.clone()).to_string();
    if text.chars().count() > cap { text.chars().take(cap).collect::<String>() + "…" } else { text }
}

/// May this call run? Ok: the verdict word for Recent activity and the fresh server.
/// Err: the verdict word and the text for Grok.
pub async fn permit(ctx: &ToolCtx<'_>, target: &Target, args: &Map<String, Value>) -> Result<(&'static str, Server), (&'static str, String)> {
    let label = format!("{} · {}", target.server_name, target.tool);
    let dir = ctx.host.config_dir();
    let Some(server) = mcp::load_servers(&dir).into_iter().find(|s| s.id == target.server_id) else {
        return Err(("error", "error: that connector was removed in Sidekix's Settings.".into()));
    };
    // Task-scoped temporary allows can promote Ask to Free; Off is never promoted.
    match crate::task_perms::promote(mcp::decide(&server, &target.tool, target.read_only), &target.server_id, &target.tool) {
        Verdict::Off => Err(("off", format!("error: {label} is turned off in Sidekix's Settings > Connectors. Don't try it again."))),
        Verdict::Free => Ok(("allowed", server)),
        Verdict::Ask => {
            let pretty = serde_json::to_string_pretty(&Value::Object(args.clone())).unwrap_or_default();
            let ask = Ask {
                action: "mcp",
                tool: target.tool.clone(),
                path: server.name.clone(),
                server: server.name.clone(),
                args: if pretty.chars().count() > 1500 { pretty.chars().take(1500).collect::<String>() + "\n…" } else { pretty },
                ..Ask::default()
            };
            ctx.host.step(&format!("Waiting for you to allow {label}"));
            match ctx.host.ask(ask).await {
                Decision::Allow => Ok(("asked_allowed", server)),
                Decision::Always => {
                    let tool = target.tool.clone();
                    let _ = mcp::update_server(&dir, &server.id, |s| {
                        if !s.always_tools.contains(&tool) {
                            s.always_tools.push(tool.clone());
                        }
                    });
                    Ok(("asked_allowed", server))
                }
                Decision::Deny => Err(("denied", format!("denied: The user did not allow Sidekix to use {label}. Don't try again unless the user asks."))),
            }
        }
    }
}

/// Run one connector tool call: text for Grok, plus images to show it.
pub async fn run(ctx: &ToolCtx<'_>, target: &Target, arguments: &str) -> (String, Vec<(String, String)>) {
    let started = std::time::Instant::now();
    let label = format!("{} · {}", target.server_name, target.tool);
    ctx.host.step(&label);
    let args: Map<String, Value> = serde_json::from_str::<Value>(arguments).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let (word, outcome) = match permit(ctx, target, &args).await {
        Err((word, text)) => (word, Err(text)),
        Ok((word, server)) => match mcp::call(&server, &target.tool, args.clone()).await {
            Ok(result) => {
                let (text, images) = mcp::result_text(&result);
                (if text.starts_with("error: ") { "error" } else { word }, Ok((text, images)))
            }
            Err(err) => ("error", Err(format!("error: {err}"))),
        },
    };
    // v0.9.5.5: playbook memory records every successful browser step (navigation, setup, actions).
    let ok = matches!(&outcome, Ok((text, _)) if !text.starts_with("error: "));
    let result_text = match &outcome { Ok((text, _)) => text.as_str(), Err(_) => "" };
    crate::playbook::on_connector(ctx.host.request_id(), &target.tool, &args, result_text, ok);
    ctx.host.log(&format!("mcp: {label} -> {word}"));
    ctx.host.activity(Activity {
        at: crate::tools::now_ms(),
        action: "mcp".into(),
        tool: label.clone(),
        path: format!("{label}  {}", preview(&args, 140)),
        result: word.into(),
        duration_ms: crate::tools::ms_since(started),
    });
    outcome.unwrap_or_else(|text| (text, Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::tests::TestHost;

    fn saved(host: &TestHost, approval: Approval) -> Target {
        let server = Server { id: "gh".into(), name: "GitHub".into(), enabled: true, approval, ..Server::default() };
        mcp::save_servers(&host.config_dir(), &[server]).unwrap();
        Target { server_id: "gh".into(), server_name: "GitHub".into(), tool: "create_issue".into(), read_only: false }
    }

    use crate::tools::Host;

    #[test]
    fn ask_mode_shows_the_card_and_always_remembers_the_tool() {
        let host = TestHost::new("mcp-ask");
        let target = saved(&host, Approval::Ask);
        let ctx = ToolCtx::new(&host, &[]);
        let mut args = Map::new();
        args.insert("title".into(), Value::from("Bug"));
        *host.answers.lock().unwrap() = vec![Decision::Deny];
        let denied = tauri::async_runtime::block_on(permit(&ctx, &target, &args));
        assert!(matches!(denied, Err(("denied", ref text)) if text.starts_with("denied:")));
        {
            let asks = host.asks.lock().unwrap();
            assert_eq!(asks.len(), 1);
            assert_eq!((asks[0].action, asks[0].server.as_str(), asks[0].tool.as_str()), ("mcp", "GitHub", "create_issue"));
            assert!(asks[0].args.contains("\"title\": \"Bug\""));
        }
        *host.answers.lock().unwrap() = vec![Decision::Always];
        assert!(matches!(tauri::async_runtime::block_on(permit(&ctx, &target, &args)), Ok(("asked_allowed", _))));
        // Remembered: the next call runs without a card.
        assert!(matches!(tauri::async_runtime::block_on(permit(&ctx, &target, &args)), Ok(("allowed", _))));
        assert_eq!(host.asks.lock().unwrap().len(), 2);
        assert_eq!(mcp::load_servers(&host.config_dir())[0].always_tools, vec!["create_issue".to_string()]);
    }

    /// Live: the "everything" MCP server over stdio (npx) and Grok through the real xAI API.
    /// Grok calls the echo tool after an Allow on the card; a Deny comes back as denied; an image
    /// tool's picture reaches Grok. Never prints the key.
    #[test]
    #[ignore]
    fn e2e_grok_uses_an_mcp_tool_through_the_card() {
        use crate::chat::Outgoing;
        use crate::tools::tests::block;
        let appdata = std::env::var("APPDATA").expect("APPDATA");
        let settings = crate::settings::load_stored(&std::path::Path::new(&appdata).join("com.sidekix.app").join("settings.json")).expect("settings").normalized();
        assert!(!settings.api_key.is_empty(), "no API key in settings");
        let history = |text: &str| vec![Outgoing { role: "user".into(), text: text.into(), image: None }];
        let host = TestHost::new("e2e-mcp");
        let server = Server {
            id: "everything".into(),
            name: "Everything".into(),
            enabled: true,
            command: "npx".into(),
            args: vec!["-y".into(), "@modelcontextprotocol/server-everything".into()],
            ..Server::default()
        };
        mcp::save_servers(&host.config_dir(), &[server.clone()]).unwrap();
        block(async {
            mcp::connect(&server).await;
            let status = mcp::status_of("everything");
            eprintln!("status: {} {} tools={}", status.state, status.info, mcp::tools_of("everything").len());
            assert_eq!(status.state, "connected", "{}", status.error);

            *host.answers.lock().unwrap() = vec![Decision::Allow];
            crate::responses::ask(&host, &settings, history("Use the Everything connector's echo tool to echo exactly: sidekix mcp works. Then tell me what it returned."), false, Vec::new()).await.expect("ask");
            let reply = host.text.lock().unwrap().clone();
            let asks: Vec<(String, String)> = host.asks.lock().unwrap().iter().map(|a| (a.action.to_string(), a.tool.clone())).collect();
            eprintln!("asks: {asks:?}\nsteps: {:?}\nreply: {reply}", host.steps.lock().unwrap());
            assert!(asks.iter().any(|(action, tool)| action == "mcp" && tool == "echo"), "the card asked for echo");
            assert!(reply.to_lowercase().contains("sidekix mcp works"), "the echo came back");
            let activity = host.activity.lock().unwrap().clone();
            assert!(activity.iter().any(|a| a.action == "mcp" && a.tool == "Everything · echo" && a.result == "asked_allowed"));
            assert!(host.steps.lock().unwrap().iter().any(|s| s == "Everything · echo"));

            let deny = TestHost::new("e2e-mcp-deny");
            mcp::save_servers(&deny.config_dir(), &[server.clone()]).unwrap();
            crate::responses::ask(&deny, &settings, history("Use the Everything connector's get-sum tool to add 2 and 3."), false, Vec::new()).await.expect("ask");
            let denied = deny.activity.lock().unwrap().iter().any(|a| a.action == "mcp" && a.result == "denied");
            eprintln!("deny reply: {}", deny.text.lock().unwrap());
            assert!(denied, "the deny was recorded");

            let image = TestHost::new("e2e-mcp-image");
            let always = Server { approval: Approval::Always, ..server.clone() };
            mcp::save_servers(&image.config_dir(), &[always]).unwrap();
            crate::responses::ask(&image, &settings, history("Use the Everything connector's get-tiny-image tool, then describe the image in one short sentence."), false, Vec::new()).await.expect("ask with an image");
            eprintln!("image reply: {}", image.text.lock().unwrap());
            assert!(image.asks.lock().unwrap().is_empty(), "always allow: no card");
            mcp::disconnect("everything").await;
            for h in [&host, &deny, &image] {
                let _ = std::fs::remove_dir_all(&h.base);
            }
        });
    }

    #[test]
    fn read_only_mode_and_switched_off_tools() {
        let host = TestHost::new("mcp-ro");
        let mut target = saved(&host, Approval::ReadOnly);
        let ctx = ToolCtx::new(&host, &[]);
        target.read_only = true;
        assert!(matches!(tauri::async_runtime::block_on(permit(&ctx, &target, &Map::new())), Ok(("allowed", _))));
        mcp::update_server(&host.config_dir(), "gh", |s| s.disabled_tools = vec!["create_issue".into()]).unwrap();
        assert!(matches!(tauri::async_runtime::block_on(permit(&ctx, &target, &Map::new())), Err(("off", _))));
        assert!(host.asks.lock().unwrap().is_empty());
    }
}
