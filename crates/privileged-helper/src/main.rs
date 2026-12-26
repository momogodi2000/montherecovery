// SPDX-License-Identifier: GPL-3.0-or-later
//! Framed IPC on a private stdin/stdout pair. Physical writes excluded by default.
//! `monthe-eraser [--allow-image-writes]`
use monthe_ipc::{Envelope, Sequence, MAX_REPLY};
use privileged_helper::{image::Images, Backend, Opened, Session, MAX_MESSAGE};
use serde_json::{json, Value};

struct Targets {
    images: Images,
}
impl Backend for Targets {
    fn open(&mut self, name: &str) -> Result<Opened, &'static str> {
        if name.starts_with("disk:") {
            #[cfg(feature = "device-write")]
            return privileged_helper::device::Devices.open(name);
            #[cfg(not(feature = "device-write"))]
            return Err("DEVICE_ERASE_DISABLED");
        }
        self.images.open(name)
    }
}

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a != "--allow-image-writes") {
        eprintln!("usage: monthe-eraser [--allow-image-writes]");
        return std::process::ExitCode::from(2);
    }
    let mut session = Session::new(Targets {
        images: Images {
            allow_writes: !args.is_empty(),
        },
    });
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let mut sequence = Sequence::default();
    loop {
        let message: Envelope<String> = match monthe_ipc::receive(&mut input, MAX_MESSAGE) {
            Ok(message) => message,
            Err(monthe_ipc::Error::Disconnected) => break,
            Err(_) => return std::process::ExitCode::FAILURE,
        };
        let seq = message.seq;
        if let Err(code) = sequence.accept(message.v, seq) {
            let _ = monthe_ipc::send(
                &mut output,
                &json!({"v":1,"seq":seq,"ok":false,"error":{"code":code}}),
                MAX_REPLY,
            );
            return std::process::ExitCode::FAILURE;
        }
        let legacy = json!({"v":1,"id":seq,"cmd":message.cmd,"params":message.params});
        let mut last = None;
        let mut response = session.handle(&legacy.to_string(), &mut |done, total| {
            if last.is_some_and(|previous: std::time::Instant| previous.elapsed().as_millis() < 250)
            {
                return true;
            }
            last = Some(std::time::Instant::now());
            monthe_ipc::send(
                &mut output,
                &json!({"v":1,"seq":seq,"event":"progress","bytes_done":done,"bytes_total":total}),
                MAX_REPLY,
            )
            .is_ok()
        });
        if let Value::Object(fields) = &mut response {
            fields.remove("id");
            fields.insert("seq".into(), seq.into());
        }
        if monthe_ipc::send(&mut output, &response, MAX_REPLY).is_err() {
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}
