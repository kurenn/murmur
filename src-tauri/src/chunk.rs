//! Pause-aligned chunking for long local dictations (issue #8).
//!
//! One `whisper_full` call over audio longer than 30 s walks it in 30 s windows and primes each
//! window with the previous window's text (the rolling context). A phrase that is repeated can
//! then reinforce itself from window to window and collapse the take into a loop. Splitting the
//! audio here and decoding each chunk with its own `full` call starts every chunk with an empty
//! rolling text context.
//!
//! The guarantee is deliberately narrow: this **resets rolling text context between application
//! chunks; it does not prevent repetition inside one ≤30 s window or reset all decoder state**.
//!
//! Chunks are cut at the quietest 50 ms frame in the last 10 s of each 30 s window, so a cut is
//! likely, not guaranteed, to fall in a pause. For multi-chunk input, no chunk is shorter than
//! 5 s: whisper.cpp drops the past prompt for a trailing segment under 5 s inside one call, which
//! a fresh per-chunk call cannot do (see [`MIN_TAIL_SAMPLES`]).
//!
//! Pure `std`: no tauri, no whisper_rs. The caller supplies the decode closure.

use std::ops::Range;

pub const SAMPLE_RATE: usize = 16_000;
/// One whisper window (`WHISPER_CHUNK_SIZE`): 480 000 samples.
pub const MAX_CHUNK_SAMPLES: usize = 30 * SAMPLE_RATE;
/// Cut anywhere in the last 10 s of a window: 160 000 samples.
pub const SEARCH_SAMPLES: usize = 10 * SAMPLE_RATE;
/// 50 ms energy frames: 800 samples.
pub const FRAME_SAMPLES: usize = SAMPLE_RATE / 20;
/// Never leave a final chunk under 5 s: 80 000 samples.
/// whisper.cpp drops the prompt for a trailing segment under 500 frames = 5 s, WCPP:7026
/// (`seek > seek_start && seek + 500 >= seek_end`); a per-chunk call always starts at
/// `seek_start`, so it cannot use that guard.
pub const MIN_TAIL_SAMPLES: usize = 5 * SAMPLE_RATE;

/// Tile `audio` into consecutive ranges, each at most [`MAX_CHUNK_SAMPLES`] long.
///
/// Empty input gives no ranges; input of at most `MAX_CHUNK_SAMPLES` gives exactly one.
/// While more than `MAX_CHUNK_SAMPLES` remain after `pos`, the window's search region is
/// `lo = pos + MAX_CHUNK_SAMPLES - SEARCH_SAMPLES` to
/// `hi = min(pos + MAX_CHUNK_SAMPLES, len - MIN_TAIL_SAMPLES)`. Non-overlapping 800-sample
/// frames `lo, lo + 800, …` are scanned while `start + FRAME_SAMPLES <= hi`; the frame with the
/// lowest energy (sum of squares in `f64`) wins, and on a tie the later frame wins. The cut is
/// the centre of that frame.
///
/// # Bounds
///
/// Let `r = len - pos > 480 000`. Then `hi - lo = min(160 000, r - 400 000) >= 80 001`, so at
/// least 100 complete 800-sample frames exist and the search is never empty. Every candidate
/// frame starts in `[lo, hi - 800]`, so its centre is in `[pos + 320 400, pos + 479 600]`:
/// the cut is never `pos`, and every non-final chunk is between 320 400 and 479 600 samples.
/// Because `start + 800 <= hi <= len - 80 000`, at least `400 + 80 000 = 80 400` samples follow
/// the cut, so the final chunk of a multi-chunk input is at least 80 400 samples (5.025 s).
/// A trailing silence shorter than 5 s is therefore never a cut candidate.
// U2 wires this into `WhisperEngine::transcribe`; until then nothing in production calls it.
#[allow(dead_code)]
pub fn chunk_ranges(audio: &[f32]) -> Vec<Range<usize>> {
    let len = audio.len();
    if len == 0 {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut pos = 0usize;
    while len - pos > MAX_CHUNK_SAMPLES {
        let lo = pos + MAX_CHUNK_SAMPLES - SEARCH_SAMPLES;
        let hi = (pos + MAX_CHUNK_SAMPLES).min(len - MIN_TAIL_SAMPLES);
        let mut best_start = lo;
        let mut best_energy = f64::INFINITY;
        let mut start = lo;
        while start + FRAME_SAMPLES <= hi {
            let energy: f64 = audio[start..start + FRAME_SAMPLES]
                .iter()
                .map(|&s| {
                    let s = s as f64;
                    s * s
                })
                .sum();
            if energy <= best_energy {
                best_energy = energy;
                best_start = start;
            }
            start += FRAME_SAMPLES;
        }
        let cut = best_start + FRAME_SAMPLES / 2;
        ranges.push(pos..cut);
        pos = cut;
    }
    ranges.push(pos..len);
    ranges
}

/// Decode each range from [`chunk_ranges`] with `decode(index, slice)`, indices `0..n` in order.
///
/// Each returned text is trimmed; empty ones are skipped; the rest are joined with single
/// spaces. Stops at the first `Err` and returns it without calling `decode` again.
// U2 wires this into `WhisperEngine::transcribe`; until then nothing in production calls it.
#[allow(dead_code)]
pub fn decode_chunks<E>(
    audio: &[f32],
    mut decode: impl FnMut(usize, &[f32]) -> Result<String, E>,
) -> Result<String, E> {
    let mut out = String::new();
    for (i, range) in chunk_ranges(audio).into_iter().enumerate() {
        let text = decode(i, &audio[range])?;
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(text);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(len: usize) -> Vec<f32> {
        vec![0.1; len]
    }

    fn silence(audio: &mut [f32], range: Range<usize>) {
        for s in &mut audio[range] {
            *s = 0.0;
        }
    }

    /// `audio[i] = i as f32`: exact below 2^24, so `chunk[0] as usize` is the chunk's offset.
    fn ramp(len: usize) -> Vec<f32> {
        (0..len).map(|i| i as f32).collect()
    }

    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }
    }

    #[test]
    fn empty_input_yields_no_ranges() {
        assert!(chunk_ranges(&[]).is_empty());
    }

    #[test]
    fn at_or_under_limit_is_one_range() {
        for len in [1usize, 4_000, 479_999, 480_000] {
            assert_eq!(chunk_ranges(&tone(len)), vec![0..len], "len {len}");
        }
    }

    #[test]
    fn just_over_limit_exact_cuts_and_tail() {
        assert_eq!(
            chunk_ranges(&tone(480_001)),
            vec![0..399_600, 399_600..480_001]
        );
        let r = chunk_ranges(&tone(480_800));
        assert_eq!(r, vec![0..400_400, 400_400..480_800]);
        assert_eq!(r[1].len(), 80_400);
    }

    #[test]
    fn ranges_tile_input_exactly() {
        let mut lens: Vec<usize> = vec![
            0, 1, 4_000, 16_000, 480_000, 480_001, 480_800, 960_000, 960_800, 1_440_000,
            3_200_000,
        ];
        let mut rng = Lcg(0x5eed_1234);
        for _ in 0..40 {
            lens.push(1 + (rng.next() as usize) % 3_200_000);
        }
        assert!(lens.len() >= 50);
        for (n, &len) in lens.iter().enumerate() {
            let mut audio: Vec<f32> = (0..len)
                .map(|_| (rng.next() % 2001) as f32 / 10_000.0 - 0.1)
                .collect();
            if len > 0 {
                for _ in 0..(1 + n % 4) {
                    let span = SAMPLE_RATE / 10 + (rng.next() as usize) % (SAMPLE_RATE * 3 / 10);
                    let start = (rng.next() as usize) % len;
                    silence(&mut audio, start..(start + span).min(len));
                }
            }
            let r = chunk_ranges(&audio);
            if len == 0 {
                assert!(r.is_empty());
                continue;
            }
            assert_eq!(r[0].start, 0, "len {len}");
            assert_eq!(r.last().unwrap().end, len, "len {len}");
            for w in r.windows(2) {
                assert_eq!(w[0].end, w[1].start, "len {len}");
            }
            for x in &r {
                assert!(!x.is_empty(), "len {len}");
                assert!(x.len() <= MAX_CHUNK_SAMPLES, "len {len}");
            }
            for x in &r[..r.len() - 1] {
                assert!(x.len() >= 320_400 && x.len() <= 479_600, "len {len}: {x:?}");
            }
            if r.len() > 1 {
                assert!(r.last().unwrap().len() >= 80_400, "len {len}");
            }
            assert_eq!(r.len() == 1, len <= MAX_CHUNK_SAMPLES, "len {len}");
        }
    }

    #[test]
    fn cuts_in_silence_inside_search_region() {
        let mut audio = tone(960_000);
        silence(&mut audio, 384_000..388_800);
        let r = chunk_ranges(&audio);
        assert_eq!(r, vec![0..388_400, 388_400..868_000, 868_000..960_000]);
        assert_eq!(r[0].end, 388_400);
    }

    #[test]
    fn no_pause_hard_cuts_at_limit() {
        assert_eq!(
            chunk_ranges(&tone(720_000)),
            vec![0..479_600, 479_600..720_000]
        );
    }

    #[test]
    fn silence_outside_region_is_ignored() {
        let mut audio = tone(960_000);
        silence(&mut audio, 160_000..164_800);
        let r = chunk_ranges(&audio);
        assert_eq!(r, vec![0..479_600, 479_600..879_200, 879_200..960_000]);
        assert_eq!(r[0].end, 479_600);
    }

    #[test]
    fn cut_translates_with_pos() {
        let mut audio = tone(1_280_000);
        silence(&mut audio, 864_000..868_800);
        assert_eq!(
            chunk_ranges(&audio),
            vec![0..479_600, 479_600..868_000, 868_000..1_280_000]
        );
    }

    #[test]
    fn decode_chunks_calls_once_for_short_input() {
        let audio = tone(480_000);
        let mut calls: Vec<(usize, usize)> = Vec::new();
        let out = decode_chunks(&audio, |i, c| {
            calls.push((i, c.len()));
            Ok::<String, ()>("x".to_string())
        });
        assert_eq!(out, Ok("x".to_string()));
        assert_eq!(calls, vec![(0, 480_000)]);
    }

    #[test]
    fn decode_chunks_passes_tiling_slices() {
        let audio = ramp(1_200_000);
        let exp = chunk_ranges(&audio);
        assert!(exp.len() >= 2);
        assert_eq!(
            exp,
            vec![0..320_400, 320_400..640_800, 640_800..961_200, 961_200..1_200_000]
        );
        let mut seen: Vec<(usize, usize, usize)> = Vec::new();
        decode_chunks(&audio, |i, c| {
            seen.push((i, c[0] as usize, c.len()));
            Ok::<String, ()>(String::new())
        })
        .unwrap();
        assert_eq!(seen.len(), exp.len());
        for (k, &(i, first, len)) in seen.iter().enumerate() {
            assert_eq!(i, k);
            assert_eq!(first, exp[k].start);
            assert_eq!(len, exp[k].len());
        }
    }

    #[test]
    fn decode_chunks_indices_in_order() {
        let audio = tone(1_200_000);
        assert_eq!(chunk_ranges(&audio).len(), 3);
        let mut idx = Vec::new();
        decode_chunks(&audio, |i, _| {
            idx.push(i);
            Ok::<String, ()>(String::new())
        })
        .unwrap();
        assert_eq!(idx, vec![0, 1, 2]);
    }

    #[test]
    fn decode_chunks_joins_with_single_spaces() {
        let audio = tone(1_200_000);
        let texts = ["Hello ", "", " world"];
        let out = decode_chunks(&audio, |i, _| Ok::<String, ()>(texts[i].to_string()));
        assert_eq!(out, Ok("Hello world".to_string()));
    }

    #[test]
    fn decode_chunks_propagates_error_and_stops() {
        let audio = tone(1_200_000);
        let mut calls = 0;
        let out = decode_chunks(&audio, |i, _| {
            calls += 1;
            if i == 1 {
                Err("boom")
            } else {
                Ok("ok".to_string())
            }
        });
        assert_eq!(out, Err("boom"));
        assert_eq!(calls, 2);
    }
}
