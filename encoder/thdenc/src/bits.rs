//! MSB-first bit writer.
//!
//! Dolby's syntax tables (2018, §3.2) give every field as a count of bits,
//! most significant bit first, so this is the only primitive the writers need.

/// Collects bits into bytes, most significant bit first.
#[derive(Debug, Default, Clone)]
pub(crate) struct BitWriter {
    bytes: Vec<u8>,
    /// Bits not yet written out; only the low `pending` bits are meaningful.
    acc: u64,
    pending: u32,
}

impl BitWriter {
    pub fn with_capacity(bytes: usize) -> Self {
        Self { bytes: Vec::with_capacity(bytes), acc: 0, pending: 0 }
    }

    /// Append the low `bits` bits of `value` (at most 32). Bits of `value`
    /// above `bits` must be zero.
    #[inline]
    pub fn put(&mut self, bits: u32, value: u32) {
        debug_assert!(bits <= 32);
        debug_assert!(bits == 32 || value >> bits == 0, "value {value:#x} does not fit {bits} bits");
        self.acc = (self.acc << bits) | u64::from(value);
        self.pending += bits;
        while self.pending >= 8 {
            self.pending -= 8;
            self.bytes.push((self.acc >> self.pending) as u8);
        }
    }

    #[inline]
    pub fn put_bit(&mut self, bit: bool) {
        self.put(1, u32::from(bit));
    }

    pub fn bit_len(&self) -> usize {
        self.bytes.len() * 8 + self.pending as usize
    }

    /// Zero bits up to the next 16-bit boundary (`pad(0…15)` in the syntax).
    pub fn align16(&mut self) {
        let pad = (16 - (self.bit_len() & 15)) & 15;
        self.put(pad as u32, 0);
    }

    /// The bytes written. The writer must be at a byte boundary.
    pub fn into_bytes(self) -> Vec<u8> {
        assert_eq!(self.pending, 0, "bit writer is not at a byte boundary");
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_fields_msb_first_across_bytes() {
        let mut w = BitWriter::default();
        w.put(3, 0b101);
        w.put(7, 0b0110001);
        w.put(4, 4);
        w.put(2, 0b11);
        assert_eq!(w.bit_len(), 16);
        assert_eq!(w.into_bytes(), [0b1010_1100, 0b0101_0011]);
    }

    #[test]
    fn writes_32_bit_fields_at_any_offset() {
        let mut w = BitWriter::default();
        w.put(5, 0b10101);
        w.put(32, 0xF872_6FBA);
        w.put(3, 0b011);
        // 10101 111|11000 011|10010 011|01111 101|11010 011
        assert_eq!(w.into_bytes(), [0xAF, 0xC3, 0x93, 0x7D, 0xD3]);
    }

    #[test]
    fn aligns_to_16_bits_with_zeros() {
        let mut w = BitWriter::default();
        w.align16();
        assert_eq!(w.bit_len(), 0);
        w.put(1, 1);
        w.align16();
        assert_eq!(w.bit_len(), 16);
        w.put(16, 0xFFFF);
        w.align16();
        assert_eq!(w.into_bytes(), [0x80, 0x00, 0xFF, 0xFF]);
    }
}
