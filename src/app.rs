//! UI messages and worker lifecycle. WebView2 is only used on the STA thread.
use crate::{bridge, catalog, desktop, files, model::*, process, runner};
use anyhow::{Result, bail, ensure};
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
    pub active: Option<(String, Arc<runner::Control>)>,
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
            active: None,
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
            if !self.reader
                && v["status"] == "running"
                && !self.active.as_ref().is_some_and(|a| v["id"] == a.0)
            {
                v["status"] = json!("paused")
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
    fn start(&mut self, mut j: Job, only: bool) -> Result<()> {
        ensure!(self.active.is_none(), "已有任务运行中，请先暂停");
        ensure!(
            !j.finished() && (!only || j.retryable()),
            "当前步骤无法继续或无需补取"
        );
        j.codex_only = only;
        j.options = self.settings.with_models(&j.options);
        catalog::bind(&mut j)?;
        let ctl = Arc::new(runner::Control::default());
        j.status = "running".into();
        j.issue = None;
        j.persist()?;
        self.active = Some((j.id.clone(), ctl.clone()));
        self.send("show", json!(j));
        self.history(true);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                runner::run(&mut j, &ctl, |j| {
                    j.persist()?;
                    emit(&tx, "update", json!(j));
                    Ok(())
                })
            }));
            match r {
                Ok(Ok(())) => {}
                Ok(Err(e)) => emit(&tx, "error", json!(process::short(&format!("{e:#}")))),
                Err(_) => emit(
                    &tx,
                    "error",
                    json!("执行线程异常退出，已保留上次保存的答复"),
                ),
            }
            emit(&tx, "idle", json!(j.id));
        });
        Ok(())
    }
    pub fn idle(&mut self) {
        self.active = None;
        self.history(true)
    }
    pub fn stop(&self, pause: bool) {
        if let Some((_, c)) = &self.active {
            if pause { &c.pause } else { &c.cancel }.store(true, Ordering::Release)
        }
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
                "ready" | "show" | "start" | "history" | "saveView" | "pause" | "stop"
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
                        rounds: 1,
                        brief: if req.writing {
                            "写一篇短文，说明怎样让课题组例会更有效。"
                        } else {
                            "讨论如何把每周一小时的研究组例会缩短到半小时。"
                        }
                        .into(),
                        ..Default::default()
                    }
                } else {
                    Job {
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
                j.init()?;
                self.start(j, false)?
            }
            "show" => {
                let mut j = Job::read(id)?;
                if self.reader {
                    self.selection = id.into();
                    self.last = None
                } else {
                    if j.status == "running" && !self.active.as_ref().is_some_and(|a| a.0 == id) {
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
            "pause" | "stop" => {
                if self.active.as_ref().is_some_and(|a| a.0 == id) {
                    let pause = cmd == "pause";
                    self.stop(pause);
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
            "resume" | "retryCodex" => self.start(Job::read(id)?, cmd == "retryCodex")?,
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
                            "接入指令已复制，请粘贴到对应桌面应用的新会话"
                        } else {
                            "已复制"
                        }),
                    )
                }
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
