#![cfg_attr(windows, windows_subsystem = "windows")]
fn main() -> std::process::ExitCode {
    let Ok(mut peer) = monthe_platform::channel::connect_reader() else {
        return std::process::ExitCode::FAILURE;
    };
    match monthe_reader::Session::new(monthe_reader::Local).serve(&mut peer) {
        Err(monthe_ipc::Error::Disconnected | monthe_ipc::Error::Timeout) | Ok(()) => {
            std::process::ExitCode::SUCCESS
        }
        _ => std::process::ExitCode::FAILURE,
    }
}
