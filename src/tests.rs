//! Tests never start the models. Historical data is read only on explicit opt-in.
use crate::{
    bridge, catalog, files,
    model::*,
    process, queue,
    runner::{self, Control},
};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, sync::atomic::Ordering, time::Duration};
use uuid::Uuid;

fn test_job(writing: bool, rounds: u32) -> Job {
    let mut j = Job {
        brief: "示例课题".into(),
        writing,
        rounds,
        demo: true,
        ..Default::default()
    };
    j.init().unwrap();
    j
}
fn fill(j: &mut Job, n: usize, a: &str, b: &str) {
    for (i, s) in [(0, a), (1, b)] {
        if !j.steps[n].solo() || i == j.editor {
            runner::accept(j, n, i, s, "").unwrap()
        }
    }
}
fn guid() -> String {
    Uuid::new_v4().to_string()
}
#[test]
fn workflow_sizes() {
    for w in [true, false] {
        for r in 1..=10 {
            let j = test_job(w, r);
            assert_eq!(j.steps.len(), 2 * r as usize + 3);
            assert_eq!(
                j.steps
                    .iter()
                    .map(|s| if s.solo() { 1 } else { 2 })
                    .sum::<u32>(),
                4 * r + 5
            );
            assert!(j.steps[1].label.contains(if w { "互审" } else { "质询" }));
        }
    }
}
#[test]
fn limits_and_paths() {
    let mut j = test_job(false, 1);
    assert!(j.dir().is_ok());
    assert!(folder("../bad").is_err());
    for r in [0, 11] {
        j.rounds = r;
        assert!(j.init().is_err())
    }
    j.rounds = 1;
    j.brief = "😀".repeat(30001);
    assert!(j.init().is_err());
    j.brief = "x".into();
    j.pins[1] = "../bad".into();
    assert!(j.init().is_err());
    j.pins[1].clear();
    j.sources.push(Source {
        name: "x".into(),
        content: "文".repeat(160001),
        ..Default::default()
    });
    assert!(j.init().is_err());
}
#[test]
fn peer_review_uses_both_drafts_and_reviews() {
    let mut j = test_job(true, 2);
    fill(&mut j, 0, "draft-a", "draft-b");
    fill(&mut j, 1, "review-a", "review-b");
    for i in 0..2 {
        let s = j.prompt(2, i).unwrap();
        for fragment in ["draft-a", "draft-b", "review-a", "review-b"] {
            assert!(s.contains(fragment))
        }
    }
    fill(&mut j, 2, "revised-a", "revised-b");
    let s = j.prompt(3, 1).unwrap();
    assert!(s.contains("revised-a") && s.contains("revised-b") && !s.contains("draft-a"));
}
#[test]
fn editor_and_independent_votes() {
    let mut j = test_job(true, 1);
    j.editor = 1;
    for n in 0..3 {
        fill(&mut j, n, "甲", "乙")
    }
    let w = runner::work(&j, 3).unwrap();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, 1);
    fill(&mut j, 3, "", "合并全文");
    for i in 0..2 {
        assert!(j.prompt(4, i).unwrap().contains("合并全文"))
    }
    assert!(runner::accept(&mut j, 4, 0, "[同意]", "").is_err());
    fill(&mut j, 4, "[同意]\n甲", "[同意]\n乙");
    assert!(j.advance().unwrap().is_none());
    assert_eq!(j.status, "approved");
    assert_eq!(j.final_text(), "合并全文");
}
#[test]
fn objections_are_never_approved_implicitly() {
    for w in [true, false] {
        let mut j = test_job(w, 1);
        for n in 0..4 {
            fill(&mut j, n, "甲", "乙")
        }
        fill(&mut j, 4, "[保留]\n需要来源", "[同意]\n可行");
        assert_eq!(j.advance().unwrap(), Some(5));
        assert!(j.prompt(5, 0).unwrap().contains("需要来源"));
        fill(&mut j, 5, "复核稿", "");
        fill(&mut j, 6, "[保留]\n待核", "[同意]\n可行");
        assert_eq!(j.advance().unwrap(), None);
        assert_eq!(j.status, "disputed");
        j.persist().unwrap();
        let p = j.dir().unwrap();
        assert!(
            p.join(if w {
                "待复核_合并稿.md"
            } else {
                "待复核_结论.md"
            })
            .is_file()
        );
        assert_eq!(Job::read(&j.id).unwrap().final_text(), "复核稿");
        fs::remove_dir_all(p).unwrap();
    }
}
#[test]
fn demo_pause_resume_and_keep_reply() {
    let mut j = test_job(false, 1);
    let c = Control::default();
    runner::accept(&mut j, 0, 0, "已保存", "").unwrap();
    c.pause.store(true, Ordering::Release);
    runner::run(&mut j, &c, |_| Ok(())).unwrap();
    assert_eq!(j.status, "paused");
    assert_eq!(j.current(), Some(0));
    c.pause.store(false, Ordering::Release);
    runner::run(&mut j, &c, |_| Ok(())).unwrap();
    assert_eq!(j.status, "approved");
    assert_eq!(j.steps[0].text(0), "已保存");
}
#[test]
fn writing_demo_complete() {
    let mut j = test_job(true, 1);
    j.editor = 1;
    runner::run(&mut j, &Control::default(), |_| Ok(())).unwrap();
    assert_eq!(j.status, "approved");
    assert!(j.final_text().starts_with('#'));
    assert_eq!(j.steps.len(), 5);
}
#[test]
fn interrupted_before_start() {
    let mut j = test_job(false, 1);
    let c = Control::default();
    c.cancel.store(true, Ordering::Release);
    runner::run(&mut j, &c, |_| Ok(())).unwrap();
    assert_eq!(j.status, "paused");
    assert!(!j.steps[0].has(0));
}
#[test]
fn pin_binds_once() {
    let mut j = test_job(false, 1);
    j.demo = false;
    j.routes = ["cli".into(), "app".into()];
    let id = guid();
    runner::accept(&mut j, 0, 0, "甲", &id).unwrap();
    assert_eq!(j.pins[0], id);
    assert!(runner::accept(&mut j, 0, 0, "乙", &guid()).is_err());
    assert_eq!(j.steps[0].text(0), "甲");
    assert!(runner::accept(&mut j, 0, 1, "乙", "").is_err());
}
#[test]
fn codex_only_cannot_send_to_both() {
    let mut j = test_job(false, 1);
    j.demo = false;
    j.pins[0] = guid();
    j.routes = ["cli".into(), "app".into()];
    j.codex_only = true;
    assert!(j.retryable());
    let w = runner::work(&j, 0).unwrap();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, 0);
    j.steps[0].answer[0] = Some("已有答复".into());
    assert!(!j.retryable());
    assert!(runner::work(&j, 0).unwrap().is_empty());
    j.codex_only = false;
    assert_eq!(runner::work(&j, 0).unwrap()[0].0, 1);
}
#[test]
fn queue_conflict_only_before_turn() {
    let id = guid();
    let msg = format!("thread/resume: {id} already has an active writer");
    assert!(process::conflict(&id, &msg, ""));
    assert!(!process::conflict(&guid(), &msg, ""));
    assert!(!process::conflict(&id, &msg, "turn.started"));
}
#[test]
fn unresolved_queue_survives_restart() {
    let mut s = Step::new("draft", 0, "x");
    s.queue_client = guid();
    for p in [
        "submitting",
        "queued",
        "pending",
        "compacting",
        "confirming",
        "working",
    ] {
        s.queue_phase = p.into();
        let read: Step = serde_json::from_value(json!(s)).unwrap();
        assert!(read.pending());
        assert_eq!(read.queue_client, s.queue_client)
    }
    for p in ["completed", "withdrawn", "failed"] {
        s.queue_phase = p.into();
        assert!(!s.pending())
    }
}
#[test]
fn compaction_has_bounded_separate_time() {
    let mut c = queue::AdmissionClock::default();
    let sec = Duration::from_secs;
    for (at, phase, expired) in [
        (0, "pending", false),
        (30, "compacting", false),
        (75, "compacting", false),
        (110, "queued", false),
        (120, "queued", true),
    ] {
        assert_eq!(c.expired(sec(at), sec(60), phase), expired)
    }
    let mut c = queue::AdmissionClock::default();
    assert!(c.expired(sec(60), sec(60), "confirming"));
}
#[test]
fn ag_stream_accepts_result_only() {
    assert!(process::parse_ag(r#"{"event":"delta"}"#).is_err());
    let id = guid();
    let msg = json!({"event":"result","result":{"status":"SUCCESS","response":"公开答复","conversation_id":id}});
    assert_eq!(
        process::parse_ag(&msg.to_string()).unwrap(),
        ("公开答复".into(), id)
    );
}
#[test]
fn two_independent_models() {
    let o = Options {
        model_c: "alpha".into(),
        effort_c: "high".into(),
        model_a: "beta-medium".into(),
        effort_a: "medium".into(),
        ..Default::default()
    };
    o.check().unwrap();
    assert_eq!(
        process::model_args(&o, 0),
        ["--model", "alpha", "-c", "model_reasoning_effort=high"]
    );
    assert_eq!(
        process::model_args(&o, 1),
        ["--model", "beta-medium", "--effort", "medium"]
    );
    let models = catalog::parse_ag("beta-medium\tBeta (Medium)\nbeta-high\tBeta (High)");
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].levels["high"], "beta-high");
}
#[test]
fn invalid_settings() {
    let mut o = Options::default();
    o.effort_c = "unknown".into();
    assert!(o.check().is_err());
    o.effort_c.clear();
    o.model_c = "--option".into();
    assert!(o.check().is_err());
}
#[test]
fn metadata_root_boundary() {
    let roots = [vec![r"C:\project".into(), "示例".into()]];
    assert_eq!(catalog::project("C:/project/sub", &roots), "示例");
    assert_eq!(catalog::project("C:/project-other/sub", &roots), "sub");
}
#[test]
fn preserve_future_fields() {
    let mut v = json!(test_job(true, 1));
    v["other"] = json!({"field":true});
    v["steps"][1]["future"] = json!(14);
    let j: Job = serde_json::from_value(v.clone()).unwrap();
    assert!(v == json!(j));
}
#[test]
fn docx_and_markdown() {
    let path = std::env::temp_dir().join(uid());
    fs::create_dir(&path).unwrap();
    for ext in ["md", "txt", "docx"] {
        let p = path.join(format!("试验.{ext}"));
        files::export(&p, "# 标题\n甲 & 乙 < 比较 >").unwrap();
        let s = files::import(&p).unwrap();
        assert!(s.content.contains("甲 & 乙 < 比较 >") && s.content.contains("标题"));
    }
    let p = path.join("gb.txt");
    write(&p, encoding_rs::GBK.encode("例子").0).unwrap();
    assert_eq!(files::import(&p).unwrap().content, "例子");
    fs::remove_dir_all(path).unwrap();
}
#[test]
fn secrets_redacted_in_failures() {
    let s = process::short("错误\nAuthorization: secret-placeholder\n恢复");
    assert!(s.contains("已隐藏") && !s.contains("placeholder") && s.contains("恢复"));
}
#[test]
fn sidecar_handshake_on_test_executable() {
    std::thread::spawn(|| {
        if let Err(e) = bridge::listen() {
            eprintln!("{e}")
        }
    });
    std::thread::sleep(Duration::from_millis(130));
    for _ in 0..3 {
        assert_eq!(bridge::exchange("PING", 750).unwrap(), "OK")
    }
}

#[test]
#[ignore = "Requires a read-only legacy fixture root; prints counts only"]
fn legacy_round_trip() {
    let root = PathBuf::from(std::env::var_os("CONCORD_COMPAT_ROOT").unwrap());
    let mut tasks = 0;
    let mut steps = 0;
    for p in catalog::children(&root.join("任务记录")) {
        let path = p.join("task.json");
        if !path.is_file() {
            continue;
        }
        let before = load::<Value>(&path).unwrap();
        let j = serde_json::from_value::<Job>(before.clone()).expect("old task schema");
        let mut expected = before;
        // Older versions predate named pairs, queue receipts and per-seat efforts.
        for (name, default) in [
            ("groupName", json!("")),
            ("captions", json!(["", ""])),
            ("codexOnly", json!(false)),
        ] {
            expected
                .as_object_mut()
                .unwrap()
                .entry(name)
                .or_insert(default);
        }
        for key in ["effortC", "effortA"] {
            expected["options"]
                .as_object_mut()
                .unwrap()
                .entry(key)
                .or_insert(json!(""));
        }
        for step in expected["steps"].as_array_mut().unwrap() {
            for k in ["queueClient", "queueReceipt", "queueTurn", "queuePhase"] {
                step.as_object_mut().unwrap().entry(k).or_insert(json!(""));
            }
        }
        assert!(json!(j) == expected, "legacy fields differ");
        j.options.check().unwrap();
        assert!(folder(&j.id).is_ok());
        let index = load::<Value>(&p.join("index.json")).unwrap();
        assert!(index["id"] == j.id);
        tasks += 1;
        steps += j.steps.len();
    }
    assert!(tasks > 0);
    for (name, kind) in [("会话组合", 0), ("连接设置", 1), ("模型目录", 2)] {
        let p = root.join(format!("{name}.json"));
        if !p.is_file() {
            continue;
        }
        let before = load::<Value>(&p).unwrap();
        let after = match kind {
            0 => json!(serde_json::from_value::<Vec<catalog::Group>>(before.clone()).unwrap()),
            1 => json!(serde_json::from_value::<Options>(before.clone()).unwrap()),
            _ => json!(serde_json::from_value::<Vec<catalog::Model>>(before.clone()).unwrap()),
        };
        assert!(before == after, "{name} schema");
    }
    println!("verified {tasks} tasks, {steps} steps");
}

#[test]
fn reader_preferences_and_bounds() {
    let v = crate::app::reading(
        &json!({"font":30,"split":1,"sidebar":850,"pageWidth":100.4,"collapsed":true}),
    );
    assert_eq!(v["font"], 24);
    assert_eq!(v["split"], 15.0);
    assert_eq!(v["sidebar"], 420);
    assert_eq!(v["pageWidth"], 100.0);
    assert_eq!(v["collapsed"], true);
}
#[test]
fn manual_file_handoff() {
    let mut j = test_job(false, 1);
    j.demo = false;
    j.routes = ["manual".into(), "manual".into()];
    let ctl = Control::default();
    let dir = j.dir().unwrap();
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| runner::run(&mut j, &ctl, |j| j.persist()));
        let started = std::time::Instant::now();
        let mut count = 0;
        while !worker.is_finished() {
            if started.elapsed().as_secs() > 9 {
                ctl.cancel.store(true, Ordering::Release);
                break;
            }
            for name in NAMES {
                let p = dir.join(name);
                let Ok(key) = fs::read_to_string(p.join("inbox.txt")) else {
                    continue;
                };
                if key.len() != 16 {
                    continue;
                }
                let dest = p.join(format!("out-{key}.md"));
                if dest.exists() {
                    continue;
                }
                let Ok(text) = fs::read_to_string(p.join(format!("in-{key}.md"))) else {
                    continue;
                };
                let reply = if text.contains("唯一待审文本") {
                    "[同意]\n通过"
                } else {
                    "示例"
                };
                if write(&dest, format!("\u{feff}{reply}\r\nEND-{key}\r\n")).is_ok() {
                    count += 1
                }
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        worker.join().unwrap().unwrap();
        assert_eq!(count, 9);
    });
    assert_eq!(j.status, "approved");
    for name in NAMES {
        assert_eq!(
            fs::read_to_string(dir.join(name).join("inbox.txt")).unwrap(),
            "STOP"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}
#[test]
#[ignore = "Requires a sample text PDF and a local pdftotext.exe"]
fn pdf_text() {
    let file = PathBuf::from(std::env::var_os("CONCORD_PDF").unwrap());
    assert!(!files::import(&file).unwrap().content.is_empty())
}

#[test]
fn queue_matches_only_final_and_exact_client() {
    use std::ffi::{CString, c_char, c_void};
    #[link(name = "winsqlite3", kind = "raw-dylib")]
    unsafe extern "C" {
        fn sqlite3_open(path: *const c_char, db: *mut *mut c_void) -> i32;
        fn sqlite3_exec(
            db: *mut c_void,
            sql: *const c_char,
            callback: *mut c_void,
            arg: *mut c_void,
            err: *mut *mut c_char,
        ) -> i32;
        fn sqlite3_close(db: *mut c_void) -> i32;
    }
    let p = std::env::temp_dir().join(uid());
    let name = CString::new(p.to_str().unwrap()).unwrap();
    let (id, client) = (guid(), guid());
    let sql=CString::new(format!(r#"
 create table thread_turns(thread_id,turn_id,status,first_user_item_id,final_agent_item_id,rollout_ordinal);
 create table thread_items(thread_id,turn_id,item_id,item_type,item_json);
 insert into thread_turns values ('{id}','one','completed','u','f',1),('{id}','two','completed','u','f',2);
 insert into thread_items values ('{id}','one','u','userMessage','{{"clientId":"{client}"}}'),
 ('{id}','one','f','agentMessage','{{"type":"agentMessage","phase":"final_answer","text":"RESULT"}}'),
 ('{id}','one','other','agentMessage','{{"type":"agentMessage","text":"ignore"}}'),
 ('{id}','two','u','userMessage','{{"clientId":"other","text":"{client}"}}');
 "#)).unwrap();
    let mut db = std::ptr::null_mut();
    unsafe {
        assert_eq!(sqlite3_open(name.as_ptr(), &mut db), 0);
        let rc = sqlite3_exec(
            db,
            sql.as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        sqlite3_close(db);
        assert_eq!(rc, 0);
    }
    let row = queue::lookup(&p, &id, &client).unwrap().unwrap();
    assert_eq!(row.turn, "one");
    assert_eq!(row.answer, "RESULT");
    assert!(queue::lookup(&p, &id, &guid()).unwrap().is_none());
    fs::remove_file(p).unwrap();
}

#[test]
fn save_reload_rename_and_delete_session_pair() {
    // Re-run just this test in an isolated folder with synthetic client catalogs.
    if std::env::var_os("CONCORD_CHILD_FIXTURE").is_none() {
        let dest = std::env::temp_dir().join(uid());
        fs::create_dir(&dest).unwrap();
        let exe = dest.join("pair-test.exe");
        fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        if home().join("WebView2Loader.dll").is_file() {
            fs::copy(
                home().join("WebView2Loader.dll"),
                dest.join("WebView2Loader.dll"),
            )
            .unwrap();
        }
        let status = std::process::Command::new(exe)
            .env("CONCORD_CHILD_FIXTURE", "1")
            .env("USERPROFILE", &dest)
            .env("CODEX_HOME", dest.join(".codex"))
            .current_dir(&dest)
            .args([
                "--exact",
                "tests::save_reload_rename_and_delete_session_pair",
            ])
            .status()
            .unwrap();
        fs::remove_dir_all(dest).unwrap();
        assert!(status.success());
        return;
    }
    assert_eq!(home().file_name(), catalog::profile().file_name());
    assert!(home().join("pair-test.exe").is_file());
    assert!(!home().join("会话组合.json").exists());
    let pins = [guid(), guid()];
    write(
        &catalog::codex().join(format!("sessions/rollout-example-{}.jsonl", pins[0])),
        "",
    )
    .unwrap();
    write(
        &catalog::ag(true).join(format!("conversations/{}.db", pins[1])),
        "",
    )
    .unwrap();
    save(
        &catalog::codex().join("session_index.jsonl"),
        &json!({"id":pins[0],"thread_name":"测试标题"}),
    )
    .unwrap();
    let data = json!({"id":"","name":"演示组","pins":pins,"routes":["cli","app"],"settings":{"modelC":"alpha","effortC":"high","modelA":"beta-medium","effortA":"medium"}});
    let r = catalog::change("save", &data).unwrap();
    let id = &r["item"]["id"];
    assert!(
        r["all"][0]["captions"][0]
            .as_str()
            .unwrap()
            .contains("测试标题")
    );
    let pair = catalog::groups().unwrap().remove(0);
    assert_eq!(pair.pins, pins);
    assert_eq!(pair.settings.effort_a, "medium");
    assert_eq!(pair.settings.effort_c, "high");
    assert!(catalog::change("save", &data).is_err());
    let x = catalog::change("rename", &json!({"name":"新名称","id":id})).unwrap();
    assert_eq!(x["item"]["name"], "新名称");
    catalog::change("delete", &json!({"id":id})).unwrap();
    assert!(catalog::groups().unwrap().is_empty());
}
