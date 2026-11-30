//! MSB-first bit reader with a hard end, so a truncated or corrupt segment
//! surfaces as an error instead of reading into the next one.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eof;

#[derive(Clone)]
pub struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    end: usize,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0, end: data.len() * 8 }
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.end.saturating_sub(self.pos)
    }

    /// Next `n` bits (n <= 32) without consuming; zero-padded past the end.
    #[inline]
    pub fn peek(&self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        let byte = self.pos >> 3;
        let off = (self.pos & 7) as u32;
        let v = if byte + 8 <= self.data.len() {
            u64::from_be_bytes(self.data[byte..byte + 8].try_into().unwrap())
        } else {
            let mut v = 0u64;
            for i in 0..8 {
                v = (v << 8) | u64::from(*self.data.get(byte + i).unwrap_or(&0));
            }
            v
        };
        ((v << off) >> (64 - n)) as u32
    }

    #[inline]
    pub fn skip(&mut self, n: usize) -> Result<(), Eof> {
        if self.pos + n > self.end {
            self.pos = self.end;
            return Err(Eof);
        }
        self.pos += n;
        Ok(())
    }

    #[inline]
    pub fn get(&mut self, n: u32) -> Result<u32, Eof> {
        let v = self.peek(n);
        self.skip(n as usize)?;
        Ok(v)
    }

    #[inline]
    pub fn bit(&mut self) -> Result<bool, Eof> {
        Ok(self.get(1)? != 0)
    }

    /// Two's complement signed field of `n` bits.
    #[inline]
    pub fn get_s(&mut self, n: u32) -> Result<i32, Eof> {
        if n == 0 {
            return Ok(0);
        }
        let v = self.get(n)?;
        Ok(((v << (32 - n)) as i32) >> (32 - n))
    }

    /// Skip to the next 16-bit boundary. Returns the skipped bits' value.
    pub fn align16(&mut self) -> Result<u32, Eof> {
        let n = (16 - (self.pos & 15)) & 15;
        self.get(n as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_across_bytes_and_stops_at_the_end() {
        let d = [0b1010_1100, 0b0101_0011, 0xFF];
        let mut b = BitReader::new(&d);
        assert_eq!(b.get(3), Ok(0b101));
        assert_eq!(b.get(7), Ok(0b0110001));
        assert_eq!(b.get_s(4), Ok(0b0100));
        assert_eq!(b.get_s(2), Ok(-1));
        assert_eq!(b.remaining(), 8);
        assert_eq!(b.get(9), Err(Eof));
    }

    #[test]
    fn peek_pads_with_zeros() {
        let d = [0xFF];
        let b = BitReader::new(&d);
        assert_eq!(b.peek(12), 0xFF0);
    }
}
