//! UI messages and worker lifecycle. WebView2 is only used on the STA thread.
use crate::{bridge, catalog, desktop, files, model::*, process, runner};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::Sender,
    },
    thread,
    time::{Duration, Instant, SystemTime},
};
pub type Output = Sender<(&'static str, Value)>;
fn emit(tx: &Output, k: &'static str, v: Value) {
    let _ = tx.send((k, v));
}
pub(crate) fn reading(v: &Value) -> Value {
    let number =
        |key: &str, default: i64, min, max| v[key].as_i64().unwrap_or(default).clamp(min, max);
    json!({"font":number("font",16,13,24),"sidebar":number("sidebar",228,165,420),
 "split":v["split"].as_f64().unwrap_or(50.).clamp(15.,85.),"pageWidth":v["pageWidth"].as_f64().unwrap_or(100.).clamp(15.,100.),"collapsed":v["collapsed"]==true})
}
pub struct App {
    pub hwnd: isize,
    pub reader: bool,
    pub tx: Output,
    pub settings: Options,
    pub tasks: crate::scheduler::Scheduler,
    pub quitting: bool,
    pub generation: Arc<AtomicUsize>,
    pub selection: String,
    watch: Instant,
    last: Option<SystemTime>,
    index: Value,
}
impl App {
    pub fn new(hwnd: isize, reader: bool, tx: Output) -> Result<Self> {
        let p = home().join("连接设置.json");
        let mut settings: Options = if !reader && p.exists() {
            load(&p)?
        } else {
            Options::default()
        };
        settings.minutes = settings.minutes.clamp(1, 180);
        settings.check()?;
        Ok(Self {
            hwnd,
            reader,
            tx,
            settings,
            tasks: Default::default(),
            quitting: false,
            generation: Default::default(),
            selection: String::new(),
            watch: Instant::now(),
            last: None,
            index: Value::Null,
        })
    }
    pub fn send(&self, k: &'static str, v: Value) {
        emit(&self.tx, k, v)
    }
    fn history(&mut self, force: bool) {
        let (mut items, bad) = catalog::history();
        for v in &mut items {
            if self.reader {
                continue;
            }
            let id = field(v, "id");
            if self.tasks.queued(id) {
                v["status"] = json!("queued");
            } else if v["status"] == "running" && !self.tasks.active(id) {
                v["status"] = json!("paused");
            }
        }
        let data = json!({"items":items,"bad":bad});
        if force || data != self.index {
            self.index = data.clone();
            self.send("history", data)
        }
    }
    pub fn tick(&mut self) {
        if !self.reader || self.watch.elapsed() < Duration::from_secs(3) {
            return;
        }
        self.watch = Instant::now();
        self.history(false);
        if let Ok(p) = folder(&self.selection) {
            let stamp = p
                .join("task.json")
                .metadata()
                .and_then(|m| m.modified())
                .ok();
            if stamp != self.last {
                if let Ok(j) = Job::read(&self.selection) {
                    self.last = stamp;
                    self.send("update", json!(j))
                }
            }
        }
    }
    fn refresh(&self, models_only: bool) {
        let o = self.settings.clone();
        let tx = self.tx.clone();
        let gen_id = self.generation.clone();
        let serial = if models_only {
            gen_id.load(Ordering::Acquire)
        } else {
            gen_id.fetch_add(1, Ordering::AcqRel) + 1
        };
        thread::spawn(move || {
            if !models_only {
                let checks = thread::scope(|scope| {
                    let a = scope.spawn(|| process::probe(&o, 0));
                    let b = process::probe(&o, 1);
                    json!([a.join().unwrap_or_default(), b])
                });
                if serial != gen_id.load(Ordering::Acquire) {
                    return;
                }
                emit(&tx, "checks", checks);
                emit(&tx, "models", catalog::models(&o, false));
            }
            let models = catalog::models(&o, true);
            if serial == gen_id.load(Ordering::Acquire) {
                emit(&tx, "models", models)
            }
        });
    }
    fn start(&mut self, mut j: Job, only: bool, fresh: bool) -> Result<()> {
        ensure!(!self.quitting, "正在退出，无法启动新任务");
        self.tasks.check_new(&j.id)?;
        ensure!(
            !j.finished() && (!only || j.retryable()),
            "当前步骤无法继续或无需补取"
        );
        if let Some(plan) = &mut j.command {
            plan.validate(j.rounds)?;
            plan.settle_interrupted();
            ensure!(!only, "请从当前指挥步骤继续");
        }
        j.codex_only = only;
        j.options = self.settings.with_models(&j.options);
        if self.tasks.blocked(&j) {
            ensure!(!only, "Codex 会话正被占用，请等原任务结束再单独重试");
            // Save as paused on disk for compatibility. Only the live scheduler
            // has permission to convert a waiting job into an active job.
            j.status = "paused".into();
            j.issue = None;
            j.persist()?;
            j.status = "queued".into();
            self.tasks.enqueue(j.clone());
        } else {
            self.launch(&mut j)?;
        }
        self.send(if fresh { "submitted" } else { "show" }, json!(j));
        self.history(true);
        Ok(())
    }
    fn launch(&mut self, j: &mut Job) -> Result<()> {
        catalog::bind(j)?;
        crate::direction::validate_workspace(j)?;
        let ctl = self.tasks.admit(j)?;
        j.status = "running".into();
        if let Some(plan) = &mut j.command {
            plan.active_since = Some(chrono::Utc::now().timestamp_millis());
        }
        j.issue = None;
        if let Err(e) = j.persist() {
            self.tasks.release(&j.id);
            return Err(e);
        }
        let tx = self.tx.clone();
        let sessions = self.tasks.sessions.clone();
        let mut task = j.clone();
        let worker = thread::Builder::new()
            .name(format!("task-{}", j.id))
            .spawn(move || {
                let j = &mut task;
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    runner::run(j, &ctl, |j| {
                        sessions.claim(j)?;
                        j.persist()?;
                        emit(&tx, "update", json!(j));
                        Ok(())
                    })
                }));
                let issue = match r {
                    Ok(Ok(())) => None,
                    Ok(Err(e)) => Some(process::short(&format!("{e:#}"))),
                    Err(_) => Some("执行线程异常退出，已保留上次保存的答复".into()),
                };
                if let Some(msg) = issue {
                    j.status = "failed".into();
                    if let Some(plan) = &mut j.command { plan.settle_interrupted(); }
                    j.issue = Some(msg);
                    if j.persist().is_err() {
                        emit(
                            &tx,
                            "workerError",
                            json!(format!("「{}」无法保存，请检查任务目录。", j.title)),
                        );
                    }
                    emit(&tx, "update", json!(j));
                }
                emit(&tx, "idle", json!({"id":j.id,"finished":j.finished() && (j.command.is_none() || j.status=="approved")}));
            });
        if let Err(e) = worker {
            self.tasks.release(&j.id);
            j.status = "paused".into();
            j.persist()?;
            return Err(e.into());
        }
        Ok(())
    }
    fn park(&self, mut j: Job, reason: Option<String>) {
        j.status = if reason.is_some() { "failed" } else { "paused" }.into();
        j.issue = reason;
        if let Err(e) = j.persist() {
            self.send("workerError", json!(process::short(&e.to_string())))
        }
        self.send("update", json!(j));
    }
    fn advance_queue(&mut self) {
        if self.quitting {
            return;
        }
        while let Some(mut j) = self.tasks.next() {
            if let Err(e) = self.launch(&mut j) {
                let held = self
                    .tasks
                    .hold_shared(&crate::scheduler::Reservation::from(&j));
                self.park(j, Some(process::short(&format!("{e:#}"))));
                for q in held {
                    self.park(
                        q,
                        Some("共用会话或项目的前一任务启动失败，请核对后继续。".into()),
                    );
                }
            } else {
                // Never navigate away from another task or overwrite a new draft.
                self.send("update", json!(j));
            }
        }
    }
    pub fn idle(&mut self, id: &str, finished: bool) {
        let Some(pins) = self.tasks.release(id) else {
            return;
        };
        if !finished {
            for q in self.tasks.hold_shared(&pins) {
                self.park(
                    q,
                    Some("共用会话或项目的前一任务未正常完成，请核对后再继续。".into()),
                );
            }
        }
        self.advance_queue();
        self.history(true);
    }
    pub fn dispatch(&mut self, v: Value) -> Result<()> {
        let cmd = field(&v, "cmd");
        let id = field(&v, "id");
        let target = field(&v, "target");
        let i = v["seat"].as_u64().unwrap_or_default().min(1) as usize;
        if self.reader
            && !matches!(
                cmd,
                "ready" | "show" | "history" | "copy" | "folder" | "saveView"
            )
        {
            return Ok(());
        }
        if cfg!(feature = "ui-test")
            && !matches!(
                cmd,
                "ready"
                    | "show"
                    | "start"
                    | "history"
                    | "saveView"
                    | "pause"
                    | "stop"
                    | "resume"
                    | "cancelQueue"
            )
        {
            return Ok(());
        }
        match cmd {
            "ready" => {
                self.send(
                    "view",
                    reading(&load::<Value>(&home().join("阅读设置.json")).unwrap_or_default()),
                );
                self.history(true);
                if self.reader {
                    return Ok(());
                }
                self.send("settings", json!(self.settings));
                if cfg!(feature = "ui-test") {
                    self.send("checks", json!([{"ok":true},{"ok":true}]));
                    self.send("groups", json!([]));
                    self.send("models", json!({"agy":[],"codex":[],"live":false}));
                    return Ok(());
                }
                self.refresh(false);
                let mut groups = catalog::groups()?;
                catalog::fill(&mut groups);
                self.send("groups", json!(groups));
            }
            "saveView" => save(&home().join("阅读设置.json"), &reading(&v["view"]))?,
            "settings" => {
                let o: Options = serde_json::from_value(v["settings"].clone())?;
                o.check()?;
                save(&home().join("连接设置.json"), &o)?;
                self.send("settings", json!(o));
                self.settings = o;
                self.send("notice", json!("连接设置已保存"));
                self.refresh(false)
            }
            "group" => self.send("groupChanged", catalog::change(target, &v["group"])?),
            "workRoot" => {
                let p = crate::direction::target(id, None).ok();
                self.send("workRoot", json!({"id":id,"project":p}))
            }
            "projects" => {
                let tx = self.tx.clone();
                let ticket = v["ticket"].clone();
                thread::spawn(move || {
                    let (items, error) = match crate::projects::list(i) {
                        Ok(items) => (items, String::new()),
                        Err(e) => (Vec::new(), e.to_string()),
                    };
                    emit(
                        &tx,
                        "projects",
                        json!({"seat":i,"ticket":ticket,"items":items,"error":error}),
                    );
                });
            }
            "desktopScan" => {
                let tx = self.tx.clone();
                let p: crate::projects::Project = serde_json::from_value(v["project"].clone())?;
                thread::spawn(move || {
                    let result = (|| -> Result<Value> {
                        if v["baseline"] == true {
                            crate::projects::resolve(1, &p)?;
                            return Ok(json!({"previous":crate::projects::ag_baseline()?}));
                        }
                        let marker = field(&v, "marker");
                        ensure!(
                            marker.len() == 12 && marker.bytes().all(|c| c.is_ascii_hexdigit()),
                            "无效的开场标识"
                        );
                        Ok(json!({"items":crate::projects::ag_candidates(&p,marker)?}))
                    })();
                    let mut data = result.unwrap_or_else(|e| json!({"error":e.to_string()}));
                    data["ticket"] = v["ticket"].clone();
                    data["serial"] = v["serial"].clone();
                    data["projectId"] = json!(p.id);
                    emit(&tx, "desktopScan", data);
                });
            }
            "sessions" => {
                let tx = self.tx.clone();
                let ticket = v["ticket"].clone();
                thread::spawn(move || {
                    emit(
                        &tx,
                        "sessions",
                        json!({"seat":i,"ticket":ticket,"listing":catalog::list(i)}),
                    )
                });
            }
            "models" | "check" => self.refresh(cmd == "models"),
            "bridge" | "install" => {
                if cmd == "install" {
                    bridge::register()?;
                    self.send(
                        "notice",
                        json!("已登记组件，请在 Antigravity 自动化中启用合议"),
                    )
                }
                self.send(
                    "bridge",
                    json!({"installed":bridge::descriptor().exists(),"online":bridge::online()}),
                )
            }
            "path" => {
                if let Some(p) =
                    desktop::choose(self.hwnd, "程序文件\0*.exe\0\0", None, false)?.first()
                {
                    self.send("path", json!({"seat":i,"path":p}))
                }
            }
            "login" => {
                Command::new(process::exe(&self.settings, i)?)
                    .arg("login")
                    .current_dir(home())
                    .spawn()?;
                self.send("notice", json!("完成登录后点击重新检测"))
            }
            "add" => {
                let paths = desktop::choose(
                    self.hwnd,
                    "参考资料\0*.md;*.txt;*.docx;*.pdf;*.tex;*.csv;*.bib;*.json;*.markdown\0\0",
                    None,
                    true,
                )?;
                if !paths.is_empty() {
                    self.send("reading", json!(true));
                    let tx = self.tx.clone();
                    thread::spawn(move || {
                        for p in paths {
                            match files::import(&p) {
                                Ok(f) => emit(&tx, "source", json!(f)),
                                Err(e) => emit(&tx, "error", json!(e.to_string())),
                            }
                        }
                        emit(&tx, "reading", json!(false))
                    });
                }
            }
            "start" => {
                let req: Job = serde_json::from_value(v["job"].clone())?;
                ensure!(!cfg!(feature = "ui-test") || req.demo, "测试窗口仅支持演示");
                let mut j = if req.demo {
                    Job {
                        demo: true,
                        writing: req.writing,
                        editor: req.editor,
                        rounds: if req.command.is_some() { 2 } else { 1 },
                        command: req.command.as_ref().map(|_| Default::default()),
                        brief: if req.command.is_some() {
                            "为一次组会制定并核验 30 分钟议程。"
                        } else if req.writing {
                            "写一篇短文，说明怎样让课题组例会更有效。"
                        } else {
                            "讨论如何把每周一小时的研究组例会缩短到半小时。"
                        }
                        .into(),
                        ..Default::default()
                    }
                } else {
                    Job {
                        command: req.command,
                        brief: req.brief,
                        sources: req.sources,
                        writing: req.writing,
                        editor: req.editor,
                        rounds: req.rounds,
                        pins: req.pins,
                        projects: req.projects,
                        captions: req.captions,
                        routes: req.routes,
                        group_name: req.group_name,
                        options: self.settings.with_models(&req.options),
                        ..Default::default()
                    }
                };
                if let Some(value) = v.get("parentId") {
                    let parent_id = value.as_str().context("缺少原任务编号")?;
                    let parent = Job::read(parent_id).context("原任务不可用，请重新查看原任务")?;
                    j.init_follow_up(&parent)?;
                } else {
                    j.init()?;
                }
                ensure!(!j.dir()?.exists(), "任务编号已占用，请重新提交");
                self.start(j, false, true)?
            }
            "show" => {
                let mut j = Job::read(id)?;
                if self.reader {
                    self.selection = id.into();
                    self.last = None
                } else {
                    if self.tasks.queued(id) {
                        j.status = "queued".into()
                    } else if j.status == "running" && !self.tasks.active(id) {
                        j.status = "paused".into()
                    }
                    if !j.demo
                        && j.captions.iter().any(String::is_empty)
                        && j.pins.iter().all(|s| valid(s))
                    {
                        let mut pair = catalog::Group {
                            pins: j.pins.clone(),
                            routes: j.routes.clone(),
                            captions: j.captions.clone(),
                            ..Default::default()
                        };
                        catalog::fill(std::slice::from_mut(&mut pair));
                        for k in 0..2 {
                            if j.captions[k].is_empty() {
                                j.captions[k] = pair.captions[k].clone()
                            }
                        }
                    }
                }
                self.send("show", json!(j))
            }
            "cancelQueue" => {
                let j = self
                    .tasks
                    .cancel_wait(id)
                    .ok_or_else(|| anyhow::anyhow!("排队已结束，请核对当前任务状态"))?;
                self.park(j, None);
                self.advance_queue();
                self.history(true);
                self.send("notice", json!("已取消排队，任务保留为已暂停"));
            }
            "pause" | "stop" => {
                let pause = cmd == "pause";
                if self.tasks.stop(id, pause) {
                    self.send(
                        "notice",
                        json!(if pause {
                            "当前步骤结束后暂停"
                        } else {
                            "正在中断"
                        }),
                    )
                }
            }
            "resume" | "retryCodex" => self.start(Job::read(id)?, cmd == "retryCodex", false)?,
            "copy" | "invite" => {
                let text = if cmd == "invite" {
                    runner::invite(&Job::read(id)?, i)?
                } else {
                    field(&v, "text").into()
                };
                if !text.trim().is_empty() {
                    desktop::copy(self.hwnd, &text)?;
                    self.send(
                        "notice",
                        json!(if cmd == "invite" {
                            "接入指令已复制，请粘贴到对应的桌面对话中"
                        } else {
                            "已复制"
                        }),
                    )
                }
            }
            "openCodex" => {
                let j = Job::read(id)?;
                let pin = &j.pins[0];
                ensure!(
                    !j.demo && j.status != "running" && catalog::exists(pin, 0, "cli"),
                    "请等待任务停止，并核对 Codex 会话"
                );
                Command::new(process::system("../explorer.exe"))
                    .arg(format!("codex://threads/{pin}"))
                    .spawn()?;
            }
            "folder" => {
                let p = if id.is_empty() {
                    records()
                } else if target == "box" {
                    Job::read(id)?.seat(i)?
                } else {
                    folder(id)?
                };
                if p.is_dir() {
                    Command::new(process::system("../explorer.exe"))
                        .arg(p)
                        .spawn()?;
                }
            }
            "export" => {
                let j = Job::read(id)?;
                let all = target == "all";
                ensure!(all || j.finished(), "终审尚未完成");
                let title = if all {
                    "全过程"
                } else if j.command.is_some() {
                    "执行与验收"
                } else if j.writing {
                    "合并稿"
                } else {
                    "结论"
                };
                let name = format!(
                    "{}{}{title}_{}",
                    if j.demo { "演示_" } else { "" },
                    if !all && j.status == "disputed" {
                        "待复核_"
                    } else {
                        ""
                    },
                    id
                );
                if let Some(p) = desktop::choose(
                    self.hwnd,
                    "Markdown 文件\0*.md\0Word 文档\0*.docx\0纯文本\0*.txt\0\0",
                    Some(&j.dir()?.join(name)),
                    false,
                )?
                .first()
                {
                    let out = if all {
                        j.report()
                    } else {
                        j.final_text().to_owned()
                    };
                    files::export(p, &out)?;
                    self.send("notice", json!(format!("已保存到 {}", p.display())))
                }
            }
            "history" => self.history(true),
            _ => bail!("未知操作"),
        }
        Ok(())
    }
}
