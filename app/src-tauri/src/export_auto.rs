//! 标注变化后自动导出（默认关闭）。
//!
//! 命令里只调用 `notify_changed()`：记下「有变化」的时间。后台线程在 10 秒没有新变化后，
//! 跑一次和手动「导出」一样的完整导出。同一时间只有一个导出在跑，手动和自动互相排队。

use crate::export::{export_everything, saved_folder};
use crate::AppState;
use crate::commands::{library, text};
use duibao_export::Report;
use serde::Serialize;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

/// 最后一次变化之后等多久再导出。
pub(crate) const DEBOUNCE: Duration = Duration::from_secs(10);
/// 后台线程检查的间隔。
const TICK: Duration = Duration::from_millis(500);
const KEY: &str = "export.auto";

/// 默认关：没设置过、值不是布尔，都当关。
pub(crate) fn auto_on(lib: &duibao_library::Library) -> Result<bool, String> {
    Ok(lib
        .setting(KEY)
        .map_err(text)?
        .and_then(|v| v.as_bool())
        .unwrap_or(false))
}

/// 手动导出和自动导出共用的锁：后来的等先开始的那次结束。
static EXPORT_LOCK: Mutex<()> = Mutex::new(());

pub(crate) fn serialized<T>(work: impl FnOnce() -> T) -> T {
    let _one_at_a_time: MutexGuard<'_, ()> = EXPORT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    work()
}

/// 防抖。时间由调用方传入（距程序启动多久），所以测试不用等。
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Debounce {
    last_change: Option<Duration>,
}

impl Debounce {
    fn changed(&mut self, now: Duration) {
        self.last_change = Some(now);
    }

    /// 到时间了就返回 true，并清掉记录（导出期间再有变化会重新记）。
    fn due(&mut self, now: Duration) -> bool {
        match self.last_change {
            Some(at) if now.saturating_sub(at) >= DEBOUNCE => {
                self.last_change = None;
                true
            }
            _ => false,
        }
    }

    fn pending(&self) -> bool {
        self.last_change.is_some()
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Tick {
    Run,
    Wait,
    /// 没事做了，线程可以退出
    Stop,
}

/// 开关、防抖和后台线程的状态。不碰时钟和线程，方便测试。
#[derive(Debug, Default)]
pub(crate) struct Auto {
    on: bool,
    debounce: Debounce,
    worker: bool,
}

impl Auto {
    /// 返回 true = 需要新开后台线程。关闭时什么都不记。
    pub(crate) fn change(&mut self, now: Duration) -> bool {
        if !self.on {
            return false;
        }
        self.debounce.changed(now);
        !std::mem::replace(&mut self.worker, true)
    }

    pub(crate) fn tick(&mut self, now: Duration) -> Tick {
        if !self.on {
            self.debounce = Debounce::default();
            self.worker = false;
            return Tick::Stop;
        }
        if self.debounce.due(now) {
            return Tick::Run;
        }
        if !self.debounce.pending() {
            self.worker = false;
            return Tick::Stop;
        }
        Tick::Wait
    }

    pub(crate) fn set_on(&mut self, on: bool) {
        self.on = on;
        if !on {
            self.debounce = Debounce::default();
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AutoResult {
    /// RFC 3339 UTC
    at: String,
    report: Option<Report>,
    error: Option<String>,
}

struct Shared {
    auto: Auto,
    last: Option<AutoResult>,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    auto: Auto { on: false, debounce: Debounce { last_change: None }, worker: false },
    last: None,
});
static APP: OnceLock<AppHandle> = OnceLock::new();
static START: OnceLock<Instant> = OnceLock::new();

fn shared() -> MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

fn now() -> Duration {
    START.get_or_init(Instant::now).elapsed()
}

pub(crate) fn last_result() -> Option<AutoResult> {
    shared().last.clone()
}

/// 启动时调用：记下应用句柄，读开关。
pub(crate) fn init(app: &AppHandle) {
    let _ = START.set(Instant::now());
    let _ = APP.set(app.clone());
    let state = app.state::<AppState>();
    if let Ok(mutex) = &state.library {
        let on = auto_on(&crate::lock(mutex)).unwrap_or(false);
        shared().auto.set_on(on);
    }
}

/// 标注相关的命令开头调用一行。关闭时只是看一眼开关，什么都不做。
pub(crate) fn notify_changed() {
    let spawn = shared().auto.change(now());
    if spawn {
        std::thread::spawn(worker);
    }
}

fn worker() {
    loop {
        std::thread::sleep(TICK);
        let tick = shared().auto.tick(now());
        match tick {
            Tick::Wait => {}
            Tick::Stop => return,
            Tick::Run => run_once(),
        }
    }
}

fn run_once() {
    let Some(app) = APP.get() else { return };
    // 没选文件夹或文件夹不见了：不导出，也不当成错误打扰
    let ready = {
        let state = app.state::<AppState>();
        match &state.library {
            Ok(mutex) => saved_folder(&crate::lock(mutex)).ok().flatten().is_some_and(|p| p.is_dir()),
            Err(_) => false,
        }
    };
    if !ready {
        return;
    }
    let at = time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .unwrap_or_else(|_| time::OffsetDateTime::now_utc())
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    let result = match export_everything(app) {
        Ok(report) => AutoResult { at, report: Some(report), error: None },
        Err(error) => AutoResult { at, report: None, error: Some(error) },
    };
    shared().last = Some(result.clone());
    let _ = app.emit("export_auto_done", result);
}

#[tauri::command]
pub(crate) async fn set_export_auto(state: State<'_, AppState>, on: bool) -> Result<bool, String> {
    let lib = library(&state)?;
    lib.set_setting(KEY, &serde_json::Value::Bool(on)).map_err(text)?;
    shared().auto.set_on(on);
    Ok(on)
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: fn(u64) -> Duration = Duration::from_secs;

    fn on() -> Auto {
        Auto { on: true, ..Default::default() }
    }

    #[test]
    fn debounce_is_ten_seconds() {
        assert_eq!(DEBOUNCE, Duration::from_secs(10));
    }

    #[test]
    fn auto_is_off_until_the_user_turns_it_on() {
        let dir = tempfile::tempdir().unwrap();
        let lib = duibao_library::Library::open(dir.path().join("库")).unwrap();
        assert_eq!(lib.setting(KEY).unwrap(), None, "没有预置值");
        assert!(!auto_on(&lib).unwrap());
        assert!(!Auto::default().on);
        lib.set_setting(KEY, &serde_json::Value::Bool(true)).unwrap();
        assert!(auto_on(&lib).unwrap());
        lib.set_setting(KEY, &serde_json::json!("yes")).unwrap();
        assert!(!auto_on(&lib).unwrap(), "乱值当关");
    }

    #[test]
    fn a_burst_of_changes_runs_once_after_the_last_one() {
        let mut a = on();
        assert!(a.change(S(0)), "第一次变化要开线程");
        assert!(!a.change(S(3)), "线程已经在了");
        assert!(!a.change(S(8)));
        assert_eq!(a.tick(S(17)), Tick::Wait, "距最后一次变化不到 10 秒");
        assert_eq!(a.tick(S(18)), Tick::Run);
        assert_eq!(a.tick(S(19)), Tick::Stop, "跑完没有新变化，线程退出");
        assert!(a.change(S(30)), "之后再有变化重新开线程");
    }

    #[test]
    fn a_change_during_the_run_triggers_one_more_run() {
        let mut a = on();
        a.change(S(0));
        assert_eq!(a.tick(S(10)), Tick::Run);
        // 导出进行中又有变化（导出本身很快完成；线程在导出时不检查）
        a.change(S(12));
        assert_eq!(a.tick(S(13)), Tick::Wait);
        assert_eq!(a.tick(S(22)), Tick::Run);
        assert_eq!(a.tick(S(23)), Tick::Stop);
    }

    #[test]
    fn nothing_is_recorded_or_started_while_off() {
        let mut a = Auto::default();
        assert!(!a.change(S(0)));
        assert_eq!(a.debounce, Debounce::default());
        assert_eq!(a.tick(S(100)), Tick::Stop);
    }

    #[test]
    fn turning_it_off_drops_pending_work() {
        let mut a = on();
        a.change(S(0));
        a.set_on(false);
        assert_eq!(a.tick(S(50)), Tick::Stop);
        a.set_on(true);
        assert_eq!(a.tick(S(60)), Tick::Stop, "之前的变化不再补导出");
    }

    #[test]
    fn exports_queue_instead_of_overlapping() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        let inside = Arc::new(AtomicBool::new(false));
        let overlapped = Arc::new(AtomicBool::new(false));
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let (inside, overlapped) = (inside.clone(), overlapped.clone());
                std::thread::spawn(move || {
                    serialized(|| {
                        if inside.swap(true, Ordering::SeqCst) {
                            overlapped.store(true, Ordering::SeqCst);
                        }
                        std::thread::sleep(Duration::from_millis(40));
                        inside.store(false, Ordering::SeqCst);
                    })
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        assert!(!overlapped.load(Ordering::SeqCst));
    }
}
