// No terminal window behind the app on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use cloud_core::settings::Settings;
use cloud_gcp::Endpoint;
use gcloud_ui::config::{Config, Login};
use gpui_kit::TaskExt as _;

fn main() {
    let mut config = match Config::read(|name| std::env::var_os(name)) {
        Ok(c) => c,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    // Started again from the welcome, to look around. The stand-in lives as long as the app.
    let sample = std::env::args().any(|a| a == SAMPLE);
    let _stand_in = sample.then(|| sample_data(&mut config));
    // Scripts and local work against a stand-in go straight to the app, unless they ask.
    let welcome = config.endpoint.is_google() && !sample || std::env::var_os("GCLOUD_UI_ONBOARDING").is_some();
    let data_dir = config.data_dir.clone();
    gcloud_ui::report::keep_crashes(data_dir.clone());
    let cloud = config.cloud();
    gpui_kit::application()
        .with_assets(gcloud_ui::ui::icons::Assets)
        .run(move |cx| {
            gcloud_ui::init(cloud, data_dir, cx);
            gcloud_ui::updates::install(updates(), cx);
            gcloud_ui::demo::install(sample, std::rc::Rc::new(start_again), cx);
            if welcome {
                gcloud_ui::shell::welcome::on_first_launch(cx);
            }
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

const SAMPLE: &str = "--sample-data";

/// Points the app at a stand-in of its own, with settings of its own: the real ones are not touched.
fn sample_data(config: &mut Config) -> fakecloud::FakeCloud {
    config.data_dir = config.data_dir.join("sample-data");
    let (stand_in, secret) = fakecloud::FakeCloud::start_private(config.data_dir.join("seeds"));
    config.endpoint = Endpoint::local(&stand_in.url()).expect("an address on this computer");
    config.login = Login::Secret(secret);
    if !config.data_dir.join("settings.json").exists() {
        let mut settings = Settings {
            onboarded: true,
            ..Settings::default()
        };
        settings.visit(fakecloud::PROD);
        gcloud_ui::store::save(&config.data_dir, &settings).ok();
    }
    stand_in
}

/// The app closes and opens again, on the other kind of data.
fn start_again(sample: bool, cx: &mut gpui_kit::App) {
    let started = std::env::current_exe().and_then(|app| {
        let mut again = std::process::Command::new(app);
        if sample {
            again.arg(SAMPLE);
        }
        again.spawn()
    });
    match started {
        Ok(_) => cx.quit(),
        Err(error) => eprintln!("The app could not start again: {error}"),
    }
}

fn updates() -> Option<std::sync::Arc<dyn gcloud_ui::updates::Updater>> {
    // For the photos of the app: a new version that is not there. Never in a release build.
    #[cfg(feature = "driver")]
    if std::env::var_os("GCLOUD_UI_PRETEND_UPDATE").is_some() {
        return Some(std::sync::Arc::new(Pretend));
    }
    gcloud_ui::updates::releases()
}

#[cfg(feature = "driver")]
struct Pretend;

#[cfg(feature = "driver")]
impl gcloud_ui::updates::Updater for Pretend {
    fn check(&self) -> Result<Option<gcloud_ui::updates::Found>, gcloud_ui::updates::Problem> {
        Ok(Some(gcloud_ui::updates::Found {
            version: "0.0.2".into(),
            notes: "Tables scroll faster. Logs can be saved as a file.".into(),
        }))
    }

    fn install(&self, progress: &mut dyn FnMut(u8)) -> Result<(), gcloud_ui::updates::Problem> {
        for percent in 1..=99 {
            std::thread::sleep(std::time::Duration::from_millis(60));
            progress(percent);
        }
        Ok(())
    }

    fn restart(&self, cx: &mut gpui_kit::App) {
        cx.quit();
    }
}
