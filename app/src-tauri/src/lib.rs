//! 只做接线：把各模块接到界面。

pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("启动读报失败");
}
