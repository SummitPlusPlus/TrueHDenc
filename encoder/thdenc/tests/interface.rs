//! The library interface the app uses, frozen in step 7 of
//! `docs/ENCODER-PLAN.md` (`encoder/INTERFACE.md`). Every public item is
//! used here with its type spelled out, so removing, renaming or changing
//! one fails this build.

use std::io::Cursor;

use thdenc::{CancelHandle, Config, DecoderBuffer, Encoder, Error, Layout, Progress, Summary, VERSION};

#[test]
fn the_interface_stays() {
    let _: &str = VERSION;
    let all: [Layout; 15] = Layout::ALL;
    for layout in all {
        let _: usize = layout.channels();
        let _: &'static str = layout.name();
        let mask: u32 = layout.channel_mask();
        let back: Result<Layout, Error> = Layout::from_channel_mask(mask);
        assert_eq!(back.unwrap(), layout);
    }
    let mut config: Config = Config::new(Layout::Surround51, 48_000, 24);
    let _: Layout = config.layout;
    let _: u32 = config.sample_rate;
    let _: u8 = config.bit_depth;
    config.threads = 2;
    config.total_frames = Some(4_800);
    config.iir_prediction = true;
    config.decorrelation = true;
    config.max_fifo_delay_ms = 75;
    let _: usize = Config::MAX_THREADS;

    let mut enc: Encoder<Cursor<Vec<u8>>> = Encoder::new(config, Cursor::new(Vec::new())).unwrap();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    enc.on_progress(move |p: Progress| {
        let _: Option<u64> = p.frames_total;
        log.lock().unwrap().push(p.frames_done);
    });
    let cancel: CancelHandle = enc.cancel_handle();
    let _: bool = cancel.is_cancelled();
    let result: Result<(), Error> = enc.write(&vec![0i32; 6 * 4_800]);
    result.unwrap();
    let summary: Summary = enc.finish().unwrap();
    let Summary {
        frames,
        padding_frames,
        access_units,
        major_syncs,
        bytes,
        largest_access_unit,
        peak_data_rate,
        peak_bits_per_second,
        fifo_delay_samples,
        held_back_access_units,
        decoder_buffers,
        ..
    } = summary;
    let _: (u64, u32, u64, u64, u64, u32, u32, u64, u32, u64) = (
        frames,
        padding_frames,
        access_units,
        major_syncs,
        bytes,
        largest_access_unit,
        peak_data_rate,
        peak_bits_per_second,
        fifo_delay_samples,
        held_back_access_units,
    );
    for b in &decoder_buffers {
        let DecoderBuffer { channels, bytes, limit, .. } = *b;
        let _: (u8, u32, u32) = (channels, bytes, limit);
    }
    assert_eq!(frames, 4_800);
    assert_eq!(*seen.lock().unwrap().last().unwrap(), 4_800);

    // Every error has a message for the user and is a std error.
    let errors: Vec<Error> = vec![
        Error::UnsupportedSampleRate(32_000),
        Error::SampleRateTooHighForLayout { layout: Layout::Surround71, sample_rate: 192_000 },
        Error::UnsupportedChannelMask(0x6CF),
        Error::UnsupportedBitDepth(32),
        Error::PartialFrame { samples: 5, channels: 2 },
        Error::SampleOutOfRange { value: 1 << 20, bit_depth: 16 },
        Error::NoAudio,
        Error::AccessUnitTooLarge { access_unit: 7 },
        Error::DataRateTooHigh { access_unit: 7 },
        Error::DecoderBufferTooSmall { channels: 8, bytes: 130_000, limit: 120_000 },
        Error::Cancelled,
        Error::Aborted,
        Error::Io(std::io::Error::other("disk full")),
    ];
    for e in errors {
        let message = e.to_string();
        assert!(!message.is_empty() && !message.ends_with('.'), "{message}");
        let _: &dyn std::error::Error = &e;
    }
    cancel.cancel();
    assert!(cancel.is_cancelled());
}
