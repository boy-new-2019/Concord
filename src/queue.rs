//! Codex desktop owns its thread writer. Correlate the exact user message and
//! its final answer, even when the app is restarted during context compaction.
use crate::{
    catalog::{codex, db, query},
    model::*,
    process,
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, Stdio},
    sync::{atomic::AtomicBool, mpsc},
    thread,
    time::{Duration, Instant},
};
pub fn locked(id: &str) -> Result<bool> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{LockFile, UnlockFile};
    ensure!(valid(id), "会话 ID 无效");
    let p = codex()
        .join("thread-writer-locks")
        .join(format!("{id}.lock"));
    let f = match fs::File::open(p) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) if e.raw_os_error() == Some(32) => return Ok(true),
        Err(e) => return Err(e.into()),
    };
    unsafe {
        if LockFile(f.as_raw_handle(), 0, 0, 1, 0) != 0 {
            UnlockFile(f.as_raw_handle(), 0, 0, 1, 0);
            return Ok(false);
        }
    }
    let err = std::io::Error::last_os_error();
    if matches!(err.raw_os_error(), Some(32 | 33)) {
        Ok(true)
    } else {
        Err(err.into())
    }
}
fn check(id: &str, o: &Options) -> Result<()> {
    let state = query(
        &db("state")?,
        "select model,reasoning_effort,history_mode from threads where archived=0 and id=?",
        &[id],
    )?;
    let row = state.first().context("找不到活动会话")?;
    ensure!(
        row[2] == "paginated",
        "当前版本不能精确核对会话，请让桌面端释放会话后继续"
    );
    ensure!(
        (o.model_c.is_empty() || row[0] == o.model_c)
            && (o.effort_c.is_empty() || row[1] == o.effort_c),
        "桌面原会话模型与强度为 {} / {}，与任务指定值不符，未发送",
        row[0],
        row[1]
    );
    let last = query(
        &db("thread_history")?,
        "select status from thread_turns where thread_id=? order by rollout_ordinal desc limit 1",
        &[id],
    )?;
    ensure!(
        last.first().is_none_or(|r| matches!(
            r[0].as_str(),
            "completed" | "failed" | "interrupted" | "cancelled" | "canceled" | "empty"
        )),
        "Codex 还有一轮未结束，本步未下发"
    );
    ensure!(
        query(
            &db("queue")?,
            "select 1 from queued_items where thread_id=? limit 1",
            &[id]
        )?
        .is_empty(),
        "原会话还有排队消息，本步未下发"
    );
    Ok(())
}
pub struct Match {
    pub turn: String,
    pub status: String,
    pub answer: String,
}
pub fn lookup(history: &Path, id: &str, client: &str) -> Result<Option<Match>> {
    ensure!(valid(id) && valid(client), "原消息编号无效");
    let rows=query(history,"select t.turn_id,t.status,u.item_json,coalesce(f.item_json,'') from thread_turns t
 join thread_items u on u.thread_id=t.thread_id and u.turn_id=t.turn_id and u.item_id=t.first_user_item_id and u.item_type='userMessage'
 left join thread_items f on t.status='completed' and f.thread_id=t.thread_id and f.turn_id=t.turn_id and f.item_id=t.final_agent_item_id and f.item_type='agentMessage'
 where t.thread_id=? and instr(substr(u.item_json,1,512),?)>0 order by t.rollout_ordinal desc limit 3",&[id,client])?;
    let mut matched = None;
    for r in rows {
        let user: Value = serde_json::from_str(&r[2])?;
        if field(&user, "clientId") != client {
            continue;
        }
        ensure!(matched.is_none(), "同一消息匹配多个轮次，停止自动取回");
        let mut answer = String::new();
        if !r[3].is_empty() {
            let v: Value = serde_json::from_str(&r[3])?;
            if v["type"] == "agentMessage" && matches!(field(&v, "phase"), "" | "final_answer") {
                answer = field(&v, "text").into()
            }
        }
        matched = Some(Match {
            turn: r[0].clone(),
            status: r[1].clone(),
            answer,
        });
    }
    Ok(matched)
}
fn phase(history: &Path, id: &str, s: &Step) -> Result<&'static str> {
    if !query(history,"select 1 from thread_turns t join thread_items i on i.thread_id=t.thread_id and i.turn_id=t.turn_id
 where t.thread_id=? and t.status='inProgress' and i.item_type='contextCompaction' and i.completed_at_ms is null limit 1",&[id])?.is_empty(){return Ok("compacting")}
    if valid(&s.queue_receipt)
        && !query(
            &db("queue")?,
            "select 1 from queued_items where thread_id=? and id=?",
            &[id, &s.queue_receipt],
        )?
        .is_empty()
    {
        return Ok("queued");
    }
    Ok("confirming")
}
struct Rpc {
    child: Child,
    send: mpsc::Sender<(String, mpsc::Sender<bool>)>,
    lines: mpsc::Receiver<String>,
    seq: usize,
    rejected: bool,
}
impl Drop for Rpc {
    fn drop(&mut self) {
        // Let the writer close stdin so the server can flush its queue before exit.
        drop(std::mem::replace(&mut self.send, mpsc::channel().0));
        for _ in 0..20 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(50))
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Rpc {
    fn new(o: &Options) -> Result<Self> {
        let mut child = process::command(&process::exe(o, 0)?, &home())
            .args(["app-server", "--stdio"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let (tx, lines) = mpsc::channel();
        let out = child.stdout.take().unwrap();
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let (send, rx) = mpsc::channel::<(String, mpsc::Sender<bool>)>();
        let mut input = child.stdin.take().unwrap();
        thread::spawn(move || {
            for (msg, ack) in rx {
                let ok = writeln!(input, "{msg}").and_then(|_| input.flush()).is_ok();
                let _ = ack.send(ok);
                if !ok {
                    break;
                }
            }
        });
        let mut rpc = Self {
            child,
            send,
            lines,
            seq: 0,
            rejected: false,
        };
        rpc.call("initialize",json!({"clientInfo":{"name":"concord_local","title":"合议","version":env!("CARGO_PKG_VERSION")},"capabilities":{"experimentalApi":true}}))?;
        rpc.write(json!({"method":"initialized","params":{}}))?;
        Ok(rpc)
    }
    fn write(&self, v: Value) -> Result<()> {
        let (ack, rx) = mpsc::channel();
        self.send
            .send((v.to_string(), ack))
            .map_err(|_| anyhow::anyhow!("队列连接断开"))?;
        ensure!(
            rx.recv_timeout(Duration::from_secs(12)).unwrap_or(false),
            "队列写入超时或断开"
        );
        Ok(())
    }
    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.seq += 1;
        let key = self.seq.to_string();
        self.rejected = false;
        self.write(json!({"id":key,"method":method,"params":params}))?;
        let until = Instant::now() + Duration::from_secs(18);
        loop {
            let left = until.saturating_duration_since(Instant::now());
            ensure!(!left.is_zero(), "队列接口超时");
            let v: Value = serde_json::from_str(
                &self
                    .lines
                    .recv_timeout(left)
                    .context("队列连接断开或响应超时")?,
            )?;
            if v["id"] != key || v.get("method").is_some() {
                continue;
            }
            if let Some(err) = v.get("error") {
                self.rejected = true;
                bail!(
                    "Codex 队列拒绝请求。{}",
                    process::short(field(err, "message"))
                )
            }
            return Ok(v["result"].clone());
        }
    }
}

// With no Windows sandbox configured, exec can silently downgrade
// workspace-write to read-only. Don't change the user's sandbox settings.
pub fn check_write_support(j: &Job) -> Result<()> {
    let Some(p) = j.workspace() else {
        return Ok(());
    };
    let mut rpc = Rpc::new(&j.options)?;
    let config = rpc
        .call("config/read", json!({"cwd":p.root,"includeLayers":false}))
        .context("无法核对 Codex 的 Windows 沙箱设置，未开始派工")?;
    ensure!(
        matches!(
            config["config"]["windows"]["sandbox"].as_str(),
            Some("elevated" | "unelevated")
        ),
        "Codex 未启用 Windows 沙箱，项目写入可能退回只读。请在 Codex 中核对沙箱设置，或新建只读任务。"
    );
    Ok(())
}

// Create only the empty project thread through App Server. Once the server
// releases the writer, exec resume keeps the original source, project and ID.
// Never fall back to a fresh exec thread on a desktop initialization error.
pub fn prepare_project(j: &mut Job, publish: &impl Fn(&mut Job) -> Result<()>) -> Result<()> {
    if j.demo || !crate::projects::desktop(j, 0) || !j.pins[0].is_empty() {
        return Ok(());
    }
    let p = crate::projects::resolve(0, j.projects[0].as_ref().unwrap())?;
    let mut rpc = Rpc::new(&j.options)?;
    let mut params = json!({"cwd":p.root,"projectId":p.id,"ephemeral":false,
        "approvalPolicy":"never","sandbox":j.sandbox(),"historyMode":"paginated","threadSource":"user"});
    if !j.options.model_c.is_empty() {
        params["model"] = json!(j.options.model_c);
    }
    if !j.options.effort_c.is_empty() {
        params["config"] = json!({"model_reasoning_effort":j.options.effort_c});
    }
    let started = rpc
        .call("thread/start", params)
        .context("无法创建 Codex 桌面会话，未改用 CLI 新建")?;
    let t = &started["thread"];
    let id = field(t, "id");
    ensure!(
        valid(id)
            && t["source"] == "vscode"
            && t["projectId"] == p.id
            && t["ephemeral"] == false
            && t["threadSource"] == "user"
            && t["historyMode"] == "paginated",
        "Codex 未确认创建可续接的项目桌面会话，未下发任务"
    );
    let title = format!(
        "合议 {} · {} · {}",
        j.created
            .replace(':', "")
            .chars()
            .take(15)
            .collect::<String>(),
        if j.command.is_some() {
            "指挥执行"
        } else if j.writing {
            "协同写作"
        } else {
            "双向研讨"
        },
        j.id.rsplit('-').next().unwrap_or_default()
    );
    rpc.call("thread/name/set", json!({"threadId":id,"name":title}))
        .context("无法保存 Codex 桌面会话标题，未下发任务")?;
    drop(rpc);
    ensure!(
        crate::projects::verify_codex(&p, id)? == title && crate::catalog::exists(id, 0, "cli"),
        "Codex 桌面会话未完成保存，未下发任务"
    );
    j.pins[0] = id.to_owned();
    j.captions[0] = format!("{} / {}", p.name, title);
    // Durable checkpoint before sending anything to either client.
    publish(j)
}

fn withdraw(s: &Step, id: &str, o: &Options) -> Result<bool> {
    let mut rpc = Rpc::new(o)?;
    let v = rpc.call("thread/queue/list", json!({"threadId":id,"limit":20}))?;
    for item in v["data"].as_array().context("队列格式错误")? {
        let key = field(item, "id");
        if key.is_empty()
            || item["clientUserMessageId"] != s.queue_client
            || (!s.queue_receipt.is_empty() && s.queue_receipt != key)
        {
            continue;
        }
        rpc.call(
            "thread/queue/delete",
            json!({"threadId":id,"queuedSubmissionId":key}),
        )?;
        return Ok(true);
    }
    Ok(false)
}
#[derive(Default)]
pub struct AdmissionClock {
    last: Duration,
    credit: Duration,
    compacting: bool,
}
impl AdmissionClock {
    pub fn expired(&mut self, now: Duration, limit: Duration, phase: &str) -> bool {
        if self.compacting {
            self.credit = (self.credit + now.saturating_sub(self.last)).min(limit)
        }
        self.last = now;
        self.compacting = phase == "compacting";
        now >= limit + self.credit
    }
}
fn failed(m: &Match) -> bool {
    matches!(
        m.status.as_str(),
        "failed" | "interrupted" | "cancelled" | "canceled"
    )
}
pub fn admit(
    j: &Job,
    n: usize,
    prompt: &str,
    stop: &AtomicBool,
    mut publish: impl FnMut(&Step) -> Result<()>,
) -> Result<Step> {
    let id = &j.pins[0];
    let mut s = j.steps[n].clone();
    let o = &j.options;
    ensure!(!process::stopped(Some(stop)), "已中断");
    let history = db("thread_history")?;
    ensure!(
        j.workspace().is_none(),
        "原 Codex 会话正由桌面端占用，无法确认项目写入权限。请释放该会话后从断点继续。"
    );
    if !s.pending() {
        check(id, o)?;
        let mut rpc = Rpc::new(o)?;
        let q = rpc.call("thread/queue/list", json!({"threadId":id,"limit":1}))?;
        ensure!(
            q["data"].as_array().is_some_and(Vec::is_empty),
            "原会话还有待处理的消息，本步未下发"
        );
        check(id, o)?;
        ensure!(locked(id)?, "原会话已释放，请从断点继续");
        ensure!(!process::stopped(Some(stop)), "已中断");
        s.queue_client = uuid::Uuid::new_v4().to_string();
        s.queue_receipt.clear();
        s.queue_turn.clear();
        s.queue_phase = "submitting".into();
        publish(&s)?;
        if process::stopped(Some(stop)) {
            s.queue_phase = "withdrawn".into();
            publish(&s)?;
            bail!("已中断")
        }
        let v=match rpc.call("thread/queue/add",json!({"threadId":id,"clientUserMessageId":s.queue_client,"input":[{"type":"text","text":prompt}]})){
   Ok(r)=>r,Err(e)=>{if rpc.rejected{s.queue_phase="failed".into();publish(&s)?}return Err(e)}
  };
        let item = &v["queuedSubmission"];
        ensure!(
            item["clientUserMessageId"] == s.queue_client && !field(item, "id").is_empty(),
            "回执缺失或不符，继续时只核对原消息"
        );
        s.queue_receipt = field(item, "id").into();
        s.queue_phase = "pending".into();
        publish(&s)?;
    }
    let mut clock = AdmissionClock::default();
    let start = Instant::now();
    let m = loop {
        if process::stopped(Some(stop)) {
            if s.queue_turn.is_empty() && withdraw(&s, id, o).unwrap_or(false) {
                s.queue_phase = "withdrawn".into();
                publish(&s)?
            }
            bail!("已中断")
        }
        if let Some(m) = lookup(&history, id, &s.queue_client)? {
            break m;
        }
        let p = phase(&history, id, &s)?;
        if s.queue_phase != p {
            s.queue_phase = p.into();
            publish(&s)?
        }
        if clock.expired(
            start.elapsed(),
            Duration::from_secs(60 * o.minutes as u64),
            p,
        ) {
            break lookup(&history, id, &s.queue_client)?.context(
                "等待 Codex 原会话确认超时。已保留消息编号，继续时只查找原消息，不会重复发送。",
            )?;
        }
        thread::sleep(Duration::from_millis(900))
    };
    ensure!(
        s.queue_turn.is_empty() || s.queue_turn == m.turn,
        "原会话轮次不匹配"
    );
    s.queue_turn = m.turn.clone();
    if failed(&m) {
        s.queue_phase = "failed".into();
        publish(&s)?;
        bail!("Codex 原会话本轮已失败或中断")
    }
    s.queue_phase = "working".into();
    publish(&s)?;
    Ok(s)
}
pub fn wait(j: &Job, s: &Step, stop: &AtomicBool) -> Result<(String, String)> {
    let start = Instant::now();
    let history = db("thread_history")?;
    loop {
        ensure!(!process::stopped(Some(stop)), "已中断");
        if let Some(m) = lookup(&history, &j.pins[0], &s.queue_client)? {
            ensure!(m.turn == s.queue_turn, "原消息轮次不符");
            ensure!(!failed(&m), "原会话本轮失败或中断");
            if m.status == "completed" && !m.answer.trim().is_empty() {
                return Ok((m.answer, j.pins[0].clone()));
            }
        }
        ensure!(
            start.elapsed().as_secs() < 60 * j.options.minutes as u64,
            "答复超时，继续时仍核对原消息"
        );
        thread::sleep(Duration::from_millis(900))
    }
}
