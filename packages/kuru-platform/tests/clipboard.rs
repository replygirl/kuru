//! Separate binary so the Windows fixture owns its process window station.
#![cfg(all(feature = "clipboard", feature = "test-support"))]

const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 4, 0,
    0, 0, 181, 28, 12, 2, 0, 0, 0, 11, 73, 68, 65, 84, 120, 218, 99, 100, 248, 15, 0, 1, 5, 1, 1,
    39, 24, 227, 102, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

#[test]
#[cfg_attr(target_os = "linux", ignore = "child of the isolated X11 test")]
fn private_desktop_image() {
    kuru_platform::clipboard::check_private_image(PNG);
}

#[cfg(target_os = "linux")]
#[test]
fn isolated_display() {
    let status = std::process::Command::new("xvfb-run")
        .args([
            "--auto-servernum",
            "--server-args=-screen 0 64x64x24 -nolisten tcp",
            // Keep xvfb-run in charge of its own server and auth file if
            // the fixture stalls in the display server itself.
            "timeout",
            "60s",
        ])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "private_desktop_image",
            "--nocapture",
        ])
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .status()
        .expect("Linux clipboard verification needs xvfb-run and xauth");
    assert!(
        status.success(),
        "private X11 clipboard test failed with {status}"
    );
}
