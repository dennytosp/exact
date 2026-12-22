use super::*;
use std::io::Read;

/// A font of `squares` simple glyphs after an empty one, with short offsets.
/// Each square is stored in 26 bytes; a decoder rebuilds it in 25 and pads it
/// to 28 (§5.1), so 4,681 squares rebuild to 131,068 bytes and 4,682 to 131,096.
fn squares(squares: u16) -> (Vec<u8>, Vec<u8>) {
    let mut glyf = Vec::new();
    let mut loca = vec![0, 0, 0, 0];
    for _ in 0..squares {
        glyf.extend([0, 1, 0, 0, 0xff, 0xf6, 0x01, 0xf4, 0x02, 0x4e]); // 1 contour, bbox
        glyf.extend([0, 3, 0, 0]); // the last point, no instructions
        glyf.extend([0x15, 0x21, 0x11, 0x21]); // on curve; x same or long, y short or same
        glyf.extend([0x01, 0xf4, 0xfe, 0x0c]); // x: +500, -500
        glyf.extend([10, 0x02, 0x58, 0]); // y: -10, +600, padding
        loca.extend(((glyf.len() / 2) as u16).to_be_bytes());
    }
    (glyf, loca)
}

#[test]
fn short_offsets_hold_until_the_rebuilt_glyphs_pass_128_kib() {
    for (count, long) in [(4_681, false), (4_682, true)] {
        let (glyf, loca) = squares(count);
        let transformed = transform_glyf(&glyf, &loca, count + 1, false).unwrap();
        assert_eq!(transformed[7], u8::from(long), "{count}");
    }
    let (glyf, loca) = squares(4_682);
    let long_loca: Vec<u8> = loca
        .chunks(2)
        .flat_map(|o| (2 * u32::from(u16::from_be_bytes([o[0], o[1]]))).to_be_bytes())
        .collect();
    assert_eq!(
        transform_glyf(&glyf, &long_loca, 4_683, true).unwrap()[7],
        1
    );
}

/// `head` names the offsets of the `loca` a decoder rebuilds: Chrome refused
/// a font whose short offsets wrapped past 128 KiB.
#[test]
fn head_names_the_long_offsets_a_decoder_rebuilds() {
    for (count, long) in [(4_681, false), (4_682, true)] {
        let (glyf, loca) = squares(count);
        let mut head = vec![0u8; 54];
        head[12..16].copy_from_slice(&0x5f0f_3cf5u32.to_be_bytes());
        let maxp = [
            0,
            0,
            0x50,
            0,
            (count + 1).to_be_bytes()[0],
            (count + 1).to_be_bytes()[1],
        ];
        let tables: [(&[u8; 4], &[u8]); 4] = [
            (b"glyf", &glyf),
            (b"head", &head),
            (b"loca", &loca),
            (b"maxp", &maxp),
        ];
        let mut sfnt = vec![0, 1, 0, 0, 0, 4, 0, 0x40, 0, 2, 0, 0];
        let mut offset = 12 + 16 * tables.len();
        let mut body = Vec::new();
        for (tag, data) in tables {
            sfnt.extend_from_slice(tag);
            sfnt.extend([0; 4]);
            sfnt.extend((offset as u32).to_be_bytes());
            sfnt.extend((data.len() as u32).to_be_bytes());
            body.extend_from_slice(data);
            body.resize(body.len().next_multiple_of(4), 0);
            offset = 12 + 16 * tables.len() + body.len();
        }
        sfnt.extend(body);
        let woff2 = encode(&sfnt).unwrap();
        // The directory: glyf with its transformed length, loca, head, maxp (§4.1).
        let mut at = 48;
        let base128 = |at: &mut usize| {
            let mut value = 0usize;
            loop {
                let byte = woff2[*at];
                *at += 1;
                value = value << 7 | usize::from(byte & 0x7f);
                if byte & 0x80 == 0 {
                    return value;
                }
            }
        };
        at += 1; // glyf
        base128(&mut at);
        let glyf_len = base128(&mut at);
        for transformed in [true, false, false] {
            at += 1;
            base128(&mut at);
            if transformed {
                base128(&mut at);
            }
        }
        let compressed = u32_at(&woff2, 20).unwrap() as usize;
        let mut stream = Vec::new();
        brotlic::DecompressorReader::new(&woff2[at..at + compressed])
            .read_to_end(&mut stream)
            .unwrap();
        assert_eq!(stream[7], u8::from(long), "{count}: transformed glyf");
        assert_eq!(
            &stream[glyf_len + 50..glyf_len + 52],
            &[0, u8::from(long)],
            "{count}: head"
        );
    }
}
