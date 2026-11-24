use tauri::webview::PageLoadEvent;
use tauri::Manager;

fn main() {
    let smoke = std::env::args_os().any(|arg| arg == "--smoke");
    tauri::Builder::default()
        .on_page_load(move |window, event| {
            if smoke && window.label() == "probe" && event.event() == PageLoadEvent::Finished {
                println!("webview-page-loaded arch={}", std::env::consts::ARCH);
                window.app_handle().exit(0);
            }
        })
        .run(tauri::generate_context!())
        .expect("run native Tauri probe");
}
