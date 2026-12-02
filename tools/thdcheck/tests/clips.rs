//! The checker against real streams.
//!
//! * Dolby's own encodes in `tests/reference/` must pass with no error and no
//!   warning, and decode to the PCM FFmpeg decodes.
//! * The streams of Arc tests 1 and 2 must fail for the reasons the tests
//!   found (`docs/research/arc-test-2.md`).
//! * A Dolby stream damaged in one known place must be reported under the rule
//!   for that place.
//!
//! The references are Matroska files, so these tests need an `ffmpeg` to pull
//! the track out (`$FFMPEG`, else the one on the path). The fixtures are raw.

use std::path::PathBuf;
use std::sync::OnceLock;

use thdcheck::report::Severity;
use thdcheck::stream::{parse_directory, MajorSync};
use thdcheck::{check, crc, input, Options, Report, Verdict};

fn repo(path: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(path).to_string_lossy().into_owned()
}

/// The disc clips are not in the repository (they are excerpts of Chris's
/// discs): `scripts/get-reference-clips.sh` copies them into `tests/reference/`.
/// CI has no copy and sets `DTS2TRUEHD_NO_CLIPS=1`, which skips the tests
/// that need one; anywhere else a missing clip is an error.
fn clips_present() -> bool {
    if std::path::Path::new(&repo("tests/reference/sample_7.1_TrueHD.mka")).exists() {
        return true;
    }
    assert!(
        std::env::var("DTS2TRUEHD_NO_CLIPS").as_deref() == Ok("1"),
        "tests/reference/ has no disc clips: run scripts/get-reference-clips.sh, or set DTS2TRUEHD_NO_CLIPS=1 to skip these tests"
    );
    false
}

/// Returns from the test when the disc clips are missing (and allowed to be).
macro_rules! need_clips {
    () => {
        if !clips_present() {
            eprintln!("skipped: no disc clips in tests/reference/ (DTS2TRUEHD_NO_CLIPS=1)");
            return;
        }
    };
}

fn reference(name: &str) -> Vec<u8> {
    let path = repo(&format!("tests/reference/{name}"));
    input::load(&path, &input::default_ffmpeg(), 0)
        .unwrap_or_else(|e| panic!("{e}\nthese tests need ffmpeg: set FFMPEG or put it on the path"))
}

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn dolby71() -> &'static [u8] {
    static S: OnceLock<Vec<u8>> = OnceLock::new();
    S.get_or_init(|| reference("sample_7.1_TrueHD.mka"))
}

/// (offset, length) of every access unit.
fn units(data: &[u8]) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    let mut pos = 0;
    while pos + 4 <= data.len() {
        let len = ((usize::from(data[pos]) << 8 | usize::from(data[pos + 1])) & 0xFFF) * 2;
        assert!(len >= 4 && pos + len <= data.len(), "broken test stream");
        v.push((pos, len));
        pos += len;
    }
    v
}

/// The first `n` access units of Dolby's 7.1 stream: small enough to check
/// once per damaged copy.
fn dolby71_head(n: usize) -> Vec<u8> {
    head(dolby71(), n)
}

fn head(d: &[u8], n: usize) -> Vec<u8> {
    let (off, len) = units(d)[n - 1];
    d[..off + len].to_vec()
}

fn is_major(unit: &[u8]) -> bool {
    unit.len() >= 8 && unit[4..8] == [0xF8, 0x72, 0x6F, 0xBA]
}

fn fix_major_sync_crc(unit: &mut [u8]) {
    let size = MajorSync::parse(&unit[4..]).unwrap().size;
    let crc = crc::major_sync_crc(&unit[4..4 + size - 2]);
    unit[4 + size - 2] = crc as u8;
    unit[4 + size - 1] = (crc >> 8) as u8;
}

/// Offset of the first substream segment in a unit, and the substream count.
fn segments_start(unit: &[u8], substreams: usize) -> usize {
    let header = if is_major(unit) { 4 + MajorSync::parse(&unit[4..]).unwrap().size } else { 4 };
    let (_, dir_len) = parse_directory(&unit[header..], substreams).unwrap();
    header + dir_len
}

fn fix_check_nibble(unit: &mut [u8], substreams: usize) {
    let header = if is_major(unit) { 4 + MajorSync::parse(&unit[4..]).unwrap().size } else { 4 };
    let (_, dir_len) = parse_directory(&unit[header..], substreams).unwrap();
    let nib = crc::nibble_xor(&[&unit[..4], &unit[header..header + dir_len]]);
    unit[0] ^= (nib ^ 0xF) << 4;
}

fn run(data: &[u8]) -> Report {
    check(data, &Options::default())
}

fn errors(rep: &Report) -> Vec<&'static str> {
    rep.rule_ids(Severity::Error)
}

fn warnings(rep: &Report) -> Vec<&'static str> {
    rep.rule_ids(Severity::Warning)
}

fn assert_clean(rep: &Report, what: &str) {
    assert_eq!(rep.verdict(), Verdict::Pass, "{what}:\n{}", rep.to_text(what));
    assert!(errors(rep).is_empty() && warnings(rep).is_empty(), "{what}");
}

// ---------------------------------------------------------------- references

#[test]
fn dolby_7_1_reference_passes_clean() {
    need_clips!();
    let rep = run(dolby71());
    assert_clean(&rep, "sample_7.1_TrueHD.mka");
    let text = rep.to_text("ref");
    // Each of the three presentations decodes and matches all its check words.
    assert_eq!(text.matches("561 of 561 passed").count(), 3, "{text}");
    // 2ch and 6ch: the same bytes FFmpeg 6.1.1 writes with `-downmix stereo`
    // and `-downmix 5.1(side)` as s24le. 8ch: the same per channel; FFmpeg
    // orders the back and side pairs the other way round.
    assert!(text.contains("aa2dd2266028210d9cae15b4ef99e39e"), "{text}");
    assert!(text.contains("0e6002f3da641ad13d6a01ee84898294"), "{text}");
    assert!(text.contains("b6f3ae97679ce396db4fd4ee147d22dc"), "{text}");
    // Figures `truehdd verify` reports for the same stream.
    assert!(text.contains("3594 of 30000 bytes"), "{text}");
    assert!(text.contains("8484 of 90000 bytes"), "{text}");
    assert!(text.contains("11464 of 120000 bytes"), "{text}");
    // Dolby's encoder schedule and peak rate hold for every access unit.
    assert!(text.contains("71935 of 71935"), "{text}");
    assert!(text.contains("1566 / 1566"), "{text}");
    assert!(text.contains("sample 2882560"), "{text}");
}

#[test]
fn dolby_atmos_reference_passes_clean() {
    need_clips!();
    let rep = run(&reference("sample_7.1_MLP_FBA_TrueHD_Atmos.mka"));
    assert_clean(&rep, "sample_7.1_MLP_FBA_TrueHD_Atmos.mka");
    let text = rep.to_text("ref");
    assert_eq!(text.matches("561 of 561 passed").count(), 3, "{text}");
    assert!(text.contains("71935 of 71935"), "{text}");
    assert!(text.contains("1961 / 1961"), "{text}");
    // The 16-channel substream is parsed to the last bit but not decoded.
    assert!(rep.rule_ids(Severity::Info).contains(&"decode.not-verified"));
}

// ------------------------------------------------------- Arc test 1 and 2 clips

/// Clip A (test 1, silent on the Arc): harlettizer's 7.1 in two substreams.
#[test]
fn harlettizer_two_substream_7_1_fails_on_its_layout() {
    let rep = run(&fixture("harlettizer_7.1_two_substreams.thd"));
    assert_eq!(rep.verdict(), Verdict::Fail);
    assert_eq!(errors(&rep), ["layout.assignment-mismatch", "layout.copy-assignment", "layout.presentation-channels"]);
    assert_eq!(warnings(&rep), ["fold.not-a-downmix", "timing.dee-schedule", "timing.peak-mismatch"]);
}

/// Clip B (test 1, silent; with 0x7C in test 2 it played with dropouts):
/// subwoofa's 7.1 in three substreams, announced as 0x3C.
#[test]
fn subwoofa_7_1_fails_on_layout_and_coding() {
    let rep = run(&fixture("subwoofa_7.1_0x3c.thd"));
    assert_eq!(rep.verdict(), Verdict::Fail);
    assert_eq!(
        errors(&rep),
        ["block.huff-lsbs", "layout.copy-assignment", "layout.substream-count", "restart.lossless-check"]
    );
    assert_eq!(warnings(&rep), ["restart.hires-output-timing", "timing.peak-mismatch"]);
}

/// Clip E (test 2, plays): stock FFmpeg 5.1. Legal, but not what Dolby's
/// encoder writes.
#[test]
fn ffmpeg_5_1_passes_with_warnings() {
    let rep = run(&fixture("ffmpeg_5.1.thd"));
    assert_eq!(rep.verdict(), Verdict::Warnings, "{}", rep.to_text("E"));
    assert!(errors(&rep).is_empty());
    assert_eq!(warnings(&rep), ["fold.not-a-downmix", "restart.hires-output-timing", "timing.peak-mismatch"]);
    assert_eq!(rep.to_text("E").matches("255 of 255 passed").count(), 2);
}

/// Clip D1 (test 2, silent): Dolby's stream with nothing changed but
/// substream_info 0x7C -> 0x3C.
#[test]
fn end_of_stream_padding_is_not_output() {
    // 5,127 samples of stereo noise: the last access unit carries 33 samples
    // of padding that its end-of-stream marker (zero_samples) tells decoders
    // to drop. The digest is FFmpeg n9.1's s24le output of the same stream.
    let rep = run(&fixture("harlettizer_stereo_5127_samples.thd"));
    let text = rep.to_text("fixture");
    assert!(text.contains("5127"), "{text}");
    assert!(text.contains("244ae8aafdb21573a630699cab672ee5"), "{text}");
}

#[test]
fn dolby_stream_announced_as_0x3c_fails_on_its_layout() {
    need_clips!();
    let mut d = dolby71_head(1024);
    for (off, len) in units(&d) {
        let unit = &mut d[off..off + len];
        if is_major(unit) {
            assert_eq!(unit[21], 0x7C);
            unit[21] = 0x3C;
            fix_major_sync_crc(unit);
        }
    }
    let rep = run(&d);
    assert_eq!(errors(&rep), ["layout.copy-assignment", "layout.substream-count"]);
    assert!(warnings(&rep).is_empty());
}

// ------------------------------------------------------------ damaged streams

#[test]
fn undamaged_head_of_the_reference_passes_clean() {
    need_clips!();
    assert_clean(&run(&dolby71_head(1024)), "first 1024 access units");
}

#[test]
fn damaged_major_sync_is_a_crc_error() {
    need_clips!();
    let mut d = dolby71_head(1024);
    d[4 + 22] ^= 0x01; // inside channel_meaning
    let rep = run(&d);
    assert!(errors(&rep).contains(&"sync.crc"), "{:?}", errors(&rep));
}

#[test]
fn damaged_check_nibble_is_reported() {
    need_clips!();
    let mut d = dolby71_head(1024);
    let (off, _) = units(&d)[5];
    d[off] ^= 0x10;
    assert_eq!(errors(&run(&d)), ["au.check-nibble"]);
}

#[test]
fn flipped_audio_bit_fails_parity_and_lossless_check() {
    need_clips!();
    let mut d = dolby71_head(1024);
    let (off, len) = units(&d)[10];
    let start = segments_start(&d[off..off + len], 3);
    d[off + start + 20] ^= 0x04;
    let e = errors(&run(&d));
    assert!(e.contains(&"segment.parity"), "{e:?}");
    assert!(e.contains(&"segment.crc"), "{e:?}");
}

#[test]
fn wrong_restart_sync_word_is_reported() {
    need_clips!();
    let mut d = dolby71_head(1024);
    let (off, len) = units(&d)[0];
    let start = segments_start(&d[off..off + len], 3);
    // block_header_exists, restart_header_exists, then the 14-bit sync word:
    // 0x31EA -> 0x31EB in substream 0.
    assert_eq!(u16::from_be_bytes([d[off + start], d[off + start + 1]]) & 0x3FFF, 0x31EA);
    d[off + start + 1] ^= 0x01;
    let e = errors(&run(&d));
    assert!(e.contains(&"restart.sync-word"), "{e:?}");
}

#[test]
fn understated_peak_data_rate_is_an_error() {
    need_clips!();
    let mut d = dolby71_head(1024);
    for (off, len) in units(&d) {
        let unit = &mut d[off..off + len];
        if is_major(unit) {
            // variable_rate (1 bit) + peak_data_rate (15 bits)
            assert_eq!(u16::from_be_bytes([unit[18], unit[19]]), 0x8000 | 1566);
            unit[18..20].copy_from_slice(&(0x8000u16 | 800).to_be_bytes());
            fix_major_sync_crc(unit);
        }
    }
    let e = errors(&run(&d));
    assert_eq!(e, ["timing.peak-exceeded"]);
}

#[test]
fn moved_input_timing_leaves_dolbys_schedule() {
    need_clips!();
    let mut d = dolby71_head(1024);
    let (off, len) = units(&d)[500];
    let unit = &mut d[off..off + len];
    assert!(!is_major(unit));
    let t = u16::from_be_bytes([unit[2], unit[3]]).wrapping_sub(3);
    unit[2..4].copy_from_slice(&t.to_be_bytes());
    fix_check_nibble(unit, 3);
    let rep = run(&d);
    assert!(errors(&rep).is_empty(), "{:?}", errors(&rep));
    assert!(warnings(&rep).contains(&"timing.dee-schedule"), "{:?}", warnings(&rep));
}

#[test]
fn truncated_stream_is_a_length_error() {
    need_clips!();
    let mut d = dolby71_head(1024);
    d.truncate(d.len() - 7);
    assert_eq!(errors(&run(&d)), ["au.length"]);
}

#[test]
fn repeated_access_unit_breaks_timing_and_decode() {
    need_clips!();
    let mut d = dolby71_head(1024);
    let (off, len) = units(&d)[300];
    let copy = d[off..off + len].to_vec();
    d.splice(off..off, copy);
    let e = errors(&run(&d));
    assert!(e.contains(&"timing.input-order"), "{e:?}");
}

/// Whatever is wrong with a stream, the checker has to report it, not crash.
#[test]
fn random_damage_never_panics() {
    need_clips!();
    let rounds: usize = std::env::var("THDCHECK_FUZZ_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
    let sources = [
        dolby71_head(160),
        head(&reference("sample_7.1_MLP_FBA_TrueHD_Atmos.mka"), 160),
        fixture("ffmpeg_5.1.thd")[..20_000].to_vec(),
        fixture("subwoofa_7.1_0x3c.thd")[80_000..].to_vec(),
    ];
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for round in 0..rounds {
        let mut d = sources[round % sources.len()].clone();
        match next() % 4 {
            0 => {
                // a few flipped bits
                for _ in 0..1 + next() % 4 {
                    let i = (next() % d.len() as u64) as usize;
                    d[i] ^= 1 << (next() % 8);
                }
            }
            1 => {
                // a run of random bytes
                let i = (next() % d.len() as u64) as usize;
                let n = (1 + next() % 64) as usize;
                for b in d.iter_mut().skip(i).take(n) {
                    *b = next() as u8;
                }
            }
            2 => d.truncate((next() % d.len() as u64) as usize),
            _ => {
                // bytes cut out of the middle
                let i = (next() % d.len() as u64) as usize;
                let n = ((1 + next() % 512) as usize).min(d.len() - i);
                d.drain(i..i + n);
            }
        }
        let rep = run(&d);
        let _ = rep.to_text("fuzz");
        let _ = rep.to_json("fuzz");
    }
    assert_eq!(run(&[]).verdict(), Verdict::Fail);
}
