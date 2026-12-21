#![windows_subsystem = "windows"]
mod app;
mod bridge;
mod catalog;
mod desktop;
mod direction;
mod files;
mod model;
mod process;
mod projects;
mod queue;
mod runner;
mod scheduler;
#[cfg(test)]
mod tests;

fn start() -> anyhow::Result<()> {
    let arg = std::env::args().nth(1);
    if !cfg!(feature = "ui-test") && arg.as_deref() == Some("--reader") {
        if let Some(p) = std::env::args_os().nth(2) {
            model::select_reader_directory(p.into())?
        }
    }
    if cfg!(feature = "ui-test") {
        anyhow::ensure!(
            model::home().join(".isolated-ui-test").is_file(),
            "测试版仅限隔离目录"
        );
        return desktop::run(arg.as_deref() == Some("--reader"));
    }
    match arg.as_deref() {
        Some("--ag-bridge") => bridge::listen(),
        Some("--register") => bridge::register(),
        Some("--reader") => desktop::run(true),
        None => desktop::run(false),
        _ => anyhow::bail!("未知参数"),
    }
}
fn main() {
    if let Err(e) = start() {
        if cfg!(feature = "ui-test") {
            let _ = std::fs::write(model::home().join("ui.log"), format!("ERROR {e:#}"));
        } else if std::env::args().nth(1).as_deref() != Some("--ag-bridge") {
            desktop::message(&format!("{e:#}"))
        }
        std::process::exit(1)
    }
}
