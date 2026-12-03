//! Registers for pushed notifications and prints every packet the headset
//! sends for 60 s (change settings on the phone meanwhile). Read-only apart
//! from the registration. Wrap in a .app and start with `open`, like
//! live_probe.

use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use sen_control_lib::gaia::{self, NOTIFY_FEATURES, cmd};
use sen_control_lib::transport::{self, HeadphoneTransport, MainDispatcher};

type Job = Box<dyn FnOnce() + Send>;

fn main() {
    let (tx, rx) = mpsc::channel::<Job>();
    let dispatch: MainDispatcher = Arc::new(move |job| {
        let _ = tx.send(job);
    });
    let worker = std::thread::spawn(move || run(dispatch));
    while !worker.is_finished() {
        while let Ok(job) = rx.try_recv() {
            job();
        }
        #[cfg(target_os = "macos")]
        transport::macos::pump(Duration::from_millis(5));
    }
    std::process::exit(worker.join().unwrap_or(3));
}

fn hex(b: &[u8]) -> String {
    b.iter()
        .map(|x| format!("{x:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn run(dispatch: MainDispatcher) -> i32 {
    let mut t: Box<dyn HeadphoneTransport> = transport::live(None, dispatch);
    if let Err(e) = t.connect() {
        println!("connect failed: {e}");
        return 1;
    }
    let start = Instant::now();
    for f in NOTIFY_FEATURES {
        match t.request(cmd::REGISTER_NOTIFICATION, &[f]) {
            Ok(p) => println!("register feature {f}: ok [{}]", hex(&p)),
            Err(e) => println!("register feature {f}: {e}"),
        }
    }
    let secs = std::env::var("SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60);
    while start.elapsed() < Duration::from_secs(secs) {
        match t.notifications(Duration::from_millis(500)) {
            Ok(ps) => {
                for p in ps {
                    println!(
                        "{:6.2}s  {:04X} (feature {}, base {:04X})  [{}]",
                        start.elapsed().as_secs_f32(),
                        p.command,
                        gaia::feature_of(p.command),
                        p.command & !gaia::NOTIFY_BIT,
                        hex(&p.payload)
                    );
                }
            }
            Err(e) => {
                println!("read failed: {e}");
                return 2;
            }
        }
    }
    t.disconnect();
    0
}
