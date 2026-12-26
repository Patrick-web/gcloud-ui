use gcloud_ui::config::Config;
use gpui_kit::TaskExt as _;

fn main() {
    let config = match Config::read(|name| std::env::var_os(name)) {
        Ok(c) => c,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let data_dir = config.data_dir.clone();
    let cloud = config.cloud();
    gpui_kit::application()
        .with_assets(gcloud_ui::ui::icons::Assets)
        .run(move |cx| {
            gcloud_ui::init(cloud, data_dir, cx);
            gcloud_ui::shell::actions::set_menus(cx);
            // The shell hears Quit as well, and asks when something is not saved.
            cx.on_action(|_: &gcloud_ui::shell::actions::Quit, cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            });
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.activate(true);
            gcloud_ui::icon::show_in_dock();
            gcloud_ui::open_main_window(cx).detach_and_log_err(cx);
        });
}
