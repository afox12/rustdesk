#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]
#![allow(improper_ctypes)]
#![allow(dead_code)]

include!(concat!(env!("OUT_DIR"), "/yuv_ffi.rs"));

#[cfg(not(target_os = "ios"))]
use crate::PixelBuffer;
use crate::{generate_call_macro, EncodeYuvFormat, TraitPixelBuffer};
use hbb_common::{bail, log, ResultType};

generate_call_macro!(call_yuv, false);

#[derive(Clone, Copy)]
pub(crate) struct SendPtr<T>(pub *const T);
unsafe impl<T> Send for SendPtr<T> {}
unsafe impl<T> Sync for SendPtr<T> {}

#[derive(Clone, Copy)]
pub(crate) struct SendMutPtr<T>(pub *mut T);
unsafe impl<T> Send for SendMutPtr<T> {}
unsafe impl<T> Sync for SendMutPtr<T> {}

pub(crate) fn stripe_count(width: usize, height: usize) -> usize {
    if width.saturating_mul(height) < 1920 * 1080 || height < 128 {
        return 1;
    }
    let cpus = num_cpus::get();
    if cpus <= 1 {
        return 1;
    }
    let max_by_height = height / 64;
    cpus.min(4).min(max_by_height).max(1)
}

pub(crate) fn parallel_stripes<F>(width: usize, height: usize, f: F) -> std::os::raw::c_int
where
    F: Fn(usize, usize) -> std::os::raw::c_int + Sync,
{
    let n = stripe_count(width, height);
    if n <= 1 {
        return f(0, height);
    }
    // Keep stripe heights even so 4:2:0 chroma rows stay aligned across stripes.
    let stripe_h = (height / n) & !1;
    if stripe_h == 0 {
        return f(0, height);
    }
    let f_ref = &f;
    std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(n - 1);
        for i in 0..(n - 1) {
            let y0 = i * stripe_h;
            handles.push(s.spawn(move || f_ref(y0, stripe_h)));
        }
        let last_y0 = (n - 1) * stripe_h;
        let last_h = height - last_y0;
        let mut ret = f_ref(last_y0, last_h);
        for h in handles {
            match h.join() {
                Ok(r) if r != 0 => ret = r,
                Ok(_) => {}
                Err(_) => ret = -1,
            }
        }
        ret
    })
}

#[cfg(not(target_os = "ios"))]
pub fn convert_to_yuv(
    captured: &PixelBuffer,
    dst_fmt: EncodeYuvFormat,
    dst: &mut Vec<u8>,
    mid_data: &mut Vec<u8>,
) -> ResultType<()> {
    let src = captured.data();
    let src_stride = captured.stride();
    let src_pixfmt = captured.pixfmt();
    let src_width = captured.width();
    let src_height = captured.height();
    if src_width > dst_fmt.w || src_height > dst_fmt.h {
        bail!(
            "src rect > dst rect: ({src_width}, {src_height}) > ({},{})",
            dst_fmt.w,
            dst_fmt.h
        );
    }
    if src_pixfmt == crate::Pixfmt::BGRA
        || src_pixfmt == crate::Pixfmt::RGBA
        || src_pixfmt == crate::Pixfmt::RGB565LE
    {
        // stride is calculated, not real, so we need to check it
        if src_stride[0] < src_width * src_pixfmt.bytes_per_pixel() {
            bail!(
                "src_stride too small: {} < {}",
                src_stride[0],
                src_width * src_pixfmt.bytes_per_pixel()
            );
        }
        if src.len() < src_stride[0] * src_height {
            bail!(
                "wrong src len, {} < {} * {}",
                src.len(),
                src_stride[0],
                src_height
            );
        }
    }
    let align = |x: usize| (x + 63) / 64 * 64;
    let unsupported = format!(
        "unsupported pixfmt conversion: {src_pixfmt:?} -> {:?}",
        dst_fmt.pixfmt
    );

    match (src_pixfmt, dst_fmt.pixfmt) {
        (crate::Pixfmt::BGRA, crate::Pixfmt::I420)
        | (crate::Pixfmt::RGBA, crate::Pixfmt::I420)
        | (crate::Pixfmt::RGB565LE, crate::Pixfmt::I420) => {
            let dst_stride_y = dst_fmt.stride[0];
            let dst_stride_uv = dst_fmt.stride[1];
            dst.resize(dst_fmt.h * dst_stride_y * 2, 0); // waste some memory to ensure memory safety
            let dst_y = dst.as_mut_ptr();
            let dst_u = dst[dst_fmt.u..].as_mut_ptr();
            let dst_v = dst[dst_fmt.v..].as_mut_ptr();
            let f = match src_pixfmt {
                crate::Pixfmt::BGRA => ARGBToI420,
                crate::Pixfmt::RGBA => ABGRToI420,
                crate::Pixfmt::RGB565LE => RGB565ToI420,
                _ => bail!(unsupported),
            };
            let src_p = SendPtr(src.as_ptr());
            let dst_yp = SendMutPtr(dst_y);
            let dst_up = SendMutPtr(dst_u);
            let dst_vp = SendMutPtr(dst_v);
            let s_stride = src_stride[0];
            call_yuv!(parallel_stripes(src_width, src_height, |y0, sh| unsafe {
                let uv_y = y0 >> 1;
                f(
                    src_p.0.add(y0 * s_stride),
                    s_stride as _,
                    dst_yp.0.add(y0 * dst_stride_y),
                    dst_stride_y as _,
                    dst_up.0.add(uv_y * dst_stride_uv),
                    dst_stride_uv as _,
                    dst_vp.0.add(uv_y * dst_stride_uv),
                    dst_stride_uv as _,
                    src_width as _,
                    sh as _,
                )
            }));
        }
        (crate::Pixfmt::BGRA, crate::Pixfmt::NV12)
        | (crate::Pixfmt::RGBA, crate::Pixfmt::NV12)
        | (crate::Pixfmt::RGB565LE, crate::Pixfmt::NV12) => {
            let dst_stride_y = dst_fmt.stride[0];
            let dst_stride_uv = dst_fmt.stride[1];
            dst.resize(
                align(dst_fmt.h) * (align(dst_stride_y) + align(dst_stride_uv / 2)),
                0,
            );
            let dst_y = dst.as_mut_ptr();
            let dst_uv = dst[dst_fmt.u..].as_mut_ptr();
            let (input, input_stride) = match src_pixfmt {
                crate::Pixfmt::BGRA => (src.as_ptr(), src_stride[0]),
                crate::Pixfmt::RGBA => (src.as_ptr(), src_stride[0]),
                crate::Pixfmt::RGB565LE => {
                    let mid_stride = src_width * 4;
                    mid_data.resize(mid_stride * src_height, 0);
                    call_yuv!(RGB565ToARGB(
                        src.as_ptr(),
                        src_stride[0] as _,
                        mid_data.as_mut_ptr(),
                        mid_stride as _,
                        src_width as _,
                        src_height as _,
                    ));
                    (mid_data.as_ptr(), mid_stride)
                }
                _ => bail!(unsupported),
            };
            let f = match src_pixfmt {
                crate::Pixfmt::BGRA => ARGBToNV12,
                crate::Pixfmt::RGBA => ABGRToNV12,
                crate::Pixfmt::RGB565LE => ARGBToNV12,
                _ => bail!(unsupported),
            };
            let in_p = SendPtr(input);
            let dst_yp = SendMutPtr(dst_y);
            let dst_uvp = SendMutPtr(dst_uv);
            call_yuv!(parallel_stripes(src_width, src_height, |y0, sh| unsafe {
                let uv_y = y0 >> 1;
                f(
                    in_p.0.add(y0 * input_stride),
                    input_stride as _,
                    dst_yp.0.add(y0 * dst_stride_y),
                    dst_stride_y as _,
                    dst_uvp.0.add(uv_y * dst_stride_uv),
                    dst_stride_uv as _,
                    src_width as _,
                    sh as _,
                )
            }));
        }
        (crate::Pixfmt::BGRA, crate::Pixfmt::I444)
        | (crate::Pixfmt::RGBA, crate::Pixfmt::I444)
        | (crate::Pixfmt::RGB565LE, crate::Pixfmt::I444) => {
            let dst_stride_y = dst_fmt.stride[0];
            let dst_stride_u = dst_fmt.stride[1];
            let dst_stride_v = dst_fmt.stride[2];
            dst.resize(
                align(dst_fmt.h)
                    * (align(dst_stride_y) + align(dst_stride_u) + align(dst_stride_v)),
                0,
            );
            let dst_y = dst.as_mut_ptr();
            let dst_u = dst[dst_fmt.u..].as_mut_ptr();
            let dst_v = dst[dst_fmt.v..].as_mut_ptr();
            let (input, input_stride) = match src_pixfmt {
                crate::Pixfmt::BGRA => (src.as_ptr(), src_stride[0]),
                crate::Pixfmt::RGBA => {
                    mid_data.resize(src.len(), 0);
                    let src_p = SendPtr(src.as_ptr());
                    let mid_p = SendMutPtr(mid_data.as_mut_ptr());
                    let s_stride = src_stride[0];
                    call_yuv!(parallel_stripes(src_width, src_height, |y0, sh| unsafe {
                        ABGRToARGB(
                            src_p.0.add(y0 * s_stride),
                            s_stride as _,
                            mid_p.0.add(y0 * s_stride),
                            s_stride as _,
                            src_width as _,
                            sh as _,
                        )
                    }));
                    (mid_data.as_ptr(), src_stride[0])
                }
                crate::Pixfmt::RGB565LE => {
                    let mid_stride = src_width * 4;
                    mid_data.resize(mid_stride * src_height, 0);
                    call_yuv!(RGB565ToARGB(
                        src.as_ptr(),
                        src_stride[0] as _,
                        mid_data.as_mut_ptr(),
                        mid_stride as _,
                        src_width as _,
                        src_height as _,
                    ));
                    (mid_data.as_ptr(), mid_stride)
                }
                _ => bail!(unsupported),
            };

            let in_p = SendPtr(input);
            let dst_yp = SendMutPtr(dst_y);
            let dst_up = SendMutPtr(dst_u);
            let dst_vp = SendMutPtr(dst_v);
            call_yuv!(parallel_stripes(src_width, src_height, |y0, sh| unsafe {
                ARGBToI444(
                    in_p.0.add(y0 * input_stride),
                    input_stride as _,
                    dst_yp.0.add(y0 * dst_stride_y),
                    dst_stride_y as _,
                    dst_up.0.add(y0 * dst_stride_u),
                    dst_stride_u as _,
                    dst_vp.0.add(y0 * dst_stride_v),
                    dst_stride_v as _,
                    src_width as _,
                    sh as _,
                )
            }));
        }
        _ => {
            bail!(unsupported);
        }
    }
    Ok(())
}

#[cfg(not(target_os = "ios"))]
pub fn convert(captured: &PixelBuffer, pixfmt: crate::Pixfmt, dst: &mut Vec<u8>) -> ResultType<()> {
    if captured.pixfmt() == pixfmt {
        dst.extend_from_slice(captured.data());
        return Ok(());
    }

    let src = captured.data();
    let src_stride = captured.stride();
    let src_pixfmt = captured.pixfmt();
    let src_width = captured.width();
    let src_height = captured.height();

    let unsupported = format!(
        "unsupported pixfmt conversion: {src_pixfmt:?} -> {:?}",
        pixfmt
    );

    match (src_pixfmt, pixfmt) {
        (crate::Pixfmt::BGRA, crate::Pixfmt::RGBA) | (crate::Pixfmt::RGBA, crate::Pixfmt::BGRA) => {
            dst.resize(src.len(), 0);
            call_yuv!(ABGRToARGB(
                src.as_ptr(),
                src_stride[0] as _,
                dst.as_mut_ptr(),
                src_stride[0] as _,
                src_width as _,
                src_height as _,
            ));
        }
        _ => {
            bail!(unsupported);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn test_stripe_count_thresholds() {
        assert_eq!(stripe_count(1280, 720), 1);
        assert_eq!(stripe_count(1920, 100), 1);
        assert!(stripe_count(3840, 2160) >= 1);
        assert!(stripe_count(3840, 2160) <= 4);
    }

    #[test]
    fn test_parallel_stripes_covers_all_rows_even_aligned() {
        for &(w, h) in &[(3840usize, 2160usize), (2560, 1441), (1920, 1080)] {
            let ranges = Mutex::new(Vec::new());
            let rc = parallel_stripes(w, h, |y0, sh| {
                ranges.lock().unwrap().push((y0, sh));
                0
            });
            assert_eq!(rc, 0);
            let mut ranges = ranges.into_inner().unwrap();
            ranges.sort_by_key(|r| r.0);
            let mut next = 0;
            for (y0, sh) in ranges {
                assert_eq!(y0, next);
                assert_eq!(y0 % 2, 0);
                assert!(sh > 0);
                next += sh;
            }
            assert_eq!(next, h);
        }
    }
}
