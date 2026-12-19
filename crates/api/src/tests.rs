use super::*;
use axum::body::Body;
use axum::http::Request as HttpRequest;
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

fn test_app(dir: Option<std::path::PathBuf>) -> St {
    let mut tokens = HashMap::new();
    tokens.insert("tok-a".to_string(), "ws_a".to_string());
    tokens.insert("tok-b".to_string(), "ws_b".to_string());
    let cfg = AppConfig {
        addr: "127.0.0.1:0".into(),
        data_dir: dir,
        tokens,
        model: ModelConfig {
            provider: "mock".into(),
            opus: "claude-opus-5-5".into(),
            sonnet: "claude-sonnet-5-5".into(),
            haiku: "claude-haiku-5-5".into(),
        },
        live_requested: false,
        market_provider: "fixture".into(),
        market_endpoint: None,
        solana_rpc_url: None,
        signer_provider: "mock".into(),
        devnet_rpc_url: studio_adapters::solana::DEFAULT_DEVNET_RPC.into(),
    };
    build_app(cfg).unwrap()
}

async fn call(
    st: &St,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = HttpRequest::builder().method(method).uri(uri);
    if let Some(t) = token {
        b = b.header("authorization", format!("Bearer {t}"));
    }
    let req = match body {
        Some(v) => b
            .header("content-type", "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => b.body(Body::empty()).unwrap(),
    };
    let resp = router(st.clone()).oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let v = serde_json::from_slice(&bytes)
        .unwrap_or(Value::String(String::from_utf8_lossy(&bytes).into()));
    (status, v)
}

fn template_doc(id: &str) -> Value {
    serde_json::to_value(&studio_strategy::templates::template(id).unwrap().doc).unwrap()
}

async fn create_strategy(st: &St, token: &str) -> String {
    let (s, v) = call(
        st,
        "POST",
        "/v1/strategies",
        Some(token),
        Some(json!({"doc": template_doc("active-liquid-momentum"), "source": "template"})),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    v["strategy"]["id"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn health_is_public_and_demo() {
    let st = test_app(None);
    let (s, v) = call(&st, "GET", "/v1/health", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["mode"], "demo");
    assert_eq!(v["liveTradingEnabled"], false);
    let (s, _) = call(&st, "GET", "/v1/meta", None, None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = call(&st, "GET", "/v1/meta", Some("wrong"), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn ux04_strategy_versions_are_immutable_and_diffed() {
    let st = test_app(None);
    let id = create_strategy(&st, "tok-a").await;
    // identical content → conflict (no semantic change)
    let (s, v) = call(
        &st,
        "POST",
        &format!("/v1/strategies/{id}/versions"),
        Some("tok-a"),
        Some(json!({"doc": template_doc("active-liquid-momentum")})),
    )
    .await;
    assert_eq!(s, StatusCode::CONFLICT, "{v}");
    let mut doc = template_doc("active-liquid-momentum");
    doc["exits"]["stopLossBps"] = json!(450);
    let (s, v) = call(
        &st,
        "POST",
        &format!("/v1/strategies/{id}/versions"),
        Some("tok-a"),
        Some(json!({"doc": doc, "note": "wider stop"})),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["version"]["version"], 2);
    let (_, v) = call(
        &st,
        "GET",
        &format!("/v1/strategies/{id}"),
        Some("tok-a"),
        None,
    )
    .await;
    let versions = v["strategy"]["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 2);
    assert_ne!(versions[0]["hash"], versions[1]["hash"]);
    assert_ne!(
        versions[0]["doc"]["exits"]["stopLossBps"],
        json!(450),
        "v1 must be unchanged"
    );
    let (s, v) = call(
        &st,
        "GET",
        &format!("/v1/strategies/{id}/diff?from=1&to=2"),
        Some("tok-a"),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let diff = v["diff"].as_array().unwrap();
    assert!(!diff.is_empty());
    assert!(
        diff.iter().any(|d| d.to_string().contains("stopLossBps")
            || d.to_string().to_lowercase().contains("stop")),
        "{v}"
    );
}

#[tokio::test]
async fn eng03_invalid_strategy_rejected() {
    let st = test_app(None);
    let mut doc = template_doc("active-liquid-momentum");
    doc["entry"] = json!({"op": "eval", "children": []});
    let (s, _) = call(
        &st,
        "POST",
        "/v1/strategies",
        Some("tok-a"),
        Some(json!({"doc": doc})),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let mut doc = template_doc("active-liquid-momentum");
    doc["shellCommand"] = json!("rm -rf /");
    let (_, v) = call(
        &st,
        "POST",
        "/v1/strategies/validate",
        Some("tok-a"),
        Some(json!({"doc": doc})),
    )
    .await;
    assert_eq!(v["validation"]["valid"], false, "{v}");
}

#[tokio::test]
async fn sec01_tenant_isolation() {
    let st = test_app(None);
    let id = create_strategy(&st, "tok-a").await;
    let (s, _) = call(
        &st,
        "GET",
        &format!("/v1/strategies/{id}"),
        Some("tok-b"),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = call(
        &st,
        "POST",
        &format!("/v1/strategies/{id}/versions"),
        Some("tok-b"),
        Some(json!({"doc": template_doc("ema-crossover-trend")})),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = call(
        &st,
        "POST",
        "/v1/backtests",
        Some("tok-b"),
        Some(json!({"strategyId": id, "version": 1})),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = call(
        &st,
        "POST",
        "/v1/paper/sessions",
        Some("tok-b"),
        Some(json!({"strategyId": id, "version": 1})),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (_, v) = call(&st, "GET", "/v1/strategies", Some("tok-b"), None).await;
    assert_eq!(v["strategies"].as_array().unwrap().len(), 0);
    // paper session owned by A is invisible to B
    let (_, v) = call(
        &st,
        "POST",
        "/v1/paper/sessions",
        Some("tok-a"),
        Some(json!({"strategyId": id, "version": 1})),
    )
    .await;
    let ps = v["session"]["id"].as_str().unwrap().to_string();
    let (s, _) = call(
        &st,
        "GET",
        &format!("/v1/paper/sessions/{ps}"),
        Some("tok-b"),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = call(
        &st,
        "POST",
        &format!("/v1/paper/sessions/{ps}/actions"),
        Some("tok-b"),
        Some(json!({"action": "stop"})),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (_, v) = call(&st, "GET", "/v1/paper/sessions", Some("tok-b"), None).await;
    assert_eq!(v["sessions"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn sec04_live_activation_always_refused() {
    let st = test_app(None);
    let id = create_strategy(&st, "tok-a").await;
    let (s, v) = call(
        &st,
        "POST",
        "/v1/deployments/rehearse",
        Some("tok-a"),
        Some(json!({"strategyId": id, "version": 1, "budgetSol": "1", "acknowledgeLosses": true})),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["deployment"]["status"], "rehearsed");
    let dep = v["deployment"]["id"].as_str().unwrap().to_string();
    let (s, v) = call(
        &st,
        "POST",
        &format!("/v1/deployments/{dep}/activate"),
        Some("tok-a"),
        Some(json!({})),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert_eq!(v["error"]["code"], "live_trading_disabled");
    // without acknowledgement → refused
    let (s, _) = call(
        &st,
        "POST",
        "/v1/deployments/rehearse",
        Some("tok-a"),
        Some(json!({"strategyId": id, "version": 1, "budgetSol": "1"})),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    // live mode at the signer is refused regardless of stop state
    assert!(studio_engine::engine::MockSigner::authorize(
        studio_domain::Mode::Live,
        &Default::default()
    )
    .is_err());
}

#[tokio::test]
async fn risk02_emergency_stop_is_durable_across_restart() {
    let dir = std::env::temp_dir().join(format!(
        "studio-api-test-{}-{}",
        std::process::id(),
        now_ms()
    ));
    {
        let st = test_app(Some(dir.clone()));
        let id = create_strategy(&st, "tok-a").await;
        let (_, v) = call(
            &st,
            "POST",
            "/v1/paper/sessions",
            Some("tok-a"),
            Some(json!({"strategyId": id, "version": 1})),
        )
        .await;
        let ps = v["session"]["id"].as_str().unwrap().to_string();
        let (s, v) = call(
            &st,
            "POST",
            "/v1/workspace/emergency-stop",
            Some("tok-a"),
            Some(json!({"engaged": true, "reason": "test"})),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v["sessionsAffected"], 1);
        let (_, v) = call(
            &st,
            "GET",
            &format!("/v1/paper/sessions/{ps}"),
            Some("tok-a"),
            None,
        )
        .await;
        assert_eq!(v["session"]["stop"]["emergency"], true);
        // resume refused while stop engaged
        let (s, _) = call(
            &st,
            "POST",
            &format!("/v1/paper/sessions/{ps}/actions"),
            Some("tok-a"),
            Some(json!({"action": "pause_entries"})),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let (s, v) = call(
            &st,
            "POST",
            &format!("/v1/paper/sessions/{ps}/actions"),
            Some("tok-a"),
            Some(json!({"action": "resume"})),
        )
        .await;
        assert_eq!(s, StatusCode::CONFLICT, "{v}");
        // other workspace unaffected
        let (_, v) = call(
            &st,
            "GET",
            "/v1/workspace/emergency-stop",
            Some("tok-b"),
            None,
        )
        .await;
        assert_eq!(v["emergencyStop"], false);
    }
    // restart: state reloaded from the journal
    let st = test_app(Some(dir.clone()));
    let (_, v) = call(
        &st,
        "GET",
        "/v1/workspace/emergency-stop",
        Some("tok-a"),
        None,
    )
    .await;
    assert_eq!(v["emergencyStop"], true);
    let (_, v) = call(&st, "GET", "/v1/strategies", Some("tok-a"), None).await;
    assert_eq!(v["strategies"].as_array().unwrap().len(), 1);
    // new sessions inherit the stop
    let id = v["strategies"][0]["id"].as_str().unwrap().to_string();
    let (_, v) = call(
        &st,
        "POST",
        "/v1/paper/sessions",
        Some("tok-a"),
        Some(json!({"strategyId": id, "version": 1})),
    )
    .await;
    assert_eq!(v["session"]["stop"]["emergency"], true);
    // release requires confirmation
    let (s, _) = call(
        &st,
        "POST",
        "/v1/workspace/emergency-stop",
        Some("tok-a"),
        Some(json!({"engaged": false})),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, _) = call(
        &st,
        "POST",
        "/v1/workspace/emergency-stop",
        Some("tok-a"),
        Some(json!({"engaged": false, "confirm": true})),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    // IDs issued after restart never collide with existing ones
    let id2 = create_strategy(&st, "tok-a").await;
    assert_ne!(id, id2);
    let (_, v) = call(&st, "GET", "/v1/strategies", Some("tok-a"), None).await;
    assert_eq!(v["strategies"].as_array().unwrap().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn backtest_job_runs_and_is_deterministic() {
    let st = test_app(None);
    let id = create_strategy(&st, "tok-a").await;
    let mut hashes = vec![];
    for _ in 0..2 {
        let (s, v) = call(
            &st,
            "POST",
            "/v1/backtests",
            Some("tok-a"),
            Some(json!({"strategyId": id, "version": 1, "capitalSol": "10", "seed": 7})),
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{v}");
        let bt = v["id"].as_str().unwrap().to_string();
        let mut done = Value::Null;
        for _ in 0..600 {
            let (_, v) = call(
                &st,
                "GET",
                &format!("/v1/backtests/{bt}"),
                Some("tok-a"),
                None,
            )
            .await;
            if v["status"] == "completed" {
                done = v;
                break;
            }
            assert_ne!(v["status"], "failed", "{v}");
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(done["status"], "completed");
        hashes.push((
            done["result"]["hashes"]["decisions"].clone(),
            done["result"]["hashes"]["ledger"].clone(),
        ));
        let (s, v) = call(
            &st,
            "GET",
            &format!("/v1/backtests/{bt}/export"),
            Some("tok-a"),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert!(v["export"]["label"].as_str().unwrap().contains("SYNTHETIC"));
        let (s, _) = call(
            &st,
            "GET",
            &format!("/v1/backtests/{bt}"),
            Some("tok-b"),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND);
    }
    assert_eq!(hashes[0], hashes[1]);
}

#[tokio::test]
async fn paper_session_actions() {
    let st = test_app(None);
    let id = create_strategy(&st, "tok-a").await;
    let (s, v) = call(
        &st,
        "POST",
        "/v1/paper/sessions",
        Some("tok-a"),
        Some(json!({"strategyId": id, "version": 1, "speed": 600})),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["session"]["modeLabel"], "Demo replay");
    let ps = v["session"]["id"].as_str().unwrap().to_string();
    // advance manually (pacer is not running in tests)
    {
        let sess = st.paper.lock().unwrap().get(&ps).cloned().unwrap();
        let mut s = sess.lock().unwrap();
        let ds = st.ds.clone();
        s.advance(&ds, 60 * 60_000);
        assert!(s.engine.counters.events > 0);
    }
    for a in ["pause_entries", "request_closure", "resume", "stop"] {
        let (s, v) = call(
            &st,
            "POST",
            &format!("/v1/paper/sessions/{ps}/actions"),
            Some("tok-a"),
            Some(json!({"action": a})),
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{a}: {v}");
    }
    let (s, _) = call(
        &st,
        "POST",
        &format!("/v1/paper/sessions/{ps}/actions"),
        Some("tok-a"),
        Some(json!({"action": "resume"})),
    )
    .await;
    assert_eq!(s, StatusCode::CONFLICT);
    let (s, _) = call(
        &st,
        "POST",
        &format!("/v1/paper/sessions/{ps}/actions"),
        Some("tok-a"),
        Some(json!({"action": "rm -rf"})),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, v) = call(
        &st,
        "GET",
        &format!("/v1/paper/sessions/{ps}"),
        Some("tok-a"),
        None,
    )
    .await;
    assert_eq!(v["session"]["status"], "stopped");
    assert_eq!(v["session"]["account"]["virtual"], true);
}

#[tokio::test]
async fn assistant_streams_validated_proposal() {
    let st = test_app(None);
    let req = HttpRequest::builder().method("POST").uri("/v1/assistant/messages").header("authorization", "Bearer tok-a").header("content-type", "application/json")
        .body(Body::from(json!({"message": "Find unusually active tokens with decent liquidity, use 1 SOL per trade, 5% stop loss and 10% take profit"}).to_string())).unwrap();
    let resp = router(st.clone()).oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = String::from_utf8(
        resp.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(body.contains("event: meta"));
    assert!(body.contains("event: delta"));
    assert!(body.contains("event: result"));
    let result_line = body
        .lines()
        .skip_while(|l| *l != "event: result")
        .nth(1)
        .unwrap();
    let v: Value = serde_json::from_str(result_line.trim_start_matches("data: ")).unwrap();
    assert_eq!(v["response"]["status"], "proposal", "{v}");
    assert_eq!(v["validation"]["valid"], true, "{v}");
    assert_eq!(v["response"]["provenance"]["mock"], true);
}

#[tokio::test]
async fn integrations_are_off_by_default() {
    let st = test_app(None);
    assert!(st.live().is_none() && st.rpc().is_none() && st.signer().is_none());
    let (s, v) = call(&st, "GET", "/v1/providers", Some("tok-a"), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["marketData"]["configured"], false);
    assert_eq!(v["solanaRpc"]["configured"], false);
    assert_eq!(v["signer"]["configured"], false);
    assert_eq!(v["execution"]["liveTradingEnabled"], false);
    for (m, uri, code) in [
        ("GET", "/v1/live/markets", "live_data_unavailable"),
        ("GET", "/v1/solana/network", "rpc_unavailable"),
        (
            "GET",
            "/v1/wallet/9WTHZuyJwCXwxKaunPaowBwv3iFdBGeEuBS9GykLPHmp",
            "rpc_unavailable",
        ),
        ("GET", "/v1/signer", "signer_unavailable"),
        ("POST", "/v1/signer/airdrop", "signer_unavailable"),
        (
            "POST",
            "/v1/deployments/dep_1/devnet-rehearsal",
            "signer_unavailable",
        ),
    ] {
        let (s, v) = call(&st, m, uri, Some("tok-a"), None).await;
        assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE, "{uri}");
        assert_eq!(v["error"]["code"], code, "{uri}");
    }
    // Unauthenticated callers never reach the integrations.
    let (s, _) = call(&st, "GET", "/v1/providers", None, None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn live_paper_requires_provider_and_live_venue() {
    let st = test_app(None);
    let id = create_strategy(&st, "tok-a").await;
    let body = json!({"strategyId": id, "version": 1, "source": "live", "pools": ["9WTHZuyJwCXwxKaunPaowBwv3iFdBGeEuBS9GykLPHmp"]});
    let (s, v) = call(&st, "POST", "/v1/paper/sessions", Some("tok-a"), Some(body)).await;
    assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE, "{v}");
    let (s, v) = call(
        &st,
        "POST",
        "/v1/paper/sessions",
        Some("tok-a"),
        Some(json!({"strategyId": id, "version": 1, "source": "nope"})),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "{v}");
}

#[tokio::test]
async fn live_variant_is_a_new_immutable_version() {
    let st = test_app(None);
    let id = create_strategy(&st, "tok-a").await;
    let (s, v) = call(
        &st,
        "POST",
        &format!("/v1/strategies/{id}/live-variant"),
        Some("tok-a"),
        Some(json!({"version": 1})),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let ver = &v["version"];
    assert_eq!(ver["version"], 2);
    assert_eq!(ver["parent"], 1);
    assert_eq!(ver["source"], "live_variant");
    let venues: Vec<String> =
        serde_json::from_value(ver["doc"]["universe"]["venues"].clone()).unwrap();
    assert!(venues.iter().all(|v| v.starts_with("live-")), "{venues:?}");
    assert!(ver["doc"]["limits"]["maxDataAgeMs"].as_u64().unwrap() >= 120_000);
    // v1 unchanged.
    let (_, vs) = call(
        &st,
        "GET",
        &format!("/v1/strategies/{id}"),
        Some("tok-a"),
        None,
    )
    .await;
    let v1 = vs["strategy"]["versions"]
        .as_array()
        .or(vs["versions"].as_array())
        .unwrap()
        .iter()
        .find(|x| x["version"] == 1)
        .unwrap()
        .clone();
    assert!(v1["doc"]["universe"]["venues"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x.as_str().unwrap().starts_with("fixture-")));
    // Idempotent: same content → existing version, no new revision.
    let (_, again) = call(
        &st,
        "POST",
        &format!("/v1/strategies/{id}/live-variant"),
        Some("tok-a"),
        Some(json!({"version": 1})),
    )
    .await;
    assert_eq!(again["existing"], true);
    // Other workspaces cannot derive from it.
    let (s, _) = call(
        &st,
        "POST",
        &format!("/v1/strategies/{id}/live-variant"),
        Some("tok-b"),
        Some(json!({"version": 1})),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[test]
fn config_refuses_mainnet_or_real_execution_providers() {
    let _guard = ENV_LOCK.lock().unwrap();
    std::env::set_var("SIGNER_PROVIDER", "mainnet");
    assert!(AppConfig::from_env().is_err());
    std::env::set_var("SIGNER_PROVIDER", "devnet-sandbox");
    std::env::set_var("EXECUTION_PROVIDER", "jupiter");
    assert!(AppConfig::from_env().is_err());
    std::env::remove_var("EXECUTION_PROVIDER");
    std::env::set_var("MARKET_DATA_PROVIDER", "somewhere");
    assert!(AppConfig::from_env().is_err());
    std::env::remove_var("MARKET_DATA_PROVIDER");
    assert!(AppConfig::from_env().is_ok());
    std::env::remove_var("SIGNER_PROVIDER");
}

static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

async fn call_with(
    st: &St,
    method: &str,
    uri: &str,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, String) {
    let mut b = HttpRequest::builder()
        .method(method)
        .uri(uri)
        .header("authorization", "Bearer tok-a");
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    let req = match body {
        Some(v) => b
            .header("content-type", "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => b.body(Body::empty()).unwrap(),
    };
    let resp = router(st.clone()).oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

fn fresh_dir(tag: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("studio-{tag}-{}-{}", std::process::id(), now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[tokio::test]
async fn integration_settings_validate_and_refuse_foreign_origins() {
    let st = test_app(None);
    let (s, body) = call_with(&st, "GET", "/v1/integrations", &[], None).await;
    assert_eq!(s, StatusCode::OK);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["origin"], "startup");
    assert_eq!(v["marketData"]["enabled"], false);
    assert_eq!(v["realMoney"]["available"], false);

    // A web page on another origin cannot change integrations.
    let (s, body) = call_with(
        &st,
        "PUT",
        "/v1/integrations",
        &[("origin", "https://evil.example")],
        Some(json!({"devnetSigner": {"enabled": false}})),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{body}");
    assert!(body.contains("origin_not_allowed"));

    // Keyed plans need a key; malformed keys are refused without being echoed.
    let (s, body) = call_with(
        &st,
        "PUT",
        "/v1/integrations",
        &[("origin", "http://localhost:3000")],
        Some(json!({"marketData": {"enabled": true, "plan": "coingecko-demo"}})),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body.contains("api_key_required"));
    let (s, body) = call_with(
        &st,
        "PUT",
        "/v1/integrations",
        &[],
        Some(json!({"marketData": {"enabled": true, "plan": "coingecko-demo", "apiKey": "bad key <script>"}})),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body.contains("invalid_api_key") && !body.contains("<script>"));

    // Plain-http RPC endpoints are refused; unknown fields are refused.
    let (s, _) = call_with(
        &st,
        "PUT",
        "/v1/integrations",
        &[],
        Some(json!({"solanaRpc": {"enabled": true, "url": "http://rpc.example.com"}})),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, _) = call_with(
        &st,
        "PUT",
        "/v1/integrations",
        &[],
        Some(json!({"liveTrading": {"enabled": true}})),
    )
    .await;
    assert!(s.is_client_error());
    assert!(st.live().is_none() && st.rpc().is_none() && st.signer().is_none());
}

#[tokio::test]
async fn saved_integration_secrets_never_leave_the_server() {
    let dir = fresh_dir("integ");
    let key = "CG-SECRETKEY1234567890";
    let rpc = "https://rpc.example.invalid/v1?api-key=RPCSECRET999";
    std::fs::write(
        dir.join("integrations.json"),
        json!({
            "version": 1,
            "marketData": {"enabled": true, "plan": "coingecko-demo", "apiKey": key},
            "solanaRpc": {"enabled": true, "url": rpc},
            "devnetSigner": {"enabled": false},
            "updatedMs": 1
        })
        .to_string(),
    )
    .unwrap();
    let st = test_app(Some(dir.clone()));
    // Saved settings win over startup flags (which are all off here).
    let live = st.live().expect("market data from saved settings");
    assert_eq!(
        live.gecko.plan(),
        studio_adapters::gecko::Plan::CoingeckoDemo
    );
    assert!(live.gecko.has_key());
    assert!(st.rpc().is_some());

    for uri in ["/v1/integrations", "/v1/providers", "/v1/audit"] {
        let (s, body) = call_with(&st, "GET", uri, &[], None).await;
        assert_eq!(s, StatusCode::OK, "{uri}: {body}");
        assert!(
            !body.contains("SECRETKEY") && !body.contains("RPCSECRET"),
            "{uri} leaked a secret: {body}"
        );
    }
    let (_, body) = call_with(&st, "GET", "/v1/integrations", &[], None).await;
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["origin"], "settings");
    assert_eq!(v["marketData"]["keySet"], true);
    assert_eq!(v["solanaRpc"]["custom"], true);
    assert_eq!(v["solanaRpc"]["endpoint"], "https://rpc.example.invalid/…");

    // Turning things off needs no network check; the file is rewritten owner-only and the
    // stored key is kept (absent apiKey = keep), but never echoed.
    let (s, body) = call_with(
        &st,
        "PUT",
        "/v1/integrations",
        &[("origin", "http://127.0.0.1:3000")],
        Some(json!({"marketData": {"enabled": false}, "solanaRpc": {"enabled": false}})),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{body}");
    assert!(!body.contains("SECRETKEY") && !body.contains("RPCSECRET"));
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["applied"], true);
    assert!(st.live().is_none() && st.rpc().is_none());
    let saved = std::fs::read_to_string(dir.join("integrations.json")).unwrap();
    assert!(saved.contains(key), "key kept for re-enabling");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join("integrations.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let (_, audit) = call_with(&st, "GET", "/v1/audit", &[], None).await;
    assert!(audit.contains("integrations.update") && !audit.contains("SECRETKEY"));

    // Reset deletes the saved file (and with it the key) and returns to startup flags.
    let (s, body) = call_with(&st, "DELETE", "/v1/integrations", &[], None).await;
    assert_eq!(s, StatusCode::OK, "{body}");
    assert!(!dir.join("integrations.json").exists());
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["origin"], "startup");
    let _ = std::fs::remove_dir_all(&dir);
}
