use super::*;
use std::collections::BTreeSet;

#[test]
fn launch_clamps_and_loops_wrap() {
    let idle = frame_index("idle", 0);
    assert_eq!(frame_index("intro", 0), idle);
    assert_ne!(frame_index("intro", INTRO_MS / 2), idle);
    assert_eq!(frame_index("intro", INTRO_MS), idle);
    assert_eq!(frame_index("intro", u64::MAX), idle);
    assert_eq!(frame_index("unknown", 0), idle);

    for (state, duration) in [("running", 3730), ("upload", 1100), ("download", 1100)] {
        assert_eq!(frame_index(state, 0), frame_index(state, duration));
        assert_ne!(frame_index(state, 0), frame_index(state, duration / 4));
        assert_eq!(
            frame_index(state, u64::MAX),
            frame_index(state, u64::MAX % duration)
        );
    }
}

#[test]
fn all_semantic_static_poses_are_distinct() {
    let mut seen = BTreeSet::new();
    for state in [
        "idle", "running", "waiting", "upload", "download", "success", "error",
    ] {
        assert!(seen.insert(tray(state, 0)), "{state}");
    }
}

#[test]
fn native_deadlines_skip_holds_and_never_drift_after_a_slow_paint() {
    for (name, limit) in [
        ("intro", INTRO_MS),
        ("running", 7460),
        ("download", 3300),
        ("upload", 3300),
        ("success", 450),
        ("waiting", 560),
        ("error", 360),
    ] {
        // Walk backwards to obtain the next visible change independently
        // from the sampling formula. Test every possible late wake-up.
        let mut next = limit;
        for ms in (0..limit).rev() {
            if frame_index(name, ms) != frame_index(name, ms + 1) {
                next = ms + 1;
            }
            assert_eq!(next_change(name, ms), Some(next - ms), "{name} at {ms}");
        }
        assert_eq!(next_change(name, limit), None);
        assert_eq!(next_change(name, u64::MAX), None);
    }
    assert_eq!(next_change("idle", 0), None);
}

#[test]
fn monochrome_errors_cannot_be_mistaken_for_the_launch_x() {
    let template = include_bytes!("template.rgba");
    let icon = |i: &usize| &template[i * TRAY_BYTES..(i + 1) * TRAY_BYTES];
    for error in tracks::ERROR.1 {
        for pose in tracks::INTRO.1 {
            assert_ne!(icon(error), icon(pose));
        }
    }
}

#[test]
fn intro_settles_on_the_idle_mask_at_the_installed_launcher_size() {
    let installed = include_bytes!("../../../../icons/icon.iconset/icon_256x256.png");
    let idle = dock("idle", 0);
    // The stored frame is an intensity mask. The installed launcher already
    // includes the glass finish, so compare PNG signature and dimensions.
    assert_eq!(&idle[..24], &installed[..24]);
    assert_eq!(dock("intro", INTRO_MS), idle);
}

#[test]
fn all_generated_frames_fit_the_native_packs() {
    let mut seen = BTreeSet::new();
    for (state, (duration, samples)) in [
        ("intro", tracks::INTRO),
        ("running", tracks::RUNNING),
        ("upload", tracks::UPLOAD),
        ("download", tracks::DOWNLOAD),
        ("waiting", tracks::WAITING),
        ("success", tracks::SUCCESS),
        ("error", tracks::ERROR),
    ] {
        for (slot, expected) in samples.iter().enumerate() {
            let elapsed = (slot as u64 * duration).div_ceil(samples.len() as u64);
            assert_eq!(frame_index(state, elapsed), *expected);
            seen.insert(*expected);
            let png = dock(state, elapsed);
            assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
            assert_eq!(&png[16..26], &[0, 0, 1, 0, 0, 0, 1, 0, 8, 6]);
            assert_eq!(tray(state, elapsed).len(), TRAY_BYTES);
        }
    }

    assert_eq!(seen.len() + 1, tracks::DOCK_OFFSETS.len());
    assert_eq!(tracks::DOCK_OFFSETS.last(), Some(&DOCK.len()));
    assert_eq!(seen.len() * TRAY_BYTES, TRAY.len());

    let template = include_bytes!("template.rgba");
    assert_eq!(template.len(), TRAY.len());
    assert!(template.chunks_exact(4).all(|px| px[..3] == [0; 3]));
    for frame in template.chunks_exact(TRAY_BYTES) {
        assert!(frame.chunks_exact(4).any(|px| px[3] == 255));
        assert_eq!(frame[3], 0);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn measured_paths_are_independent_and_idle_artwork_is_immutable() {
    let surface = glass::Surface {
        material: super::super::model::Material::Clear,
        reflections: false,
    };
    let render = |values: &[u8]| progress::render(values, surface, "running", 0);
    let before = dock("idle", 0).to_vec();
    let mut seen = BTreeSet::new();
    for values in [
        [0, 0, 0],
        [100, 0, 0],
        [0, 100, 0],
        [0, 0, 100],
        [100, 100, 100],
    ] {
        let Some(image) = render(&values) else {
            panic!("progress rendering failed")
        };
        assert!(seen.insert(image));
    }
    assert!(render(&[]).is_some());
    assert!(render(&[1, 2, 3, 4]).is_none());
    assert_eq!(dock("idle", 0), before);
}

#[cfg(target_os = "macos")]
#[test]
fn glass_lighting_preserves_alerts_and_respects_static_progress() {
    use super::super::model::Material;
    let mut finishes = BTreeSet::new();
    for material in [Material::Clear, Material::Frost, Material::Prism] {
        let still = glass::Surface {
            material,
            reflections: false,
        };
        let measured = |surface, ms| progress::render(&[25, 50, 75], surface, "running", ms);
        let base = measured(still, 0).expect("three lanes");
        assert_eq!(Some(&base), measured(still, 932).as_ref());
        let moving = glass::Surface {
            reflections: true,
            ..still
        };
        assert_ne!(Some(&base), measured(moving, 932).as_ref());
        assert!(finishes.insert(base));
        let mut pixels = [
            0, 0, 0, 0, 163, 57, 87, 255, 255, 255, 255, 255, 50, 79, 104, 255,
        ];
        still.apply(&mut pixels, 2, 0, "error", 0);
        assert_eq!(pixels[..8], [0, 0, 0, 0, 163, 57, 87, 255]);
        assert_eq!(pixels[15], 255);
    }
}
