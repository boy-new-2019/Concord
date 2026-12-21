use crate::model::*;
use anyhow::{Context, Result, anyhow, bail, ensure};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Write},
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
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
// A CLI helper may outlive the process and keep a copy of its pipe open.
// Read only the available bytes, and make a last pass *after* try_wait.
// Each stream has exactly one reader. No descendant EOF is required.
fn drain(pipe: &mut (impl Read + AsRawHandle), bytes: &mut Vec<u8>) -> std::io::Result<bool> {
    use std::ptr::null_mut;
    use windows_sys::Win32::{
        Foundation::{ERROR_BROKEN_PIPE, ERROR_NO_DATA, ERROR_PIPE_NOT_CONNECTED},
        System::Pipes::PeekNamedPipe,
    };
    let mut available = 0;
    if unsafe {
        PeekNamedPipe(
            pipe.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            &mut available,
            null_mut(),
        )
    } == 0
    {
        let e = std::io::Error::last_os_error();
        if matches!(
            e.raw_os_error().map(|n| n as u32),
            Some(ERROR_BROKEN_PIPE | ERROR_PIPE_NOT_CONNECTED | ERROR_NO_DATA)
        ) {
            return Ok(false);
        }
        return Err(e);
    }
    if available == 0 {
        return Ok(false);
    }
    let start = bytes.len();
    bytes.resize(start + available as usize, 0);
    pipe.read_exact(&mut bytes[start..])?;
    Ok(true)
}
#[cfg(test)]
#[test]
fn output_does_not_wait_for_inherited_pipe_handles() {
    use std::{os::windows::io::FromRawHandle, ptr::null_mut};
    use windows_sys::Win32::System::Pipes::CreatePipe;
    let (mut r, mut w) = (null_mut(), null_mut());
    let (mut input, mut output) = unsafe {
        assert_ne!(CreatePipe(&mut r, &mut w, std::ptr::null(), 0), 0);
        (fs::File::from_raw_handle(r), fs::File::from_raw_handle(w))
    };
    let inherited = output.try_clone().unwrap();
    let mut bytes = vec![];
    assert!(!drain(&mut input, &mut bytes).unwrap());
    let payload = "并行测试 · final\n".as_bytes();
    output.write_all(&payload[..2]).unwrap();
    assert!(drain(&mut input, &mut bytes).unwrap());
    output.write_all(&payload[2..]).unwrap();
    drop(output);
    assert!(drain(&mut input, &mut bytes).unwrap());
    assert_eq!(decode(&bytes), "并行测试 · final");
    assert!(!drain(&mut input, &mut bytes).unwrap());
    drop(inherited);
    assert!(!drain(&mut input, &mut bytes).unwrap());
}
fn decode(b: &[u8]) -> String {
    String::from_utf8_lossy(b)
        .trim()
        .trim_start_matches('\u{feff}')
        .to_owned()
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
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut stdin = child.stdin.take().unwrap();
    let body = input.as_bytes().to_vec();
    thread::spawn(move || {
        let _ = stdin.write_all(&body);
    });
    let t = Instant::now();
    let code = loop {
        let status = child.try_wait()?;
        let activity =
            drain(&mut stdout, &mut out).and_then(|a| drain(&mut stderr, &mut err).map(|b| a || b));
        let activity = match activity {
            Ok(read) => read,
            Err(e) => {
                if status.is_none() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                return Err(e).context("读取命令输出失败");
            }
        };
        if let Some(s) = status {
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
        if !activity {
            thread::sleep(Duration::from_millis(45))
        }
    };
    let out = decode(&out);
    let err = decode(&err);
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
    if crate::projects::desktop(j, i) {
        ensure!(i == 0 && !fresh, "桌面会话未完成绑定，未改用 CLI 新建");
        crate::projects::verify_codex(j.projects[i].as_ref().unwrap(), id)?;
    }
    let dir = j.seat(i)?.join("work");
    fs::create_dir_all(&dir)?;
    let filename = format!("final-{}.txt", uid());
    let result = dir.join(&filename);
    let result_path = result.to_string_lossy();
    let mut args: Vec<&str> = if i == 0 {
        vec![
            "exec",
            "--sandbox",
            j.sandbox(),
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
    let mut cwd = project_context(j, i, &dir, &mut args);
    if i == 0
        && let Some(w) = j.workspace()
    {
        crate::direction::validate_workspace(j)?;
        cwd = Path::new(&w.root);
    }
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
