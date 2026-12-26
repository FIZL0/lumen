//! AV1 codec configuration: the sequence header OBU picked out of a temporal unit, read, and
//! written as the `av1C` record (AV1-ISOBMFF, section 2.3) that VideoToolbox needs in its
//! format description.
//!
//! The host sends each AV1 frame as a temporal unit in the low-overhead bitstream format: OBUs
//! back to back, each with its size field. Key frames carry the sequence header OBU. Everything
//! here is pure and works on borrowed bytes.

/// OBU type of a sequence header.
pub const OBU_SEQUENCE_HEADER: u8 = 1;

/// Why a sequence header could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Av1cError {
    /// The OBU or its payload ends before a field it must hold.
    #[error("AV1 sequence header is cut short")]
    Truncated,
    /// A field holds a value the AV1 specification does not allow.
    #[error("AV1 sequence header is invalid: {0}")]
    Invalid(&'static str),
}

/// One OBU of a temporal unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Obu<'a> {
    /// `obu_type`.
    pub kind: u8,
    /// The whole OBU: header, extension, size field and payload.
    pub bytes: &'a [u8],
    /// The payload alone.
    pub payload: &'a [u8],
}

/// The OBUs of a temporal unit, in stream order. Stops at the first OBU that is malformed or
/// runs past the end. An OBU without a size field runs to the end of the data.
pub fn split_obus(data: &[u8]) -> Obus<'_> {
    Obus { rest: data }
}

/// Iterator returned by [`split_obus`].
#[derive(Clone, Debug)]
pub struct Obus<'a> {
    rest: &'a [u8],
}

impl<'a> Iterator for Obus<'a> {
    type Item = Obu<'a>;

    fn next(&mut self) -> Option<Obu<'a>> {
        let data = self.rest;
        let header = *data.first()?;
        // obu_forbidden_bit must be zero.
        if header & 0x80 != 0 {
            self.rest = &[];
            return None;
        }
        let kind = (header >> 3) & 0x0f;
        let has_extension = header & 0x04 != 0;
        let has_size = header & 0x02 != 0;
        let mut at = 1 + usize::from(has_extension);
        let size = if has_size {
            match leb128(data.get(at..).unwrap_or(&[])) {
                Some((value, used)) => {
                    at += used;
                    usize::try_from(value).ok()
                }
                None => None,
            }
        } else {
            data.len().checked_sub(at)
        };
        let end = size
            .and_then(|s| at.checked_add(s))
            .filter(|&e| e <= data.len());
        let Some(end) = end else {
            self.rest = &[];
            return None;
        };
        self.rest = &data[end..];
        Some(Obu {
            kind,
            bytes: &data[..end],
            payload: &data[at..end],
        })
    }
}

/// Reads a `leb128()` value: the value and how many bytes it took (at most 8).
pub fn leb128(data: &[u8]) -> Option<(u64, usize)> {
    let mut value = 0u64;
    for (i, &byte) in data.iter().take(8).enumerate() {
        value |= u64::from(byte & 0x7f) << (7 * i);
        if byte & 0x80 == 0 {
            return Some((value, i + 1));
        }
    }
    None
}

/// Writes `value` as `leb128()` in as few bytes as it needs.
pub fn write_leb128(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// The first sequence header OBU of a temporal unit, if it has one.
pub fn find_sequence_header(temporal_unit: &[u8]) -> Option<Obu<'_>> {
    split_obus(temporal_unit).find(|o| o.kind == OBU_SEQUENCE_HEADER)
}

/// What the `av1C` record and the format description need from a sequence header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SequenceHeader {
    /// `seq_profile`: 0 Main, 1 High, 2 Professional.
    pub profile: u8,
    /// `seq_level_idx[0]`.
    pub level: u8,
    /// `seq_tier[0]`.
    pub tier: u8,
    /// 8, 10 or 12.
    pub bit_depth: u8,
    pub monochrome: bool,
    pub subsampling_x: bool,
    pub subsampling_y: bool,
    /// `chroma_sample_position`: 0 unknown, 1 vertical, 2 colocated.
    pub chroma_sample_position: u8,
    /// `color_primaries` (2 when the stream gives none).
    pub color_primaries: u8,
    /// `transfer_characteristics` (2 when the stream gives none).
    pub transfer_characteristics: u8,
    /// `matrix_coefficients` (2 when the stream gives none).
    pub matrix_coefficients: u8,
    /// `color_range`: true for full range.
    pub full_range: bool,
    /// `max_frame_width_minus_1 + 1`.
    pub max_width: u32,
    /// `max_frame_height_minus_1 + 1`.
    pub max_height: u32,
    /// `initial_display_delay_minus_1[0] + 1`, when the stream gives it for operating point 0.
    pub initial_display_delay: Option<u8>,
}

impl SequenceHeader {
    /// Reads a sequence header OBU's payload (AV1 specification, section 5.5).
    pub fn parse(payload: &[u8]) -> Result<Self, Av1cError> {
        let mut r = BitReader::new(payload);
        let profile = r.bits(3)? as u8;
        if profile > 2 {
            return Err(Av1cError::Invalid("seq_profile above 2"));
        }
        let _still_picture = r.flag()?;
        let reduced = r.flag()?;
        let mut tier = 0;
        let mut initial_display_delay = None;
        let level = if reduced {
            r.bits(5)? as u8
        } else {
            let timing_info_present = r.flag()?;
            let mut decoder_model_info_present = false;
            let mut buffer_delay_length = 0;
            if timing_info_present {
                r.skip(32 + 32)?; // num_units_in_display_tick, time_scale
                if r.flag()? {
                    r.uvlc()?; // num_ticks_per_picture_minus_1
                }
                decoder_model_info_present = r.flag()?;
                if decoder_model_info_present {
                    buffer_delay_length = r.bits(5)? + 1;
                    r.skip(32 + 5 + 5)?;
                }
            }
            let initial_display_delay_present = r.flag()?;
            let operating_points = r.bits(5)? + 1;
            let mut first_level = 0;
            for i in 0..operating_points {
                r.skip(12)?; // operating_point_idc
                let op_level = r.bits(5)? as u8;
                let op_tier = if op_level > 7 { r.bits(1)? as u8 } else { 0 };
                if decoder_model_info_present && r.flag()? {
                    // decoder_buffer_delay, encoder_buffer_delay, low_delay_mode_flag
                    r.skip(2 * buffer_delay_length + 1)?;
                }
                let mut op_delay = None;
                if initial_display_delay_present && r.flag()? {
                    op_delay = Some(r.bits(4)? as u8 + 1);
                }
                if i == 0 {
                    first_level = op_level;
                    tier = op_tier;
                    initial_display_delay = op_delay;
                }
            }
            first_level
        };
        let width_bits = r.bits(4)? + 1;
        let height_bits = r.bits(4)? + 1;
        let max_width = r.bits(width_bits)? + 1;
        let max_height = r.bits(height_bits)? + 1;
        if !reduced && r.flag()? {
            // delta_frame_id_length_minus_2, additional_frame_id_length_minus_1
            r.skip(4 + 3)?;
        }
        // use_128x128_superblock, enable_filter_intra, enable_intra_edge_filter
        r.skip(3)?;
        if !reduced {
            // enable_interintra_compound, enable_masked_compound, enable_warped_motion,
            // enable_dual_filter
            r.skip(4)?;
            let enable_order_hint = r.flag()?;
            if enable_order_hint {
                r.skip(2)?; // enable_jnt_comp, enable_ref_frame_mvs
            }
            let force_screen_content_tools = if r.flag()? {
                2 // seq_choose_screen_content_tools: SELECT
            } else {
                r.bits(1)?
            };
            if force_screen_content_tools > 0 && !r.flag()? {
                r.skip(1)?; // seq_force_integer_mv
            }
            if enable_order_hint {
                r.skip(3)?; // order_hint_bits_minus_1
            }
        }
        r.skip(3)?; // enable_superres, enable_cdef, enable_restoration

        // color_config()
        let high_bitdepth = r.flag()?;
        let bit_depth = if profile == 2 && high_bitdepth {
            if r.flag()? { 12 } else { 10 }
        } else if high_bitdepth {
            10
        } else {
            8
        };
        let monochrome = profile != 1 && r.flag()?;
        let (mut color_primaries, mut transfer_characteristics, mut matrix_coefficients) =
            (2, 2, 2);
        if r.flag()? {
            color_primaries = r.bits(8)? as u8;
            transfer_characteristics = r.bits(8)? as u8;
            matrix_coefficients = r.bits(8)? as u8;
        }
        let full_range;
        let (subsampling_x, subsampling_y);
        let mut chroma_sample_position = 0;
        if monochrome {
            full_range = r.flag()?;
            (subsampling_x, subsampling_y) = (true, true);
        } else if color_primaries == 1 && transfer_characteristics == 13 && matrix_coefficients == 0
        {
            // sRGB with the identity matrix: 4:4:4, full range.
            full_range = true;
            (subsampling_x, subsampling_y) = (false, false);
        } else {
            full_range = r.flag()?;
            (subsampling_x, subsampling_y) = match profile {
                0 => (true, true),
                1 => (false, false),
                _ if bit_depth == 12 => {
                    let x = r.flag()?;
                    let y = x && r.flag()?;
                    (x, y)
                }
                _ => (true, false),
            };
            if subsampling_x && subsampling_y {
                chroma_sample_position = r.bits(2)? as u8;
            }
        }
        Ok(SequenceHeader {
            profile,
            level,
            tier,
            bit_depth,
            monochrome,
            subsampling_x,
            subsampling_y,
            chroma_sample_position,
            color_primaries,
            transfer_characteristics,
            matrix_coefficients,
            full_range,
            max_width,
            max_height,
            initial_display_delay,
        })
    }

    /// True for 4:2:0 colour (both chroma planes halved in each direction), not monochrome.
    pub fn is_420(&self) -> bool {
        !self.monochrome && self.subsampling_x && self.subsampling_y
    }
}

/// Builds the `av1C` record for a sequence header OBU (`obu` from [`find_sequence_header`],
/// `header` its parsed payload): the four fixed bytes, then the sequence header OBU as its
/// `configOBUs`, rewritten with a size field and no extension, as the record requires.
pub fn av1c_record(obu: &Obu<'_>, header: &SequenceHeader) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + 2 + 8 + obu.payload.len());
    out.push(0x81); // marker 1, version 1
    out.push((header.profile << 5) | (header.level & 0x1f));
    out.push(
        (header.tier << 7)
            | (u8::from(header.bit_depth > 8) << 6)
            | (u8::from(header.bit_depth == 12) << 5)
            | (u8::from(header.monochrome) << 4)
            | (u8::from(header.subsampling_x) << 3)
            | (u8::from(header.subsampling_y) << 2)
            | (header.chroma_sample_position & 0x03),
    );
    // initial_presentation_delay_present = 0: the record's delay counts samples, which the
    // sequence header's initial_display_delay does not give; FFmpeg leaves it out too.
    out.push(0);
    out.push(OBU_SEQUENCE_HEADER << 3 | 0x02); // obu_has_size_field
    write_leb128(&mut out, obu.payload.len() as u64);
    out.extend_from_slice(obu.payload);
    out
}

/// What VideoToolbox needs from a key frame's temporal unit to start a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Av1Config {
    pub header: SequenceHeader,
    /// The `av1C` record.
    pub record: Vec<u8>,
    /// The sequence header OBU as it came, to spot a change.
    pub sequence_header: Vec<u8>,
}

impl Av1Config {
    /// Reads the sequence header out of `temporal_unit`. `None` when it carries none (not a
    /// key frame); an error when it carries one that cannot be read.
    pub fn from_temporal_unit(temporal_unit: &[u8]) -> Option<Result<Self, Av1cError>> {
        let obu = find_sequence_header(temporal_unit)?;
        Some(SequenceHeader::parse(obu.payload).map(|header| Av1Config {
            header,
            record: av1c_record(&obu, &header),
            sequence_header: obu.bytes.to_vec(),
        }))
    }
}

/// Reads bits most significant first, as the AV1 `f(n)` descriptor does.
pub(crate) struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> BitReader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        BitReader { data, pos: 0 }
    }

    pub(crate) fn bits(&mut self, n: u32) -> Result<u32, Av1cError> {
        debug_assert!(n <= 32);
        let mut value = 0u32;
        for _ in 0..n {
            let byte = *self.data.get(self.pos / 8).ok_or(Av1cError::Truncated)?;
            let bit = (byte >> (7 - self.pos % 8)) & 1;
            value = (value << 1) | u32::from(bit);
            self.pos += 1;
        }
        Ok(value)
    }

    pub(crate) fn flag(&mut self) -> Result<bool, Av1cError> {
        Ok(self.bits(1)? == 1)
    }

    pub(crate) fn skip(&mut self, n: u32) -> Result<(), Av1cError> {
        let end = self.pos + n as usize;
        if end > self.data.len() * 8 {
            return Err(Av1cError::Truncated);
        }
        self.pos = end;
        Ok(())
    }

    /// `uvlc()`: leading zeros, a one, then that many bits. HEVC's `ue(v)` is the same code.
    pub(crate) fn uvlc(&mut self) -> Result<u32, Av1cError> {
        let mut zeros = 0;
        while !self.flag()? {
            zeros += 1;
            if zeros >= 32 {
                return Err(Av1cError::Invalid("uvlc longer than 32 bits"));
            }
        }
        Ok(((1u64 << zeros) - 1 + u64::from(self.bits(zeros)?)) as u32)
    }
}
