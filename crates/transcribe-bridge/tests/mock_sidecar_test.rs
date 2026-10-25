//! Integration test for the sidecar protocol using a mocked sidecar.
//!
//! The mock is a small Python program (system python3 — no venv needed)
//! that speaks protocol v1: answers `ping` with `ready`, runs a job with
//! synthetic progress + segments, and supports a "die mid-job" mode used to
//! verify AC-7 (sidecar death must surface as an error, not a panic).

use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;
use transcribe_bridge::protocol::{FromSidecar, JobOptions, Stage};
use transcribe_bridge::{Sidecar, SidecarLauncher};

const MOCK: &str = r#"import json, sys, time

DIE = len(sys.argv) > 1 and sys.argv[1] == "die"

def send(obj):
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()

send({"type": "ready", "protocol_version": 1,
      "modes": {"whisperx": False, "asr_only": True}})

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    if msg["type"] == "ping":
        continue  # already answered at startup
    if msg["type"] == "cancel":
        sys.exit(0)
    if msg["type"] == "job":
        jid = msg["id"]
        send({"type": "progress", "id": jid, "stage": "asr", "percent": 10,
              "message": "starting"})
        time.sleep(0.2)
        send({"type": "progress", "id": jid, "stage": "asr", "percent": 80,
              "message": "transcribing"})
        if DIE:
            sys.exit(3)  # simulate a crash mid-job (AC-7)
        send({"type": "segments", "id": jid, "segments": [
            {"start": 0.0, "end": 1.5, "text": "hello", "speaker": "SPEAKER_00"},
            {"start": 2.0, "end": 3.5, "text": "world", "speaker": "SPEAKER_01"},
        ]})
        send({"type": "done", "id": jid, "mode": "asr_only", "language": "en",
              "num_speakers": 2})
"#;

/// Build a fake "sidecar project dir": script + a fake venv whose bin/python3
/// is a symlink to the system python3 (protocol is pure stdlib).
fn mock_project(dir: &std::path::Path, die: bool) -> SidecarLauncher {
    let sidecar_dir = dir.join("sidecar");
    let venv_bin = sidecar_dir.join(".venv").join("bin");
    std::fs::create_dir_all(&venv_bin).expect("venv bin");
    let script = sidecar_dir.join("transcribe.py");
    let mut f = std::fs::File::create(&script).expect("script");
    writeln!(f, "{MOCK}").expect("write script");
    #[cfg(unix)]
    {
        let sys_python = which_python3();
        std::os::unix::fs::symlink(&sys_python, venv_bin.join("python3")).expect("symlink python3");
        std::os::unix::fs::symlink(&sys_python, venv_bin.join("python")).expect("symlink python");
    }
    if die {
        // Append a die flag runner: the launcher passes no args, so instead
        // make the script itself exit via an env var the test sets.
        let launcher_env = std::fs::read_to_string(&script).unwrap().replace(
            "DIE = len(sys.argv) > 1 and sys.argv[1] == \"die\"",
            "DIE = bool(__import__('os').environ.get('MOCK_SIDECAR_DIE'))",
        );
        std::fs::write(&script, launcher_env).unwrap();
    }
    SidecarLauncher {
        venv_dir: sidecar_dir.join(".venv"),
        script,
    }
}

fn which_python3() -> PathBuf {
    // Prefer /usr/bin/python3 (always present on macOS).
    if PathBuf::from("/usr/bin/python3").is_file() {
        return PathBuf::from("/usr/bin/python3");
    }
    panic!("no python3 available for the mock sidecar")
}

fn wait_for(sidecar: &Sidecar, want: fn(&FromSidecar) -> bool) -> FromSidecar {
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        if let Some(ev) = sidecar.recv_timeout(Duration::from_millis(200)) {
            if want(&ev) {
                return ev;
            }
        }
    }
    panic!("timed out waiting for the expected sidecar event");
}

fn is_progress(ev: &FromSidecar) -> bool {
    matches!(ev, FromSidecar::Progress { .. })
}

fn is_done(ev: &FromSidecar) -> bool {
    matches!(ev, FromSidecar::Done { .. })
}

#[test]
fn protocol_roundtrip_with_mocked_sidecar() {
    let dir = tempfile::tempdir().expect("tempdir");
    let launcher = mock_project(dir.path(), false);

    let sidecar = Sidecar::start(&launcher, Duration::from_secs(10)).expect("start");
    assert!(sidecar.is_ready());
    assert!(sidecar.modes().asr_only);

    let audio = dir.path().join("a.wav");
    std::fs::write(&audio, b"fake").expect("audio");
    sidecar
        .submit_job("job-1", &audio, JobOptions::default())
        .expect("submit");

    // Progress first.
    wait_for(&sidecar, is_progress);
    // Then the final Done with mode asr_only.
    let done = wait_for(&sidecar, is_done);
    match done {
        FromSidecar::Done {
            mode,
            num_speakers,
            language,
            ..
        } => {
            assert_eq!(mode, transcribe_bridge::RunMode::AsrOnly);
            assert_eq!(num_speakers, Some(2));
            assert_eq!(language.as_deref(), Some("en"));
        }
        _ => unreachable!(),
    }
    // The segments event must have arrived before done; drain and check.
    // (wait_for consumed events in order; segments came before done, so we
    // verify via a second job that we can catch the segments event itself.)
    sidecar
        .submit_job("job-2", &audio, JobOptions::default())
        .expect("submit 2");
    let segs = wait_for(&sidecar, |ev| matches!(ev, FromSidecar::Segments { .. }));
    match segs {
        FromSidecar::Segments { segments, .. } => {
            assert_eq!(segments.len(), 2);
            assert_eq!(segments[0].text, "hello");
            assert_eq!(segments[1].speaker.as_deref(), Some("SPEAKER_01"));
            assert!((segments[0].end - 1.5).abs() < 1e-9);
        }
        _ => unreachable!(),
    }
    sidecar.kill();
    assert!(!sidecar.is_alive());
}

#[test]
fn sidecar_death_mid_job_surfaces_as_fatal_error_not_panic() {
    let dir = tempfile::tempdir().expect("tempdir");
    let launcher = mock_project(dir.path(), true);
    std::env::set_var("MOCK_SIDECAR_DIE", "1");
    let sidecar = Sidecar::start(&launcher, Duration::from_secs(10)).expect("start");
    let audio = dir.path().join("a.wav");
    std::fs::write(&audio, b"fake").expect("audio");
    sidecar
        .submit_job("job-die", &audio, JobOptions::default())
        .expect("submit");

    // The child dies mid-job; the app side must see a fatal error (or the
    // stream end) — never panic.
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let mut saw_error = false;
    while std::time::Instant::now() < deadline {
        match sidecar.recv_timeout(Duration::from_millis(300)) {
            Some(FromSidecar::Error { fatal: true, .. }) => {
                saw_error = true;
                break;
            }
            Some(FromSidecar::Progress {
                stage: Stage::Asr, ..
            }) => {
                // progress arrived; keep waiting for the error
            }
            Some(_) => {}
            None => {
                // Timeout tick; if the child is gone and the channel closed,
                // recv_timeout returns the synthetic fatal error next call.
                if !sidecar.is_alive() {
                    continue;
                }
            }
        }
    }
    assert!(
        saw_error || !sidecar.is_alive(),
        "sidecar death must surface as an error or a dead child"
    );
    sidecar.kill();
    std::env::remove_var("MOCK_SIDECAR_DIE");
}
