//! JPEG encoding with the Windows Imaging Component (4:4:4 chroma subsampling).
//! Ported from Freefall (MIT License, Copyright (c) 2026 Freefall contributors,
//! https://github.com/walidboulanouar/freefall).

#![cfg(windows)]

const DEFAULT_QUALITY: f32 = 0.7;

fn prepare_bgr24(w: u32, h: u32, bgra: &[u8]) -> Result<(u32, Vec<u8>), String> {
    if w == 0 || h == 0 {
        return Err("jpeg: empty image dimensions".into());
    }
    let px_count = (w as usize)
        .checked_mul(h as usize)
        .ok_or_else(|| "jpeg: image dimensions overflow".to_string())?;
    let expected = px_count
        .checked_mul(4)
        .ok_or_else(|| "jpeg: BGRA buffer size overflow".to_string())?;
    if bgra.len() != expected {
        return Err(format!(
            "jpeg: expected {} BGRA bytes for {}x{}, got {}",
            expected,
            w,
            h,
            bgra.len()
        ));
    }

    let row_bytes = (w as usize)
        .checked_mul(3)
        .ok_or_else(|| "jpeg: BGR row size overflow".to_string())?;
    let stride = row_bytes
        .checked_add(3)
        .map(|n| (n / 4) * 4)
        .ok_or_else(|| "jpeg: BGR stride overflow".to_string())?;
    let stride_u32 = u32::try_from(stride).map_err(|_| "jpeg: BGR stride exceeds u32".to_string())?;
    let total_bytes = stride
        .checked_mul(h as usize)
        .ok_or_else(|| "jpeg: BGR buffer size overflow".to_string())?;

    let mut rows = vec![0u8; total_bytes];
    let src_row_bytes = w as usize * 4;
    for y in 0..h as usize {
        let src_row = &bgra[y * src_row_bytes..(y + 1) * src_row_bytes];
        let dst_row = &mut rows[y * stride..y * stride + row_bytes];
        for (src_px, dst_px) in src_row.chunks_exact(4).zip(dst_row.chunks_exact_mut(3)) {
            dst_px.copy_from_slice(&src_px[..3]);
        }
    }
    Ok((stride_u32, rows))
}

mod imp {
    use windows::core::{w, Error, GUID, PWSTR, VARIANT};
    use windows::Win32::Foundation::{HGLOBAL, RPC_E_CHANGED_MODE, S_FALSE, S_OK};
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR,
        IWICBitmapFrameEncode, IWICImagingFactory, WICBitmapEncoderNoCache,
        WICJpegYCrCbSubsampling444,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        CreateStreamOnHGlobal, IPropertyBag2, PROPBAG2,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET,
    };
    use windows::Win32::System::Variant::{VT_R4, VT_UI1};

    struct ComGuard(bool);

    impl ComGuard {
        fn init() -> Result<Self, String> {
            // SAFETY: Initializes COM on the calling thread; STA-bound threads
            // return RPC_E_CHANGED_MODE and already have COM initialized.
            let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if hr == S_OK || hr == S_FALSE {
                Ok(Self(true))
            } else if hr == RPC_E_CHANGED_MODE {
                Ok(Self(false))
            } else {
                Err(format!("jpeg: COM init failed: {}", Error::from(hr)))
            }
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: Matches a successful CoInitializeEx on this thread.
                unsafe { CoUninitialize() };
            }
        }
    }

    fn err(what: &str) -> impl Fn(Error) -> String + '_ {
        move |e| format!("jpeg: {what}: {e}")
    }

    fn write_encoder_options(props: &IPropertyBag2, quality: f32) -> Result<(), String> {
        let q_name = w!("ImageQuality");
        let q_bag = PROPBAG2 {
            vt: VT_R4,
            pstrName: PWSTR(q_name.as_ptr().cast_mut()),
            ..Default::default()
        };
        let q_val = VARIANT::from(quality);
        // SAFETY: `q_name` lives through the COM call; `q_bag` and `q_val` are valid pointers to single items.
        unsafe { props.Write(1, &q_bag, &q_val) }.map_err(err("quality"))?;

        let sub_name = w!("JpegYCrCbSubsampling");
        let sub_bag = PROPBAG2 {
            vt: VT_UI1,
            pstrName: PWSTR(sub_name.as_ptr().cast_mut()),
            ..Default::default()
        };
        let sub_val = VARIANT::from(WICJpegYCrCbSubsampling444.0 as u8);
        // SAFETY: `sub_name` lives through the COM call; `sub_bag` and `sub_val` are valid pointers to single items.
        unsafe { props.Write(1, &sub_bag, &sub_val) }.map_err(err("subsampling"))?;
        Ok(())
    }

    pub fn encode_bgr24(w: u32, h: u32, stride: u32, rows: &[u8], quality: f32) -> Result<Vec<u8>, String> {
        let _com = ComGuard::init()?;
        // SAFETY: Every COM interface is released when this inner block exits, before `_com` drops.
        unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                    .map_err(err("factory"))?;
            let stream = CreateStreamOnHGlobal(HGLOBAL::default(), true).map_err(err("stream"))?;
            let encoder = factory
                .CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())
                .map_err(err("encoder"))?;
            encoder
                .Initialize(&stream, WICBitmapEncoderNoCache)
                .map_err(err("init"))?;

            let mut frame: Option<IWICBitmapFrameEncode> = None;
            let mut props: Option<IPropertyBag2> = None;
            encoder
                .CreateNewFrame(&mut frame, &mut props)
                .map_err(err("frame"))?;
            let frame = frame.ok_or_else(|| "jpeg: no frame".to_string())?;

            if let Some(props) = &props {
                write_encoder_options(props, quality)?;
            }

            frame.Initialize(props.as_ref()).map_err(err("frame init"))?;
            frame.SetSize(w, h).map_err(err("size"))?;
            let mut format: GUID = GUID_WICPixelFormat24bppBGR;
            frame.SetPixelFormat(&mut format).map_err(err("format"))?;
            if format != GUID_WICPixelFormat24bppBGR {
                return Err("jpeg: encoder refused 24-bit BGR".into());
            }
            frame.WritePixels(h, stride, rows).map_err(err("pixels"))?;
            frame.Commit().map_err(err("frame commit"))?;
            encoder.Commit().map_err(err("commit"))?;

            let mut stat = STATSTG::default();
            stream
                .Stat(&mut stat, STATFLAG_NONAME)
                .map_err(err("stat"))?;
            let len_u32 =
                u32::try_from(stat.cbSize).map_err(|_| "jpeg: encoded output too large".to_string())?;
            let len = len_u32 as usize;
            stream.Seek(0, STREAM_SEEK_SET, None).map_err(err("seek"))?;

            let mut out = vec![0u8; len];
            let mut offset = 0usize;
            while offset < len {
                let mut read = 0u32;
                stream
                    .Read(
                        out[offset..].as_mut_ptr().cast(),
                        (len - offset) as u32,
                        Some(&mut read),
                    )
                    .ok()
                    .map_err(err("read"))?;
                if read == 0 {
                    break;
                }
                offset += read as usize;
            }
            out.truncate(offset);
            if out.len() < 4 || out[..2] != [0xFF, 0xD8] {
                return Err("jpeg: encoder wrote invalid JPEG stream".into());
            }
            Ok(out)
        }
    }
}

/// Encode tightly packed `w * h * 4` BGRA bytes into a 4:4:4 JPEG using Windows Imaging.
pub fn encode_bgra(w: u32, h: u32, bgra: &[u8], quality: f32) -> Result<Vec<u8>, String> {
    let clamped_quality = if quality.is_finite() {
        quality.clamp(0.0, 1.0)
    } else {
        DEFAULT_QUALITY
    };
    let (stride, rows) = prepare_bgr24(w, h, bgra)?;
    imp::encode_bgr24(w, h, stride, &rows, clamped_quality)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_dimensions_and_buffer_lengths() {
        assert!(encode_bgra(0, 4, &[], 0.8).is_err());
        assert!(encode_bgra(4, 0, &[], 0.8).is_err());
        assert!(encode_bgra(2, 2, &[0u8; 12], 0.8).is_err());
        assert!(encode_bgra(2, 2, &[0u8; 20], 0.8).is_err());
    }

    #[test]
    fn bgr24_packing_pads_rows_to_four_bytes() {
        // 3x2 BGRA: row_bytes = 9, padded stride = 12.
        let mut bgra = Vec::new();
        for i in 0..6u8 {
            bgra.extend_from_slice(&[i * 10 + 1, i * 10 + 2, i * 10 + 3, 255]);
        }
        let (stride, rows) = prepare_bgr24(3, 2, &bgra).unwrap();
        assert_eq!(stride, 12);
        assert_eq!(rows.len(), 24);
        assert_eq!(&rows[0..9], &[1, 2, 3, 11, 12, 13, 21, 22, 23]);
        assert_eq!(&rows[9..12], &[0, 0, 0]);
        assert_eq!(&rows[12..21], &[31, 32, 33, 41, 42, 43, 51, 52, 53]);
        assert_eq!(&rows[21..24], &[0, 0, 0]);
    }

    fn parse_sof_sampling_factors(jpeg: &[u8]) -> Option<Vec<u8>> {
        if jpeg.len() < 4 || jpeg[..2] != [0xFF, 0xD8] {
            return None;
        }
        let mut i = 2usize;
        while i + 1 < jpeg.len() {
            if jpeg[i] != 0xFF {
                i += 1;
                continue;
            }
            while i < jpeg.len() && jpeg[i] == 0xFF {
                i += 1;
            }
            if i >= jpeg.len() {
                break;
            }
            let marker = jpeg[i];
            i += 1;
            if marker == 0xD9 || marker == 0xDA || marker == 0x00 {
                break;
            }
            if (0xD0..=0xD8).contains(&marker) || marker == 0x01 {
                continue;
            }
            if i + 1 >= jpeg.len() {
                break;
            }
            let seg_len = u16::from_be_bytes([jpeg[i], jpeg[i + 1]]) as usize;
            if seg_len < 2 || i + seg_len > jpeg.len() {
                break;
            }
            // Baseline (SOF0 = 0xC0) or progressive (SOF2 = 0xC2).
            if marker == 0xC0 || marker == 0xC2 {
                let body = &jpeg[i + 2..i + seg_len];
                if body.len() < 6 {
                    return None;
                }
                let components = body[5] as usize;
                if body.len() < 6 + components * 3 {
                    return None;
                }
                let factors = (0..components).map(|c| body[6 + c * 3 + 1]).collect();
                return Some(factors);
            }
            i += seg_len;
        }
        None
    }

    pub(crate) fn decode_jpeg_bgra_via_wic(jpeg: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
        use windows::core::Error;
        use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
        use windows::Win32::Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory,
            WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
        };
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_MULTITHREADED,
        };

        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let should_uninit = hr == S_OK || hr == S_FALSE;
        if !should_uninit && hr != RPC_E_CHANGED_MODE {
            return Err(format!("decode COM init failed: {}", Error::from(hr)));
        }

        let res = unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| e.to_string())?;
            let stream = factory.CreateStream().map_err(|e| e.to_string())?;
            stream
                .InitializeFromMemory(jpeg)
                .map_err(|e| e.to_string())?;
            let decoder = factory
                .CreateDecoderFromStream(
                    &stream,
                    std::ptr::null(),
                    WICDecodeMetadataCacheOnDemand,
                )
                .map_err(|e| e.to_string())?;
            let frame = decoder.GetFrame(0).map_err(|e| e.to_string())?;
            let mut w = 0u32;
            let mut h = 0u32;
            frame.GetSize(&mut w, &mut h).map_err(|e| e.to_string())?;

            let converter = factory.CreateFormatConverter().map_err(|e| e.to_string())?;
            converter
                .Initialize(
                    &frame,
                    &GUID_WICPixelFormat32bppBGRA,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .map_err(|e| e.to_string())?;

            let stride = w * 4;
            let mut out = vec![0u8; stride as usize * h as usize];
            converter
                .CopyPixels(std::ptr::null(), stride, &mut out)
                .map_err(|e| e.to_string())?;
            Ok((w, h, out))
        };

        if should_uninit {
            unsafe { CoUninitialize() };
        }
        res
    }

    #[test]
    fn encodes_and_decodes_444_jpeg_via_wic() {
        let w = 16u32;
        let h = 16u32;
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                let (b, g, r) = match (x < 8, y < 8) {
                    (true, true) => (20u8, 30u8, 235u8),   // top-left: red
                    (false, true) => (20u8, 210u8, 30u8),  // top-right: green
                    (true, false) => (235u8, 40u8, 20u8),  // bottom-left: blue
                    (false, false) => (240u8, 240u8, 240u8), // bottom-right: light gray
                };
                bgra[idx] = b;
                bgra[idx + 1] = g;
                bgra[idx + 2] = r;
                bgra[idx + 3] = 255;
            }
        }

        let jpeg = encode_bgra(w, h, &bgra, 0.92).expect("encode_bgra should succeed");
        assert!(jpeg.starts_with(&[0xFF, 0xD8]));
        assert!(jpeg.ends_with(&[0xFF, 0xD9]));

        // Verify SOF sampling factors are 1x1 (0x11) for all 3 components (4:4:4).
        let factors = parse_sof_sampling_factors(&jpeg).expect("JPEG SOF marker missing");
        assert_eq!(factors, vec![0x11, 0x11, 0x11], "expected 4:4:4 sampling");

        let (dw, dh, decoded) =
            decode_jpeg_bgra_via_wic(&jpeg).expect("WIC decode should succeed");
        assert_eq!((dw, dh), (w, h));
        assert_eq!(decoded.len(), bgra.len());

        // Check quadrant centers against original BGRA colors.
        for (x, y) in [(3u32, 3u32), (12, 3), (3, 12), (12, 12)] {
            let idx = ((y * w + x) * 4) as usize;
            for ch in 0..3 {
                let diff = bgra[idx + ch].abs_diff(decoded[idx + ch]);
                assert!(
                    diff <= 14,
                    "pixel ({x},{y}) channel {ch} differed by {diff}: expected {}, got {}",
                    bgra[idx + ch],
                    decoded[idx + ch]
                );
            }
        }
    }

    #[test]
    fn quality_controls_output_size_and_non_finite_falls_back() {
        let w = 64u32;
        let h = 64u32;
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                bgra[idx] = ((x * 7 + y * 13) % 256) as u8;
                bgra[idx + 1] = ((x * 17 + y * 5) % 256) as u8;
                bgra[idx + 2] = ((x * 3 + y * 23) % 256) as u8;
                bgra[idx + 3] = 255;
            }
        }

        let low = encode_bgra(w, h, &bgra, 0.2).expect("low quality encode");
        let high = encode_bgra(w, h, &bgra, 0.95).expect("high quality encode");
        assert!(
            low.len() < high.len(),
            "expected low quality ({}) < high quality ({})",
            low.len(),
            high.len()
        );

        let fallback = encode_bgra(w, h, &bgra, f32::NAN).expect("NaN quality fallback");
        let (dw, dh, _) = decode_jpeg_bgra_via_wic(&fallback).expect("decode fallback JPEG");
        assert_eq!((dw, dh), (w, h));
    }

    #[test]
    fn encodes_and_decodes_odd_dimensions_with_row_padding() {
        let w = 17u32;
        let h = 13u32;
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                bgra[idx] = 40;
                bgra[idx + 1] = 180;
                bgra[idx + 2] = 220;
                bgra[idx + 3] = 255;
            }
        }
        let jpeg = encode_bgra(w, h, &bgra, 0.85).expect("odd-size encode");
        let (dw, dh, decoded) = decode_jpeg_bgra_via_wic(&jpeg).expect("odd-size decode");
        assert_eq!((dw, dh), (w, h));
        let center = ((6 * w + 8) * 4) as usize;
        assert!(decoded[center].abs_diff(40) <= 10);
        assert!(decoded[center + 1].abs_diff(180) <= 10);
        assert!(decoded[center + 2].abs_diff(220) <= 10);
    }
}
