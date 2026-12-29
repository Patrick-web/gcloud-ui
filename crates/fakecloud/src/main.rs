use fakecloud::logging::FRONT;

const PATHS: [&str; 4] = ["/cart", "/products/41", "/checkout", "/health"];

fn main() {
    let port = std::env::args().nth(1).and_then(|p| p.parse().ok()).unwrap_or(8790);
    let cloud = fakecloud::FakeCloud::start_on(port);
    println!("fakecloud on {}", cloud.url());
    println!("GCLOUD_UI_ENDPOINT={} cargo run -p gcloud-ui", cloud.url());
    // The shop goes on serving: a request every two seconds, so that Live has something to show.
    // It starts when Live was first asked for, so that every other screen shows the same lines
    // each time.
    let mut n = 0usize;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        if cloud.count("entries:tail") == 0 {
            continue;
        }
        let message = format!("GET 200 {} {} ms", PATHS[n % PATHS.len()], 40 + (n * 37) % 160);
        cloud.write_log(fakecloud::PROD, "INFO", FRONT, &message);
        n = n.wrapping_add(1);
    }
}
