use crate::windows_data::{self, CopyItem};
use crate::{
    Island, NAME,
    agents::Scanner,
    desktop::{Clip, Desktop, Page},
    media::{self, Media},
};
use rune::OverlayHandle;
use std::{
    cell::RefCell,
    ffi::OsString,
    fs,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{DataExchange::*, Ole::RevokeDragDrop, Power::*, Threading::*},
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

#[derive(Default)]
pub struct FramePacer {
    timer: Option<std::os::windows::io::OwnedHandle>,
    last: Option<Instant>,
}

impl FramePacer {
    pub fn pace(&mut self) {
        use std::os::windows::io::{AsRawHandle, FromRawHandle};
        const PERIOD: Duration = Duration::from_nanos(1_000_000_000 / 120);
        if let Some(remaining) = self
            .last
            .and_then(|last| PERIOD.checked_sub(last.elapsed()))
            && remaining >= Duration::from_micros(100)
        {
            unsafe {
                if self.timer.is_none() {
                    let handle = CreateWaitableTimerExW(
                        null(),
                        null(),
                        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                        TIMER_ALL_ACCESS,
                    );
                    if !handle.is_null() {
                        self.timer =
                            Some(std::os::windows::io::OwnedHandle::from_raw_handle(handle));
                    }
                }
                let due = -(remaining.as_nanos() as i64 / 100);
                if let Some(timer) = &self.timer
                    && SetWaitableTimer(timer.as_raw_handle(), &due, 0, None, null(), 0) != 0
                {
                    WaitForSingleObject(timer.as_raw_handle(), 10);
                } else {
                    thread::sleep(remaining);
                }
            }
        }
        self.last = Some(Instant::now());
    }
}

pub const KEYS: &[(&str, u32, u32)] = &[
    ("Off", 0, 0),
    ("Ctrl + Alt + Space", MOD_CONTROL | MOD_ALT, 32),
    ("Ctrl + Alt + K", MOD_CONTROL | MOD_ALT, 75),
    ("Alt + Space", MOD_ALT, 32),
    ("Ctrl + Alt + M", MOD_CONTROL | MOD_ALT, 77),
    ("Ctrl + Alt + T", MOD_CONTROL | MOD_ALT, 84),
    ("Ctrl + Alt + J", MOD_CONTROL | MOD_ALT, 74),
    ("Ctrl + Alt + I", MOD_CONTROL | MOD_ALT, 73),
];
pub enum MediaKind {
    Image,
    Video,
}
pub fn media_kind(path: &Path) -> Option<MediaKind> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "webp" | "avif" | "heic" | "png" | "bmp" | "gif" | "tif" | "tiff" => {
            Some(MediaKind::Image)
        }
        "mov" | "mkv" | "avi" | "webm" | "mp4" | "m4v" | "wmv" => Some(MediaKind::Video),
        _ => None,
    }
}
pub enum Command {
    Thumbnails(Vec<PathBuf>),
    History(u64),
    Camera(std::sync::Arc<std::sync::atomic::AtomicBool>),
    OnlineLyrics(u64, String, String, u64),
    Playback(usize),
    Files,
}
enum Event {
    Hotkey(usize),
    Binding(u32, u32),
    DragError,
    Files(Vec<PathBuf>),
    Clipboard,
}
thread_local! { static EVENTS:RefCell<Vec<Event>>=const {RefCell::new(Vec::new())}; }
thread_local! { static WAKE:RefCell<Option<rune::Waker>>=const {RefCell::new(None)}; }
pub fn install_wake(wake: rune::Waker) {
    WAKE.set(Some(wake));
}
thread_local! { static RECORD:std::cell::Cell<bool>=const {std::cell::Cell::new(false)}; }
thread_local! { static OUTGOING:RefCell<Option<PathBuf>>=const {RefCell::new(None)}; }
const BEGIN_DRAG: u32 = WM_APP + 0x5d1;

pub fn drag_file(desk: &Desktop, path: &Path) {
    if desk.verify || !path.exists() {
        return;
    }
    OUTGOING.replace(Some(path.to_owned()));
    unsafe {
        PostMessageW(desk.window as HWND, BEGIN_DRAG, 0, 0);
    }
}

fn shell_item(path: &Path) -> windows::core::Result<windows::Win32::System::Com::IDataObject> {
    use windows::{
        Win32::UI::Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName},
        core::HSTRING,
    };
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
        item.BindToHandler(None, &BHID_DataObject)
    }
}

fn shell_drag(hwnd: HWND, path: &Path) -> windows::core::Result<()> {
    use windows::Win32::{
        System::Ole::{DROPEFFECT_COPY, OleInitialize, OleUninitialize},
        UI::Shell::SHDoDragDrop,
    };
    unsafe {
        OleInitialize(None)?;
        let result = (|| {
            let data = shell_item(path)?;
            SHDoDragDrop(
                Some(windows::Win32::Foundation::HWND(hwnd)),
                &data,
                None,
                DROPEFFECT_COPY,
            )?;
            Ok(())
        })();
        OleUninitialize();
        result
    }
}

pub struct Instance(HANDLE);
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
pub fn instance(verify: bool) -> Option<Instance> {
    let name = if verify {
        windows_sys::w!("Local\\OpenIsland.Rune.Verify")
    } else {
        windows_sys::w!("Local\\OpenIsland.Desktop")
    };
    unsafe {
        let handle = CreateMutexW(null(), 0, name);
        if handle.is_null() {
            return None;
        }
        let guard = Instance(handle);
        (GetLastError() != ERROR_ALREADY_EXISTS).then_some(guard)
    }
}

pub fn chime(verify: bool) {
    if !verify {
        thread::spawn(|| unsafe {
            windows_sys::Win32::System::Diagnostics::Debug::Beep(840, 240);
        });
    }
}

pub fn launch(target: &str) -> bool {
    let target: Vec<_> = target.encode_utf16().chain([0]).collect();
    unsafe {
        ShellExecuteW(
            null_mut(),
            null(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        ) as isize
            > 32
    }
}

pub fn defaults() -> Vec<(String, String)> {
    [
        ("File Explorer", "explorer.exe"),
        ("Calculator", "calc.exe"),
        ("Windows Settings", "ms-settings:"),
        ("Camera", "microsoft.windows.camera:"),
    ]
    .into_iter()
    .map(|(name, path)| (name.into(), path.into()))
    .collect()
}

fn apps() -> Vec<(String, String)> {
    fn visit(path: &Path, items: &mut Vec<(String, String)>) {
        let Ok(entries) = fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                visit(&path, items);
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
            {
                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                if !items
                    .iter()
                    .any(|(title, _)| title.eq_ignore_ascii_case(&name))
                {
                    items.push((name.into_owned(), path.to_string_lossy().into_owned()));
                }
            }
        }
    }
    let mut items = defaults();
    for variable in ["APPDATA", "ProgramData"] {
        if let Some(base) = std::env::var_os(variable) {
            visit(
                &PathBuf::from(base).join("Microsoft/Windows/Start Menu/Programs"),
                &mut items,
            );
        }
    }
    items[4..].sort();
    items
}

pub fn activate(window: isize) {
    unsafe {
        let hwnd = window as HWND;
        if SetForegroundWindow(hwnd) != 0 {
            SetFocus(hwnd);
        }
    }
}

unsafe extern "system" fn find_window(hwnd: HWND, data: LPARAM) -> i32 {
    let mut buffer = [0u16; 64];
    unsafe {
        let len = GetWindowTextW(hwnd, buffer.as_mut_ptr(), 64) as usize;
        if String::from_utf16_lossy(&buffer[..len]) == NAME {
            *(data as *mut isize) = hwnd as isize;
            return 0;
        }
    }
    1
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    first: WPARAM,
    second: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        match message {
            BEGIN_DRAG => {
                if let Some(path) = OUTGOING.take()
                    && GetKeyState(VK_LBUTTON as i32) < 0
                    && shell_drag(hwnd, &path).is_err()
                {
                    EVENTS.with_borrow_mut(|events| events.push(Event::DragError));
                }
            }
            WM_KILLFOCUS if RECORD.replace(false) => {
                EVENTS.with_borrow_mut(|events| events.push(Event::Binding(0, 27)));
                return DefSubclassProc(hwnd, message, first, second);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if RECORD.get() => {
                let key = first as u32;
                if !matches!(key,16..=18|91|92|160..=165) && second & (1 << 30) == 0 {
                    let mut mods = 0;
                    for (flag, vk) in [
                        (MOD_CONTROL, VK_CONTROL),
                        (MOD_SHIFT, VK_SHIFT),
                        (MOD_ALT, VK_MENU),
                        (MOD_WIN, VK_LWIN),
                        (MOD_WIN, VK_RWIN),
                    ] {
                        if GetKeyState(vk as i32) < 0 {
                            mods |= flag;
                        }
                    }
                    EVENTS.with_borrow_mut(|events| events.push(Event::Binding(mods, key)));
                }
            }
            WM_HOTKEY if (1..=6).contains(&first) => {
                EVENTS.with_borrow_mut(|events| events.push(Event::Hotkey(first - 1)))
            }
            WM_CLIPBOARDUPDATE => EVENTS.with_borrow_mut(|events| events.push(Event::Clipboard)),
            WM_DROPFILES => {
                let drop = first as HDROP;
                let mut files = Vec::new();
                for index in 0..DragQueryFileW(drop, u32::MAX, null_mut(), 0) {
                    let len = DragQueryFileW(drop, index, null_mut(), 0);
                    let mut buffer = vec![0; len as usize + 1];
                    if len > 0 && DragQueryFileW(drop, index, buffer.as_mut_ptr(), len + 1) == len {
                        files.push(OsString::from_wide(&buffer[..len as usize]).into());
                    }
                }
                DragFinish(drop);
                EVENTS.with_borrow_mut(|events| events.push(Event::Files(files)));
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(hwnd, Some(window_proc), id);
                return DefSubclassProc(hwnd, message, first, second);
            }
            _ => return DefSubclassProc(hwnd, message, first, second),
        }
    }
    WAKE.with_borrow(|wake| {
        if let Some(wake) = wake {
            wake()
        }
    });
    0
}

pub fn register(desk: &mut Desktop) {
    if desk.verify || desk.window == 0 {
        return;
    }
    let hwnd = desk.window as HWND;
    unsafe {
        for id in 1..=desk.settings.shortcuts.len() as i32 {
            UnregisterHotKey(hwnd, id);
        }
        for (index, &key) in desk.settings.shortcuts.iter().enumerate() {
            let (_, default_mods, default_key) = KEYS[key];
            let (mods, code) = desk.settings.bindings[index].unwrap_or((default_mods, default_key));
            desk.unavailable[index] =
                code != 0 && RegisterHotKey(hwnd, index as i32 + 1, mods | MOD_NOREPEAT, code) == 0;
        }
    }
}

pub fn valid_binding(mods: u32, key: u32) -> bool {
    mods <= 15
        && (mods & (MOD_ALT | MOD_CONTROL | MOD_WIN) != 0 || (112..=135).contains(&key))
        && matches!(key,8|9|13|32..=40|45..=57|65..=90|96..=135|186..=192|219..=222)
}

pub fn binding_label(desk: &Desktop, index: usize) -> String {
    if desk.recording == Some(index) {
        return "Press keys...".into();
    }
    let Some((mods, key)) = desk.settings.bindings[index] else {
        return KEYS[desk.settings.shortcuts[index]].0.into();
    };
    let mut parts = Vec::new();
    for (flag, name) in [
        (MOD_CONTROL, "Ctrl"),
        (MOD_ALT, "Alt"),
        (MOD_SHIFT, "Shift"),
        (MOD_WIN, "Win"),
    ] {
        if mods & flag != 0 {
            parts.push(name.to_owned());
        }
    }
    let mut name = [0u16; 64];
    let count = unsafe {
        GetKeyNameTextW(
            (MapVirtualKeyW(key, MAPVK_VK_TO_VSC) << 16) as i32,
            name.as_mut_ptr(),
            64,
        )
    };
    parts.push(if count > 0 {
        String::from_utf16_lossy(&name[..count as usize])
    } else {
        format!("VK {key}")
    });
    parts.join(" + ")
}

pub fn record(desk: &mut Desktop, index: Option<usize>) {
    desk.recording = index;
    RECORD.set(index.is_some() && !desk.verify);
    if index.is_some() && !desk.verify {
        activate(desk.window);
    }
}

fn bind(desk: &mut Desktop, mods: u32, key: u32) {
    let Some(index) = desk.recording else { return };
    record(desk, None);
    if key == 27 {
        return;
    }
    let clear = mods == 0 && matches!(key, 8 | 46);
    if !clear && !valid_binding(mods, key) {
        desk.notify("Use Ctrl, Alt, Win or a function key");
        return;
    }
    let old = desk.settings.clone();
    let previous_errors = desk.unavailable;
    if !clear
        && old.shortcuts.iter().enumerate().any(|(slot, &preset)| {
            let (_, flags, vk) = KEYS[preset];
            slot != index && old.bindings[slot].unwrap_or((flags, vk)) == (mods, key)
        })
    {
        desk.notify("Shortcut already in use");
        return;
    }
    desk.settings.shortcuts[index] = 0;
    desk.settings.bindings[index] = (!clear).then_some((mods, key));
    register(desk);
    if desk.unavailable[index]
        || desk
            .unavailable
            .iter()
            .zip(previous_errors)
            .any(|(&failed, before)| failed && !before)
    {
        desk.settings = old;
        register(desk);
        desk.notify("Shortcut unavailable");
    } else {
        desk.persist();
    }
}

pub fn toggle_clipboard(desk: &mut Desktop) {
    let hwnd = desk.window as HWND;
    if desk.clipboard {
        if !desk.verify {
            unsafe {
                RemoveClipboardFormatListener(hwnd);
            }
        }
        desk.clear_copies();
        desk.offset = 0;
        desk.inputs[crate::desktop::FILTER].replace_text("");
        desk.clipboard = false;
    } else {
        desk.clipboard = desk.verify || unsafe { AddClipboardFormatListener(hwnd) != 0 };
        if !desk.clipboard {
            desk.notify("Clipboard unavailable");
            return;
        } else {
            desk.read_pins();
            if !desk.verify {
                desk.send(Command::History(desk.clip_generation));
            }
        }
    }
    if desk.settings.clipboard_history != desk.clipboard {
        desk.settings.clipboard_history = desk.clipboard;
        desk.persist();
    }
}

fn capture_clip(desk: &mut Desktop) {
    if !desk.clipboard || desk.verify {
        return;
    }
    let Ok(mut clipboard) = arboard::Clipboard::new() else {
        return;
    };
    if let Ok(text) = clipboard.get_text() {
        insert_copy(desk, CopyItem::Text(text));
    } else if let Ok(image) = clipboard.get_image() {
        insert_copy(desk, CopyItem::Picture(image.to_owned_img()));
    }
}
fn insert_copy(desk: &mut Desktop, copy: CopyItem) {
    let item = match copy {
        CopyItem::Text(text) => {
            if text.trim().is_empty() || text.len() > 8192 {
                return;
            }
            if desk.clips[..desk.pinned_count]
                .iter()
                .any(|clip| matches!(clip,Clip::Text(existing) if existing==&text))
            {
                return;
            }
            desk.clips
                .retain(|item| !matches!(item, Clip::Text(existing) if existing==&text));
            Clip::Text(text)
        }
        CopyItem::Picture(image) => {
            if image.width.saturating_mul(image.height) > 2_000_000 {
                return;
            }
            let Some(cache) = &desk.images else { return };
            let mut images = 0;
            for clip in &desk.clips[..desk.pinned_count] {
                if let Clip::Picture(existing, _) = clip {
                    if existing.bytes == image.bytes {
                        return;
                    }
                    images += 1;
                }
            }
            if images >= 3 {
                return;
            }
            images = 0;
            desk.clips.retain(|item| match item {
                Clip::Picture(existing, _) => {
                    if image.bytes == existing.bytes {
                        return false;
                    }
                    images += 1;
                    images < 3
                }
                _ => true,
            });
            let preview = cache.rgba(
                image.width as u32,
                image.height as u32,
                image.bytes.to_vec(),
            );
            Clip::Picture(image, preview)
        }
    };
    desk.clips.insert(desk.pinned_count, item);
    desk.clips.truncate(12);
    if desk.page == Page::Clips {
        desk.offset = 0;
    }
}

pub fn copy_clip(desk: &mut Desktop, index: usize) {
    if desk.verify {
        return;
    }
    let Some(item) = desk.clips.get(index) else {
        return;
    };
    let result = arboard::Clipboard::new().and_then(|mut clipboard| match item {
        Clip::Text(text) => clipboard.set_text(text.as_str()),
        Clip::Picture(image, _) => clipboard.set_image(image.to_owned_img()),
    });
    desk.notify(if result.is_ok() {
        "Copied"
    } else {
        "Clipboard unavailable"
    });
}

fn pick_color() -> Option<String> {
    unsafe {
        let mut point = POINT::default();
        if GetCursorPos(&mut point) == 0 {
            return None;
        }
        let dc = GetDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let rgb = GetPixel(dc, point.x, point.y);
        ReleaseDC(null_mut(), dc);
        if rgb == u32::MAX {
            return None;
        }
        let text = format!(
            "#{:02X}{:02X}{:02X}",
            rgb & 255,
            (rgb >> 8) & 255,
            (rgb >> 16) & 255
        );
        arboard::Clipboard::new()
            .ok()?
            .set_text(text.as_str())
            .ok()?;
        Some(text)
    }
}

pub fn pointer_inside(window: isize, size: (f32, f32)) -> Option<bool> {
    unsafe {
        let mut rect = RECT::default();
        let mut cursor = POINT::default();
        if GetWindowRect(window as HWND, &mut rect) == 0
            || GetCursorPos(&mut cursor) == 0
            || GetAsyncKeyState(VK_LBUTTON as i32) < 0
            || rect.right <= rect.left
        {
            return None;
        }
        let scale = (rect.right - rect.left) as f32 / crate::WINDOW.0;
        let x = (cursor.x - rect.left) as f32 / scale - crate::WINDOW.0 / 2.;
        let y = (cursor.y - rect.top) as f32 / scale;
        Some(x >= -size.0 / 2. && x < size.0 / 2. && y >= 0. && y < size.1)
    }
}

pub fn events(s: &mut Island, tx: &mut rune::Tx) -> bool {
    let events = EVENTS.take();
    let mut changed = !events.is_empty();
    for event in events {
        match event {
            Event::Hotkey(id) => {
                tx.instant();
                s.shortcut(id)
            }
            Event::Binding(mods, key) => bind(&mut s.desk, mods, key),
            Event::DragError => s.desk.notify("Could not drag file"),
            Event::Files(files) => {
                s.show(Page::Files);
                s.desk.add_files(files);
            }
            Event::Clipboard => capture_clip(&mut s.desk),
        }
    }
    if s.desk.pick_at.is_some_and(|at| Instant::now() >= at) {
        s.desk.pick_at = None;
        s.show(Page::Search);
        s.desk.notify(pick_color().map_or_else(
            || "Could not copy color".into(),
            |value| format!("Copied {value}"),
        ));
        changed = true;
    }
    changed
}

fn fullscreen() -> bool {
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() || window == GetShellWindow() || IsZoomed(window) != 0 {
            return false;
        }
        let mut bounds = RECT::default();
        let mut origin = POINT::default();
        GetClientRect(window, &mut bounds) != 0
            && ClientToScreen(window, &mut origin) != 0
            && origin.x == 0
            && origin.y == 0
            && bounds.right >= GetSystemMetrics(SM_CXSCREEN)
            && bounds.bottom >= GetSystemMetrics(SM_CYSCREEN)
    }
}

fn battery() -> String {
    let mut info = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut info) } != 0
        && info.BatteryLifePercent <= 100
        && info.BatteryFlag & 128 == 0
    {
        format!(
            "{}%{}",
            info.BatteryLifePercent,
            if info.ACLineStatus == 1 { " +" } else { "" }
        )
    } else {
        String::new()
    }
}

pub fn start(pill: OverlayHandle<Island>, verify: bool) {
    let (send, receive) = mpsc::channel();
    pill.update(move |s, tx| {
        let mut window = 0isize;
        unsafe {
            EnumThreadWindows(
                GetCurrentThreadId(),
                Some(find_window),
                &mut window as *mut _ as isize,
            );
            if window == 0 || SetWindowSubclass(window as HWND, Some(window_proc), 1, 0) == 0 {
                s.desk.notify("Windows controls unavailable");
                return;
            }
            RevokeDragDrop(window as HWND);
            DragAcceptFiles(window as HWND, 1);
        }
        s.desk.window = window;
        s.desk.service = Some(send);
        register(&mut s.desk);
        if !verify && s.desk.settings.clipboard_history && !s.desk.clipboard {
            toggle_clipboard(&mut s.desk);
        }
        tx.wake_after(Duration::ZERO);
    });
    if verify {
        return;
    }
    crate::devices::audio(pill.clone());
    let captions = crate::captions::start(pill.clone());
    pill.update(move |state, _| state.desk.captions = Some(captions));
    let worker = pill.clone();
    let monitor = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let shared = monitor.clone();
    pill.update(move |state, _| state.desk.monitor = shared);
    thread::spawn(move || {
        let mut gpu = crate::gpu::Meter::default();
        let items = apps();
        worker.update(move |s, _| s.desk.apps = items);
        let mut scanner = Scanner::default();
        let report = std::env::var_os("OPENISLAND_PROFILE").is_some();
        loop {
            let (agents, mut system) = scanner.scan();
            system[1] = gpu.sample(monitor.load(std::sync::atomic::Ordering::Relaxed));
            let power = battery();
            let frames = report.then(|| worker.surface_stats().totals);
            worker.update_if(move |s, _| {
                if let Some(stats) = frames {
                    eprintln!(
                        "surface {} {} {} {} {} {} {}",
                        stats.presents,
                        stats.redraws,
                        stats.failed(),
                        s.open,
                        s.desk.track.playing,
                        s.desk.agents.iter().any(|row| row.state == "Working"),
                        s.desk.beat
                    );
                }
                let changed = if s.open {
                    s.desk.battery != power
                        || (s.desk.page == Page::Agents && s.desk.agents != agents)
                        || (s.desk.page == Page::Home
                            && s.desk.settings.widget == 3
                            && s.desk.system != system)
                } else {
                    s.desk
                        .agents
                        .first()
                        .map(|agent| (&agent.provider, &agent.state))
                        != agents.first().map(|agent| (&agent.provider, &agent.state))
                };
                if s.desk.page == Page::Agents && s.desk.offset >= agents.len() {
                    s.desk.offset = 0;
                }
                s.desk.agents = agents;
                s.desk.system = system;
                s.desk.battery = power;
                changed
            });
            thread::sleep(Duration::from_secs(2));
        }
    });
    let visibility = pill.clone();
    thread::spawn(move || {
        loop {
            let full = fullscreen();
            let overlay = visibility.clone();
            visibility.update_if(move |s, _| {
                if !s.fullscreen_changed(full) {
                    return false;
                }
                if s.desk.hidden {
                    overlay.hide();
                } else {
                    overlay.show();
                }
                true
            });
            thread::sleep(Duration::from_millis(500));
        }
    });
    thread::spawn(move || {
        let mut media = Media::connect().ok();
        let mut previous = (String::new(), String::new());
        loop {
            if media.is_none() {
                media = Media::connect().ok();
            }
            let (track, art) = media
                .as_ref()
                .and_then(|player| player.read(&previous).ok())
                .unwrap_or_default();
            let different = previous.0 != track.title || previous.1 != track.artist;
            previous = (track.title.clone(), track.artist.clone());
            pill.update_if(move |s, _| {
                let different = different
                    || s.desk.track.player != track.player
                    || s.desk.track.source != track.source;
                // Windows can publish the new metadata before the new timeline.
                let new_timeline = track.player == crate::captions::Player::Spotify
                    && track.duration != 0
                    && track.duration.abs_diff(s.desk.track.duration) > 1;
                if different || new_timeline {
                    s.desk.reset_lyrics();
                }
                if different {
                    s.desk.artwork =
                        art.and_then(|bytes| s.desk.images.as_ref().map(|cache| cache.load(bytes)));
                }
                if track.playing && (different || !s.desk.track.playing) {
                    s.refresh_motion();
                }
                let repaint = if s.open {
                    s.desk.page == Page::Home
                        && (different
                            || new_timeline
                            || s.desk.track.playing != track.playing
                            || s.desk.track.elapsed() != track.elapsed())
                } else {
                    different || s.desk.track.playing != track.playing
                };
                s.desk.track = track;
                if different || new_timeline {
                    s.desk.fetch_lyrics();
                }
                repaint
            });
            match receive.recv_timeout(Duration::from_millis(if previous.0.is_empty() {
                1000
            } else {
                450
            })) {
                Ok(Command::Playback(index)) => {
                    if !media
                        .as_ref()
                        .is_some_and(|player| player.control(index).unwrap_or(false))
                    {
                        pill.update(|s, _| s.desk.notify("Playback action unavailable"));
                    }
                }
                Ok(command) => {
                    let view = pill.clone();
                    thread::spawn(move || run(command, view));
                }
                Err(mpsc::RecvTimeoutError::Timeout) => (),
                Err(_) => break,
            }
        }
    });
}

fn run(command: Command, pill: OverlayHandle<Island>) {
    match command {
        Command::Thumbnails(paths) => {
            let Ok(_apartment) = crate::devices::Apartment::open() else {
                return;
            };
            for path in paths {
                if let Ok(Some(bytes)) = windows_data::thumbnail(&path) {
                    pill.update_if(move |state, _| {
                        let desk = &mut state.desk;
                        if let (Some(slot), Some(cache)) =
                            (desk.previews.get_mut(&path), &desk.images)
                        {
                            *slot = Some(cache.load(bytes));
                            return state.open && desk.page == Page::Files;
                        }
                        false
                    });
                }
            }
        }
        Command::History(generation) => {
            let entries = windows_data::history().ok().flatten();
            pill.update_if(move |state, _| {
                let desk = &mut state.desk;
                if !desk.clipboard || desk.clip_generation != generation {
                    return false;
                }
                if let Some(entries) = entries {
                    for item in entries.into_iter().rev() {
                        insert_copy(desk, item);
                    }
                } else {
                    desk.notify("Win+V unavailable. Showing new copies only.");
                }
                capture_clip(desk);
                state.open && desk.page == Page::Clips
            });
        }
        Command::Camera(running) => crate::devices::camera(pill, running),
        Command::OnlineLyrics(track_id, title, artist, duration) => {
            let lines = media::online_lyrics(&title, &artist, duration).unwrap_or_default();
            pill.update(move |state, _| {
                state.desk.finish_lyrics(track_id, lines);
            });
        }
        Command::Files => {
            if let Some(files) = rfd::FileDialog::new().pick_files() {
                pill.update(move |s, _| s.desk.add_files(files));
            }
        }
        Command::Playback(_) => unreachable!(),
    }
}

pub fn review_host(pid: u32) -> bool {
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
        unsafe {
            let result = &mut *(data as *mut (u32, HWND));
            let mut owner = 0;
            GetWindowThreadProcessId(hwnd, &mut owner);
            if owner == result.0 && IsWindowVisible(hwnd) != 0 && GetWindowTextLengthW(hwnd) > 0 {
                result.1 = hwnd;
                return 0;
            }
        }
        1
    }
    if pid == 0 {
        return false;
    }
    unsafe {
        let mut result: (u32, HWND) = (pid, null_mut());
        EnumWindows(Some(visit), &mut result as *mut _ as isize);
        if result.1.is_null() {
            return false;
        }
        if IsIconic(result.1) != 0 {
            ShowWindow(result.1, SW_RESTORE);
        }
        SetForegroundWindow(result.1) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_exports_real_file_drop() {
        use windows::Win32::System::{
            Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL},
            Ole::{CF_HDROP, OleInitialize, OleUninitialize, ReleaseStgMedium},
        };
        unsafe {
            OleInitialize(None).unwrap();
            let file = std::env::current_exe().unwrap();
            let data = shell_item(&file).unwrap();
            let format = FORMATETC {
                cfFormat: CF_HDROP.0,
                ptd: null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            };
            let mut medium = data.GetData(&format).unwrap();
            let mut path = [0u16; 1024];
            let count = DragQueryFileW(medium.u.hGlobal.0, 0, path.as_mut_ptr(), path.len() as u32);
            ReleaseStgMedium(&mut medium);
            drop(data);
            OleUninitialize();
            assert_eq!(
                PathBuf::from(OsString::from_wide(&path[..count as usize])),
                file
            );
        }
    }

    #[test]
    fn windows_accepts_and_releases_shortcut() {
        unsafe {
            let registered = RegisterHotKey(
                null_mut(),
                703,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                VK_F24 as u32,
            );
            assert_ne!(registered, 0);
            assert_ne!(UnregisterHotKey(null_mut(), 703), 0);
        }
    }

    #[test]
    fn shortcuts_reject_duplicates_and_bare_letters() {
        let mut desk = Desktop::new();
        for (key, mods, expected) in [
            (75, MOD_ALT | MOD_CONTROL, None),
            (65, 0, None),
            (119, 0, Some((0, 119))),
            (65, MOD_CONTROL, Some((MOD_CONTROL, 65))),
            (46, 0, None),
        ] {
            record(&mut desk, Some(2));
            bind(&mut desk, mods, key);
            assert_eq!(desk.settings.bindings[2], expected);
            assert!(desk.recording.is_none());
        }
    }

    #[test]
    #[ignore = "public network request"]
    fn spotify_timed_without_open_lyrics() {
        let mut desk = Desktop::new();
        desk.track.player = crate::captions::Player::Spotify;
        for (id, title, artist, duration) in [
            (1, "nightwing", "retz", 203),
            (2, "Yellow", "Coldplay", 267),
        ] {
            desk.track_id = id;
            desk.lyrics.clear();
            let lines =
                media::online_lyrics(title, artist, duration).expect("matching LRCLIB result");
            desk.finish_lyrics(id, lines);
            assert!(
                desk.lyrics.len() > 2 && desk.lyrics.windows(2).any(|pair| pair[0].0 < pair[1].0)
            );
        }
    }

    #[test]
    #[ignore = "public network request"]
    fn lyrics_service() {
        assert!(
            media::online_lyrics("Coldplay - Yellow (Official Video)", "Coldplay", 267)
                .is_some_and(|data| !data.is_empty())
        );
    }
}
