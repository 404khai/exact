use super::{ReplyDecodeErr, ReplyWriter, RuntimeFault, MAX_COUNT};

impl ReplyWriter {
    pub(super) fn write_utf8(&mut self, bytes: &[u8]) -> Result<(), ReplyDecodeErr> {
        if bytes.len() > MAX_COUNT {
            return Err(ReplyDecodeErr::Fault(RuntimeFault::MemoryLimitExceeded {
                limit_bytes: self.limit_bytes,
            }));
        }
        self.make_room(5 + bytes.len())?;
        self.out.push(2);
        self.out
            .extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        self.out.extend_from_slice(bytes);
        Ok(())
    }

    /// A single emoji can widen an entire preview. Copy ASCII runs directly
    /// when they cover at least half the input. On fallback emit nothing.
    pub(super) fn try_utf16(&mut self, bytes: &[u8]) -> bool {
        let (units, rest) = bytes.as_chunks::<2>();
        if !rest.is_empty() || units.len() < 8 || units.len() > MAX_COUNT {
            return false;
        }
        let plain = units
            .as_chunks::<8>()
            .0
            .iter()
            .filter(|chunk| ascii(chunk))
            .count()
            * 8;
        // One byte per known ASCII unit, at most three per other unit (even
        // an unpaired surrogate). If tight, let the exact byte count decide.
        let bound = units.len() + 2 * (units.len() - plain);
        if bound > 2 * units.len() || bound > MAX_COUNT || self.make_room(5 + bound).is_err() {
            return false;
        }
        let start = self.out.len();
        self.out.extend_from_slice(&[2, 0, 0, 0, 0]);
        append_utf16(units, &mut self.out);
        let len = (self.out.len() - start - 5) as u32;
        self.out[start + 1..start + 5].copy_from_slice(&len.to_le_bytes());
        true
    }
}

fn ascii(block: &[[u8; 2]; 8]) -> bool {
    let word = u128::from_le_bytes(block.as_flattened().try_into().unwrap());
    word & 0xff80_ff80_ff80_ff80_ff80_ff80_ff80_ff80 == 0
}

fn append_utf16(mut units: &[[u8; 2]], out: &mut Vec<u8>) {
    while !units.is_empty() {
        if let Some(block) = units.first_chunk::<8>() {
            if ascii(block) {
                out.extend_from_slice(&block.map(|v| v[0]));
                units = &units[8..];
                continue;
            }
        }
        let ch = char::decode_utf16(units.iter().copied().map(u16::from_le_bytes))
            .next()
            .unwrap()
            .unwrap_or(char::REPLACEMENT_CHARACTER);
        if ch.is_ascii() {
            out.push(ch as u8);
        } else {
            out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
        }
        units = &units[ch.len_utf16()..];
    }
}
