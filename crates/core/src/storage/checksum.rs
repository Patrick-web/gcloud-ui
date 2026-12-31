//! CRC32C, the checksum that Cloud Storage keeps of every file.

use base64::Engine as _;

const TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0x82F6_3B78
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

#[derive(Debug, Clone, Copy)]
pub struct Crc32c(u32);

impl Default for Crc32c {
    fn default() -> Self {
        Self(!0)
    }
}

impl Crc32c {
    pub fn add(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 >> 8) ^ TABLE[((self.0 ^ u32::from(*b)) & 0xFF) as usize];
        }
    }

    /// The number itself, which Secret Manager writes in decimal.
    pub fn number(&self) -> u32 {
        !self.0
    }

    /// As Cloud Storage writes it: big-endian, in base64.
    pub fn text(&self) -> String {
        base64::engine::general_purpose::STANDARD.encode((!self.0).to_be_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_agrees_with_the_known_answer_in_any_number_of_pieces() {
        // The check value of CRC-32C is e3069283.
        let expected = base64::engine::general_purpose::STANDARD.encode([0xe3, 0x06, 0x92, 0x83]);
        let mut whole = Crc32c::default();
        whole.add(b"123456789");
        let mut pieces = Crc32c::default();
        pieces.add(b"1234");
        pieces.add(b"");
        pieces.add(b"56789");
        assert_eq!((whole.text(), pieces.text()), (expected.clone(), expected));
    }
}
