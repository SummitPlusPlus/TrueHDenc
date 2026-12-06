# Shared FFmpeg configure options for every build we make (sourced, not run).
#
# Used by scripts/build-ffmpeg-linux.sh (test harness, CI) and
# scripts/build-ffmpeg-windows.sh (the ffmpeg.exe / ffprobe.exe the app ships),
# so both builds decode with exactly the same code. LGPL only: no
# --enable-gpl, --enable-version3 or --enable-nonfree, and no external library
# except zlib (zlib licence), which the Matroska demuxer needs for tracks that
# mkvmerge stored zlib-compressed (it does that for VobSub subtitles).
#
# What the app needs (docs/APP-PLAN.md, step A2):
# - copy real films through unchanged: every demuxer, parser and bitstream
#   filter, so any video, audio, subtitle or attachment stream in a Matroska
#   file can be read and written back with -c copy;
# - decode the audio of every source row of docs/CONVERSIONS.md (DTS family,
#   TrueHD / MLP, AC-3 / E-AC-3, FLAC, PCM) and the new tracks it checks;
# - encode FLAC, E-AC-3 and AC-3 (app 0.2: Dolby Digital Plus and Dolby
#   Digital copies of lossy DTS and PCM), and PCM for the pipe into thdenc;
# - write Matroska, and the formats the checks and the harness use.
FFMPEG_CONFIGURE_OPTS=(
  --disable-doc --disable-ffplay --disable-autodetect --disable-network
  --disable-avdevice
  --disable-everything
  --enable-protocol=file,pipe
  --enable-demuxers
  --enable-parsers
  --enable-bsfs
  --enable-muxer=matroska,webm,truehd,mlp,ac3,eac3,wav,w64,flac,framemd5,md5,streamhash,framehash,null,pcm_s32le,pcm_s24le,pcm_s16le,spdif
  --enable-decoder=truehd,mlp,flac,dca,ac3,ac3_fixed,eac3,pcm_s16le,pcm_s16be,pcm_s24le,pcm_s24be,pcm_s32le,pcm_s32be,pcm_f32le,pcm_f64le,pcm_bluray,pcm_dvd
  --enable-encoder=truehd,mlp,flac,eac3,ac3,pcm_s16le,pcm_s24le,pcm_s32le,pcm_f32le,pcm_f64le
  --enable-filter=aresample,aformat,anull,channelmap,pan,amerge,asplit,ashowinfo
  --enable-swresample
  --enable-zlib
)
