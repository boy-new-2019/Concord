//! Read-only desktop metadata and saved session pairs. Never infer identity from a title.
use crate::{bridge, model::*, process};
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    env,
    ffi::{CStr, CString, c_char, c_void},
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
pub fn profile() -> PathBuf {
    PathBuf::from(env::var_os("USERPROFILE").expect("Windows profile"))
}
pub fn codex() -> PathBuf {
    env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| profile().join(".codex"))
}
pub fn ag(app: bool) -> PathBuf {
    profile().join(".gemini").join(if app {
        "antigravity"
    } else {
        "antigravity-cli"
    })
}
pub fn children(p: &Path) -> Vec<PathBuf> {
    fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect()
}
pub fn db(family: &str) -> Result<PathBuf> {
    children(&codex())
        .into_iter()
        .filter(|f| {
            f.extension().is_some_and(|s| s == "sqlite")
                && f.file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .strip_prefix(&format!("{family}_"))
                    .is_some_and(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
        })
        .max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok())
        .context("本机 Codex 索引不可用")
}
type Ptr = *mut c_void;
#[link(name = "winsqlite3", kind = "raw-dylib")]
unsafe extern "C" {
    fn sqlite3_open_v2(path: *const c_char, db: *mut Ptr, flags: i32, vfs: Ptr) -> i32;
    fn sqlite3_busy_timeout(db: Ptr, ms: i32) -> i32;
    fn sqlite3_prepare_v2(db: Ptr, sql: *const c_char, n: i32, stmt: *mut Ptr, rest: Ptr) -> i32;
    fn sqlite3_bind_text(stmt: Ptr, i: i32, s: *const c_char, n: i32, d: Ptr) -> i32;
    fn sqlite3_step(stmt: Ptr) -> i32;
    fn sqlite3_column_count(stmt: Ptr) -> i32;
    fn sqlite3_column_text(stmt: Ptr, i: i32) -> *const c_char;
    fn sqlite3_finalize(stmt: Ptr) -> i32;
    fn sqlite3_close(db: Ptr) -> i32;
}
struct Query(Ptr, Ptr);
impl Drop for Query {
    fn drop(&mut self) {
        unsafe {
            if !self.1.is_null() {
                sqlite3_finalize(self.1);
            }
            if !self.0.is_null() {
                sqlite3_close(self.0);
            }
        }
    }
}
pub fn query(path: &Path, sql: &str, params: &[&str]) -> Result<Vec<Vec<String>>> {
    use std::ptr::null_mut;
    let name = CString::new(path.to_string_lossy().as_bytes())?;
    let stmt = CString::new(sql)?;
    let values = params
        .iter()
        .map(|s| CString::new(*s))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut q = Query(null_mut(), null_mut());
    let mut rows = vec![];
    // SQLite READONLY. Bound strings live until after q finalizes the statement.
    unsafe {
        ensure!(
            sqlite3_open_v2(name.as_ptr(), &mut q.0, 1, null_mut()) == 0,
            "无法只读打开会话索引"
        );
        sqlite3_busy_timeout(q.0, 600);
        ensure!(
            sqlite3_prepare_v2(q.0, stmt.as_ptr(), -1, &mut q.1, null_mut()) == 0,
            "本机会话索引版本不兼容"
        );
        for (i, s) in values.iter().enumerate() {
            ensure!(
                sqlite3_bind_text(q.1, i as i32 + 1, s.as_ptr(), -1, null_mut()) == 0,
                "无法核对会话编号"
            )
        }
        loop {
            match sqlite3_step(q.1) {
                100 => rows.push(
                    (0..sqlite3_column_count(q.1))
                        .map(|i| {
                            let p = sqlite3_column_text(q.1, i);
                            if p.is_null() {
                                String::new()
                            } else {
                                CStr::from_ptr(p).to_string_lossy().into_owned()
                            }
                        })
                        .collect(),
                ),
                101 => break,
                _ => bail!("会话索引正忙或暂不可读"),
            }
        }
    }
    Ok(rows)
}
fn normal(p: &str) -> String {
    p.replace('/', "\\")
        .trim_start_matches("\\\\?\\")
        .trim_end_matches('\\')
        .into()
}
pub fn project(path: &str, roots: &[Vec<String>]) -> String {
    let p = normal(path);
    let l = p.to_lowercase();
    if l.ends_with("\\codex\\work") || l.ends_with("\\antigravity\\work") {
        return "合议".into();
    }
    for r in roots {
        let root = normal(&r[0]).to_lowercase();
        if !root.is_empty() && (l == root || l.starts_with(&format!("{root}\\"))) {
            return r[1].clone();
        }
    }
    if p.is_empty() {
        "无项目".into()
    } else {
        flat(p.rsplit('\\').next().unwrap(), 55)
    }
}
fn entries(dir: &Path, c: bool, route: &str, items: &mut HashMap<String, Value>, depth: u8) {
    if depth > 14 {
        return;
    }
    for p in children(dir) {
        if c && p.is_dir() && !p.is_symlink() {
            entries(&p, c, route, items, depth + 1);
            continue;
        }
        if !p
            .extension()
            .is_some_and(|x| x == if c { "jsonl" } else { "db" })
        {
            continue;
        }
        let name = p.file_stem().unwrap().to_string_lossy();
        let Some(id) = name.get(name.len().saturating_sub(36)..) else {
            continue;
        };
        if !valid(id) || c && !name.starts_with("rollout-") {
            continue;
        }
        let stamp = p
            .metadata()
            .and_then(|m| m.modified())
            .map(|t| {
                DateTime::<Local>::from(t)
                    .format("%Y-%m-%d %H:%M")
                    .to_string()
            })
            .unwrap_or_default();
        items.insert(id.to_lowercase(),json!({"id":id.to_lowercase(),"route":route,"stamp":stamp,"child":false,"unknown":false,"preview":false,"model":"","effort":""}));
    }
}
fn codex_titles(items: &mut HashMap<String, Value>) {
    if let Ok(p) = db("state") {
        let roots=query(&p,"select r.path,p.name from project_roots r join projects p on r.project_id=p.id order by length(r.path) desc",&[]).unwrap_or_default();
        let rows=query(&p,"select t.id,p.name,t.cwd,t.name,substr(t.title,1,120),t.thread_source,t.model,t.reasoning_effort,t.updated_at,t.source from threads t left join projects p on p.id=t.project_id where t.archived=0",&[])
  .or_else(|_|query(&p,"select id,'',cwd,'',substr(title,1,120),'','','',updated_at from threads where archived=0",&[])).unwrap_or_default();
        for r in rows {
            if let Some(x) = items.get_mut(&r[0]) {
                x["project"] = json!(if r[1].trim().is_empty() {
                    project(&r[2], &roots)
                } else {
                    flat(&r[1], 96)
                });
                x["title"] = json!(if r[3].trim().is_empty() {
                    flat(&r[4], 72)
                } else {
                    flat(&r[3], 96)
                });
                x["child"] = json!(matches!(r[5].as_str(), "subagent" | "guardian_review"));
                x["source"] = json!(r.get(9));
                x["model"] = json!(r[6]);
                x["effort"] = json!(r[7]);
                if let Some(t) = r[8]
                    .parse()
                    .ok()
                    .and_then(|v| DateTime::from_timestamp(v, 0))
                {
                    x["stamp"] = json!(t.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string())
                }
            }
        }
    }
    if let Ok(txt) = fs::read_to_string(codex().join("session_index.jsonl")) {
        for v in txt
            .lines()
            .filter_map(|ln| serde_json::from_str::<Value>(ln).ok())
        {
            let n = flat(field(&v, "thread_name"), 96);
            if !n.is_empty() {
                if let Some(x) = items.get_mut(field(&v, "id")) {
                    x["title"] = json!(n)
                }
            }
        }
    }
}
fn ag_titles(items: &mut HashMap<String, Value>, app: bool) {
    let mut projects = HashMap::from([
        ("outside-of-project".to_owned(), "无项目".to_owned()),
        ("default-cli-project".into(), "CLI 默认项目".into()),
    ]);
    for p in children(&profile().join(".gemini/config/projects")) {
        if let Ok(v) = load::<Value>(&p) {
            projects.insert(field(&v, "id").into(), flat(field(&v, "name"), 96));
        }
    }
    let sql = "select conversation_id,title,project_id,workspace_uris,nesting_depth,case when trim(title)='' and nesting_depth=0 then substr(preview,1,70) else '' end,strftime('%Y-%m-%d %H:%M',last_modified_time,'localtime') from conversation_summaries";
    for r in query(&ag(app).join("conversation_summaries.db"), sql, &[]).unwrap_or_default() {
        let Some(x) = items.get_mut(&r[0]) else {
            continue;
        };
        let mut name = projects.get(&r[2]).cloned().unwrap_or_default();
        if name.is_empty() || r[2] == "default-cli-project" {
            if let Some(uri) = serde_json::from_str::<Vec<String>>(&r[3])
                .unwrap_or_default()
                .first()
            {
                name = project(
                    &percent_encoding::percent_decode_str(uri).decode_utf8_lossy(),
                    &[],
                )
            }
        }
        x["project"] = json!(if name.is_empty() {
            "无项目".into()
        } else {
            name
        });
        x["child"] = json!(!matches!(r[4].as_str(), "0" | ""));
        x["title"] = json!(flat(&r[1], 96));
        if r[1].is_empty() && !r[5].is_empty() {
            x["preview"] = json!(true);
            x["title"] = json!(flat(&r[5], 50))
        }
        if !r[6].is_empty() {
            x["stamp"] = json!(r[6])
        }
    }
}

pub fn history() -> (Vec<Value>, usize) {
    let mut rows = vec![];
    let mut bad = 0;
    for p in children(&records()) {
        let ix = p.join("index.json");
        if !ix.is_file() {
            continue;
        }
        match load::<Value>(&ix) {
            Ok(x)
                if x["updated"].is_string()
                    && x["title"].is_string()
                    && folder(field(&x, "id")).is_ok_and(|d| d == p) =>
            {
                rows.push(x)
            }
            _ => bad += 1,
        }
    }
    rows.sort_by(|a, b| field(b, "updated").cmp(field(a, "updated")));
    (rows, bad)
}
pub fn list(i: usize) -> Vec<Value> {
    let mut result = vec![];
    for &route in if i == 0 {
        &["cli"][..]
    } else {
        &["app", "cli"][..]
    } {
        let mut items = HashMap::new();
        entries(
            &if i == 0 {
                codex().join("sessions")
            } else {
                ag(route == "app").join("conversations")
            },
            i == 0,
            route,
            &mut items,
            0,
        );
        if i == 0 {
            codex_titles(&mut items)
        } else {
            ag_titles(&mut items, route == "app")
        }
        if route == "cli" {
            for j in history().0 {
                if j["demo"] == true {
                    continue;
                }
                let id = j["pins"][i]
                    .as_str()
                    .map(str::to_owned)
                    .or_else(|| Job::read(field(&j, "id")).ok().map(|j| j.pins[i].clone()));
                if let Some(x) = id.and_then(|id| items.get_mut(&id)) {
                    if field(x, "title").starts_with("任务类型为") {
                        x["title"] = j["title"].clone();
                        if field(x, "project").is_empty() {
                            x["project"] = json!("合议");
                        }
                        x["preview"] = json!(false)
                    }
                }
            }
        }
        for mut x in items.into_values() {
            if field(&x, "project").is_empty() {
                x["project"] = json!("未归类")
            }
            if field(&x, "title").is_empty() {
                x["unknown"] = json!(true);
                x["title"] = json!(if x["child"] == true {
                    "未命名子会话"
                } else {
                    "未命名会话"
                })
            }
            result.push(x)
        }
    }
    let hidden = |x: &Value| x["unknown"] == true || x["child"] == true;
    result.sort_by(|a, b| {
        hidden(a)
            .cmp(&hidden(b))
            .then_with(|| field(b, "stamp").cmp(field(a, "stamp")))
    });
    result
}
pub fn exists(id: &str, i: usize, route: &str) -> bool {
    if !valid(id) {
        return false;
    }
    if i == 1 {
        return ag(route == "app")
            .join("conversations")
            .join(format!("{id}.db"))
            .is_file();
    }
    fn find(p: &Path, s: &str, depth: u8) -> bool {
        depth < 15
            && children(p).iter().any(|p| {
                if p.is_dir() {
                    !p.is_symlink() && find(p, s, depth + 1)
                } else {
                    p.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .to_lowercase()
                        .ends_with(s)
                }
            })
    }
    find(
        &codex().join("sessions"),
        &format!("-{}.jsonl", id.to_lowercase()),
        0,
    )
}
pub fn identify(id: &str, i: usize, route: &str, mode: &str) -> Result<String> {
    if route == "manual" || (id.is_empty() && route != "cli" && mode == "desktop") {
        return Ok("manual".into());
    }
    if id.is_empty() {
        return Ok("cli".into());
    }
    let r = if i == 1 && (route == "app" || (route.is_empty() && exists(id, i, "app"))) {
        "app"
    } else {
        "cli"
    };
    ensure!(
        exists(id, i, r),
        "找不到原 {} 会话。请核对 ID 和来源，未发送任务。",
        NAMES[i]
    );
    Ok(r.into())
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub saved: String,
    pub pins: [String; 2],
    pub routes: [String; 2],
    #[serde(default)]
    pub captions: [String; 2],
    pub settings: Options,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}
pub fn fill(groups: &mut [Group]) {
    if groups.is_empty() {
        return;
    }
    for i in 0..2 {
        let rows = list(i);
        for g in groups.iter_mut() {
            if let Some(v) = rows
                .iter()
                .find(|v| v["id"] == g.pins[i] && v["route"] == g.routes[i] && v["unknown"] != true)
            {
                g.captions[i] = format!("{} / {}", field(v, "project"), field(v, "title"))
            }
        }
    }
}
pub fn groups() -> Result<Vec<Group>> {
    let p = home().join("会话组合.json");
    if p.exists() { load(&p) } else { Ok(vec![]) }
}
pub fn change(action: &str, input: &Value) -> Result<Value> {
    let mut all = groups()?;
    let id = field(input, "id");
    let pos = all.iter().position(|g| g.id == id);
    ensure!(id.is_empty() || pos.is_some(), "组合已不存在，请刷新");
    let name = field(input, "name").trim();
    if action != "delete" {
        ensure!(
            !name.is_empty() && length(name) <= 48 && !name.chars().any(char::is_control),
            "组合名请使用 1 至 48 个字符"
        );
        ensure!(
            !all.iter()
                .any(|x| x.id != id && x.name.to_lowercase() == name.to_lowercase()),
            "组合名称已占用"
        );
    }
    let item = match action {
        "delete" => {
            all.remove(pos.context("请选择组合")?);
            Value::Null
        }
        "rename" => {
            let g = &mut all[pos.context("请选择组合")?];
            g.name = name.into();
            g.saved = now();
            json!(g)
        }
        "save" => {
            let mut x: Group = serde_json::from_value(input.clone())?;
            x.settings = Options::default().with_models(&x.settings);
            x.settings.check()?;
            for i in 0..2 {
                ensure!(valid(&x.pins[i]), "请先选好两端的已有会话");
                x.pins[i] = x.pins[i].to_lowercase();
                x.captions[i] = flat(&x.captions[i], 150);
                let route = if i == 0 {
                    "cli"
                } else if matches!(x.routes[i].as_str(), "app" | "cli") {
                    &x.routes[i]
                } else {
                    ""
                };
                x.routes[i] = identify(&x.pins[i], i, route, "auto")?;
            }
            x.name = name.into();
            x.saved = now();
            if id.is_empty() {
                x.id = uid()
            }
            if let Some(k) = pos {
                x.extra = all[k].extra.clone();
                all[k] = x.clone()
            } else {
                all.push(x.clone())
            }
            json!(x)
        }
        _ => bail!("未知组合操作"),
    };
    save(&home().join("会话组合.json"), &all)?;
    fill(&mut all);
    Ok(json!({"item":item,"action":action,"all":all}))
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub normal: String,
    pub levels: BTreeMap<String, String>,
}
pub fn parse_ag(text: &str) -> Vec<Model> {
    let mut v: Vec<Model> = vec![];
    let suffix = regex::Regex::new(r"\s*\([^()]+\)\s*$").unwrap();
    for line in process::ansi(text).lines() {
        let Some((id, name)) = line.trim().split_once('\t') else {
            continue;
        };
        if !id.starts_with(|c: char| c.is_ascii_alphanumeric())
            || id.len() > 99
            || !id
                .chars()
                .all(|c| c.is_alphanumeric() || "-_./:".contains(c))
        {
            continue;
        }
        let (family, e) = id
            .rsplit_once('-')
            .filter(|(_, l)| LEVELS[..8].contains(l))
            .unwrap_or((id, ""));
        let k = v.iter().position(|x| x.id == family).unwrap_or_else(|| {
            v.push(Model {
                id: family.into(),
                label: if e.is_empty() {
                    name.trim().into()
                } else {
                    suffix.replace(name.trim(), "").into_owned()
                },
                normal: e.into(),
                ..Default::default()
            });
            v.len() - 1
        });
        v[k].levels.insert(e.into(), id.into());
        if e == "medium" {
            v[k].normal = e.into()
        }
    }
    v
}
fn codex_models() -> Vec<Model> {
    let data = load::<Value>(&codex().join("models_cache.json")).unwrap_or_default();
    let mut result = vec![];
    for m in data["models"].as_array().into_iter().flatten() {
        let id = field(m, "slug");
        if id.is_empty() || m["visibility"] == "hide" {
            continue;
        }
        let mut levels = BTreeMap::new();
        for e in m["supported_reasoning_levels"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let l = field(e, "effort");
            if LEVELS.contains(&l) {
                levels.insert(l.into(), id.into());
            }
        }
        result.push(Model {
            id: id.into(),
            label: m["display_name"].as_str().unwrap_or(id).into(),
            normal: field(m, "default_reasoning_level").into(),
            levels,
        })
    }
    result
}
pub fn models(o: &Options, refresh: bool) -> Value {
    let path = home().join("模型目录.json");
    let mut live = false;
    let mut agy = load::<Vec<Model>>(&path).unwrap_or_default();
    if refresh {
        if let Ok(out) = process::exe(o, 1)
            .and_then(|exe| process::run(&exe, &["models"], &home(), "", 55, None))
        {
            let current = parse_ag(&format!("{}\n{}", out.out, out.err));
            if out.code == 0 && !current.is_empty() {
                agy = current;
                live = save(&path, &agy).is_ok()
            }
        }
    }
    json!({"live":live,"agy":agy,"codex":codex_models(),"refreshing":!refresh,"cached":!live&&!agy.is_empty()})
}
pub fn bind(j: &mut Job) -> Result<()> {
    if j.demo {
        return Ok(());
    }
    j.options.check()?;
    for i in 0..if j.codex_only { 1 } else { 2 } {
        let (mode, m, e) = j.options.settings(i);
        if let Some(selected) = &j.projects[i] {
            let ag_desktop = i == 1 && selected.desktop;
            ensure!(
                j.routes[i] == if ag_desktop { "app" } else { "cli" },
                "项目和会话接入方式不符"
            );
            let p = crate::projects::resolve(i, selected)?;
            if ag_desktop {
                let item = crate::projects::verify_ag(&p, &j.pins[i])?;
                let title = if item.title.is_empty() {
                    "桌面新会话"
                } else {
                    &item.title
                };
                j.captions[i] = format!("{} / {}", p.name, title);
            } else if j.pins[i].is_empty() {
                j.captions[i] = format!("{} / 新会话", p.name);
            } else if p.desktop {
                crate::projects::verify_codex(&p, &j.pins[i])?;
            }
            j.projects[i] = Some(p);
        }
        let r = identify(&j.pins[i], i, &j.routes[i], mode)?;
        if r == "cli" {
            process::exe(&j.options, i)?;
        }
        if r == "manual" {
            ensure!(m.is_empty() && e.is_empty(), "手动接力请使用跟随客户端")
        }
        if r == "app" {
            ensure!(
                bridge::online(),
                "Antigravity 原会话组件未连接。请在 Automations 中启用合议组件。"
            )
        }
        if i == 0 {
            if let Some(x) = codex_models().iter().find(|x| x.id == m) {
                ensure!(
                    e.is_empty() || x.levels.contains_key(e),
                    "所选 Codex 模型不支持该强度"
                )
            }
        } else if !m.is_empty() || !e.is_empty() {
            ensure!(!m.is_empty(), "请先选择 Antigravity 模型");
            let p = home().join("模型目录.json");
            let models: Vec<Model> = load(&p).unwrap_or_default();
            let model = models.iter().find(|x| x.levels.values().any(|id| id == m));
            ensure!(
                r != "app"
                    || model.is_some()
                        && p.metadata()?
                            .modified()?
                            .elapsed()
                            .unwrap_or(Duration::ZERO)
                            < Duration::from_secs(86400),
                "请刷新模型目录，确认桌面模型"
            );
            if let Some(x) = model {
                ensure!(
                    e.is_empty() || x.levels.get(e).is_some_and(|id| id == m),
                    "模型与档位不匹配"
                )
            }
        }
        j.routes[i] = r;
    }
    Ok(())
}
