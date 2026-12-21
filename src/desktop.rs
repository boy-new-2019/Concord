//! Native Windows shell. COM objects stay on the UI thread.
use crate::{
    app::App,
    bridge::wide,
    model::{home, uid},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    env,
    ffi::OsString,
    mem::{size_of, zeroed},
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::mpsc,
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::{
        Foundation::{HWND as Window, RECT as Bounds},
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
    },
    core::{Interface, PCWSTR, PWSTR},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::*, LibraryLoader::*, Memory::*},
    UI::{Controls::Dialogs::*, WindowsAndMessaging::*},
};
pub fn choose(hwnd: isize, filter: &str, save: Option<&Path>, many: bool) -> Result<Vec<PathBuf>> {
    let mut buf = vec![0u16; 65536];
    if let Some(p) = save {
        let a = wide(&p.to_string_lossy());
        ensure!(a.len() < buf.len(), "路径过长");
        buf[..a.len()].copy_from_slice(&a)
    }
    let filter = wide(filter);
    let ext = wide("md");
    unsafe {
        let mut d: OPENFILENAMEW = zeroed();
        d.lStructSize = size_of::<OPENFILENAMEW>() as _;
        d.hwndOwner = hwnd as _;
        d.lpstrFilter = filter.as_ptr();
        d.nFilterIndex = 1;
        d.lpstrFile = buf.as_mut_ptr();
        d.nMaxFile = buf.len() as _;
        d.Flags = OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if save.is_some() {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            }
            | if many { OFN_ALLOWMULTISELECT } else { 0 };
        let ok = if save.is_some() {
            d.lpstrDefExt = ext.as_ptr();
            GetSaveFileNameW(&mut d)
        } else {
            GetOpenFileNameW(&mut d)
        };
        if ok == 0 {
            ensure!(CommDlgExtendedError() == 0, "打开文件选择器失败");
            return Ok(vec![]);
        }
        let mut paths = buf
            .split(|u| *u == 0)
            .take_while(|p| !p.is_empty())
            .map(|p| PathBuf::from(OsString::from_wide(p)))
            .collect::<Vec<_>>();
        if save.is_some() && paths.len() == 1 {
            let ext = match d.nFilterIndex {
                2 => "docx",
                3 => "txt",
                _ => "md",
            };
            if paths[0].extension().is_none() {
                paths[0].set_extension(ext);
                ensure!(
                    !paths[0].exists(),
                    "同名文件已存在，请指定含扩展名的完整文件名并确认覆盖"
                );
            }
        }
        if paths.len() > 1 {
            let root = paths.remove(0);
            for p in &mut paths {
                *p = root.join(&p)
            }
        }
        Ok(paths)
    }
}
pub fn copy(hwnd: isize, text: &str) -> Result<()> {
    let data = wide(text);
    unsafe {
        ensure!(OpenClipboard(hwnd as _) != 0, "剪贴板正忙");
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        let mut ok = false;
        if !mem.is_null() {
            let ptr = GlobalLock(mem);
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast(), data.len());
                GlobalUnlock(mem);
                ok = EmptyClipboard() != 0 && !SetClipboardData(13, mem).is_null();
            }
            if !ok {
                GlobalFree(mem);
            }
        }
        CloseClipboard();
        ensure!(ok, "无法写入剪贴板")
    }
    Ok(())
}
fn html(reader: bool) -> String {
    let css = [
        include_str!("../ui/app.css"),
        include_str!("../ui/vendor/katex.embed.css"),
        include_str!("../ui/reader.css"),
        include_str!("../ui/concord.css"),
    ]
    .join("\n");
    let mut js = include_str!("../ui/app.js")
        .replace("/*SELECTION*/", include_str!("../ui/selection.js"))
        .replace("/*READER*/", include_str!("../ui/reader.js"))
        .replace("/*DIRECTION*/", include_str!("../ui/direction.js"));
    if cfg!(feature = "ui-test") {
        js.push_str(include_str!("../tests/ui.js"));
    }
    include_str!("../ui/index.html")
        .replace("__DUET_MODE__", if reader { "reader" } else { "main" })
        .replace("__NONCE__", &uid())
        .replace("/*LOGO*/", include_str!("../assets/concord.svg"))
        .replace("/*STYLE*/", &css)
        .replace("/*MD*/", include_str!("../ui/vendor/markdown.min.js"))
        .replace("/*KATEX*/", include_str!("../ui/vendor/katex.min.js"))
        .replace("/*SCRIPT*/", &js)
}
const CLOSE_REQUEST: u32 = WM_APP + 1;
unsafe extern "system" fn window_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_CLOSE => {
                PostMessageW(h, CLOSE_REQUEST, 0, 0);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            WM_GETMINMAXINFO => {
                let info = &mut *(l as *mut MINMAXINFO);
                let scale = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(h).max(96) as i32;
                info.ptMinTrackSize.x = (890 * scale / 96).min(GetSystemMetrics(SM_CXSCREEN));
                info.ptMinTrackSize.y = (610 * scale / 96).min(GetSystemMetrics(SM_CYSCREEN));
                0
            }
            _ => DefWindowProcW(h, msg, w, l),
        }
    }
}
pub fn message(text: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            wide("合议 · Concord").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}
fn window(reader: bool) -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = wide("ConcordDesktopV1");
        let mut wc: WNDCLASSW = zeroed();
        wc.hInstance = instance;
        wc.lpfnWndProc = Some(window_proc);
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.hIcon = LoadIconW(instance, 1usize as _);
        wc.hbrBackground = (windows_sys::Win32::Graphics::Gdi::COLOR_WINDOW + 1) as _;
        ensure!(RegisterClassW(&wc) != 0, "窗口注册失败");
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForSystem() as i32;
        let w = (1440 * dpi / 96).min(sw - 36);
        let h = (950 * dpi / 96).min(sh - 78);
        let title = wide(if reader {
            "合议 · Concord   /   只读阅读器"
        } else {
            "合议 · Concord"
        });
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            (sw - w) / 2,
            (sh - h) / 2,
            w,
            h,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        ensure!(!hwnd.is_null(), "窗口创建失败");
        Ok(hwnd)
    }
}
fn webview(
    hwnd: isize,
    tx: mpsc::Sender<Value>,
) -> Result<(ICoreWebView2Controller, ICoreWebView2)> {
    let folder = PathBuf::from(env::var_os("LOCALAPPDATA").context("缺少本地应用目录")?)
        .join("Concord")
        .join(if cfg!(feature = "ui-test") {
            "QA"
        } else {
            "WebView"
        });
    let folder = wide(&folder.to_string_lossy());
    let (send, rx) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                PCWSTR(folder.as_ptr()),
                None,
                &cb,
            )
            .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |r, environment| {
            r?;
            let _ = send.send(environment);
            Ok(())
        }),
    )
    .map_err(|e| anyhow::anyhow!("WebView2 初始化失败 {e}"))?;
    let env = rx.recv()?.context("缺少 WebView2 运行时")?;
    let (send, rx) = mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| unsafe {
            env.CreateCoreWebView2Controller(Window(hwnd as _), &cb)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |r, c| {
            r?;
            let _ = send.send(c);
            Ok(())
        }),
    )
    .map_err(|e| anyhow::anyhow!("WebView2 控制器初始化失败 {e}"))?;
    let ctrl = rx.recv()?.context("WebView2 窗口创建失败")?;
    unsafe {
        let web = ctrl.CoreWebView2()?;
        let opt = web.Settings()?;
        opt.SetAreDefaultContextMenusEnabled(false)?;
        opt.SetAreDevToolsEnabled(false)?;
        opt.SetAreDefaultScriptDialogsEnabled(false)?;
        opt.SetIsStatusBarEnabled(false)?;
        opt.SetIsZoomControlEnabled(false)?;
        opt.SetIsWebMessageEnabled(true)?;
        opt.SetAreHostObjectsAllowed(false)?;
        opt.cast::<ICoreWebView2Settings3>()?
            .SetAreBrowserAcceleratorKeysEnabled(false)?;
        let mut key = 0;
        web.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, a| {
                if let Some(a) = a {
                    a.SetHandled(true)?
                }
                Ok(())
            })),
            &mut key,
        )?;
        web.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, a| {
                if let Some(a) = a {
                    a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?
                }
                Ok(())
            })),
            &mut key,
        )?;
        // NavigateToString can present the first navigation as an internal data URI.
        // No second document, including another data URI, can access the host.
        let first = std::cell::Cell::new(true);
        web.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    let mut p = PWSTR::null();
                    a.Uri(&mut p)?;
                    let uri = CoTaskMemPWSTR::from(p).to_string();
                    if !first.replace(false)
                        || !(uri == "about:blank" || uri.starts_with("data:text/html"))
                    {
                        a.SetCancel(true)?
                    }
                }
                Ok(())
            })),
            &mut key,
        )?;
        web.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let mut origin = PWSTR::null();
                    a.Source(&mut origin)?;
                    let url = CoTaskMemPWSTR::from(origin).to_string();
                    if url != "about:blank" && !url.starts_with("data:text/html") {
                        return Ok(());
                    }
                    let mut ptr = PWSTR::null();
                    a.WebMessageAsJson(&mut ptr)?;
                    if let Ok(v) = serde_json::from_str(&CoTaskMemPWSTR::from(ptr).to_string()) {
                        let _ = tx.send(v);
                    }
                }
                Ok(())
            })),
            &mut key,
        )?;
        ctrl.SetIsVisible(true)?;
        Ok((ctrl, web))
    }
}

#[cfg(feature = "ui-test")]
fn capture(web: &ICoreWebView2, name: &str) -> Result<()> {
    use windows::Win32::System::Com::IStream;
    #[link(name = "shlwapi", kind = "raw-dylib")]
    unsafe extern "system" {
        fn SHCreateStreamOnFileEx(
            p: *const u16,
            mode: u32,
            attr: u32,
            create: i32,
            template: *mut std::ffi::c_void,
            out: *mut *mut std::ffi::c_void,
        ) -> i32;
    }
    ensure!(
        name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
        "无效文件名"
    );
    let path = wide(&home().join(format!("{name}.png")).to_string_lossy());
    let mut p = null_mut();
    let stream = unsafe {
        ensure!(
            SHCreateStreamOnFileEx(path.as_ptr(), 0x1011, 0, 1, null_mut(), &mut p) >= 0,
            "无法写入截图"
        );
        IStream::from_raw(p)
    };
    let web = web.clone();
    CapturePreviewCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| unsafe {
            web.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &stream, &cb)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(|r| {
            r?;
            Ok(())
        }),
    )
    .map_err(|e| anyhow::anyhow!("截图失败 {e}"))?;
    Ok(())
}
pub fn run(reader: bool) -> Result<()> {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    // A second viewer is harmless, but two coordinators must not resume the same job.
    let _guard = if reader {
        None
    } else {
        Some(
            OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .share_mode(0)
                .open(home().join(".concord.lock"))
                .context("合议已启动或当前目录不可写")?,
        )
    };
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    let h = window(reader)?;
    let (tx, rx) = mpsc::channel();
    let (out, messages) = mpsc::channel();
    let mut app = App::new(h as isize, reader, out)?;
    let (ctrl, web) = webview(h as isize, tx)?;
    let mut old = (0, 0);
    unsafe {
        ShowWindow(h, if reader { SW_MAXIMIZE } else { SW_SHOW });
        let page = wide(&html(reader));
        web.NavigateToString(PCWSTR(page.as_ptr()))?;
        SetTimer(h, 1, 40, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == CLOSE_REQUEST && msg.hwnd == h {
                let (running, queued) = app.tasks.counts();
                if running == 0 && queued == 0 {
                    break;
                }
                if !app.quitting
                    && MessageBoxW(
                        h,
                        wide(&format!("正在运行 {running} 个任务，排队 {queued} 个。中断所有运行任务并退出吗？排队任务将暂停，已完成的答复会保留。")).as_ptr(),
                        wide("合议").as_ptr(),
                        MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                    ) == IDYES
                {
                    app.quitting = true;
                    app.tasks.stop_all()
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if msg.message != WM_TIMER && msg.message != WM_SIZE {
                continue;
            }
            let mut rect = RECT::default();
            GetClientRect(h, &mut rect);
            if rect.right > 0 && rect.bottom > 0 && old != (rect.right, rect.bottom) {
                old = (rect.right, rect.bottom);
                ctrl.SetBounds(Bounds {
                    left: 0,
                    top: 0,
                    right: rect.right,
                    bottom: rect.bottom,
                })?;
            }
            for v in rx.try_iter() {
                #[cfg(feature = "ui-test")]
                match crate::model::field(&v, "cmd") {
                    "shot" => {
                        capture(&web, crate::model::field(&v, "name"))?;
                        continue;
                    }
                    "testSize" => {
                        SetWindowPos(
                            h,
                            null_mut(),
                            0,
                            0,
                            v["w"].as_i64().unwrap() as _,
                            v["h"].as_i64().unwrap() as _,
                            SWP_NOMOVE | SWP_NOZORDER,
                        );
                        continue;
                    }
                    "testDone" => {
                        std::fs::write(home().join("ui.log"), crate::model::field(&v, "result"))?;
                        PostMessageW(h, WM_CLOSE, 0, 0);
                        continue;
                    }
                    _ => (),
                }
                if let Err(e) = app.dispatch(v) {
                    app.send("error", json!(crate::process::short(&format!("{e:#}"))))
                }
            }
            app.tick();
            for (kind, data) in messages.try_iter() {
                if kind == "idle" {
                    app.idle(crate::model::field(&data, "id"), data["finished"] == true);
                    if app.quitting && app.tasks.counts() == (0, 0) {
                        PostMessageW(h, WM_CLOSE, 0, 0);
                    }
                }
                let raw = wide(&json!({"kind":kind,"data":data}).to_string());
                web.PostWebMessageAsJson(PCWSTR(raw.as_ptr()))?;
            }
        }
        KillTimer(h, 1);
        ctrl.Close()?;
        DestroyWindow(h);
    }
    Ok(())
}
