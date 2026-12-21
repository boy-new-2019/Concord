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
        .with_context(|| {
            format!(
                "{} 项目或工作目录已不可用，请重新选择项目。未发送任务。",
                NAMES[i]
            )
        })
}
