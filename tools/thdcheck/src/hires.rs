//! High-resolution output timing.
//!
//! `output_timing` is 16 bits and wraps every 1.4 s at 48 kHz. One bit of each
//! restart header serialises the upper half of a 32-bit sample position, so a
//! decoder can recover absolute time. Dolby's public documents list the bit as
//! reserved; the serialisation was worked out by the truehdd project
//! (`truehd/src/utils/timing.rs`, Apache-2.0), and this state machine follows
//! the same rules so both tools agree on what a valid field is:
//!
//! * fields are separated by exactly five 0 bits;
//! * a field starts with a 1 and carries its value in the lengths of the zero
//!   runs between 1 bits;
//! * each completed value must continue the previous one, given how many
//!   access units lie between the two fields.

/// 0 bits before the first field (and between two fields).
pub const PREAMBLE_BITS: usize = 5;

/// Whether a substream whose restart headers all carry a 0 bit fails to write
/// the field. Up to five 0 bits are the legal run before a first field, so a
/// stream of five restart headers or fewer (0.53 s at one per 128 access
/// units) has not skipped anything; from the sixth 0 on, a field is overdue
/// and truehdd's state machine reports it as malformed.
pub fn never_written(restart_headers: usize, one_bits: usize) -> bool {
    one_bits == 0 && restart_headers > PREAMBLE_BITS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Malformed { field_au: usize, reason: &'static str },
    Sequence { value: u32, field_au: usize, prev_value: u32, prev_au: usize },
}

#[derive(Debug, Default, Clone)]
pub struct HiresState {
    state: u32,
    serial: u32,
    value: u32,
    au: usize,
    au_output_timing: u32,
    prev_value: u32,
    prev_au: usize,
    prev_au_output_timing: u32,
    run: u32,
    pub fields: usize,
    /// Sample position of the stream's first access unit, from the first field.
    pub stream_start: Option<u32>,
}

impl HiresState {
    /// Feed the bit of one restart header.
    pub fn update(&mut self, bit: bool, au: usize, output_timing: u16, samples_per_au: usize) -> Option<Fault> {
        let mut fault = None;
        match self.state {
            0 => {
                self.run = 0;
                if !bit {
                    self.state = 1;
                }
            }
            1..=4 => {
                self.state = if bit { 0 } else { self.state + 1 };
            }
            5 => {
                if bit {
                    self.state = 6;
                    self.serial = 0;
                    self.value = 0;
                    self.au = au;
                    self.au_output_timing = u32::from(output_timing);
                } else {
                    self.state = 0;
                    fault = Some(Fault::Malformed {
                        field_au: self.au,
                        reason: if self.serial != 0 {
                            "a sixth 0 after the end of a field"
                        } else {
                            "more than five 0 bits before a field"
                        },
                    });
                }
            }
            i @ 6..=10 => {
                if bit {
                    self.state = if i == 10 { 6 } else { 11 };
                    let k = i - 6;
                    self.serial += k;
                    self.value = self.value.wrapping_shl(k);
                } else if i == 10 {
                    self.state = 0;
                    fault = Some(Fault::Malformed { field_au: self.au, reason: "a run of five 0 bits inside a field" });
                } else {
                    self.state += 1;
                }
            }
            i @ 11..=15 => {
                if bit {
                    self.state = if i == 15 { 6 } else { 11 };
                    let k = i - 10;
                    self.value = self.value.wrapping_shl(k).wrapping_add(1 << (k - 1));
                    self.serial += k;
                } else if i == 15 {
                    // Five 0 bits: the field is complete.
                    let mut keep = true;
                    if self.run < 3 {
                        self.run += 1;
                    }
                    if self.run < 2 {
                        self.stream_start = Some(
                            (self.value << 16)
                                .wrapping_add(self.au_output_timing)
                                .wrapping_sub((self.au as u32).wrapping_mul(samples_per_au as u32)),
                        );
                    } else {
                        let expected = ((self.au as u32)
                            .wrapping_sub(self.prev_au as u32)
                            .wrapping_mul(samples_per_au as u32)
                            .wrapping_add(self.prev_au_output_timing))
                            >> 16;
                        if self.value.wrapping_sub(self.prev_value) != expected {
                            fault = Some(Fault::Sequence {
                                value: self.value,
                                field_au: self.au,
                                prev_value: self.prev_value,
                                prev_au: self.prev_au,
                            });
                            self.run = 0;
                            keep = false;
                        }
                    }
                    if keep {
                        self.fields += 1;
                        self.prev_value = self.value;
                        self.prev_au = self.au;
                        self.prev_au_output_timing = self.au_output_timing;
                    }
                    self.state = 5;
                } else {
                    self.state += 1;
                }
            }
            _ => unreachable!(),
        }
        fault
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drive(bits: &[u8]) -> (HiresState, Vec<Fault>) {
        let mut s = HiresState::default();
        let mut faults = Vec::new();
        for &b in bits {
            if let Some(f) = s.update(b != 0, 0, 0, 40) {
                faults.push(f);
            }
        }
        (s, faults)
    }

    #[test]
    fn first_field_gives_the_stream_start() {
        let (s, faults) = drive(&[0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0, 0]);
        assert!(faults.is_empty());
        assert_eq!(s.stream_start, Some(1 << 16));
        assert_eq!(s.fields, 1);
    }

    #[test]
    fn a_stream_too_short_for_a_field_has_not_skipped_it() {
        // One to five restart headers, all 0: the run before a first field.
        for n in 1..=5 {
            let (s, faults) = drive(&vec![0; n]);
            assert!(faults.is_empty());
            assert_eq!(s.fields, 0);
            assert!(!never_written(n, 0));
        }
        let (_, faults) = drive(&[0; 6]);
        assert_eq!(faults.len(), 1);
        assert!(never_written(6, 0));
        assert!(!never_written(6, 1));
    }

    #[test]
    fn all_zero_bits_are_malformed() {
        // What an encoder that leaves the bit at 0 produces (stock FFmpeg, subwoofa).
        let (_, faults) = drive(&[0; 24]);
        assert_eq!(faults.len(), 4);
        assert!(matches!(faults[0], Fault::Malformed { .. }));
    }

    #[test]
    fn a_field_running_backwards_is_a_sequence_fault() {
        let (_, faults) = drive(&[0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0]);
        assert_eq!(faults, [Fault::Sequence { value: 0, field_au: 0, prev_value: 1, prev_au: 0 }]);
    }
}
