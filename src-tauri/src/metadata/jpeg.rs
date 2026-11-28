use std::fs::File;
use std::io::Read;
use std::path::Path;

use super::JpegInspectionResult;

/// Inspects a JPEG file on disk, streaming only the header bytes necessary to parse dimensions
/// and verify image integrity, avoiding reading the entire file into RAM.
pub fn inspect_jpeg_file(file_path: &Path) -> JpegInspectionResult {
    let mut file = match File::open(file_path) {
        Ok(f) => f,
        Err(_) => {
            return JpegInspectionResult {
                valid: false,
                width: 0,
                height: 0,
                is_black: true,
            }
        }
    };

    let file_len = match file.metadata() {
        Ok(meta) => meta.len() as usize,
        Err(_) => 0,
    };

    if file_len < 16 {
        return JpegInspectionResult {
            valid: false,
            width: 0,
            height: 0,
            is_black: true,
        };
    }

    // Read up to 64KB for header parsing (covers all standard EXIF/SOF markers)
    let buffer_size = file_len.min(65536);
    let mut buffer = vec![0u8; buffer_size];
    if file.read_exact(&mut buffer).is_err() {
        return JpegInspectionResult {
            valid: false,
            width: 0,
            height: 0,
            is_black: true,
        };
    }

    let mut result = inspect_jpeg_bytes(&buffer);
    // Apply length heuristic based on full file size if inspection parsed dimensions
    if result.valid && file_len < 18000 && result.width >= 640 && result.height >= 360 {
        result.is_black = true;
    }

    result
}

/// Inspects an in-memory buffer containing JPEG bytes.
pub fn inspect_jpeg_bytes(bytes: &[u8]) -> JpegInspectionResult {
    if bytes.len() < 16 || bytes[0] != 0xff || bytes[1] != 0xd8 {
        return JpegInspectionResult {
            valid: false,
            width: 0,
            height: 0,
            is_black: true,
        };
    }

    let mut offset = 2;
    let mut width: u32 = 0;
    let mut height: u32 = 0;

    while offset + 8 < bytes.len() {
        if bytes[offset] != 0xff {
            offset += 1;
            continue;
        }

        let marker = bytes[offset + 1];
        if marker == 0xff || marker == 0x00 {
            offset += 1;
            continue;
        }

        // SOS (Start of Scan) or EOI (End of Image) indicates end of frame headers
        if marker == 0xda || marker == 0xd9 {
            break;
        }

        if offset + 4 > bytes.len() {
            break;
        }

        let segment_len = u16::from_be_bytes([bytes[offset + 2], bytes[offset + 3]]) as usize;
        if segment_len < 2 {
            break;
        }

        // SOF0 (Baseline DCT), SOF1 (Extended Sequential), SOF2 (Progressive DCT)
        if (marker == 0xc0 || marker == 0xc1 || marker == 0xc2) && offset + 9 <= bytes.len() {
            height = u16::from_be_bytes([bytes[offset + 5], bytes[offset + 6]]) as u32;
            width = u16::from_be_bytes([bytes[offset + 7], bytes[offset + 8]]) as u32;
            break;
        }

        offset += 2 + segment_len;
    }

    if width == 0 || height == 0 {
        return JpegInspectionResult {
            valid: false,
            width: 0,
            height: 0,
            is_black: true,
        };
    }

    // Parity heuristic: Pure-black video frame JPEGs produced by libmpv (JPEG quality 85)
    // have near-uniform DCT blocks and compress down to ~5KB-14KB for 720p/1080p frames,
    // whereas non-black frames with video detail exceed 25KB-200KB+.
    let is_black = bytes.len() < 18000 && width >= 640 && height >= 360;

    JpegInspectionResult {
        valid: true,
        width,
        height,
        is_black,
    }
}
