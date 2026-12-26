// SPDX-License-Identifier: GPL-3.0-or-later
use std::{
    io::{Cursor, Write},
    process::{Command, Stdio},
};
fn render(bytes: &[u8]) -> Option<serde_json::Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_monthe-preview"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input
        .write_all(&(bytes.len() as u64).to_le_bytes())
        .unwrap();
    input.write_all(bytes).unwrap();
    drop(input);
    let result = child.wait_with_output().unwrap();
    if !result.status.success() {
        return None;
    }
    Some(serde_json::from_slice(&result.stdout).unwrap())
}
#[test]
fn sandboxed_child_reencodes_and_bounds_input() {
    let mut png = Cursor::new(Vec::new());
    image::RgbaImage::new(400, 200)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let mut bytes = png.into_inner();
    bytes.extend_from_slice(b"private metadata");
    let p = render(&bytes).unwrap();
    assert_eq!(p["mime"], "image/png");
    assert!(p["data"].as_str().unwrap().starts_with("iVBORw0KGgo"));
    assert_eq!(render(b"bonjour").unwrap()["data"], "bonjour");
    assert_eq!(render(&bytes[..23]).unwrap()["kind"], "hex");
    assert_eq!(
        render(b"GIF89a\xff\xff\xff\xff\x80\x00\x00").unwrap()["kind"],
        "hex"
    );
    assert!(render(&vec![0; (4 << 20) + 1]).is_none());
}
