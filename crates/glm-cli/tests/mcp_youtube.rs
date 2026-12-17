use glm_mcp::McpClient;

#[tokio::test]
async fn youtube_mcp_server_conforms_to_mcp_client() {
    let directory = tempfile::tempdir().expect("tempdir");
    let env = vec![(
        "XDG_DATA_HOME".to_string(),
        directory.path().to_string_lossy().into_owned(),
    )];
    let binary = env!("CARGO_BIN_EXE_glm");
    let client = McpClient::connect(binary, &["mcp".into(), "serve-youtube".into()], &env)
        .await
        .expect("connexion MCP youtube");
    assert_eq!(client.server_name, "glm-youtube");
    assert_eq!(client.protocol_version, glm_mcp::PROTOCOL_VERSION);
    let tools: Vec<&str> = client.tools.iter().map(|tool| tool.name.as_str()).collect();
    for expected in [
        "youtube_channel_info",
        "youtube_upload_video",
        "youtube_upload_status",
        "youtube_analytics_report",
    ] {
        assert!(tools.contains(&expected), "outil MCP manquant : {expected}");
    }
    client.ping().await.expect("ping");
    let result = client
        .call_tool("youtube_channel_info", serde_json::json!({}))
        .await
        .expect("tools/call");
    assert!(
        result.is_error,
        "sans OAuth le tool doit signaler une erreur"
    );
    assert!(
        result.text.contains("client OAuth absent") || result.text.contains("absent"),
        "message inattendu : {}",
        result.text
    );
    client.close().await;
}
