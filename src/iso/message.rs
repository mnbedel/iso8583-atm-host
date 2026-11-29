use std::collections::BTreeMap;
use std::io;

/// Represents a simplified ISO 8583 message (64-field primary bitmap scope).
#[derive(Debug, Clone)]
pub struct Iso8583Message {
    pub mti: String,
    /// Map of ISO field number (2..=64) -> raw ASCII/string value.
    pub fields: BTreeMap<u8, String>,
}

impl Iso8583Message {
    pub fn new(mti: impl Into<String>) -> Self {
        Self {
            mti: mti.into(),
            fields: BTreeMap::new(),
        }
    }

    pub fn set_field(&mut self, field: u8, value: impl Into<String>) {
        if (2..=64).contains(&field) {
            self.fields.insert(field, value.into());
        }
    }

    pub fn get_field(&self, field: u8) -> Option<&str> {
        self.fields.get(&field).map(String::as_str)
    }

    pub fn processing_code(&self) -> Option<super::ProcessingCode> {
        self.get_field(3).map(super::ProcessingCode::parse)
    }

    /// Builds a 64-bit primary bitmap from present fields (2..=64).
    pub fn build_primary_bitmap(&self) -> [u8; 8] {
        let mut bitmap = [0u8; 8];
        for &field in self.fields.keys() {
            if (2..=64).contains(&field) {
                let bit_index = (field - 1) as usize;
                let byte_idx = bit_index / 8;
                let bit_in_byte = 7 - (bit_index % 8);
                bitmap[byte_idx] |= 1 << bit_in_byte;
            }
        }
        bitmap
    }

    /// Parses bits 2..=64 from an 8-byte primary bitmap.
    pub fn parse_primary_bitmap(bitmap: &[u8; 8]) -> Vec<u8> {
        let mut present = Vec::new();
        for field in 2..=64u8 {
            let bit_index = (field - 1) as usize;
            let byte_idx = bit_index / 8;
            let bit_in_byte = 7 - (bit_index % 8);
            if (bitmap[byte_idx] & (1 << bit_in_byte)) != 0 {
                present.push(field);
            }
        }
        present
    }

    /// Derives standard response MTI:
    /// Request (*x0x) -> Response (*x1x)
    /// Advice (*x2x)  -> Advice Response (*x3x)
    /// Repeat (*x21)  -> Advice Response (*x31)
    pub fn response_mti(&self) -> String {
        let bytes = self.mti.as_bytes();
        if bytes.len() == 4 {
            let third = match bytes[2] {
                b'0' => b'1',
                b'2' => b'3',
                other => other,
            };
            format!(
                "{}{}{}{}",
                bytes[0] as char, bytes[1] as char, third as char, bytes[3] as char
            )
        } else {
            "0810".to_string()
        }
    }

    /// Serializes a skeleton ASCII/bitmap payload:
    /// [4-byte MTI][8-byte Primary Bitmap][Fixed/LLVAR demo fields]
    pub fn to_wire_bytes(&self) -> io::Result<Vec<u8>> {
        if self.mti.len() != 4 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "MTI must be 4 chars",
            ));
        }

        let mut buf = Vec::new();
        buf.extend_from_slice(self.mti.as_bytes());
        let bitmap = self.build_primary_bitmap();
        buf.extend_from_slice(&bitmap);

        for (&field, val) in &self.fields {
            match field {
                3 | 11 => {
                    buf.extend_from_slice(&pad_or_trim_ascii(val, 6, '0').into_bytes());
                }
                4 | 37 => {
                    buf.extend_from_slice(&pad_or_trim_ascii(val, 12, '0').into_bytes());
                }
                39 => {
                    buf.extend_from_slice(&pad_or_trim_ascii(val, 2, '0').into_bytes());
                }
                49 => {
                    buf.extend_from_slice(&pad_or_trim_ascii(val, 3, '0').into_bytes());
                }
                41 => {
                    buf.extend_from_slice(&pad_or_trim_ascii(val, 8, ' ').into_bytes());
                }
                _ => {
                    let len = val.len().min(99);
                    buf.extend_from_slice(format!("{:02}{}", len, &val[..len]).as_bytes());
                }
            }
        }

        Ok(buf)
    }

    /// Deserializes the skeleton wire payload (without the 2-byte TCP length header).
    pub fn from_wire_bytes(data: &[u8]) -> io::Result<Self> {
        if data.len() < 12 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "ISO message too short for MTI + bitmap",
            ));
        }

        let mti = String::from_utf8_lossy(&data[0..4]).to_string();
        let mut bitmap = [0u8; 8];
        bitmap.copy_from_slice(&data[4..12]);

        let present_fields = Self::parse_primary_bitmap(&bitmap);
        let mut cursor = 12usize;
        let mut msg = Self::new(mti);

        for field in present_fields {
            match field {
                3 | 11 => {
                    let s = take_fixed(data, &mut cursor, 6)?;
                    msg.set_field(field, s);
                }
                4 | 37 => {
                    let s = take_fixed(data, &mut cursor, 12)?;
                    msg.set_field(field, s);
                }
                39 => {
                    let s = take_fixed(data, &mut cursor, 2)?;
                    msg.set_field(field, s);
                }
                49 => {
                    let s = take_fixed(data, &mut cursor, 3)?;
                    msg.set_field(field, s);
                }
                41 => {
                    let s = take_fixed(data, &mut cursor, 8)?;
                    msg.set_field(field, s.trim().to_string());
                }
                _ => {
                    let s = take_llvar(data, &mut cursor)?;
                    msg.set_field(field, s);
                }
            }
        }

        Ok(msg)
    }
}

pub fn pad_or_trim_ascii(input: &str, len: usize, pad_char: char) -> String {
    if input.len() >= len {
        input[..len].to_string()
    } else {
        let mut out = String::with_capacity(len);
        for _ in 0..(len - input.len()) {
            out.push(pad_char);
        }
        out.push_str(input);
        out
    }
}

fn take_fixed(data: &[u8], cursor: &mut usize, len: usize) -> io::Result<String> {
    let end = cursor
        .checked_add(len)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Cursor overflow"))?;
    if end > data.len() {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            format!("Truncated fixed field of length {}", len),
        ));
    }
    let s = String::from_utf8_lossy(&data[*cursor..end]).to_string();
    *cursor = end;
    Ok(s)
}

fn take_llvar(data: &[u8], cursor: &mut usize) -> io::Result<String> {
    let len_str = take_fixed(data, cursor, 2)?;
    let var_len: usize = len_str
        .trim()
        .parse()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Invalid LLVAR length"))?;
    take_fixed(data, cursor, var_len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iso::TransactionType;

    #[test]
    fn derives_response_mtis_accurately() {
        assert_eq!(Iso8583Message::new("0800").response_mti(), "0810");
        assert_eq!(Iso8583Message::new("0100").response_mti(), "0110");
        assert_eq!(Iso8583Message::new("0200").response_mti(), "0210");
        assert_eq!(Iso8583Message::new("0220").response_mti(), "0230");
        assert_eq!(Iso8583Message::new("0221").response_mti(), "0231");
        assert_eq!(Iso8583Message::new("0400").response_mti(), "0410");
        assert_eq!(Iso8583Message::new("0420").response_mti(), "0430");
    }

    #[test]
    fn encodes_and_decodes_primary_bitmap_bits() {
        let mut msg = Iso8583Message::new("0200");
        msg.set_field(3, "011000");
        msg.set_field(4, "000000015000");
        msg.set_field(11, "123456");
        msg.set_field(41, "ATM001");
        // Out-of-range fields (0, 1, 65) should be ignored in 64-field primary scope
        msg.set_field(0, "ignored");
        msg.set_field(1, "ignored");
        msg.set_field(65, "ignored");

        let bitmap = msg.build_primary_bitmap();
        let present = Iso8583Message::parse_primary_bitmap(&bitmap);
        assert_eq!(present, vec![3, 4, 11, 41]);
    }

    #[test]
    fn roundtrips_wire_message_with_fixed_and_llvar_fields() {
        let mut orig = Iso8583Message::new("0200");
        orig.set_field(3, "011000");
        orig.set_field(4, "000000025000");
        orig.set_field(11, "654321");
        orig.set_field(37, "000000000001");
        orig.set_field(41, "ATM09");
        orig.set_field(49, "949"); // ISO 4217 numeric currency code for TRY/TL

        let wire = orig.to_wire_bytes().expect("wire encode should succeed");
        let decoded = Iso8583Message::from_wire_bytes(&wire).expect("wire decode should succeed");

        assert_eq!(decoded.mti, "0200");
        assert_eq!(decoded.get_field(3), Some("011000"));
        assert_eq!(decoded.get_field(4), Some("000000025000"));
        assert_eq!(decoded.get_field(11), Some("654321"));
        assert_eq!(decoded.get_field(37), Some("000000000001"));
        assert_eq!(decoded.get_field(41), Some("ATM09"));
        assert_eq!(decoded.get_field(49), Some("949"));
        assert_eq!(
            decoded.processing_code().unwrap().tx_type,
            TransactionType::CashWithdrawal
        );
    }

    #[test]
    fn rejects_truncated_wire_payload() {
        let err = Iso8583Message::from_wire_bytes(b"0200short").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }
}
