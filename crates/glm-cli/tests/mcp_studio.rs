use glm_mcp::McpClient;

#[tokio::test]
async fn studio_mcp_server_conforms_to_mcp_client() {
    let directory = tempfile::tempdir().expect("tempdir");
    let env = vec![(
        "XDG_DATA_HOME".to_string(),
        directory.path().to_string_lossy().into_owned(),
    )];
    let binary = env!("CARGO_BIN_EXE_glm");
    let client = McpClient::connect(binary, &["mcp".into(), "serve-studio".into()], &env)
        .await
        .expect("connexion MCP studio");
    assert_eq!(client.server_name, "glm-studio");
    assert_eq!(client.protocol_version, glm_mcp::PROTOCOL_VERSION);
    let tools: Vec<&str> = client.tools.iter().map(|tool| tool.name.as_str()).collect();
    for expected in [
        "studio_create_video",
        "studio_job_status",
        "studio_list_jobs",
        "studio_cancel_job",
        "studio_render_thumbnail",
    ] {
        assert!(tools.contains(&expected), "outil MCP manquant : {expected}");
    }
    client.ping().await.expect("ping");
    let listed = client
        .call_tool("studio_list_jobs", serde_json::json!({}))
        .await
        .expect("studio_list_jobs");
    assert!(!listed.is_error, "{}", listed.text);
    let jobs: serde_json::Value = serde_json::from_str(&listed.text).expect("json");
    assert_eq!(jobs, serde_json::json!([]));

    let invalid = client
        .call_tool(
            "studio_create_video",
            serde_json::json!({"storyboard_json": "{\"version\":2}"}),
        )
        .await
        .expect("studio_create_video invalide");
    assert!(invalid.is_error);
    assert!(invalid.text.contains("storyboard"));
    client.close().await;
}
