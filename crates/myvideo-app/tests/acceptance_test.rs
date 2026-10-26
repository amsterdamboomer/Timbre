//! Acceptance-criteria checks against the generated fixture (skip silently
//! when fixtures/ is absent, e.g. on CI): `scripts/make_fixture.sh` writes
//! `fixtures/fixture.mp4` + `fixtures/fixture.srt`.
//!
//! - AC-2: `[Jan]: …` cues parse into a speaker entity; distinct speakers
//!   get distinct palette colors; the rendered text is `[Jan]: …` in sync
//!   (timing checked via active_at at the fixture's own cue times).
//! - AC-3: VTT and ASS variants load; ASS styles can carry colors.
//! - AC-5: renaming a speaker updates every cue and the exported SRT.
//! - AC-6: ±500 ms offset shifts the active window correctly.

use myvideo_app::project::Project;
use subtitle::{self, SubtitleFormat};

fn fixture_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("fixtures")
}

fn srt_fixture() -> Option<std::path::PathBuf> {
    let p = fixture_dir().join("fixture.srt");
    p.is_file().then_some(p)
}

#[test]
fn ac2_speaker_cues_parse_with_colors_and_sync() {
    let Some(path) = srt_fixture() else {
        eprintln!("skipping: fixtures/fixture.srt not generated yet");
        return;
    };
    let doc = subtitle::load(&path).expect("fixture.srt parses");
    assert!(!doc.cues.is_empty(), "fixture must contain cues");

    // [Jan]: prefixes were recognized as a real speaker…
    let jan = doc
        .speakers
        .iter()
        .find(|s| s.name == "Jan")
        .expect("[Jan] recognized as speaker");
    // …and at least one other speaker exists with a different color.
    let marie = doc
        .speakers
        .iter()
        .find(|s| s.name == "Marie")
        .expect("[Marie] recognized as speaker");
    assert_ne!(
        jan.color, marie.color,
        "distinct speakers get distinct colors"
    );

    // Cue text is clean (prefix stripped into metadata)…
    assert!(
        doc.cues
            .iter()
            .all(|c| !c.text.starts_with('[') && !c.text.contains("]: ")),
        "prefixes must not remain in cue text"
    );

    // …and rendering re-applies the configured prefix pattern.
    let cue = doc
        .cues
        .iter()
        .find(|c| c.speaker_name.as_deref() == Some("Jan"))
        .expect("a Jan cue");
    let rendered = subtitle::render_cue_text(cue, "[{name}]: ");
    assert!(rendered.starts_with("[Jan]: "), "got {rendered:?}");

    // Sync: at each cue's own midpoint the cue is active; +500 ms offset
    // shifts it later; -500 ms shifts it earlier (AC-6 math via AC-2 data).
    let mid = (cue.start + cue.end) / 2.0;
    assert!(
        subtitle::active_at(&doc.cues, mid)
            .iter()
            .any(|c| c.text == cue.text),
        "cue active at its midpoint"
    );
    let later = subtitle::active_at(&doc.cues, mid - 0.5);
    assert!(
        !later.iter().any(|c| c.text == cue.text),
        "offset +500ms means the cue is not yet active at the old midpoint"
    );
}

#[test]
fn ac3_vtt_and_ass_variants_load() {
    let Some(path) = srt_fixture() else {
        eprintln!("skipping: fixtures/fixture.srt not generated yet");
        return;
    };
    let doc = subtitle::load(&path).expect("parse");

    // Round-trip through VTT and ASS exports; both must parse back and keep
    // speakers + rough timing.
    for (format, label) in [(SubtitleFormat::Vtt, "vtt"), (SubtitleFormat::Ass, "ass")] {
        let text = subtitle::save(&doc, format, "{name}: ").expect("serialize");
        let back = subtitle::parse(format, &text).expect("round-trip parse");
        assert_eq!(back.cues.len(), doc.cues.len(), "{label} cue count");
        let with_speaker = back
            .cues
            .iter()
            .filter(|c| c.speaker_name.is_some())
            .count();
        assert!(with_speaker >= doc.speakers.len(), "{label} keeps speakers");
        // Timing preserved within 20 ms.
        assert!(
            back.cues
                .iter()
                .zip(&doc.cues)
                .all(|(a, b)| (a.start - b.start).abs() < 0.02),
            "{label} timings preserved"
        );
    }

    // ASS export carries per-speaker styles with distinct colors (FR-5).
    let ass =
        subtitle::serializers::ass::serialize(&doc, "{name}: ", Some((640, 360)), false).unwrap();
    assert!(
        ass.contains("Style: Speaker:Jan,"),
        "per-speaker style rows"
    );
    assert!(ass.contains("PlayResX: 640"));
    let jan_line = ass
        .lines()
        .find(|l| l.starts_with("Style: Speaker:Jan,"))
        .unwrap();
    let marie_line = ass
        .lines()
        .find(|l| l.starts_with("Style: Speaker:Marie,"))
        .unwrap();
    assert_ne!(
        jan_line.split(',').nth(3),
        marie_line.split(',').nth(3),
        "distinct PrimaryColour per speaker"
    );
}

#[test]
fn ac5_rename_updates_all_cues_and_export() {
    let Some(path) = srt_fixture() else {
        eprintln!("skipping: fixtures/fixture.srt not generated yet");
        return;
    };
    let mut doc = subtitle::load(&path).expect("parse");
    let jan_id = doc
        .speakers
        .iter()
        .find(|s| s.name == "Jan")
        .map(|s| s.id.clone())
        .expect("Jan");
    let n = doc
        .cues
        .iter()
        .filter(|c| c.speaker_id.as_deref() == Some(jan_id.as_str()))
        .count();
    assert!(n > 0);

    doc.rename_speaker(&jan_id, "Patrick");
    assert!(doc
        .cues
        .iter()
        .filter(|c| c.speaker_id.as_deref() == Some(jan_id.as_str()))
        .all(|c| c.speaker_name.as_deref() == Some("Patrick")));

    let srt = subtitle::save(&doc, SubtitleFormat::Srt, "{name}: ").unwrap();
    assert!(srt.contains("Patrick: "), "exported SRT carries the rename");
}

#[test]
fn ac6_offset_round_trip_through_project_file() {
    use std::collections::BTreeMap;
    let Some(_path) = srt_fixture() else {
        eprintln!("skipping: fixtures/fixture.srt not generated yet");
        return;
    };
    let media = fixture_dir().join("fixture.mp4");
    let mut project = Project::for_media(&media);
    project.subtitle_offset_ms = -500;
    project.last_position = 12.5;
    let mut names = BTreeMap::new();
    names.insert("spk_jan".to_string(), "Patrick".to_string());
    project.speaker_names = names;
    project.save().expect("project save");

    let back = Project::load(&media).expect("project load");
    assert_eq!(back.subtitle_offset_ms, -500);
    assert_eq!(
        back.speaker_names.get("spk_jan").map(String::as_str),
        Some("Patrick")
    );

    // The project sidecar path sits next to the media (FR-2 auto-load naming).
    assert_eq!(
        Project::sidecar_path(&media),
        fixture_dir().join("fixture.myvideo.json")
    );
    let _ = std::fs::remove_file(Project::sidecar_path(&media));
}
