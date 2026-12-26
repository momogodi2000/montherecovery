//! JSON lines on standard input, one response per line. Simulation unless explicitly enabled.
//! `monthe-eraser [--allow-image-writes]`
use privileged_helper::{image::Images, Backend, Opened, Session, MAX_MESSAGE};
use std::io::{BufRead, Read, Write};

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
    loop {
        let mut line = String::new();
        // Bounded read: an endless line cannot exhaust memory.
        let read = (&mut input)
            .take(MAX_MESSAGE as u64 + 1)
            .read_line(&mut line);
        if !matches!(read, Ok(n) if n > 0) {
            break;
        }
        let mut last = 0;
        let response = session.handle(line.trim_end(), &mut |done, total| {
            let percent = done * 100 / total.max(1);
            if percent > last {
                last = percent;
                eprintln!(
                    r#"{{"v":1,"event":"progress","bytes_done":{done},"bytes_total":{total}}}"#
                );
            }
            true
        });
        if writeln!(output, "{response}")
            .and_then(|()| output.flush())
            .is_err()
            || line.len() > MAX_MESSAGE
        {
            break;
        }
    }
    std::process::ExitCode::SUCCESS
}
