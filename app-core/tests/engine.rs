//! End-to-end tests of the conversion engine (gate of step A3 in
//! `docs/APP-PLAN.md`): every source row of `docs/CONVERSIONS.md` gives the
//! expected new tracks, each decodes bit for bit to its source, every other
//! stream is copied unchanged, default flags are as set, Stop leaves no
//! files, Unicode and long paths work.
//!
//! They need ffmpeg, ffprobe and mkvmerge (found as the app finds them, see
//! `Tools::find`). Without them each test says so and passes, unless
//! `DTS2TRUEHD_REQUIRE_TOOLS=1` (set in CI), where a missing tool fails.
//! Run them in release mode: the TrueHD encoder is slow without optimisation.
//!
//! The disc clips of `tests/reference/` are not in the repository (copy them
//! with `scripts/get-reference-clips.sh`). The two tests that read them fail
//! without them, unless `DTS2TRUEHD_NO_CLIPS=1` (set in CI), where they say so
//! and pass. Every other test uses generated files only.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use app_core::{
    offer, probe, run, CancelToken, DefaultAudio, Error, Event, MediaInfo, Options, Plan, Report, Stage, Target, Tools,
};

fn tools() -> Option<Tools> {
    match Tools::find() {
        Ok(t) => Some(t),
        Err(e) if std::env::var("DTS2TRUEHD_REQUIRE_TOOLS").as_deref() == Ok("1") => panic!("{e}"),
        Err(e) => {
            eprintln!("skipped: {e}");
            None
        }
    }
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

/// Whether the disc clips are in `tests/reference/`. Missing clips fail the
/// test unless `DTS2TRUEHD_NO_CLIPS=1`.
fn clips_present() -> bool {
    if repo().join("tests/reference/sample_7.1_DTS-HD-MA.mka").exists() {
        return true;
    }
    assert!(
        std::env::var("DTS2TRUEHD_NO_CLIPS").as_deref() == Ok("1"),
        "tests/reference/ has no disc clips: run scripts/get-reference-clips.sh, or set DTS2TRUEHD_NO_CLIPS=1 to skip these tests"
    );
    eprintln!("skipped: no disc clips in tests/reference/ (DTS2TRUEHD_NO_CLIPS=1)");
    false
}

/// A fresh, empty folder for one test.
fn workdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("dts2truehd-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> =
        fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn check(t: &Tools, cmd: &mut Command) -> String {
    let out = cmd.output().unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
    assert!(out.status.success(), "{cmd:?}: {}", String::from_utf8_lossy(&out.stderr));
    let _ = t;
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// MD5 of a track decoded to 32-bit PCM, by FFmpeg's own md5 muxer (not
/// the engine's hashing).
fn decoded_md5(t: &Tools, file: &Path, index: usize, bitexact: bool) -> String {
    let mut cmd = Command::new(&t.ffmpeg);
    cmd.args(["-nostdin", "-v", "error"]);
    if bitexact {
        cmd.args(["-flags", "bitexact"]);
    }
    cmd.arg("-i").arg(file).args(["-map", &format!("0:{index}"), "-c:a", "pcm_s32le", "-f", "md5", "-"]);
    check(t, &mut cmd).trim().trim_start_matches("MD5=").to_string()
}

fn convert(t: &Tools, info: &MediaInfo, plan: &Plan, options: &Options) -> Result<Report, Error> {
    run(t, info, plan, options, &CancelToken::new(), &mut |_| {}).map_err(|f| {
        eprintln!("{}", f.log);
        f.error
    })
}

/// Puts a raw stream (or any file mkvmerge reads) into an MKV.
fn wrap_mkv(t: &Tools, src: &Path, dst: &Path) {
    check(t, Command::new(&t.mkvmerge).arg("-q").arg("-o").arg(dst).arg(src));
}

struct Row {
    clip: &'static str,
    /// The format list, recommended first.
    offers: &'static [Target],
    layout: &'static str,
}

const LOSSLESS_FIRST: &[Target] = &[Target::TrueHd, Target::Eac3, Target::Ac3, Target::Flac];
const LOSSY_FIRST: &[Target] = &[Target::Eac3, Target::Ac3, Target::TrueHd, Target::Flac];

/// The source rows of docs/CONVERSIONS.md that have a real clip.
const ROWS: &[Row] = &[
    Row { clip: "sample_7.1_DTS-HD-MA.mka", offers: LOSSLESS_FIRST, layout: "7.1" },
    Row { clip: "sample_7.1_DTS-HD-MA_DTS-X.mka", offers: LOSSLESS_FIRST, layout: "7.1" },
    Row { clip: "sample_7.1_DTS-HD-HRA.mka", offers: LOSSLESS_FIRST, layout: "7.1" },
    Row { clip: "sample_5.1_DTS.mka", offers: LOSSY_FIRST, layout: "5.1" },
    Row { clip: "sample_7.1_TrueHD.mka", offers: &[], layout: "7.1" },
    Row { clip: "sample_7.1_MLP_FBA_TrueHD_Atmos.mka", offers: &[], layout: "7.1" },
    Row { clip: "sample_7.1_EAC3_DDPlus_384k.mka", offers: &[], layout: "7.1" },
    Row { clip: "sample_5.1_EAC3_DDPlus_192k.mka", offers: &[], layout: "5.1" },
    Row { clip: "sample_7.1_EAC3_DDPlus_Atmos_JOC16_1280k_a.mka", offers: &[], layout: "7.1" },
    Row { clip: "sample_5.1_EAC3_DDPlus_Atmos_JOC12_448k_a.mka", offers: &[], layout: "5.1" },
    Row { clip: "sample_5.1_AC3_SurroundEX_flagged_640k.ac3", offers: &[], layout: "5.1" },
];

/// Every format each clip offers, all in one new file: the lossless ones
/// bit for bit, E-AC-3 and AC-3 through the sound check (and, apart from
/// the engine, FFmpeg's decode of them close to the source's).
#[test]
fn every_source_row_gives_its_new_tracks() {
    let Some(t) = tools() else { return };
    if !clips_present() {
        return;
    }
    let dir = workdir("rows");
    for row in ROWS {
        let clip = repo().join("tests/reference").join(row.clip);
        let src = if row.clip.ends_with(".mka") {
            clip.clone()
        } else {
            let mkv = dir.join(format!("{}.mkv", row.clip));
            wrap_mkv(&t, &clip, &mkv);
            mkv
        };
        let info = probe(&t, &src).unwrap_or_else(|e| panic!("{}: {e}", row.clip));
        let track = info.audio_tracks().next().unwrap().clone();
        let o = offer(&track).unwrap();
        let got: Vec<Target> = o.formats.iter().map(|f| f.target).collect();
        assert_eq!(got, row.offers, "{}: {:?}", row.clip, o.missing);
        if row.offers.is_empty() {
            let why = o.reason().unwrap().to_string();
            assert!(why.ends_with("plays on the soundbar as it is. A copy would only be bigger."), "{why}");
            continue;
        }
        let mut plan = Plan::new(&info);
        plan.destination = dir.join(format!("{} (DTS2TrueHD).mkv", row.clip));
        for &target in row.offers {
            plan.add(&info, track.id, target).unwrap();
        }
        let report = convert(&t, &info, &plan, &Options::default()).unwrap_or_else(|e| panic!("{}: {e}", row.clip));

        // Independently of the engine: FFmpeg's md5 of the source track and
        // of each lossless new track in the new file.
        let bitexact = track.audio.as_ref().unwrap().source.name().starts_with("DTS");
        let want = decoded_md5(&t, &src, track.ffmpeg_index, bitexact);
        let out = probe(&t, &report.destination).unwrap();
        assert_eq!(out.tracks.len(), info.tracks.len() + plan.new_tracks.len());
        for n in &report.new_tracks {
            let f = o.get(n.target).unwrap();
            let ot = out.track(n.id).unwrap();
            let a = ot.audio.as_ref().unwrap();
            assert_eq!(ot.name.as_deref(), Some(f.label().as_str()));
            assert!(!ot.default, "new tracks are not default");
            if n.target.is_lossy() {
                let sound = n.sound.as_ref().expect("sound check");
                assert!(!n.bit_exact);
                assert_eq!(a.layout.short_name(), "5.1", "{}: {}", row.clip, n.target);
                assert_eq!(a.sample_rate, 48_000);
                let (worst, delay) = (sound.worst_db.unwrap(), sound.delay_ms.unwrap());
                assert!(worst >= 20.0 && delay.abs() < 0.1, "{}: {} {sound:?}", row.clip, n.target);
                eprintln!("{}: {} worst second {worst:.1} dB", row.clip, f.label());
            } else {
                assert!(n.bit_exact);
                assert_eq!(a.layout.short_name(), row.layout, "{}: {}", row.clip, n.target);
                assert_eq!(a.bit_depth, Some(24), "{}: {}", row.clip, n.target);
                assert_eq!(
                    decoded_md5(&t, &report.destination, ot.ffmpeg_index, false),
                    want,
                    "{}: {}",
                    row.clip,
                    n.target
                );
            }
        }
        eprintln!("{}: {} new tracks", row.clip, report.new_tracks.len());
    }
    let _ = fs::remove_dir_all(&dir);
}

/// A WAVE_FORMAT_EXTENSIBLE file with a different tone and some noise in
/// each channel (the LFE channel, if any, a 50 Hz tone).
fn write_wav(path: &Path, channels: u16, mask: u32, rate: u32, bits: u16, seconds: f64) {
    write_wav_as(path, channels, mask, rate, bits, false, seconds);
}

/// [`write_wav`], with 32-bit float samples if `float`.
fn write_wav_as(path: &Path, channels: u16, mask: u32, rate: u32, bits: u16, float: bool, seconds: f64) {
    let frames = (f64::from(rate) * seconds) as usize;
    let bytes = usize::from(bits / 8);
    let mut data = Vec::with_capacity(frames * usize::from(channels) * bytes);
    let mut seed = 0x1234_5678u32;
    let full = f64::from((1u32 << (bits - 1)) - 1);
    let lfe = (mask & 0x8 != 0).then(|| (mask & 0x7).count_ones() as u16);
    for i in 0..frames {
        for c in 0..channels {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = f64::from((seed >> 16) as i16) / 32768.0 * 0.0005;
            let f = if Some(c) == lfe { 50.0 } else { 110.0 * f64::from(c + 1) };
            let v = (2.0 * std::f64::consts::PI * f * i as f64 / f64::from(rate)).sin() * 0.4 + noise;
            if float {
                data.extend_from_slice(&(v as f32).to_le_bytes());
            } else {
                data.extend_from_slice(&((v * full).round() as i32).to_le_bytes()[..bytes]);
            }
        }
    }
    let mut h = Vec::new();
    h.extend_from_slice(b"RIFF");
    h.extend_from_slice(&((4 + 8 + 40 + 8 + data.len()) as u32).to_le_bytes());
    h.extend_from_slice(b"WAVEfmt ");
    h.extend_from_slice(&40u32.to_le_bytes());
    h.extend_from_slice(&0xFFFEu16.to_le_bytes());
    h.extend_from_slice(&channels.to_le_bytes());
    h.extend_from_slice(&rate.to_le_bytes());
    h.extend_from_slice(&(rate * u32::from(channels) * u32::from(bits / 8)).to_le_bytes());
    h.extend_from_slice(&(channels * bits / 8).to_le_bytes());
    h.extend_from_slice(&bits.to_le_bytes());
    h.extend_from_slice(&22u16.to_le_bytes());
    h.extend_from_slice(&bits.to_le_bytes());
    h.extend_from_slice(&mask.to_le_bytes());
    h.extend_from_slice(&[u8::from(float) * 2 + 1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71]);
    h.extend_from_slice(b"data");
    h.extend_from_slice(&(data.len() as u32).to_le_bytes());
    h.extend_from_slice(&data);
    fs::write(path, h).unwrap();
}

/// Layouts beyond the real clips (the "other layout" row, rates, 16-bit),
/// as lossless sources: FLAC in MKV (keeps the channel mask) and PCM in MKV.
#[test]
fn other_layouts_rates_and_depths() {
    let Some(t) = tools() else { return };
    let dir = workdir("layouts");
    // (FFmpeg name, mask, rate, bits, TrueHD offered, name of the new TrueHD track)
    let cases: &[(&str, u32, u32, u16, bool, &str)] = &[
        ("mono", 0x4, 48_000, 24, true, "1.0"),
        ("stereo-16", 0x3, 44_100, 16, true, "2.0"),
        ("2.1", 0xB, 48_000, 24, true, "2.1"),
        ("3.0", 0x7, 48_000, 24, true, "3.0"),
        ("4.0", 0x107, 48_000, 24, true, "4.0"),
        ("quad", 0x33, 48_000, 24, true, "quad"),
        ("5.0", 0x607, 48_000, 24, true, "5.0"),
        ("5.1-192k", 0x60F, 192_000, 24, true, "5.1"),
        ("hexagonal", 0x137, 48_000, 24, true, "6.0"),
        ("6.1", 0x70F, 48_000, 24, true, "6.1"),
        ("6.1(back)", 0x13F, 48_000, 24, true, "6.1"),
        ("7.0", 0x637, 48_000, 24, true, "7.0"),
        ("7.1-96k", 0x63F, 96_000, 24, true, "7.1"),
        ("7.1(wide)", 0xFF, 48_000, 24, false, ""),
        ("7.1-192k", 0x63F, 192_000, 24, false, ""),
    ];
    for &(name, mask, rate, bits, truehd, out_name) in cases {
        let channels = mask.count_ones() as u16;
        let wav = dir.join(format!("{name}.wav"));
        write_wav(&wav, channels, mask, rate, bits, 2.0);
        // FFmpeg's FLAC writer stores the channel mask; mkvmerge keeps it.
        let flac = dir.join(format!("{name}.flac"));
        check(
            &t,
            Command::new(&t.ffmpeg).args(["-nostdin", "-v", "error", "-i"]).arg(&wav).args(["-c:a", "flac"]).arg(&flac),
        );
        let src = dir.join(format!("{name}.mkv"));
        wrap_mkv(&t, &flac, &src);
        let info = probe(&t, &src).unwrap();
        let track = info.audio_tracks().next().unwrap().clone();
        let a = track.audio.as_ref().unwrap();
        assert_eq!(a.layout.mask(), mask, "{name}: layout {}", a.layout.description);
        let o = offer(&track).unwrap();
        assert!(o.get(Target::Flac).is_err(), "{name}: FLAC source offers no FLAC");
        assert_eq!(o.get(Target::TrueHd).is_ok(), truehd, "{name}: {:?}", o.get(Target::TrueHd));
        if truehd {
            assert_eq!(o.recommended().unwrap().target, Target::TrueHd, "{name}");
        } else {
            let why = o.get(Target::TrueHd).unwrap_err().to_string();
            assert!(why.starts_with("Can't encode") && why.ends_with("Use FLAC for this track."), "{why}");
            eprintln!("{name}: {why}");
            continue;
        }
        let mut plan = Plan::new(&info);
        plan.add(&info, track.id, Target::TrueHd).unwrap();
        let report = convert(&t, &info, &plan, &Options::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
        let n = &report.new_tracks[0];
        assert!(n.bit_exact);
        assert_eq!(plan.new_tracks[0].name, format!("TrueHD {out_name}"));
        let out = probe(&t, &report.destination).unwrap();
        let o = out.track(n.id).unwrap().audio.clone().unwrap();
        // FFmpeg reports every TrueHD stream as 24-bit (the format doesn't say).
        assert_eq!((o.sample_rate, o.bit_depth, o.channels), (rate, Some(24), u32::from(channels)), "{name}");
        // Where the order is the same (no back pair renamed), FFmpeg decodes
        // the new track to exactly the source's PCM.
        if a.layout.truehd().unwrap().1.is_none() {
            assert_eq!(
                decoded_md5(&t, &src, track.ffmpeg_index, false),
                decoded_md5(&t, &report.destination, o_index(&out, n.id), false)
            );
        }
        eprintln!("{name}: TrueHD {out_name} bit for bit");
    }

    // PCM in MKV (Matroska has no channel mask: 6 channels are 5.1).
    let wav = dir.join("pcm51.wav");
    write_wav(&wav, 6, 0x60F, 48_000, 24, 2.0);
    let src = dir.join("pcm51.mkv");
    wrap_mkv(&t, &wav, &src);
    let info = probe(&t, &src).unwrap();
    let id = info.audio_tracks().next().unwrap().id;
    let mut plan = Plan::new(&info);
    plan.add(&info, id, Target::TrueHd).unwrap();
    plan.add(&info, id, Target::Flac).unwrap();
    let report = convert(&t, &info, &plan, &Options::default()).unwrap();
    assert!(report.new_tracks.iter().all(|n| n.bit_exact));
    assert_eq!(plan.new_tracks.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["TrueHD 5.1", "FLAC 5.1"]);
    let _ = fs::remove_dir_all(&dir);
}

fn o_index(info: &MediaInfo, id: u32) -> usize {
    info.track(id).unwrap().ffmpeg_index
}

fn fixture() -> PathBuf {
    repo().join("tests/remux/fixture.mkv")
}

/// The remux fixture (Dolby Vision 8.1, HDR10, PGS, SRT, ASS, a font,
/// chapters in two languages, IETF language tags, every flag): every copied
/// track the same packet by packet, and every property the same.
#[test]
fn everything_else_is_copied_unchanged() {
    let Some(t) = tools() else { return };
    let dir = workdir("copies");
    let src = dir.join("fixture.mkv");
    fs::copy(fixture(), &src).unwrap();
    let info = probe(&t, &src).unwrap();
    let dts = info.audio_tracks().find(|a| a.codec.contains("DTS")).unwrap().id;
    let mut plan = Plan::new(&info);
    plan.add(&info, dts, Target::TrueHd).unwrap();
    plan.add(&info, dts, Target::Flac).unwrap();
    plan.default_audio = DefaultAudio::New(0);
    let options = Options { check_copies: true, ..Options::default() };
    let report = convert(&t, &info, &plan, &options).unwrap();
    assert_eq!(report.copies_checked, Some(info.tracks.len()));
    let out = probe(&t, &report.destination).unwrap();

    // Order: each new track right after its source track.
    let codecs: Vec<&str> = out.tracks.iter().map(|t| t.codec.as_str()).collect();
    assert_eq!(&codecs[..5], ["HEVC/H.265/MPEG-H", "DTS", "TrueHD", "FLAC", "AC-3"]);
    // New tracks carry the source track's language tag and flags.
    for n in &report.new_tracks {
        let o = out.track(n.id).unwrap();
        assert_eq!(o.language_ietf.as_deref(), Some("es-419"));
        assert!(o.flags.original);
    }
    // Only the new TrueHD track is default among the audio tracks.
    let defaults: Vec<bool> = out.audio_tracks().map(|a| a.default).collect();
    assert_eq!(defaults, [false, true, false, false]);
    // Dolby Vision configuration and HDR10 data, as FFmpeg reads them.
    let side = check(
        &t,
        Command::new(&t.ffprobe)
            .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream_side_data", "-of", "json"])
            .arg(&report.destination),
    );
    assert!(side.contains("DOVI configuration record") && side.contains("\"dv_profile\": 8"), "{side}");
    let _ = fs::remove_dir_all(&dir);
}

/// A source written by FFmpeg, which stores only the legacy ISO 639-2
/// language of each track, and keeps the HEVC parameter sets only in the
/// track header. mkvmerge adds the BCP 47 tag (eng -> en) to every
/// track it copies; the check must accept that and still see the language as
/// unchanged (app 0.1.0 stopped every such file with "Track 0 changed:
/// language").
#[test]
fn legacy_language_tags_only() {
    let Some(t) = tools() else { return };
    let dir = workdir("legacy-lang");
    let src = dir.join("from ffmpeg.mkv");
    check(
        &t,
        Command::new(&t.ffmpeg)
            .args(["-nostdin", "-v", "error", "-i"])
            .arg(fixture())
            .args(["-map", "0:v:0", "-map", "0:a:0", "-map", "0:a:1", "-c", "copy", "-map_chapters", "-1"])
            // Parameter sets only in CodecPrivate, as FFmpeg's libx265
            // writes them: mkvmerge puts them into the first packet.
            .args(["-bsf:v", "filter_units=remove_types=32|33|34"])
            .args(["-metadata:s:0", "language=eng", "-metadata:s:1", "language=ger", "-metadata:s:2", "language=und"])
            .arg(&src),
    );
    let info = probe(&t, &src).unwrap();
    let tags: Vec<(&str, Option<&str>)> =
        info.tracks.iter().map(|t| (t.language.as_str(), t.language_ietf.as_deref())).collect();
    assert_eq!(tags, [("eng", None), ("ger", None), ("und", None)]);
    let dts = info.audio_tracks().find(|a| a.codec.contains("DTS")).unwrap().id;
    let mut plan = Plan::new(&info);
    plan.add(&info, dts, Target::TrueHd).unwrap();
    // With the copy check: mkvmerge rewrites the first packet of
    // FFmpeg-made HEVC (`docs/research/app-engine.md` §3) and writes its own
    // block durations. The check accepts exactly that (app 0.2.0).
    let options = Options { check_copies: true, ..Options::default() };
    let report = convert(&t, &info, &plan, &options).unwrap();
    assert!(report.log.contains("mkvmerge put the HEVC parameter sets"), "{}", report.log);
    assert_eq!(report.copies_checked, Some(info.tracks.len()));
    let out = probe(&t, &report.destination).unwrap();
    let tags: Vec<(&str, Option<&str>)> =
        out.tracks.iter().map(|t| (t.language.as_str(), t.language_ietf.as_deref())).collect();
    assert_eq!(tags, [("eng", Some("en")), ("ger", Some("de")), ("ger", Some("de")), ("und", Some("und"))]);
    let _ = fs::remove_dir_all(&dir);
}

/// A 16 × 16 grey JPEG, as small as FFmpeg writes one.
const COVER_JPEG: &str = concat!(
    "ffd8ffe000104a46494600010200000100010000fffe00104c61766336302e33312e31303200ffdb004300083e3e493e",
    "49555555555555645d6468686864646464686868707070838383707070686870707c7c83838f938f8787838793939b9b",
    "9bbabab2b2d9d9e0ffffffffc4004a000100000000000000000000000000000000010100000000000000000000000000",
    "000000100100000000000000000000000000000000110100000000000000000000000000000000ffc000110800100010",
    "03012200021100031100ffda000c03010002110311003f00000fffd9",
);

/// Cover art, as many rips carry it: FFmpeg lists an image attachment as a
/// video stream, mkvmerge not as a track. The file must still be read, and
/// the cover must come through as an attachment (step B2 found this with
/// the film-like test file of step A2).
#[test]
fn cover_art_attachment() {
    let Some(t) = tools() else { return };
    let dir = workdir("cover");
    let cover = dir.join("cover.jpg");
    let bytes: Vec<u8> =
        (0..COVER_JPEG.len()).step_by(2).map(|i| u8::from_str_radix(&COVER_JPEG[i..i + 2], 16).unwrap()).collect();
    fs::write(&cover, bytes).unwrap();
    let src = dir.join("with cover.mkv");
    check(
        &t,
        Command::new(&t.mkvmerge)
            .arg("-q")
            .arg("-o")
            .arg(&src)
            .args(["--attachment-mime-type", "image/jpeg", "--attach-file"])
            .arg(&cover)
            .arg(fixture()),
    );
    let info = probe(&t, &src).unwrap();
    assert_eq!(info.attachments, 2);
    let dts = info.audio_tracks().find(|a| a.codec.contains("DTS")).unwrap().id;
    let mut plan = Plan::new(&info);
    plan.add(&info, dts, Target::Flac).unwrap();
    let options = Options { check_copies: true, ..Options::default() };
    let report = convert(&t, &info, &plan, &options).unwrap();
    let out = probe(&t, &report.destination).unwrap();
    assert_eq!((out.tracks.len(), out.attachments), (info.tracks.len() + 1, 2));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn default_flags_as_chosen() {
    let Some(t) = tools() else { return };
    let dir = workdir("defaults");
    let src = dir.join("fixture.mkv");
    fs::copy(fixture(), &src).unwrap();
    let info = probe(&t, &src).unwrap();
    let audio: Vec<u32> = info.audio_tracks().map(|a| a.id).collect();
    let (dts, ac3) = (audio[0], audio[1]);
    for (k, default, want) in [
        (0, DefaultAudio::Unchanged, [true, false, false]),
        (1, DefaultAudio::Source(ac3), [false, false, true]),
        (2, DefaultAudio::New(0), [false, true, false]),
    ] {
        let mut plan = Plan::new(&info);
        plan.destination = dir.join(format!("out{k}.mkv"));
        plan.add(&info, dts, Target::TrueHd).unwrap();
        plan.default_audio = default;
        let report = convert(&t, &info, &plan, &Options { full_check: false, ..Options::default() }).unwrap();
        let out = probe(&t, &report.destination).unwrap();
        let got: Vec<bool> = out.audio_tracks().map(|a| a.default).collect();
        assert_eq!(got, want, "{default:?}");
        // Subtitle defaults are never touched.
        let subs =
            |i: &MediaInfo| i.tracks.iter().filter(|t| t.codec.contains("PGS")).map(|t| t.default).collect::<Vec<_>>();
        assert_eq!(subs(&out), subs(&info));
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stop_leaves_no_files() {
    let Some(t) = tools() else { return };
    for stage in [Stage::Encoding, Stage::Writing, Stage::Checking] {
        let dir = workdir(&format!("stop-{stage:?}"));
        let src = dir.join("fixture.mkv");
        fs::copy(fixture(), &src).unwrap();
        let info = probe(&t, &src).unwrap();
        let dts = info.audio_tracks().next().unwrap().id;
        let mut plan = Plan::new(&info);
        plan.add(&info, dts, Target::TrueHd).unwrap();
        plan.add(&info, dts, Target::Flac).unwrap();
        let cancel = CancelToken::new();
        let c = cancel.clone();
        let mut on_event = |e: Event| {
            let hit = match &e {
                Event::Stage(s, _) => *s == stage && stage != Stage::Encoding,
                Event::Progress(p) => p.stage == Stage::Encoding && stage == Stage::Encoding,
                _ => false,
            };
            if hit {
                c.cancel();
            }
        };
        let r = run(&t, &info, &plan, &Options::default(), &cancel, &mut on_event);
        let err = r.expect_err("stopped").error;
        assert_eq!(err, Error::Cancelled, "{stage:?}");
        assert!(err.nothing_saved());
        assert_eq!(files_in(&dir), ["fixture.mkv"], "{stage:?}");
        let _ = fs::remove_dir_all(&dir);
    }
}

/// Replace (the app's "Destination already exists" dialog): the old file
/// stays while the job runs, through a Stop, and is only swapped for the
/// new one once that is written and checked.
#[test]
fn replace_keeps_the_old_file_until_the_new_one_is_checked() {
    let Some(t) = tools() else { return };
    let dir = workdir("replace");
    let src = dir.join("fixture.mkv");
    fs::copy(fixture(), &src).unwrap();
    let info = probe(&t, &src).unwrap();
    let dts = info.audio_tracks().next().unwrap().id;
    let mut plan = Plan::new(&info);
    plan.add(&info, dts, Target::Flac).unwrap();
    fs::write(&plan.destination, b"the old file").unwrap();
    assert!(matches!(plan.preflight(&info), Err(Error::DestinationExists(_))));
    plan.replace = true;
    plan.preflight(&info).unwrap();

    // Stopped while checking: the old file is still there, nothing else is.
    let cancel = CancelToken::new();
    let c = cancel.clone();
    let mut on_event = |e: Event| {
        if matches!(e, Event::Stage(Stage::Checking, _)) {
            c.cancel();
        }
    };
    let err = run(&t, &info, &plan, &Options::default(), &cancel, &mut on_event).expect_err("stopped").error;
    assert_eq!(err, Error::Cancelled);
    assert_eq!(fs::read(&plan.destination).unwrap(), b"the old file");
    assert_eq!(files_in(&dir), ["fixture (DTS2TrueHD).mkv", "fixture.mkv"]);

    // Run to the end: the new file takes the old one's place.
    let report = convert(&t, &info, &plan, &Options::default()).unwrap();
    assert!(report.new_tracks[0].bit_exact);
    assert!(report.log.contains("Replacing "), "{}", report.log);
    let out = probe(&t, &plan.destination).unwrap();
    assert_eq!(out.audio_tracks().count(), info.audio_tracks().count() + 1);
    assert_eq!(files_in(&dir), ["fixture (DTS2TrueHD).mkv", "fixture.mkv"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn unicode_and_long_paths() {
    let Some(t) = tools() else { return };
    let base = workdir("paths");
    // Over 260 characters in all, with accents, CJK, an emoji and spaces.
    let mut dir = base.join("Filme").join("Amélie – 天気の子 🎬 (2019)");
    while dir.as_os_str().len() < 300 {
        dir = dir.join("ein recht langer Ordnername für Windows");
    }
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("Die fabelhafte Welt der Amélie – 天気の子 🎬.mkv");
    fs::copy(fixture(), &src).unwrap();
    let info = probe(&t, &src).unwrap();
    let dts = info.audio_tracks().next().unwrap().id;
    let mut plan = Plan::new(&info);
    plan.add(&info, dts, Target::TrueHd).unwrap();
    assert!(plan.destination.as_os_str().len() > 260);
    let report = convert(&t, &info, &plan, &Options::default()).unwrap();
    assert!(report.new_tracks[0].bit_exact);
    assert_eq!(
        files_in(&dir),
        [
            "Die fabelhafte Welt der Amélie – 天気の子 🎬 (DTS2TrueHD).mkv",
            "Die fabelhafte Welt der Amélie – 天気の子 🎬.mkv"
        ]
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn checks_before_start() {
    let Some(t) = tools() else { return };
    let dir = workdir("preflight");
    let src = dir.join("fixture.mkv");
    fs::copy(fixture(), &src).unwrap();
    let info = probe(&t, &src).unwrap();
    let dts = info.audio_tracks().next().unwrap().id;
    let ac3 = info.audio_tracks().nth(1).unwrap().id;
    let mut plan = Plan::new(&info);
    assert!(matches!(plan.validate(&info), Err(Error::Plan(_))), "nothing to add");
    assert!(matches!(plan.add(&info, ac3, Target::TrueHd), Err(Error::Unavailable { .. })));
    assert!(matches!(plan.add(&info, 0, Target::Flac), Err(Error::Plan(_))), "video track");
    plan.add(&info, dts, Target::TrueHd).unwrap();
    assert!(matches!(plan.add(&info, dts, Target::TrueHd), Err(Error::Plan(_))), "twice");
    fs::write(&plan.destination, b"x").unwrap();
    assert!(matches!(plan.preflight(&info), Err(Error::DestinationExists(_))));
    fs::remove_file(&plan.destination).unwrap();
    plan.destination = src.clone();
    assert_eq!(plan.preflight(&info), Err(Error::DestinationIsSource));
    // About 80 % of 4 s of 6 × 24-bit × 48 kHz PCM.
    let est = plan.estimated_new_bytes(&info);
    assert!((2_500_000..3_000_000).contains(&est), "{est}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn damaged_source_stops_with_the_time() {
    let Some(t) = tools() else { return };
    if !clips_present() {
        return;
    }
    let dir = workdir("damaged");
    let src = dir.join("damaged.mkv");
    let mut bytes = fs::read(repo().join("tests/reference/sample_7.1_DTS-HD-MA.mka")).unwrap();
    // Overwrite 64 KB in the middle of the file (about 0:30 in).
    let mid = bytes.len() / 2;
    for (i, b) in bytes[mid..mid + 65_536].iter_mut().enumerate() {
        *b = (i * 7919 % 251) as u8;
    }
    fs::write(&src, bytes).unwrap();
    let info = probe(&t, &src).unwrap();
    let id = info.audio_tracks().next().unwrap().id;
    let mut plan = Plan::new(&info);
    plan.add(&info, id, Target::TrueHd).unwrap();
    let err = convert(&t, &info, &plan, &Options::default()).expect_err("damaged");
    match &err {
        Error::SourceDamaged { at, .. } => assert!((20.0..40.0).contains(at), "{err}"),
        e => panic!("{e:?}"),
    }
    eprintln!("{err}");
    assert_eq!(files_in(&dir), ["damaged.mkv"]);
    let _ = fs::remove_dir_all(&dir);
}

/// The engine's raw decode of one track: FFmpeg's 32-bit PCM.
fn decoded_pcm(t: &Tools, file: &Path, index: usize) -> Vec<i32> {
    let out = Command::new(&t.ffmpeg)
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(file)
        .args(["-map", &format!("0:{index}"), "-c:a", "pcm_s32le", "-f", "s32le", "-"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    out.stdout.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}

/// PCM 7.1 (folded to 5.1 by the engine), 5.1 and 96 kHz stereo (resampled
/// to 48 kHz): E-AC-3 and AC-3 copies that pass the sound check, at the
/// planned bitrates.
#[test]
fn pcm_to_eac3_and_ac3() {
    let Some(t) = tools() else { return };
    let dir = workdir("pcm-lossy");
    // (name, channels, mask, rate, E-AC-3 kbps, AC-3 kbps, new layout)
    let cases: &[(&str, u16, u32, u32, u32, u32, &str)] = &[
        ("pcm71", 8, 0x63F, 48_000, 1024, 640, "5.1"),
        ("pcm51", 6, 0x60F, 48_000, 1024, 640, "5.1"),
        ("pcm20-96k", 2, 0x3, 96_000, 640, 448, "2.0"),
    ];
    for &(name, channels, mask, rate, eac3, ac3, layout) in cases {
        let wav = dir.join(format!("{name}.wav"));
        write_wav(&wav, channels, mask, rate, 24, 3.0);
        let src = dir.join(format!("{name}.mkv"));
        wrap_mkv(&t, &wav, &src);
        let info = probe(&t, &src).unwrap();
        let track = info.audio_tracks().next().unwrap().clone();
        let o = offer(&track).unwrap();
        let got: Vec<Target> = o.formats.iter().map(|f| f.target).collect();
        assert_eq!(got, LOSSLESS_FIRST, "{name}");
        let (e, a) = (o.get(Target::Eac3).unwrap(), o.get(Target::Ac3).unwrap());
        assert_eq!((e.kbps, a.kbps, e.sample_rate), (Some(eac3), Some(ac3), 48_000), "{name}");
        assert_eq!(e.label(), format!("E-AC-3 {layout}"));
        let mut plan = Plan::new(&info);
        plan.add(&info, track.id, Target::Eac3).unwrap();
        plan.add(&info, track.id, Target::Ac3).unwrap();
        let report = convert(&t, &info, &plan, &Options::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
        let out = probe(&t, &report.destination).unwrap();
        for n in &report.new_tracks {
            let sound = n.sound.as_ref().unwrap();
            assert!(sound.worst_db.unwrap() >= 20.0, "{name}: {} {sound:?}", n.target);
            let a = out.track(n.id).unwrap().audio.clone().unwrap();
            assert_eq!((a.layout.label(), a.sample_rate), (layout.to_string(), 48_000), "{name}: {}", n.target);
            eprintln!("{name}: {} worst second {:.1} dB", n.target, sound.worst_db.unwrap());
        }
        if mask == 0x63F {
            assert!(report.log.contains("5.1"), "{}", report.log);
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

/// 32-bit integer and float PCM: TrueHD, recommended, at 24 bits (the most
/// TrueHD stores), rounded to the nearest step. FLAC can't store either.
#[test]
fn pcm_32_bit_and_float_to_truehd_24_bit() {
    let Some(t) = tools() else { return };
    let dir = workdir("pcm32");
    for (name, float) in [("s32", false), ("f32", true)] {
        let wav = dir.join(format!("{name}.wav"));
        write_wav_as(&wav, 6, 0x60F, 48_000, 32, float, 2.0);
        let src = dir.join(format!("{name}.mkv"));
        wrap_mkv(&t, &wav, &src);
        let info = probe(&t, &src).unwrap();
        let track = info.audio_tracks().next().unwrap().clone();
        let o = offer(&track).unwrap();
        let first = o.recommended().unwrap();
        assert_eq!((first.target, first.bits), (Target::TrueHd, Some(24)), "{name}");
        assert!(o.get(Target::Flac).is_err(), "{name}");
        let mut plan = Plan::new(&info);
        plan.add(&info, track.id, Target::TrueHd).unwrap();
        let report = convert(&t, &info, &plan, &Options::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(report.new_tracks[0].bit_exact, "{name}: the 24-bit samples the encoder got come back");
        // Apart from the engine: every sample of the new track within half
        // a 24-bit step of the source's, and on a 24-bit step.
        let out = probe(&t, &report.destination).unwrap();
        let want = decoded_pcm(&t, &src, track.ffmpeg_index);
        let got = decoded_pcm(&t, &report.destination, o_index(&out, report.new_tracks[0].id));
        assert_eq!(want.len(), got.len(), "{name}");
        for (w, g) in want.iter().zip(&got) {
            assert!((i64::from(*w) - i64::from(*g)).abs() <= 128 && g & 0xFF == 0, "{name}: {w} -> {g}");
        }
        eprintln!("{name}: TrueHD 24-bit, {} samples within half a step", got.len());
    }
    let _ = fs::remove_dir_all(&dir);
}

/// Replace: the source track is left out, its copy is checked even with the
/// full check off, and the default moves to the new track. Two DTS tracks
/// (as on "Planes 2") both replaced.
#[test]
fn replace_leaves_the_source_out_and_checks_the_copy() {
    let Some(t) = tools() else { return };
    let dir = workdir("replace-track");
    let (info, dts) = two_dts(&t, &dir);

    let mut plan = Plan::new(&info);
    plan.add(&info, dts[0], Target::Eac3).unwrap();
    plan.left_out.push(dts[0]);
    // The default track can't just go.
    assert!(matches!(plan.validate(&info), Err(Error::Plan(_))));
    plan.default_audio = DefaultAudio::Source(dts[0]);
    assert!(matches!(plan.validate(&info), Err(Error::Plan(_))));
    plan.default_audio = DefaultAudio::New(0);
    plan.validate(&info).unwrap();
    plan.left_out.push(dts[1]);
    plan.add(&info, dts[1], Target::Eac3).unwrap();
    plan.validate(&info).unwrap();

    let options = Options { full_check: false, check_copies: true, ..Options::default() };
    let report = convert(&t, &info, &plan, &options).unwrap();
    assert!(report.new_tracks.iter().all(|n| n.sound.as_ref().is_some_and(|s| s.worst_db.unwrap() >= 20.0)));
    let out = probe(&t, &report.destination).unwrap();
    assert_eq!(out.tracks.len(), info.tracks.len());
    assert!(!out.audio_tracks().any(|a| a.codec.contains("DTS")));
    let audio: Vec<(&str, bool)> = out.audio_tracks().map(|a| (a.name.as_deref().unwrap_or(""), a.default)).collect();
    assert_eq!(audio[0], ("E-AC-3 5.1", true));
    assert_eq!(audio.iter().filter(|a| a.1).count(), 1);
    assert_eq!(report.copies_checked, Some(info.tracks.len() - 2));
    let _ = fs::remove_dir_all(&dir);
}

/// Remove: an audio track (a commentary, say) left out with nothing in its
/// place. Nothing is encoded; the new file is the source without that track,
/// every other track checked packet by packet. The default track can only go
/// once another one is picked, and one audio track must stay.
#[test]
fn remove_leaves_a_track_out_with_nothing_added() {
    let Some(t) = tools() else { return };
    let dir = workdir("remove-track");
    let (info, dts) = two_dts(&t, &dir);
    let audio: Vec<u32> = info.audio_tracks().map(|a| a.id).collect();

    let mut plan = Plan::new(&info);
    assert!(matches!(plan.validate(&info), Err(Error::Plan(_))));
    plan.left_out.push(dts[1]);
    plan.validate(&info).unwrap();
    // The default track: only with another one picked.
    plan.left_out.push(dts[0]);
    assert!(matches!(plan.validate(&info), Err(Error::Plan(_))));
    if let Some(&other) = audio.iter().find(|id| !plan.left_out.contains(id)) {
        plan.default_audio = DefaultAudio::Source(other);
        plan.validate(&info).unwrap();
    }
    // Every audio track: never.
    let mut all = Plan::new(&info);
    all.left_out = audio.clone();
    all.default_audio = DefaultAudio::Source(audio[0]);
    assert!(matches!(all.validate(&info), Err(Error::Plan(_))));
    all.default_audio = DefaultAudio::Unchanged;
    assert!(matches!(all.validate(&info), Err(Error::Plan(_))));

    // Remove the second DTS track (not the default) and convert.
    let mut plan = Plan::new(&info);
    plan.left_out.push(dts[1]);
    let options = Options { full_check: true, check_copies: true, ..Options::default() };
    let report = convert(&t, &info, &plan, &options).unwrap();
    assert!(report.new_tracks.is_empty());
    assert_eq!(report.copies_checked, Some(info.tracks.len() - 1));
    let out = probe(&t, &report.destination).unwrap();
    assert_eq!(out.tracks.len(), info.tracks.len() - 1);
    let names = |i: &MediaInfo| i.tracks.iter().filter(|x| x.id != dts[1]).map(|x| x.codec.clone()).collect::<Vec<_>>();
    assert_eq!(out.tracks.iter().map(|x| x.codec.clone()).collect::<Vec<_>>(), names(&info));
    assert_eq!(out.audio_tracks().filter(|a| a.codec.contains("DTS")).count(), 1);
    assert_eq!(out.audio_tracks().filter(|a| a.default).count(), 1);
    assert!(report.log.contains("Left out: track"));
    let _ = fs::remove_dir_all(&dir);
}

/// The fixture with its DTS track a second time (not default), as on
/// "Planes 2"; returns its probe and the two DTS track IDs.
fn two_dts(t: &Tools, dir: &Path) -> (MediaInfo, Vec<u32>) {
    let src = dir.join("two dts.mkv");
    let first = probe(t, &fixture()).unwrap();
    let dts = first.audio_tracks().find(|a| a.codec.contains("DTS")).unwrap().id;
    // Exit code 1: the warning that the second copy gets a new track UID.
    let status = Command::new(&t.mkvmerge)
        .arg("-q")
        .arg("-o")
        .arg(&src)
        .arg(fixture())
        .args(["-D", "-S", "-B", "-M", "-T", "--no-chapters", "--no-global-tags", "-a", &dts.to_string()])
        .args(["--default-track-flag", &format!("{dts}:0")])
        .arg(fixture())
        .status()
        .unwrap();
    assert!(matches!(status.code(), Some(0 | 1)), "mkvmerge: {status}");
    let info = probe(t, &src).unwrap();
    let dts: Vec<u32> = info.audio_tracks().filter(|a| a.codec.contains("DTS")).map(|a| a.id).collect();
    assert_eq!(dts.len(), 2);
    assert!(info.track(dts[0]).unwrap().default);
    (info, dts)
}
