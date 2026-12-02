# How fan edits make German Atmos tracks from English Atmos

2026-12-01. Research only, no code. Question from Chris: German tracks on UHD
Blu-ray rarely get Atmos while the English track usually does, and fan edits
have built German TrueHD Atmos tracks from the English one. How is that done,
and could our app or `thdenc` do it?

Every claim below names its source. Lines marked **(inferred)** are our own
reading and were not confirmed by a source. Nothing here was tried on real
material in this thread.

## Summary

- **The method in use is dialogue replacement, not "copying the heights".**
  The release group that labels these tracks "German Atmos Dubbed" describes
  them as a 1:1 copy of the English Atmos mix in which the English voices were
  removed from every channel, the German voices were separated from the German
  dub, and those voices were put into the English mix. The same comment says
  the result is laid out as 9.1.6. (Uploader's comment on an xrel.to release
  page, seen through a search summary; the page itself could not be opened from
  here, see "Blocked sites".)
- **The building blocks are all public now**: an Atmos object decoder
  (truehdd, Cavern, oadec, harletty), machine-learning dialogue separation
  (Mel-Band RoFormer and similar models via UVR, MSST or MVSEP), and an Atmos
  encoder. The encoder is the hard part: the only route that produces a stream
  known to play on receivers is Dolby's licensed Dolby Encoding Engine (DEE).
  Free Atmos TrueHD encoders exist, but none has a public hardware playback
  report, and they need a secret key that Dolby doesn't publish.
- **One open tool already automates the whole chain**: mgth/omnifrog
  (GPL-3.0, first release October 2026), built for French dubs. It decodes the
  original Atmos into per-object WAVs, strips the dialogue from each object,
  separates the voices from the dub, cancels the dub's duplicated music and
  effects, levels and places the voices, and encodes with harlettizer or DEE.
- **Quality depends on the separation.** Dialogue separation leaves residue
  and artefacts, and the dub's own copy of the music and effects causes a comb
  filter unless it is cancelled (omnifrog README). Sync between the English
  and German versions is a second risk.
- **Not a good fit for our app.** It needs a GPU machine-learning stack, an
  Atmos object decoder, and an Atmos encoder that Sonos would accept. Our
  encoder plan stops at 7.1 for good reasons (see the Atmos section of
  [truehd-atmos-survey.md](truehd-atmos-survey.md)). The honest estimate is
  that this would be a project larger than the whole current encoder plan,
  ending at a signing-key barrier we can't clear legally. Recommendation and
  options are at the end.

## 1. Background: why German Atmos is rare

A Heimkinoverein thread quotes surroundsound.info: about 25% of Atmos titles
offer German Atmos, and about 30% of all 3D-audio titles offer German 3D audio.
Posters there put it down to cost: a proper German Atmos mix needs the studio
to redo the dub mix in Atmos. Some posters suspect German Atmos mixes that do
exist have less height activity than the original (opinion, not measured).
Dolby markets an Atmos dubbing service to European studios (brochure found,
not read in detail). **(inferred)** The professional route is a separate dub
mix built on the original Atmos music-and-effects (M&E) stems, as section 2
describes, not a conversion of the finished track.

## 2. How the professional version works (for comparison)

In a real dub, the studio has the stems. Netflix's dubbing guidelines ask for
an ADM BWF master in which the original dialogue is a separate group, and for
Atmos say it is "only necessary to ensure dubbed dialogue is routed to a Dubbed
Dialogue group". The Dolby Atmos Renderer can re-render a master into
channel-based mixes or group stems (dialogue, music, effects). With the stems,
replacing the dialogue is clean: mute the English dialogue group, add the
German one, re-render, encode with DEE.

Fans don't have stems. Everything in sections 3 to 5 is about getting
something close to them from the finished disc tracks.

## 3. The fan workflows found

### 3.1 Object-level replacement (the "Atmos Dubbed" method)

1. **Decode the English Atmos track to its elements.** truehdd decodes the
   16-channel presentation to a Dolby Atmos Master File set (`.atmos`,
   `.atmos.audio`, `.atmos.metadata`) with `truehdd decode --presentation 3`.
   rainbaby (truehdd author, doom9 thread 186454, August 2025): the set "can be
   imported into DAWs with an integrated Dolby Atmos Renderer, or used as input
   for encoders such as DEE". oadec (Rust, GPL-3.0) and harletty do the same;
   Cavern exports objects to ADM BWF and added TrueHD decoding in August 2025.
2. **Remove the English dialogue from every element.** A separation model runs
   on each object WAV. omnifrog's default is Gabox's Mel-Band Fullness V3 for
   the original.
3. **Extract the German voices from the German track.** The German 5.1 or 7.1
   is decoded and each channel (or channel pair) is separated. omnifrog's
   default is Kim's Mel-Band FT2 Bleedless.
4. **Cancel the duplicate M&E.** The dub's music and effects are the
   original's, "played again a few tens of milliseconds later". omnifrog moves
   the voices onto the original's clock and subtracts the original's M&E with a
   short-time Fourier transform and a local complex gain. Without this the
   voices leave "a comb filter, which sounds metallic" (omnifrog README).
5. **Level and place the voices.** omnifrog levels them to the original's
   dialogue loudness (BS.1770) and places them as static objects, or pans them
   onto the original's existing elements.
6. **Encode and mux.** omnifrog offers harlettizer (TrueHD Atmos, keeps the
   original elements and pans the voices onto them), DEE (re-clusters the whole
   scene) or IAMF; mkvmerge writes the file.

omnifrog's own limits (README): tested on two films only; separation takes
hours (4 h 38 for a whole film, 1 h 38 with paired channels) and needs a CUDA
or ROCm GPU; 30 to 45 GB of temporary space per film; Windows build only tested
under Wine; a DTS:X 7.1.4 with five objects has 17 elements, more than
TrueHD's 16, and must go through DEE. It is French-oriented (it prefers "the
home dub before the Québec one"); German isn't mentioned. **(inferred)** The
language choice looks like a setting, not a design limit, but we haven't read
the code.

### 3.2 Channel-based replacement (render first, then replace)

1. Render the English Atmos to a large speaker layout (7.1.4 or 9.1.6) with
   the Dolby Reference Player, Cavern or the Dolby Atmos Renderer. tormento on
   doom9 (August 2025) describes exporting discrete channels with the Dolby
   Player and encoding them with DEE as 9.1.6 or 5.1.2.
2. Separate and replace dialogue per channel. Dialogue lives mostly in the
   centre, with some in left and right; heights rarely carry it.
   **(inferred)** This is why the method needs less work than 3.1: often only
   the front channels need separation, and the heights pass untouched. That is
   probably what "brought the height channels over from the English track"
   means in practice.
3. Encode the channel layout as a channel-based Atmos master with DEE (DeeZy
   is a free command-line wrapper around DEE, deew another).

**(inferred)** The "9.1.6" remark in the release comment fits this route,
because 9.1.6 is a rendered speaker layout, not an object count. The cost is
that the result is no longer object-based: it is fixed to the rendered layout,
and a 5.1.2 or soundbar system gets a re-render of a render.

### 3.3 Older advice: don't

An older doom9 thread (with a follow-up in 2021 calling the decode,
manipulate, encode route "still tricky") answered the same question with
"record the EN Atmos output from your AVR and insert some DE into that. But then
there's a problem playing it back." That was before free object decoders
existed. It explains why fan Atmos dubs only appear in recent years.

## 4. Tools

| Tool | Role | Licence / cost | Note |
|---|---|---|---|
| truehdd / `truehd` crate | TrueHD Atmos decode to DAMF | Apache-2.0 | "experimental, research"; same licence family as ours |
| oadec | TrueHD Atmos and E-AC-3 JOC decode to WAV, DAMF, ADM BWF | GPL-3.0 | Says encoding "is left to the licensed encoders, whose metadata protection keys are not public" |
| Cavern / Cavernize | Atmos decode, render, ADM export | free (own licence, not checked) | TrueHD decode since August 2025 |
| harletty / harlettizer | decode / encode TrueHD Atmos, E-AC-3 JOC, IAMF, DTS | GPL-3.0 | Signs the Evolution frame only with a user-supplied key, otherwise writes a constant. Its 7.1 (0x3C) was silent on our Arc |
| omnifrog | whole dub pipeline | GPL-3.0 | needs GPU, harletty, harlettizer or DEE |
| UVR, MSST, MVSEP, Demucs | dialogue separation | apps free; model licences vary | MVSEP's cinematic DnR v3 model reports 12.27 dB SDR on speech (Mel-Band RoFormer), higher for SCNet and ensembles |
| Dolby Reference Player | render Atmos to channels | Dolby, free to registered professionals **(not confirmed)** | used by tormento |
| Dolby Atmos Renderer | re-render, group stems, ADM export | Dolby, $299 at launch in 2023, 90-day trial | price not re-checked for 2026 |
| Dolby Atmos Conversion Tool | ADM ↔ `.atmos`, frame rate | Dolby, described as free by a forum user | not confirmed with Dolby |
| DEE (Dolby Encoding Engine) | encode TrueHD Atmos, DD+ JOC | Dolby, paid product licence file | the only encoder with known receiver playback |
| DeeZy, deew | command-line wrappers for DEE | open source | still need DEE; deew says TrueHD needs the Windows DEE |

## 5. Quality caveats

From sources:

- **Separation artefacts.** Separation is measured in SDR, not listening
  tests; 12 dB SDR on speech still leaves audible residue. A UVR discussion on
  film dialogue warns there is "a LOT of other stuff in the center channel".
  Singing, shouting and voices under loud effects are the hard cases; research
  on cinematic separation notes singing can belong to dialogue or music
  depending on context.
- **Comb filtering** from the dub's delayed copy of the M&E, unless cancelled
  (omnifrog).
- **Object loudness.** Extracted objects sound quieter on their own because
  their level partly comes from panning metadata (Balling, doom9, June 2026),
  so per-object loudness matching needs care.
- **Playback.** Balling (doom9, June 2026): without the reverse-engineered
  HMAC a self-encoded Atmos track "will not play on AVRs". See section 6.

What users report about real fan tracks (added after Chris asked, same day).
Only search-engine summaries of release comments were available, because
nima4k.org, xrel.to and heimkinoverein.de don't resolve from the cloud
session. Treat these as anecdotes:

- **English voices left over.** On one "Atmos Dubbed" release (Alarmstufe:
  Rot, 1992), commenters say the Atmos plays without problems, but one lists
  timestamps where English speech is still audible in the German Atmos track,
  in the surround back and front channels, and another recommends the German
  stereo track instead.
- **Only the centre replaced.** On an Avatar: The Way of Water release, a
  commenter calls the German Atmos mixes from another board "largely
  unusable", because mostly only the German centre channel was mixed into the
  English TrueHD Atmos. That release itself shipped English Atmos plus the
  official German DD+ 7.1 instead.
- **Suspected AI artefacts.** A blog on AI in Atmos mastering says forum
  listeners have spotted Atmos versions made by AI separation "due to peculiar
  artifacts" (no release named).
- **Dialogue is harder than vocals.** Gaudio Lab (a vendor) notes that generic
  models treat singing and speech alike, and that bleed makes a dialogue stem
  "useless" for professional replacement.
- No independent listening test or measurement of these tracks was found.

**(inferred)**, not from a source but from how dubs are made:

- **Different cuts and speeds.** Older German dubs often come from PAL masters
  (25 fps, 4% faster) or a different cut, so the German track needs time
  stretching and per-scene re-sync before its voices fit the UHD timeline.
- **Different dub mixes.** Some German dubs were mixed from different M&E or
  with changed music; then the cancellation in step 4 leaves leftovers.
- **Baked-in room sound.** The German voices carry the dub's reverb and EQ,
  which won't match the English mix's per-scene treatment in the heights.
- **Dialnorm.** DEE's analysis of an ADM master is based on its 5.1 rendering
  and the external renderer can't set dialnorm (Steinberg forum); a fan track
  can end up with a dialogue level different from the disc's German track.

## 6. Why self-encoded Atmos may not play on the Arc

This repeats what [truehd-atmos-survey.md](truehd-atmos-survey.md) already
established, applied to this question:

- Atmos TrueHD carries its object metadata in an Evolution frame protected by
  an HMAC-SHA-256 with a 32-byte secret key. truehdd and harlettizer document
  the algorithm; neither ships the key.
- DEE writes a correctly signed stream, so the DEE route is the only one known
  to play on receivers. That is why fan releases that play on receivers almost
  certainly went through DEE. **(inferred)**: no release names its encoder.
- harlettizer's Atmos layout uses `substream_info` 0xFC with extension 3,
  while Dolby's own Atmos reference uses 0xCC with extension 1. Its 7.1 layout
  (0x3C) was already silent on our Arc. **(inferred)** We'd expect the same
  risk for its Atmos output, untested.

## 7. Legal and licensing (not legal advice)

- **Distribution.** Publishing such a track, as the release groups do,
  infringes the film producer's rights and the German dub's own rights (the dub
  studio, and the voice actors' performer rights under §§ 73 ff. UrhG). Our app
  would never distribute anything; this only matters for what users do.
- **Getting the source.** Copying a UHD disc means circumventing AACS 2, which
  § 95a UrhG forbids even for a private copy. Our app works on MKVs the user
  already has and doesn't touch this.
- **Private adaptation.** **(inferred)** Under § 23 UrhG, making an adaptation
  for private use is generally allowed; publishing or exploiting it needs
  consent. A lawyer would have to confirm this for audio edits of films.
- **Dolby's tools.** DEE, the Renderer and the Reference Player are licensed
  products with their own terms; a project can't bundle them. An app could only
  call a copy the user licensed themselves.
- **The signing key.** Shipping or recovering Dolby's Evolution key would
  mean using a secret Dolby doesn't publish. **(inferred)** That could raise
  trade-secret or anti-circumvention questions, and it would put the whole
  project at risk. We should not do it, which is also why
  [truehd-atmos-survey.md](truehd-atmos-survey.md) keeps Atmos out of scope.
- **Licences of code and models.** omnifrog, oadec and harlettizer are GPL-3.0,
  so their code can't be pulled into our Apache-2.0 code; running them as
  separate programs is fine. Separation models have mixed and often unclear
  licences. truehdd's `truehd` crate is Apache-2.0 and compatible.
- **Trademarks.** Our UI must not call any output "Dolby Atmos" unless it is a
  real, licensed Atmos stream.

## 8. Could this become a feature of our app or `thdenc`?

What it would take, built properly (no shortcuts):

| Part | What it is | Rough size **(inferred)** |
|---|---|---|
| Atmos object decode | `truehd` crate (Apache-2.0) to DAMF, plus E-AC-3 JOC for streaming sources | small to medium; the crate exists |
| Dialogue separation | GPU inference (ONNX Runtime with CUDA or DirectML), models with clear licences, per object or channel | large; adds hundreds of MB to the download, needs a GPU for usable speed |
| Sync and cancellation | align the dub to the original (fps, cuts), cancel duplicate M&E | large; this is where quality is won or lost |
| Voice placement and levels | static objects or panning onto existing elements, BS.1770 levelling | medium |
| Atmos TrueHD encode | 4th substream, 16-channel presentation, sync C matrices with interpolation, OAMD in an Evolution frame | very large; beyond step 9 of our plan, and it ends at the key |
| Signing | Evolution HMAC key | blocked; not something we can legally obtain |
| UI | choose original and dub track, preview, progress over hours | medium |

**Honest assessment.** Without the key, our own Atmos encoder could at best
produce a track that decodes in software (FFmpeg, mpv, truehdd) but, by the
only report we have, won't render as Atmos on a receiver or the Arc. With DEE,
the encoding works but the user needs a Dolby licence we can't provide. The
separation part alone is a research project of its own, and its result would
still be audibly imperfect. In total this is well beyond the size of our whole
encoder plan.

**Options, if Chris wants to go further:**

1. **Leave it out** (recommended). It doesn't serve the app's goal (7.1 DTS-HD
   to something the Arc plays), and the playback barrier sits outside our
   control.
2. **Try omnifrog by hand first** (cheap, labelled as such). Run it on the
   HTPC for one German title with the harlettizer route, and play the result on
   the Arc. That one test would answer the big unknown (does an unsigned or
   self-signed Atmos TrueHD play on the Arc at all?) before anyone spends real
   effort. omnifrog is French-oriented, so the German dub track would need to
   be chosen by hand.
3. **A "prepare for DEE" export** (medium). Our app does decode, separation
   and placement, and writes an ADM BWF or DAMF master that users with their
   own DEE licence encode. Still needs the full separation stack, and few users
   own DEE.

## Blocked sites and gaps

- **nima4k.org** and **heimkinoverein.de** didn't resolve either (user
  comments on fan tracks; Heimkinoverein thread "Grobi auf der Jagd nach
  deutschem Atmoston" not read).
- **xrel.to** didn't resolve from this cloud session (DNS failure). The
  release comments that describe the "Atmos Dubbed" method are there; we only
  have the search engine's summary of them.
- **jessielw.github.io** (DeeZy's documentation) didn't resolve either.
- **github.com/nuruodo/scp-atmos** returned 404 (removed or renamed);
  only the search snippet was seen.
- Not checked: hifi-forum.de and Heimkinoverein had no thread describing the
  fan method; no German forum guide was found. Release NFOs on scene sites
  were deliberately not used beyond the one technical comment.

## Sources

- omnifrog README: https://github.com/mgth/omnifrog
- harlettizer README and `docs/encode.md`: https://github.com/harletty/harlettizer
- oadec README: https://github.com/blast1see/oadec
- truehdd: https://github.com/truehdd/truehdd ; doom9 thread "TrueHDD: A new
  TrueHD decoder with Atmos support": https://forum.doom9.org/archive/index.php/t-186454.html
  (rainbaby 6, 10 and 20 Aug 2025; tormento 29 Aug 2025; Gatorman3385 6 Oct
  2025; Balling 12 and 23 Jun 2026)
- doom9, older dub question: https://forum.doom9.org/showthread.php?p=1737162
- doom9, Atmos is beds plus objects: https://forum.doom9.org/showthread.php?t=182009
- Cavernize thread: https://forum.doom9.org/showthread.php?t=184364
- "Atmos Dubbed" release comment (Final Destination Bloodlines, QfG):
  https://www.xrel.to/p2p/396563-Final-Destination-Bloodlines-2025-German-Atmos-Dubbed-DL-2160p-UHD-BluRay-DV-HDR-HEVC-Remux-QfG/comments.html
  (not opened, see above)
- Heimkinoverein, why German Atmos is rare:
  https://www.heimkinoverein.de/forum/thread/20992-hintergrund-wieso-atmos-meist-nur-im-eng-orginalton/ and
  https://www.heimkinoverein.de/forum/thread/21969-atmos-installation-only-wie-wird-sie-genutzt-deutsche-tonspur-englische-tonspur/?pageNo=15
- Dolby Atmos European dubbing (German):
  https://professional.dolby.com/siteassets/dolby-for-professionals-eu/dolby-atmos-content-services/overview-german/dolby-atmos-european-dubbing_de_vf3.pdf
- Netflix, BWAV ADM guidelines for dubbing:
  https://partnerhelp.netflixstudios.com/hc/en-us/articles/38234663714835-BWAV-ADM-Creation-Guidelines-for-Dubbing
- Dolby Atmos Renderer guide: https://professional.dolby.com/siteassets/content-creation/dolby-atmos/dolby_atmos_renderer_guide.pdf ;
  launch price: https://www.soundonsound.com/news/dolby-atmos-renderer-application-released
- Steinberg forum, dialnorm and the external renderer:
  https://forums.steinberg.net/t/important-dolby-atmos-and-the-dialogue-level-aka-dialnorm/861632
- DEE: https://professional.dolby.com/product/media-processing-and-delivery/dee--dolby-encoding-engine ;
  release notes (licence file): https://ott.dolby.com/DEE/DolbyEncodingEngineReleaseNotes_3.5.0.html ;
  deew: https://pypi.org/project/deew/ ; DeeZy: https://github.com/jessielw/DeeZy
- Dolby support, TrueHD can't be converted to DD+ JOC, encode from the master:
  https://professionalsupport.dolby.com/s/question/0D54u00008FGd6YCAT/converting-atmos-to-dd-with-joint-object-coding?language=en_US
- UVR discussion on film dialogue: https://github.com/Anjok07/ultimatevocalremovergui/discussions/605 ;
  MVSEP algorithms: https://mvsep.com/en/algorithms?page=3 ;
  cinematic separation: https://arxiv.org/abs/2408.03588v1
- User reports (search summaries only, pages blocked):
  https://nima4k.org/release/4676/alarmstufe-rot-1992-german-atmos-dubbed-dl-2160p-uhd-bluray-dv-hdr-hevc-remux-qfg ,
  https://nima4k.org/release/3878/avatar-the-way-of-water-2022-german-atmos-dubbed-dl-2160p-hybrid-uhd-bluray-dv-hdr10plus-hevc-remux-repack-qfg ,
  https://beatstorapon.com/blog/ai-in-spatial-audio-dolby-atmos-mastering/ ,
  https://www.gaudiolab.com/blog/233
- Our own: [truehd-atmos-survey.md](truehd-atmos-survey.md) (Atmos structure,
  Evolution HMAC, harlettizer and the Arc).
