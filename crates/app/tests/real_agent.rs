//! Reads a real timetable picture with the AI program installed on this computer.
//! Skipped unless SM_REAL_AGENT names the program (for example `claude`): it uses the
//! owner's own AI account, so it never runs in an ordinary `cargo test`.

use std::path::Path;
use std::sync::Arc;

use self_manager_app_lib::agents::LocalAgents;
use self_manager_core::platform::Platform;
use self_manager_core::service::CoreService;

#[tokio::test]
async fn reads_a_picture_with_the_installed_program() {
    let Ok(id) = std::env::var("SM_REAL_AGENT") else {
        eprintln!("skipped: set SM_REAL_AGENT=claude to run");
        return;
    };
    let (mut plat, ..) = Platform::fake_windows();
    plat.agents = Arc::new(LocalAgents);
    let svc = CoreService::open_in_memory("Test", Arc::new(plat)).await.unwrap();

    let found = svc.ai_agents().await.unwrap();
    eprintln!("{}", serde_json::to_string_pretty(&found).unwrap());
    svc.ai_choose_agent(Some(&id)).await.unwrap();

    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/fixtures/grid_1000.png");
    let r = svc.timetable_import_agent(&picture.to_string_lossy()).await.unwrap();
    for e in &r.events {
        eprintln!("{}", serde_json::to_string(e).unwrap());
    }
    assert!(r.events.len() >= 5, "only {} rows", r.events.len());
}
