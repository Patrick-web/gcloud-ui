fn main() {
    let port = std::env::args().nth(1).and_then(|p| p.parse().ok()).unwrap_or(8790);
    let cloud = fakecloud::FakeCloud::start_on(port);
    println!("fakecloud on {}", cloud.url());
    println!("GCLOUD_UI_ENDPOINT={} cargo run -p gcloud-ui", cloud.url());
    loop {
        std::thread::park();
    }
}
