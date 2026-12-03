//! Read-only check of Live mode outside the app: connects to the paired
//! MOMENTUM over RFCOMM, prints its status, writes nothing.
//!
//! macOS only lets a process use Bluetooth if it is an app bundle with
//! NSBluetoothAlwaysUsageDescription that was launched on its own (not as a
//! child of a terminal/IDE), so wrap this binary in a .app and start it with
//! `open` — see README.

use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use sen_control_lib::headset;
use sen_control_lib::transport::{self, HeadphoneTransport, MainDispatcher};

type Job = Box<dyn FnOnce() + Send>;

fn main() {
    // The main thread runs IOBluetooth work and its run loop; the probe itself
    // runs on a worker thread, like a Tauri command does.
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
    let code = worker.join().unwrap_or(3);
    std::process::exit(code);
}

fn run(dispatch: MainDispatcher) -> i32 {
    let mut t: Box<dyn HeadphoneTransport> = transport::live(None, dispatch);

    let started = Instant::now();
    match t.connect() {
        Ok(info) => println!(
            "connected: {} ({}) on RFCOMM channel {:?} in {:.1}s",
            info.name,
            info.address,
            info.channel,
            started.elapsed().as_secs_f32()
        ),
        Err(e) => {
            println!("connect failed: {e}");
            return 1;
        }
    }

    let started = Instant::now();
    let code = match headset::status(&mut *t) {
        Ok(s) => {
            println!("status read in {:.2}s", started.elapsed().as_secs_f32());
            println!("{}", serde_json::to_string_pretty(&s).unwrap());
            0
        }
        Err(e) => {
            println!("status failed: {e}");
            2
        }
    };
    t.disconnect();
    code
}
