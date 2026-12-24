use cloud_gcp::{Cloud, Endpoint, FixedToken, Gcloud, TokenSource};
use gpui_kit::TaskExt as _;
use std::path::PathBuf;
use std::sync::Arc;

fn main() {
    let (cloud, data_dir) = match configure() {
        Ok(c) => c,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gcloud_ui::init(cloud, data_dir, cx);
            gcloud_ui::shell::actions::set_menus(cx);
            cx.on_action(|_: &gcloud_ui::shell::actions::Quit, cx| cx.quit());
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.activate(true);
            gcloud_ui::open_main_window(cx).detach_and_log_err(cx);
        });
}

/// Reads the environment. See docs/decisions/0004-endpoint-override.md.
fn configure() -> Result<(Cloud, PathBuf), String> {
    let endpoint = match std::env::var("GCLOUD_UI_ENDPOINT") {
        Ok(base) => Endpoint::local(&base).map_err(|e| e.to_string())?,
        Err(_) => Endpoint::google(),
    };
    let binary = std::env::var_os("GCLOUD_UI_GCLOUD").map(PathBuf::from);
    let auth: Arc<dyn TokenSource> = match (binary, endpoint.is_google()) {
        (Some(path), _) => Arc::new(Gcloud::at(path)),
        (None, true) => Arc::new(Gcloud::installed()),
        (None, false) => Arc::new(FixedToken),
    };
    let data_dir = std::env::var_os("GCLOUD_UI_DATA_DIR").map_or_else(
        || {
            let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
            gcloud_ui::store::default_dir(&home, !endpoint.is_google())
        },
        PathBuf::from,
    );
    Ok((Cloud::new(endpoint, auth), data_dir))
}
