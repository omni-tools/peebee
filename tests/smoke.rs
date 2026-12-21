use std::process::Command;

#[test]
fn peebee_starts_successfully() {
    let status = Command::new(env!("CARGO_BIN_EXE_peebee"))
        .status()
        .expect("failed to start peebee");
    assert!(status.success());
}
