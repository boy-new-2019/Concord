use crate::model::*;
use anyhow::{Context, Result, anyhow, bail, ensure};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
pub const HIDDEN: u32 = 0x08000000;
pub fn ansi(t: &str) -> String {
    Regex::new(r"\x1B\[[0-9;]*[a-zA-Z]")
        .unwrap()
        .replace_all(t, "")
        .into_owned()
}
pub fn short(t: &str) -> String {
    let r=Regex::new(r"(?i)bearer\s+|access_token|refresh_token|sk-[a-z0-9]|authorization:|github_pat_|gh[pousr]_").unwrap();
    let a = ansi(t);
    let text = a
        .lines()
        .map(|line| {
            if r.is_match(line) {
                "[凭据信息已隐藏]"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let trimmed = text.trim();
    trimmed
        .chars()
        .skip(trimmed.chars().count().saturating_sub(520))
        .collect()
}
pub fn find(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .filter(|p| p.is_absolute())
        .map(|p| p.join(name))
        .find(|p| p.is_file())
}
pub fn system(name: &str) -> PathBuf {
    PathBuf::from(env::var_os("SystemRoot").expect("Windows"))
        .join("System32")
        .join(name)
}
pub fn exe(o: &Options, i: usize) -> Result<PathBuf> {
    let custom = if i == 0 { &o.codex } else { &o.agy }
        .trim()
        .trim_matches('"');
    let path = if !custom.is_empty() {
        PathBuf::from(custom)
    } else if i == 0 {
        let env = find("codex.exe");
        if let Some(p) = env
            .as_ref()
            .filter(|p| p.to_string_lossy().to_lowercase().contains("openai.codex_"))
        {
            return Ok(p.clone());
        }
        let ps = system("WindowsPowerShell/v1.0/powershell.exe");
        run(&ps,&["-NoProfile","-NonInteractive","-Command","[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; (Get-AppxPackage -Name OpenAI.Codex | Select-Object -First 1).InstallLocation"],&home(),"",15,None).ok()
   .map(|r|PathBuf::from(r.out).join("app/resources/codex.exe")).filter(|p|p.is_absolute()&&p.is_file()).or(env).unwrap_or_default()
    } else {
        let agy = home().join("tools/agy.exe");
        if agy.is_file() {
            agy
        } else {
            find("agy.exe").unwrap_or_else(|| {
                PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default())
                    .join("agy/bin/agy.exe")
            })
        }
    };
    ensure!(
        path.is_absolute()
            && path.is_file()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe")),
        "找不到 {}，请检查连接设置",
        NAMES[i]
    );
    Ok(path)
}
pub fn command(exe: &Path, dir: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.current_dir(dir)
        .creation_flags(HIDDEN)
        .env("NO_COLOR", "1");
    for key in [
        "CODEX_THREAD_ID",
        "CODEX_SESSION_ID",
        "CODEX_MCP_PARENT_PID",
        "CODEX_MCP_PARENT_BINDING",
        "CODEX_APP_TOOLS_PIPE_PATH",
        "CODEX_TOOL_CALL_ID",
        "CODEX_INTERNAL_ORIGINATOR_OVERRIDE",
        "CODEX_CI",
        "CODEX_PERMISSION_PROFILE",
        "CODEX_TASK_WORKSPACE_VERIFYING_IDENTITY",
    ] {
        cmd.env_remove(key);
    }
    cmd
}
pub struct Output {
    pub code: i32,
    pub out: String,
    pub err: String,
}
pub fn stopped(stop: Option<&AtomicBool>) -> bool {
    stop.is_some_and(|x| x.load(Ordering::Acquire))
}
pub fn run(
    exe: &Path,
    args: &[&str],
    dir: &Path,
    input: &str,
    seconds: u32,
    stop: Option<&AtomicBool>,
) -> Result<Output> {
    ensure!(!stopped(stop), "已中断");
    let mut child = command(exe, dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let (tx, rx) = mpsc::channel();
    for (i, mut pipe) in [
        Box::new(child.stdout.take().unwrap()) as Box<dyn Read + Send>,
        Box::new(child.stderr.take().unwrap()),
    ]
    .into_iter()
    .enumerate()
    {
        let tx = tx.clone();
        thread::spawn(move || {
            let mut b = vec![];
            let r = pipe.read_to_end(&mut b).map(|_| {
                String::from_utf8_lossy(&b)
                    .trim()
                    .trim_start_matches('\u{feff}')
                    .to_owned()
            });
            let _ = tx.send((i, r));
        });
    }
    drop(tx);
    let mut stdin = child.stdin.take().unwrap();
    let body = input.as_bytes().to_vec();
    thread::spawn(move || {
        let _ = stdin.write_all(&body);
    });
    let t = Instant::now();
    let code = loop {
        if let Some(s) = child.try_wait()? {
            break s.code().unwrap_or(-1);
        }
        if stopped(stop) || t.elapsed() >= Duration::from_secs(seconds.into()) {
            let _ = Command::new(system("taskkill.exe"))
                .args(["/T", "/F", "/PID", &child.id().to_string()])
                .creation_flags(HIDDEN)
                .output();
            let _ = child.kill();
            let _ = child.wait();
            bail!("已中断或等待响应超时，请检查连接")
        }
        thread::sleep(Duration::from_millis(100))
    };
    let mut buffers = [String::new(), String::new()];
    for _ in 0..2 {
        let (n, r) = rx
            .recv_timeout(Duration::from_secs(12))
            .context("命令输出管道未关闭")?;
        buffers[n] = r?
    }
    let [out, err] = buffers;
    Ok(Output { code, out, err })
}
pub fn probe(o: &Options, i: usize) -> Value {
    if o.settings(i).0 == "desktop" {
        return json!({"ok":true,"text":"等待桌面对话接入","path":""});
    }
    let result = (|| -> Result<Value> {
        let path = exe(o, i)?;
        let ok = run(
            &path,
            &["login", if i == 0 { "status" } else { "--status" }],
            &home(),
            "",
            30,
            None,
        )?
        .code
            == 0;
        let v = run(&path, &["--version"], &home(), "", 15, None)?;
        Ok(
            json!({"path":path,"version":v.out.lines().next().unwrap_or_default(),"ok":ok,"text":if ok{"已登录"}else{"需要登录"}}),
        )
    })();
    result.unwrap_or_else(|e| json!({"ok":false,"text":short(&e.to_string()),"path":""}))
}
pub fn parse_ag(t: &str) -> Result<(String, String)> {
    let mut result = None;
    for line in t.lines().filter(|s| s.trim_start().starts_with('{')) {
        let x: Value = serde_json::from_str(line)?;
        if x["event"] != "result" {
            continue;
        }
        let r = &x["result"];
        let status = field(r, "status");
        ensure!(
            matches!(status, "SUCCESS" | "OK" | "COMPLETED"),
            "Antigravity {status} {}",
            short(field(r, "error"))
        );
        result = Some((
            field(r, "response").to_string(),
            field(r, "conversation_id").to_string(),
        ))
    }
    result
        .filter(|r| !r.0.trim().is_empty())
        .context("Antigravity 未返回完整 result 事件")
}
pub fn model_args(o: &Options, i: usize) -> Vec<String> {
    let (_, m, e) = o.settings(i);
    let mut v = vec![];
    if !m.is_empty() {
        v.extend(["--model".to_string(), m.into()])
    }
    if !e.is_empty() {
        if i == 0 {
            v.extend(["-c".into(), format!("model_reasoning_effort={e}")])
        } else {
            v.extend(["--effort".into(), e.into()])
        }
    }
    v
}
pub fn conflict(id: &str, msg: &str, out: &str) -> bool {
    valid(id)
        && msg.contains("already has an active writer")
        && msg.to_lowercase().contains(id)
        && msg.contains("thread/resume")
        && !out.contains("thread.started")
        && !out.contains("turn.started")
}
#[derive(Debug)]
pub struct WriterConflict;
impl std::fmt::Display for WriterConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Codex 原会话已有写入进程")
    }
}
impl std::error::Error for WriterConflict {}
// The output file always stays with the task. Only the agent's work context changes.
pub(crate) fn project_context<'a>(
    j: &'a Job,
    i: usize,
    work: &'a Path,
    args: &mut Vec<&'a str>,
) -> &'a Path {
    if let Some(project) = &j.projects[i] {
        if i == 0 {
            return Path::new(&project.root);
        }
        if j.pins[i].is_empty() {
            args.extend(["--project", &project.id]);
        }
    }
    work
}
pub fn call(j: &Job, i: usize, body: &str, stop: &AtomicBool) -> Result<(String, String)> {
    let bin = exe(&j.options, i)?;
    let id = &j.pins[i];
    let fresh = id.is_empty();
    ensure!(
        fresh || crate::catalog::exists(id, i, "cli"),
        "指定会话已不可用，未发送"
    );
    let dir = j.seat(i)?.join("work");
    fs::create_dir_all(&dir)?;
    let filename = format!("final-{}.txt", uid());
    let result = dir.join(&filename);
    let result_path = result.to_string_lossy();
    let mut args: Vec<&str> = if i == 0 {
        vec![
            "exec",
            "--sandbox",
            "read-only",
            "--skip-git-repo-check",
            "--json",
            "--output-last-message",
            &result_path,
        ]
    } else {
        vec![
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--mode",
            "plan",
            "--disable-slash-commands",
        ]
    };
    let cwd = project_context(j, i, &dir, &mut args);
    let models = model_args(&j.options, i);
    args.extend(models.iter().map(String::as_str));
    if !fresh {
        args.extend([if i == 0 { "resume" } else { "--conversation" }, id])
    } else if i == 0 {
        args.push("--no-subagents")
    }
    let input = if i == 0 {
        args.push("-");
        body.into()
    } else {
        format!("{}\n", json!({"event":"user","message":{"content":body}}))
    };
    let res = (|| {
        let r = run(&bin, &args, cwd, &input, j.options.minutes * 60, Some(stop))?;
        if r.code != 0 {
            if i == 0 && !fresh && conflict(id, &format!("{}\n{}", r.err, r.out), &r.out) {
                return Err(anyhow!(WriterConflict));
            }
            let mut why = short(&r.err);
            if i == 1 && r.out.contains("\"result\"") {
                if let Err(e) = parse_ag(&r.out) {
                    why = e.to_string()
                }
            } else if i == 0 {
                for v in r
                    .out
                    .lines()
                    .filter_map(|l| serde_json::from_str::<Value>(l).ok())
                {
                    if v["type"] == "error" && !field(&v, "message").is_empty() {
                        why = short(field(&v, "message"))
                    }
                }
            }
            bail!(
                "退出码 {}。{}",
                r.code,
                if why.is_empty() {
                    "请检查账号、模型与连接状态"
                } else {
                    &why
                }
            )
        }
        if i == 1 {
            return parse_ag(&r.out);
        }
        let sess = r
            .out
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .find(|v| v["type"] == "thread.started")
            .context("Codex 未确认会话 ID")?;
        Ok((
            fs::read_to_string(&result).context("Codex 未写出最终答复")?,
            field(&sess, "thread_id").into(),
        ))
    })();
    if result.is_file() {
        let _ = fs::remove_file(result);
    }
    res
}
