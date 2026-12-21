//! A project is a destination for the first prompt, never a session identity.
use crate::{catalog, model::*};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Project {
    pub id: String,
    pub name: String,
    // Codex can have multiple working roots. Antigravity chooses its own
    // resources by ID and does not need a directory argument.
    pub root: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub desktop: bool,
}

pub type Targets = [Option<Project>; 2];
pub fn empty(t: &Targets) -> bool {
    t.iter().all(Option::is_none)
}

fn codex_projects(db: &Path) -> Result<Vec<Project>> {
    let rows = catalog::query(
        db,
        "select p.id,p.name,r.path from projects p join project_roots r on p.id=r.project_id
         order by p.position,r.position",
        &[],
    )?;
    let mut items = vec![];
    for row in rows {
        let path = Path::new(&row[2]);
        if row[0].is_empty() || !path.is_absolute() || !path.is_dir() {
            continue;
        }
        items.push(Project {
            id: row[0].clone(),
            name: if row[1].trim().is_empty() {
                catalog::project(&row[2], &[])
            } else {
                flat(&row[1], 96)
            },
            root: row[2].clone(),
            desktop: false,
        });
    }
    Ok(items)
}

fn ag_projects(dir: &Path) -> Result<Vec<Project>> {
    ensure!(
        dir.is_dir(),
        "找不到 Antigravity 项目目录，请先在客户端打开项目"
    );
    let mut items = vec![];
    for path in catalog::children(dir) {
        if !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("json"))
        {
            continue;
        }
        let Ok(v) = load::<Value>(&path) else {
            continue;
        };
        let id = field(&v, "id");
        let name = flat(field(&v, "name"), 96);
        if matches!(id, "" | "outside-of-project" | "default-cli-project")
            || name.is_empty()
            || id.starts_with('-')
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
        {
            continue;
        }
        items.push(Project {
            id: id.into(),
            name,
            root: String::new(),
            desktop: false,
        });
    }
    items.sort_by(|a, b| a.id.cmp(&b.id));
    items.dedup_by(|a, b| a.id == b.id);
    Ok(items)
}

pub fn list(i: usize) -> Result<Vec<Project>> {
    if i == 0 {
        codex_projects(&catalog::db("state")?)
    } else {
        ag_projects(&catalog::profile().join(".gemini/config/projects"))
    }
}

// Never accept a free-form path from WebView or a saved task. A stale selection
// must not open a default conversation or another project with the same name.
pub fn resolve(i: usize, selected: &Project) -> Result<Project> {
    list(i)?
        .into_iter()
        .find(|p| p.id == selected.id && p.root == selected.root)
        .map(|p| Project {
            desktop: selected.desktop,
            ..p
        })
        .with_context(|| {
            format!(
                "{} 项目或工作目录已不可用，请重新选择项目。未发送任务。",
                NAMES[i]
            )
        })
}

// Desktop is opt-in in saved data. Pre-patch v1.1 records must retain their
// original CLI semantics, including jobs paused before the first answer.
pub fn desktop(j: &Job, seat: usize) -> bool {
    j.projects[seat].as_ref().is_some_and(|p| p.desktop)
}

pub fn verify_codex(p: &Project, id: &str) -> Result<String> {
    ensure!(valid(id), "Codex 会话 ID 无效");
    let rows = catalog::query(
        &catalog::db("state")?,
        "select cwd,name from threads where id=? and project_id=? and archived=0
         and source='vscode' and thread_source='user'",
        &[id, &p.id],
    )?;
    let row = rows
        .first()
        .context("Codex 项目或桌面会话不符，未发送。请检查项目和会话。")?;
    ensure!(
        Path::new(&row[0]).canonicalize()? == Path::new(&p.root).canonicalize()?,
        "Codex 会话工作目录已变更，未发送"
    );
    Ok(row[1].clone())
}

// Snapshot every existing ID, including hidden, busy or unindexed sessions.
// A rename, project move or completion must never turn an old ID into a new one.
pub fn ag_baseline() -> Result<Vec<String>> {
    let dir = catalog::ag(true);
    let mut ids = std::collections::BTreeSet::new();
    for entry in
        std::fs::read_dir(dir.join("conversations")).context("请先打开 Antigravity 桌面版")?
    {
        let path = entry?.path();
        if let Some(id) = path
            .file_stem()
            .and_then(|n| n.to_str())
            .filter(|id| valid(id))
        {
            ids.insert(id.to_ascii_lowercase());
        }
    }
    for row in catalog::query(
        &dir.join("conversation_summaries.db"),
        "select conversation_id from conversation_summaries",
        &[],
    )? {
        ids.insert(row[0].to_ascii_lowercase());
    }
    Ok(ids.into_iter().collect())
}

#[derive(Serialize)]
pub struct Candidate {
    pub id: String,
    pub title: String,
    stamp: String,
    matched: bool,
}

pub fn ag_candidates(project: &Project, marker: &str) -> Result<Vec<Candidate>> {
    let p = resolve(1, project)?;
    // Only return a short title and the match bit. No task text or conversation
    // preview is sent back to the picker.
    let rows = catalog::query(
        &catalog::ag(true).join("conversation_summaries.db"),
        "select conversation_id,title,strftime('%m-%d %H:%M',last_modified_time,'localtime'),
         instr(coalesce(title,'') || ' ' || coalesce(preview,''),?)>0
         from conversation_summaries where project_id=? and nesting_depth=0
         and coalesce(parent_conversation_id,'')='' and killed=0 and not_fully_idle=0
         and status='CASCADE_RUN_STATUS_IDLE' and step_count>0
         order by last_modified_time desc",
        &[marker, &p.id],
    )?;
    Ok(rows
        .into_iter()
        .filter(|r| catalog::exists(&r[0], 1, "app"))
        .map(|r| Candidate {
            id: r[0].to_ascii_lowercase(),
            title: flat(&r[1], 96),
            stamp: r[2].clone(),
            matched: !marker.is_empty() && r[3] == "1",
        })
        .collect())
}

pub fn verify_ag(p: &Project, id: &str) -> Result<Candidate> {
    ag_candidates(p,"")?.into_iter().find(|x|x.id==id)
        .context("未找到所选项目内空闲的 Antigravity 桌面会话。请等待回复结束或检查项目归属，未发送任务。")
}
