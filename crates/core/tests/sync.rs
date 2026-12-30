use std::sync::Arc;
use std::time::Duration;

use self_manager_core::diary::DiaryState;
use self_manager_core::error::{AppResult, ErrorCode};
use self_manager_core::platform::{
    Clock, FakeClock, FakeSecrets, OsRandom, Platform, Qr, RecordingEventSink, Secrets,
};
use self_manager_core::service::CoreService;
use self_manager_core::settings::{SettingsPatch, SyncProblem, SyncState};
use self_manager_core::sync::log::SyncLogKind;
use self_manager_core::sync::merge::{export_rows, merge_rows, TableRow};
use self_manager_core::sync::pairing::PairState;
use self_manager_core::tasks::{Quadrant, TaskPatch};

struct PlainQr;
impl Qr for PlainQr {
    fn render_svg(&self, payload: &str) -> AppResult<String> {
        Ok(payload.to_string())
    }
}

struct Node {
    svc: Arc<CoreService>,
    clock: Arc<FakeClock>,
    secrets: Arc<FakeSecrets>,
    events: Arc<RecordingEventSink>,
}

async fn node(name: &str) -> Node {
    let (mut plat, clock, _a, secrets, _f, events) = Platform::fake_windows();
    plat.qr = Arc::new(PlainQr);
    plat.random = Arc::new(OsRandom);
    let svc = Arc::new(CoreService::open_in_memory(name, Arc::new(plat)).await.unwrap());
    Node { svc, clock, secrets, events }
}

async fn dump(n: &Node) -> Vec<TableRow> {
    let mut tx = n.svc.pool.begin().await.unwrap();
    let mut rows = export_rows(&mut tx, 0).await.unwrap();
    rows.sort_by(|a, b| (&a.table, a.row["id"].as_str()).cmp(&(&b.table, b.row["id"].as_str())));
    rows
}

async fn until(what: &str, mut ok: impl AsyncFnMut() -> bool) {
    for _ in 0..200 {
        if ok().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("timed out: {what}");
}

async fn same_data(nodes: &[&Node]) {
    until("devices hold the same data", async || {
        let first = dump(nodes[0]).await;
        for n in &nodes[1..] {
            if dump(n).await != first {
                return false;
            }
        }
        true
    })
    .await;
}

async fn pair(shower: &Node, scanner: &Node) {
    let qr = shower.svc.pair_offer().await.unwrap().qr_svg;
    let r = scanner.svc.pair_accept(&qr).await.unwrap();
    assert_eq!(r.state, PairState::Paired);
}

async fn title(n: &Node, id: &str) -> (String, Option<String>) {
    let l = n.svc.task_list(None).await.unwrap();
    let t = l.inbox.iter().find(|t| t.id == id).unwrap();
    (t.title.clone(), t.note.clone())
}

fn patch(title: Option<&str>, note: Option<&str>) -> TaskPatch {
    TaskPatch {
        title: title.map(Into::into),
        note: note.map(|n| Some(n.to_string())),
        ..Default::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn ac_49_two_devices_identical() {
    let (a, b) = (node("Laptop").await, node("Máy bàn").await);
    a.svc.task_create("Việc của A").await.unwrap();
    b.svc.task_create("Việc của B").await.unwrap();
    b.svc.timetable_create(Some("HK1")).await.unwrap();
    a.svc.diary_setup("482913").await.unwrap();
    a.svc.diary_save("2026-12-16", "Trang chung").await.unwrap();

    assert_eq!(a.svc.sync_status().await.unwrap().state, SyncState::Unpaired);
    pair(&a, &b).await;
    same_data(&[&a, &b]).await;
    for n in [&a, &b] {
        until("status is synced", async || {
            let s = n.svc.sync_status().await.unwrap();
            s.state == SyncState::Synced && s.devices[0].connected
        })
        .await;
    }
    assert!(b.events.events.lock().unwrap().iter().any(|(n, _)| n == "sync_status_changed"));
    assert_eq!(a.svc.sync_status().await.unwrap().devices[0].name, "Máy bàn");

    until("the diary secret has arrived", async || {
        b.svc.diary_status().await.unwrap().state == DiaryState::Locked
    })
    .await;
    b.svc.diary_unlock("482913").await.unwrap();
    assert_eq!(b.svc.diary_get("2026-12-16").await.unwrap().text, "Trang chung");

    let t = b.svc.task_create("Thêm sau").await.unwrap();
    until("live push", async || {
        a.svc.task_list(None).await.unwrap().inbox.iter().any(|x| x.id == t.id)
    })
    .await;
    a.svc.diary_change_pin("482913", "111222").await.unwrap();
    b.svc.diary_lock("user").await;
    until("the new PIN arrives", async || b.svc.diary_unlock("111222").await.is_ok()).await;
    same_data(&[&a, &b]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ac_50_field_level_merge() {
    let (a, b) = (node("A").await, node("B").await);
    let t = a.svc.task_create("Gốc").await.unwrap();
    pair(&a, &b).await;
    same_data(&[&a, &b]).await;
    a.svc.sync_stop();
    b.svc.sync_stop();
    a.clock.advance_ms(1000);
    a.svc.task_update(&t.id, patch(Some("Tên mới"), None)).await.unwrap();
    b.clock.advance_ms(2000);
    b.svc.task_update(&t.id, patch(None, Some("Ghi chú"))).await.unwrap();
    exchange(&a, &b).await;
    for n in [&a, &b] {
        assert_eq!(title(n, &t.id).await, ("Tên mới".into(), Some("Ghi chú".into())));
    }
    a.clock.advance_ms(10_000);
    b.clock.advance_ms(20_000);
    b.svc.task_update(&t.id, patch(Some("Của B, sau"), None)).await.unwrap();
    a.svc.task_update(&t.id, patch(Some("Của A, trước"), None)).await.unwrap();
    exchange(&a, &b).await;
    for n in [&a, &b] {
        assert_eq!(title(n, &t.id).await.0, "Của B, sau");
    }
}

async fn exchange(a: &Node, b: &Node) {
    for _ in 0..2 {
        for (from, to) in [(a, b), (b, a)] {
            let rows = dump(from).await;
            let mut tx = to.svc.pool.begin().await.unwrap();
            merge_rows(&mut tx, &rows, &to.svc.plat).await.unwrap();
            tx.commit().await.unwrap();
        }
    }
    assert_eq!(dump(a).await, dump(b).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn ac_51_both_diary_edits_kept() {
    let (a, b) = (node("Laptop").await, node("Máy bàn").await);
    a.svc.diary_setup("482913").await.unwrap();
    a.svc.diary_save("2026-12-16", "Đầu").await.unwrap();
    pair(&a, &b).await;
    same_data(&[&a, &b]).await;
    until("locked", async || {
        b.svc.diary_status().await.unwrap().state == DiaryState::Locked
    })
    .await;
    b.svc.diary_unlock("482913").await.unwrap();
    a.svc.sync_stop();
    b.svc.sync_stop();
    tokio::time::sleep(Duration::from_millis(100)).await;

    for (n, text) in [(&a, "Viết trên laptop"), (&b, "Viết trên máy bàn")] {
        n.clock.advance_ms(60_000);
        n.svc.diary_get("2026-12-16").await.unwrap();
        n.svc.diary_save("2026-12-16", text).await.unwrap();
    }
    exchange(&a, &b).await;
    let ta = a.svc.diary_get("2026-12-16").await.unwrap().text;
    let tb = b.svc.diary_get("2026-12-16").await.unwrap().text;
    assert_eq!(ta, tb);
    assert!(ta.contains("Viết trên laptop") && ta.contains("Viết trên máy bàn"), "{ta}");
    assert!(ta.contains("--- Bản từ "));
    exchange(&a, &b).await;
    assert_eq!(a.svc.diary_get("2026-12-16").await.unwrap().text, ta);
}

#[tokio::test(flavor = "multi_thread")]
async fn ac_52_late_sync_voids_penalty() {
    late_sync_voids_penalty().await;
}

/// Both devices dial at once and one connection is dropped, possibly while it merges.
/// Many pairs side by side make that moment likely.
#[test]
fn penalty_is_voided_when_a_connection_is_replaced() {
    let pairs: Vec<_> = (0..60)
        .map(|_| {
            std::thread::spawn(|| {
                tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                    .unwrap()
                    .block_on(late_sync_voids_penalty())
            })
        })
        .collect();
    let failed = pairs.into_iter().filter_map(|p| p.join().err()).count();
    assert_eq!(failed, 0, "pairs that kept the penalty");
}

async fn late_sync_voids_penalty() {
    let (a, b) = (node("Laptop").await, node("Máy bàn").await);
    a.svc
        .settings_update(SettingsPatch {
            default_penalty_overdue: Some(Some("Nhịn trà sữa".into())),
            ..Default::default()
        })
        .await
        .unwrap();
    let t = a.svc.task_create("Nộp bài").await.unwrap();
    let due = a.clock.now_ms() + 3_600_000;
    a.svc.task_move(&t.id, Quadrant::Deadline, Some(due), None).await.unwrap();
    exchange(&a, &b).await;
    b.svc.task_complete(&t.id).await.unwrap();
    a.clock.advance_ms(2 * 3_600_000);
    b.clock.advance_ms(2 * 3_600_000);
    a.svc.run_scheduler().await.unwrap();
    assert_eq!(a.svc.task_list(None).await.unwrap().pending_penalties.len(), 1);
    pair(&a, &b).await;
    until("the penalty is voided", async || {
        a.svc.task_list(None).await.unwrap().pending_penalties.is_empty()
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kept_task_stays_kept_on_the_other_device() {
    let (a, b) = (node("Điện thoại").await, node("Laptop").await);
    let t = a.svc.task_create("Nộp bài").await.unwrap();
    let due = a.clock.now_ms() + 3_600_000;
    a.svc.task_move(&t.id, Quadrant::Important, Some(due), None).await.unwrap();
    exchange(&a, &b).await;
    a.svc.task_keep_in_board(&t.id, None).await.unwrap();
    exchange(&a, &b).await;
    for n in [&a, &b] {
        n.svc.run_scheduler().await.unwrap();
        assert_eq!(n.svc.task_list(None).await.unwrap().important.len(), 1);
    }
    b.clock.advance_ms(3_600_001);
    b.svc.run_scheduler().await.unwrap();
    assert!(b.svc.task_list(None).await.unwrap().deadline[0].overdue);
}

#[tokio::test(flavor = "multi_thread")]
async fn ac_53_and_p_11_untrusted_peers_refused() {
    let (a, b, c) = (node("A").await, node("B").await, node("C").await);
    a.svc.task_create("Bí mật").await.unwrap();

    for bad in ["", "xin chào", "{\"v\":1}"] {
        assert_eq!(b.svc.pair_accept(bad).await.unwrap_err().code, ErrorCode::Validation);
    }
    let qr = a.svc.pair_offer().await.unwrap().qr_svg;
    let outside = qr.replace("127.0.0.1", "8.8.8.8");
    assert_eq!(b.svc.pair_accept(&outside).await.unwrap_err().code, ErrorCode::Validation);
    let newer = qr.replacen("\"v\":1", "\"v\":2", 1);
    assert_eq!(b.svc.pair_accept(&newer).await.unwrap_err().code, ErrorCode::Version);
    let mut fake: serde_json::Value = serde_json::from_str(&qr).unwrap();
    fake["fingerprint"] = "ab".repeat(32).into();
    assert_eq!(
        b.svc.pair_accept(&fake.to_string()).await.unwrap_err().code,
        ErrorCode::Network
    );

    b.clock.advance_ms(6 * 60_000);
    assert_eq!(b.svc.pair_accept(&qr).await.unwrap_err().code, ErrorCode::Validation);
    b.clock.advance_ms(-6 * 60_000);
    a.clock.advance_ms(6 * 60_000);
    assert_eq!(b.svc.pair_accept(&qr).await.unwrap_err().code, ErrorCode::AuthFailed);

    let qr = a.svc.pair_offer().await.unwrap().qr_svg;
    b.svc.pair_accept(&qr).await.unwrap();
    assert_eq!(c.svc.pair_accept(&qr).await.unwrap_err().code, ErrorCode::AuthFailed);
    let qr = a.svc.pair_offer().await.unwrap().qr_svg;
    a.svc.pair_stop_offer().await;
    assert_eq!(c.svc.pair_accept(&qr).await.unwrap_err().code, ErrorCode::AuthFailed);
    assert!(c.svc.task_list(None).await.unwrap().inbox.is_empty());
    same_data(&[&a, &b]).await;

    let b_id = a.svc.sync_status().await.unwrap().devices[0].id.clone();
    a.svc.pair_revoke(&b_id).await.unwrap();
    assert_eq!(a.svc.pair_revoke(&b_id).await.unwrap_err().code, ErrorCode::NotFound);
    a.svc.task_create("Sau khi gỡ").await.unwrap();
    until("B sees the disconnection", async || {
        b.svc.sync_status().await.unwrap().state == SyncState::Disconnected
    })
    .await;
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert_eq!(b.svc.task_list(None).await.unwrap().inbox.len(), 1);
    let status = b.svc.sync_status().await.unwrap();
    assert_eq!(status.state, SyncState::Disconnected);
    assert_eq!(status.problem, SyncProblem::NotPaired);
    let log = b.svc.sync_log().await.unwrap();
    let refused: Vec<_> = log.iter().filter(|e| e.kind == SyncLogKind::Problem).collect();
    assert_eq!(refused.len(), 1);
    assert_eq!((refused[0].device_name.as_str(), refused[0].reason.as_deref()), ("A", Some("not_paired")));
}

#[tokio::test(flavor = "multi_thread")]
async fn sync_now_reconnects_and_the_log_tells_what_happened() {
    let (a, b) = (node("Laptop").await, node("Điện thoại").await);
    assert_eq!(a.svc.sync_now().await.unwrap().state, SyncState::Unpaired);
    a.svc.task_create("Việc của A").await.unwrap();
    pair(&a, &b).await;
    same_data(&[&a, &b]).await;
    until("B is in sync", async || b.svc.sync_status().await.unwrap().state == SyncState::Synced).await;

    assert_eq!(b.svc.sync_now().await.unwrap().state, SyncState::Synced);
    a.svc.task_create("Sau khi nối lại").await.unwrap();
    same_data(&[&a, &b]).await;

    let has = async |kind: SyncLogKind| {
        b.svc.sync_log().await.unwrap().iter().any(|e| e.kind == kind && e.device_name == "Laptop")
    };
    until("connected is logged", async || has(SyncLogKind::Connected).await).await;
    until("received is logged", async || has(SyncLogKind::Received).await).await;

    a.svc.sync_stop();
    until("the lost connection is logged", async || has(SyncLogKind::Disconnected).await).await;
    let status = b.svc.sync_now().await.unwrap();
    assert_eq!((status.state, status.problem), (SyncState::Disconnected, SyncProblem::PeerUnreachable));
}

#[tokio::test(flavor = "multi_thread")]
async fn ac_55_clock_skew_applies_nothing_until_fixed() {
    let (a, b) = (node("A").await, node("B").await);
    pair(&a, &b).await;
    same_data(&[&a, &b]).await;
    a.svc.sync_stop();
    b.svc.sync_stop();
    let (a2, b2) = (reopen(&a), reopen(&b));
    b.clock.advance_ms(2 * 3_600_000);
    let t = a2.task_create("Chỉ ở A").await.unwrap();
    a2.sync_start().await.unwrap();
    b2.sync_start().await.unwrap();
    until("the skew is reported", async || {
        b2.sync_status().await.unwrap().problem == SyncProblem::ClockSkew
    })
    .await;
    assert!(b2.task_list(None).await.unwrap().inbox.is_empty());
    b.clock.advance_ms(-2 * 3_600_000);
    until("sync resumes", async || {
        b2.task_list(None).await.unwrap().inbox.iter().any(|x| x.id == t.id)
    })
    .await;
}

/// Many routers do not pass mDNS between their 2.4 GHz and 5 GHz sides, and a device that
/// changes side can get a new address. The test platform has no discovery at all.
#[tokio::test(flavor = "multi_thread")]
async fn a_peer_with_a_new_address_is_found_without_discovery() {
    let (a, b) = (node("Laptop").await, node("Điện thoại").await);
    pair(&a, &b).await;
    same_data(&[&a, &b]).await;
    a.svc.sync_stop();
    b.svc.sync_stop();
    tokio::time::sleep(Duration::from_millis(100)).await;
    for n in [&a, &b] {
        let changed = sqlx::query(
            "UPDATE app_meta SET value = REPLACE(value, '127.0.0.1', '10.255.255.1') WHERE key LIKE 'peer_address:%'",
        )
        .execute(&n.svc.pool)
        .await
        .unwrap();
        assert_eq!(changed.rows_affected(), 1);
    }
    let (a2, b2) = (reopen(&a), reopen(&b));
    a2.sync_start().await.unwrap();
    b2.sync_start().await.unwrap();
    let t = a2.task_create("Sau khi đổi băng tần").await.unwrap();
    until("the peer is found again", async || {
        b2.task_list(None).await.unwrap().inbox.iter().any(|x| x.id == t.id)
    })
    .await;
}

fn reopen(n: &Node) -> Arc<CoreService> {
    Arc::new(CoreService::from_pool(n.svc.pool.clone(), n.svc.plat.clone()))
}

#[tokio::test(flavor = "multi_thread")]
async fn ac_56_both_diaries_paired_with_both_pins() {
    let (a, b) = (node("Hiện mã").await, node("Quét mã").await);
    a.svc.diary_setup("111111").await.unwrap();
    a.svc.diary_save("2026-12-15", "Trang của A").await.unwrap();
    b.svc.diary_setup("222222").await.unwrap();
    b.svc.diary_save("2026-12-16", "Trang của B").await.unwrap();

    let qr = a.svc.pair_offer().await.unwrap().qr_svg;
    let r = b.svc.pair_accept(&qr).await.unwrap();
    assert_eq!(r.state, PairState::DiaryPinsRequired);
    let before = (dump(&a).await, dump(&b).await);
    b.svc.pair_cancel(&r.pairing_id).await.unwrap();
    assert_eq!(
        b.svc.pair_cancel(&r.pairing_id).await.unwrap_err().code,
        ErrorCode::NotFound
    );
    tokio::time::sleep(Duration::from_millis(200)).await;
    for n in [&a, &b] {
        assert_eq!(n.svc.sync_status().await.unwrap().state, SyncState::Unpaired);
    }
    assert!((dump(&a).await, dump(&b).await) == before);

    let qr = a.svc.pair_offer().await.unwrap().qr_svg;
    let r = b.svc.pair_accept(&qr).await.unwrap();
    let id = &r.pairing_id;
    assert_eq!(
        b.svc.pair_resolve_diary(id, "222222", "999999").await.unwrap_err().code,
        ErrorCode::AuthFailed
    );
    b.svc.pair_resolve_diary(id, "222222", "111111").await.unwrap();
    same_data(&[&a, &b]).await;
    a.svc.diary_lock("user").await;
    for n in [&a, &b] {
        n.svc.diary_unlock("111111").await.unwrap();
        assert_eq!(n.svc.diary_list(None).await.unwrap().lines.len(), 2);
        assert_eq!(n.svc.diary_get("2026-12-16").await.unwrap().text, "Trang của B");
        assert_eq!(n.svc.diary_get("2026-12-15").await.unwrap().text, "Trang của A");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn diaries_created_offline_are_unified_later() {
    let (a, b) = (node("A").await, node("B").await);
    pair(&a, &b).await;
    same_data(&[&a, &b]).await;
    a.svc.sync_stop();
    b.svc.sync_stop();
    a.svc.diary_setup("111111").await.unwrap();
    a.svc.diary_save("2026-12-16", "Của A").await.unwrap();
    b.clock.advance_ms(5000);
    b.svc.diary_setup("222222").await.unwrap();
    b.svc.diary_save("2026-12-16", "Của B").await.unwrap();
    let secret_of = |n: &Node, id: &str| {
        n.secrets.get_secret(&format!("diary_secret:{id}")).unwrap().unwrap()
    };
    let a_key: String =
        sqlx::query_scalar("SELECT id FROM diary_key").fetch_one(&a.svc.pool).await.unwrap();
    exchange(&a, &b).await;
    b.secrets.set_secret(&format!("diary_secret:{a_key}"), &secret_of(&a, &a_key)).unwrap();
    b.svc.diary_lock("user").await;
    assert_eq!(b.svc.diary_status().await.unwrap().state, DiaryState::NeedsUnify);
    assert_eq!(
        b.svc.diary_unify("222222", "000000").await.unwrap_err().code,
        ErrorCode::AuthFailed
    );
    b.svc.diary_unify("111111", "222222").await.unwrap();
    let text = b.svc.diary_get("2026-12-16").await.unwrap().text;
    assert!(text.contains("Của A") && text.contains("Của B"), "{text}");
    exchange(&a, &b).await;
    assert_eq!(a.svc.diary_status().await.unwrap().state, DiaryState::Unlocked);
    assert_eq!(a.svc.diary_get("2026-12-16").await.unwrap().text, text);
}

#[tokio::test(flavor = "multi_thread")]
async fn changes_travel_through_a_common_device() {
    let (a, b, c) = (node("A").await, node("B").await, node("C").await);
    pair(&a, &b).await;
    pair(&b, &c).await;
    let t = a.svc.task_create("Đi vòng").await.unwrap();
    until("C gets it through B", async || {
        c.svc.task_list(None).await.unwrap().inbox.iter().any(|x| x.id == t.id)
    })
    .await;
    same_data(&[&a, &b, &c]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn p_12_three_device_convergence() {
    for seed in 0..40u64 {
        let nodes = [node("A").await, node("B").await, node("C").await];
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut dice = |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % n as u64) as usize
        };
        for _ in 0..35 {
            let n = &nodes[dice(3)];
            n.clock.advance_ms(dice(90_000) as i64);
            let s = &n.svc;
            let list = s.task_list(None).await.unwrap();
            let open: Vec<_> = [&list.inbox, &list.deadline, &list.important, &list.minor]
                .into_iter()
                .flatten()
                .map(|t| t.id.clone())
                .collect();
            let pick = (!open.is_empty()).then(|| open[dice(open.len())].clone());
            let small = s.small_task_list().await.unwrap();
            let tables = s.timetable_list().await.unwrap();
            let goals = s.goal_tree().await.unwrap();
            let name = format!("Tên {}", dice(5));
            let due = n.clock.now_ms() + dice(200) as i64 * 3_600_000 + 60_000;
            match (dice(16), pick) {
                (0 | 1, _) => drop(s.task_create(&name).await),
                (2, Some(t)) => drop(s.task_update(&t, patch(Some(&name), None)).await),
                (3, Some(t)) => drop(s.task_move(&t, Quadrant::Important, Some(due), None).await),
                (4, Some(t)) => drop(s.task_complete(&t).await),
                (5, Some(t)) => drop(s.task_delete(&t).await),
                (6, _) => drop(s.small_task_create(&name).await),
                (7, _) if !small.items.is_empty() => {
                    let i = &small.items[dice(small.items.len())];
                    drop(s.small_task_set_done(&i.id, !i.done).await)
                }
                (8, _) => drop(s.category_save(None, &name, 1 + dice(9) as i64).await),
                (9, _) => {
                    let t = s.timetable_create(Some(&name)).await.unwrap();
                    if dice(2) == 0 {
                        drop(s.timetable_activate(&t.id).await)
                    }
                }
                (10, _) if !tables.is_empty() => {
                    drop(s.timetable_delete(&tables[dice(tables.len())].id).await)
                }
                (11, _) => drop(s.roadmap_save(None, &name, 1 + dice(3) as i64, 60).await),
                (12, _) => {
                    let items = s.roadmap_list().await.unwrap().items;
                    if !items.is_empty() {
                        let i = &items[dice(items.len())];
                        if dice(2) == 0 {
                            drop(s.roadmap_delete(&i.id).await)
                        } else {
                            drop(s.roadmap_save(Some(&i.id), &i.title, 1 + dice(3) as i64, 60).await)
                        }
                    }
                }
                (13, _) => {
                    use self_manager_core::goals::GoalLevel;
                    if goals.is_empty() || dice(3) == 0 {
                        drop(s.goal_save(None, GoalLevel::Year, None, &name).await)
                    } else {
                        let g = &goals[dice(goals.len())];
                        drop(s.goal_delete(&g.id, 1).await)
                    }
                }
                _ => {
                    let from = dump(&nodes[dice(3)]).await;
                    for _ in 0..=dice(2) {
                        let mut tx = n.svc.pool.begin().await.unwrap();
                        merge_rows(&mut tx, &from, &n.svc.plat).await.unwrap();
                        tx.commit().await.unwrap();
                    }
                }
            }
        }
        let mut rounds = 0;
        loop {
            for (i, j) in [(0, 1), (1, 2), (2, 0), (1, 0), (2, 1), (0, 2)] {
                let rows = dump(&nodes[i]).await;
                let mut tx = nodes[j].svc.pool.begin().await.unwrap();
                merge_rows(&mut tx, &rows, &nodes[j].svc.plat).await.unwrap();
                tx.commit().await.unwrap();
            }
            let d = [dump(&nodes[0]).await, dump(&nodes[1]).await, dump(&nodes[2]).await];
            if d[0] == d[1] && d[1] == d[2] {
                break;
            }
            rounds += 1;
            assert!(rounds < 6, "seed {seed} does not converge: {:#?}", diff(&d[0], &d[1]));
        }
        let before = dump(&nodes[0]).await;
        let rows = dump(&nodes[1]).await;
        let mut tx = nodes[0].svc.pool.begin().await.unwrap();
        assert!(merge_rows(&mut tx, &rows, &nodes[0].svc.plat).await.unwrap().is_empty());
        tx.commit().await.unwrap();
        assert!(dump(&nodes[0]).await == before);
    }
}

fn diff(a: &[TableRow], b: &[TableRow]) -> Vec<(TableRow, Option<TableRow>)> {
    a.iter()
        .filter_map(|x| {
            let y = b.iter().find(|y| y.table == x.table && y.row["id"] == x.row["id"]);
            (y != Some(x)).then(|| (x.clone(), y.cloned()))
        })
        .take(3)
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn ac_55_interrupted_transfer() {
    let (a, b) = (node("A").await, node("B").await);
    let all = 1500;
    for i in 0..all {
        a.svc.small_task_create(&format!("Việc {i}")).await.unwrap();
    }
    let qr = a.svc.pair_offer().await.unwrap().qr_svg;
    b.svc.pair_accept(&qr).await.unwrap();
    tokio::time::sleep(Duration::from_millis(15)).await;
    b.svc.sync_stop();
    a.svc.sync_stop();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let got = b.svc.small_task_list().await.unwrap().items.len();
    assert!(got == 0 || got == all, "half a transfer was applied: {got}");
    let (a2, b2) = (reopen(&a), reopen(&b));
    a2.sync_start().await.unwrap();
    b2.sync_start().await.unwrap();
    same_data(&[&a, &b]).await;
    assert_eq!(b2.small_task_list().await.unwrap().items.len(), all);
}

async fn note_texts(n: &Node) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for item in n.svc.note_list().await.unwrap() {
        let note = n.svc.note_get(&item.id).await.unwrap();
        out.push((note.title, note.body));
    }
    out.sort();
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn notes_sync_and_separate_edits_are_both_kept() {
    let (a, b) = (node("Laptop").await, node("Điện thoại").await);
    let first = a.svc.note_create("Mua sắm", "- [ ] sữa").await.unwrap();
    pair(&a, &b).await;
    same_data(&[&a, &b]).await;

    let seen_on_b = b.svc.note_get(&first.id).await.unwrap();
    assert_eq!(seen_on_b, a.svc.note_get(&first.id).await.unwrap());
    let ticked = b.svc.note_save(&first.id, "Mua sắm", "- [x] sữa", &seen_on_b.version).await.unwrap();
    assert!(!ticked.kept_other_copy);
    same_data(&[&a, &b]).await;
    assert_eq!(note_texts(&a).await, [("Mua sắm".to_string(), "- [x] sữa".to_string())]);

    a.svc.sync_stop();
    b.svc.sync_stop();
    let version = ticked.note.version;
    a.svc.note_save(&first.id, "Mua sắm", "từ laptop", &version).await.unwrap();
    b.clock.advance_ms(1000);
    b.svc.note_save(&first.id, "Mua sắm", "từ điện thoại", &version).await.unwrap();
    exchange(&a, &b).await;
    let both = [
        ("Mua sắm".to_string(), "từ điện thoại".to_string()),
        ("Mua sắm (bản khác)".to_string(), "từ laptop".to_string()),
    ];
    assert_eq!(note_texts(&a).await, both);
    assert_eq!(note_texts(&b).await, both);

    let now = a.svc.note_get(&first.id).await.unwrap();
    a.svc.note_delete(&first.id).await.unwrap();
    b.svc.note_save(&first.id, "Mua sắm", "sửa sau khi máy kia xóa", &now.version).await.unwrap();
    exchange(&a, &b).await;
    assert_eq!(a.svc.note_get(&first.id).await.unwrap().body, "sửa sau khi máy kia xóa");
    let last = b.svc.note_get(&first.id).await.unwrap();
    assert!(b.svc.note_save(&first.id, "Mua sắm", "tiếp", &last.version).await.is_ok());
    b.svc.note_delete(&first.id).await.unwrap();
    exchange(&a, &b).await;
    assert_eq!(a.svc.note_get(&first.id).await.unwrap_err().code, ErrorCode::NotFound);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_colour_travels_and_never_competes_with_the_text() {
    let (a, b) = (node("Laptop").await, node("Điện thoại").await);
    let first = a.svc.note_create("Mua sắm", "sữa").await.unwrap();
    a.clock.advance_ms(1000);
    a.svc.note_create("Sau", "x").await.unwrap();
    pair(&a, &b).await;
    a.clock.advance_ms(1000);
    let colored = a.svc.note_set_color(&first.id, Some("yellow")).await.unwrap();
    assert_eq!((&colored.version, colored.updated_at), (&first.version, first.updated_at));
    same_data(&[&a, &b]).await;
    let listed: Vec<_> = b.svc.note_list().await.unwrap().into_iter().map(|n| (n.title, n.color)).collect();
    assert_eq!(listed, [("Sau".to_string(), None), ("Mua sắm".to_string(), Some("yellow".to_string()))]);
    assert_eq!(b.svc.note_get(&first.id).await.unwrap(), colored);

    let before = dump(&a).await;
    a.svc.note_set_color(&first.id, Some("yellow")).await.unwrap();
    assert_eq!(dump(&a).await, before, "the same colour again changes nothing");
    let bad = a.svc.note_set_color(&first.id, Some("aurora")).await.unwrap_err();
    assert_eq!(bad.details.reason, "note_color_unknown");

    a.svc.sync_stop();
    b.svc.sync_stop();
    b.svc.note_save(&first.id, "Mua sắm", "sữa, trứng", &first.version).await.unwrap();
    b.clock.advance_ms(5000);
    a.clock.advance_ms(9000);
    a.svc.note_set_color(&first.id, Some("night")).await.unwrap();
    exchange(&a, &b).await;
    for n in [&a, &b] {
        let note = n.svc.note_get(&first.id).await.unwrap();
        assert_eq!((note.body.as_str(), note.color.as_deref()), ("sữa, trứng", Some("night")));
        assert_eq!(n.svc.note_list().await.unwrap().len(), 2, "no second copy");
    }

    a.svc.note_set_color(&first.id, None).await.unwrap();
    exchange(&a, &b).await;
    assert_eq!(b.svc.note_get(&first.id).await.unwrap().color, None);

    b.svc.note_delete(&first.id).await.unwrap();
    a.clock.advance_ms(9000);
    a.svc.note_set_color(&first.id, Some("pink")).await.unwrap();
    exchange(&a, &b).await;
    assert_eq!(a.svc.note_get(&first.id).await.unwrap_err().code, ErrorCode::NotFound);
    assert_eq!(a.svc.note_set_color(&first.id, None).await.unwrap_err().code, ErrorCode::NotFound);
}

async fn take(n: &Node, rows: &[TableRow]) {
    let mut tx = n.svc.pool.begin().await.unwrap();
    merge_rows(&mut tx, rows, &n.svc.plat).await.unwrap();
    tx.commit().await.unwrap();
}

/// 0.6.0 keeps every stamp it is sent but not the colour, and dates the note by the newest stamp.
#[tokio::test]
async fn an_app_without_colours_neither_clears_them_nor_passes_on_a_wrong_one() {
    let (a, b) = (node("Laptop").await, node("Máy bàn").await);
    let note = a.svc.note_create("Mua sắm", "sữa").await.unwrap();
    a.clock.advance_ms(1000);
    a.svc.note_set_color(&note.id, Some("green")).await.unwrap();
    let mut old = dump(&a).await;
    old.retain(|r| r.table == "note");
    old[0].row.remove("color").unwrap();
    let late = old[0].row["updated_at"].as_i64().unwrap() + 1000;
    old[0].row.insert("updated_at".into(), late.into());

    take(&a, &old).await;
    assert_eq!(a.svc.note_get(&note.id).await.unwrap().color.as_deref(), Some("green"));

    take(&b, &old).await;
    let through_old = b.svc.note_get(&note.id).await.unwrap();
    assert_eq!((through_old.color, through_old.updated_at), (None, note.updated_at));
    exchange(&a, &b).await;
    assert_eq!(b.svc.note_get(&note.id).await.unwrap().color.as_deref(), Some("green"));
}

#[tokio::test]
async fn a_colour_only_a_newer_app_knows_is_kept() {
    let (a, b) = (node("Laptop").await, node("Máy bàn").await);
    let note = a.svc.note_create("Mua sắm", "sữa").await.unwrap();
    a.svc.note_set_color(&note.id, Some("green")).await.unwrap();
    let mut newer = dump(&a).await;
    newer.retain(|r| r.table == "note");
    newer[0].row.insert("color".into(), "aurora".into());
    take(&b, &newer).await;
    let got = b.svc.note_get(&note.id).await.unwrap();
    assert_eq!(got.color.as_deref(), Some("aurora"));
    b.svc.note_save(&note.id, "Mua sắm", "trứng", &got.version).await.unwrap();
    let sent = dump(&b).await;
    assert_eq!(sent.iter().find(|r| r.table == "note").unwrap().row["color"], "aurora");
}

#[tokio::test]
async fn a_save_based_on_an_old_version_keeps_the_newer_text_too() {
    let a = node("Laptop").await;
    let note = a.svc.note_create("  Ý tưởng\n", "một").await.unwrap();
    assert_eq!(note.title, "Ý tưởng");
    let newer = a.svc.note_save(&note.id, "Ý tưởng", "hai", &note.version).await.unwrap();
    let unchanged = a.svc.note_save(&note.id, "Ý tưởng", "hai", &note.version).await.unwrap();
    assert_eq!(unchanged, newer);
    let late = a.svc.note_save(&note.id, "Ý tưởng", "ba", &note.version).await.unwrap();
    assert!(late.kept_other_copy);
    assert_eq!(
        note_texts(&a).await,
        [("Ý tưởng".to_string(), "ba".to_string()), ("Ý tưởng (bản khác)".to_string(), "hai".to_string())]
    );
    let long = "a".repeat(201);
    assert_eq!(a.svc.note_create(&long, "").await.unwrap_err().code, ErrorCode::Validation);
}

const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
const GIF: &str = "R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";

fn image_id(name: &str) -> &str {
    name.split('.').next().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn images_reach_the_other_device_and_come_back_with_a_moved_link() {
    let (a, b) = (node("Laptop").await, node("Điện thoại").await);
    let png = a.svc.note_image_add(PNG).await.unwrap();
    assert!(png.ends_with(".png"));
    assert_eq!(a.svc.note_image_add(PNG).await.unwrap(), png);
    let body = format!("mẫu\n![](images/{png})");
    let first = a.svc.note_create("Ảnh", &body).await.unwrap();
    pair(&a, &b).await;
    same_data(&[&a, &b]).await;
    let there = b.svc.note_image_get(image_id(&png)).await.unwrap();
    assert_eq!((there.mime.as_str(), there.data.as_str()), ("image/png", PNG));

    let gif = b.svc.note_image_add(GIF).await.unwrap();
    let seen = b.svc.note_get(&first.id).await.unwrap();
    b.svc.note_save(&first.id, "Ảnh", &format!("{body}\n![](images/{gif})"), &seen.version).await.unwrap();
    same_data(&[&a, &b]).await;
    assert_eq!(a.svc.note_image_get(image_id(&gif)).await.unwrap().data, GIF);

    sqlx::query("DELETE FROM note_image").execute(&a.svc.pool).await.unwrap();
    assert_eq!(a.svc.note_image_get(image_id(&gif)).await.unwrap_err().code, ErrorCode::NotFound);
    b.svc.note_create("Bản mới", &format!("![](images/{gif})")).await.unwrap();
    until("the image is sent again", async || a.svc.note_image_get(image_id(&gif)).await.is_ok()).await;
}

#[tokio::test]
async fn only_real_images_are_taken_and_unused_ones_leave_after_a_month() {
    const DAY: i64 = 24 * 60 * 60 * 1000;
    let a = node("Laptop").await;
    for bad in ["", "!!!", "eGluIGNow6Bv", &"A".repeat(4 * 1024 * 1024)] {
        assert_eq!(a.svc.note_image_add(bad).await.unwrap_err().code, ErrorCode::Validation);
    }
    let (png, gif) = (a.svc.note_image_add(PNG).await.unwrap(), a.svc.note_image_add(GIF).await.unwrap());
    let note = a.svc.note_create("Ảnh", &format!("![](images/{png})\n![](images/{gif})")).await.unwrap();
    let kept = a.svc.note_save(&note.id, "Ảnh", &format!("![](images/{png})"), &note.version).await.unwrap();

    let mut forged = dump(&a).await;
    forged.retain(|r| r.table == "note_image");
    forged[0].row.insert("id".into(), "0".repeat(32).into());
    let b = node("Máy lạ").await;
    let mut tx = b.svc.pool.begin().await.unwrap();
    assert_eq!(merge_rows(&mut tx, &forged, &b.svc.plat).await.unwrap_err().code, ErrorCode::Validation);
    drop(tx);

    for days in [2, 29] {
        a.clock.advance_ms(days * DAY);
        a.svc.run_scheduler().await.unwrap();
        assert!(a.svc.note_image_get(image_id(&gif)).await.is_ok());
    }
    a.clock.advance_ms(2 * DAY);
    a.svc.run_scheduler().await.unwrap();
    assert_eq!(a.svc.note_image_get(image_id(&gif)).await.unwrap_err().code, ErrorCode::NotFound);
    a.svc.note_image_get(image_id(&png)).await.unwrap();
    assert_eq!(kept.note.body, format!("![](images/{png})"));
}
