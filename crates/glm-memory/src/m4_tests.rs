use super::*;

#[test]
fn creates_lists_and_finishes_agent_runs() {
    let db = Db::open_in_memory().expect("db");
    let run = db
        .create_agent_run(
            "/tmp/repo",
            "opencode",
            "fais X",
            "/tmp/wt",
            "glm/abc",
            "worktree",
        )
        .expect("run");
    assert_eq!(run.status, "queued");
    assert_eq!(db.list_agent_runs().expect("liste").len(), 1);

    db.set_agent_run_status(&run.id, "running").expect("statut");
    db.update_agent_run_output(&run.id, "ligne 1")
        .expect("sortie");
    db.finish_agent_run(
        &run.id,
        "done",
        Some(0),
        "ligne 1\nligne 2",
        "diff --git a/x b/x",
        1,
        2,
        0,
        0.05,
    )
    .expect("fin");

    let finished = db.get_agent_run(&run.id).expect("run").expect("présent");
    assert_eq!(finished.status, "done");
    assert_eq!(finished.exit_code, Some(0));
    assert_eq!(finished.files_changed, 1);
    assert!(finished.diff.contains("diff --git"));

    db.delete_agent_run(&run.id).expect("suppression");
    assert!(db.list_agent_runs().expect("liste").is_empty());
}
