//! Files with real content, so that previews show something and checksums are true.

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

pub fn picture(width: u32, height: u32, tint: u8, format: ImageFormat) -> Vec<u8> {
    let image = RgbImage::from_fn(width, height, |x, y| {
        let (fx, fy) = (x as f32 / width as f32, y as f32 / height as f32);
        let wave = (fx * 9. + (fy * 5.).sin() * 2.).sin() * 0.5 + 0.5;
        let sea = fy > 0.55 + 0.03 * (fx * 20.).sin();
        let (r, g, b) = if sea {
            (20. + 40. * wave, 70. + 60. * wave, 110. + 80. * wave)
        } else {
            (250. - 90. * fy, 190. - 60. * fy + 20. * wave, 120. + 120. * fy)
        };
        let shift = f32::from(tint);
        Rgb([
            (r + shift).min(255.) as u8,
            g.min(255.) as u8,
            (b - shift / 2.).max(0.) as u8,
        ])
    });
    let mut out = Cursor::new(vec![]);
    DynamicImage::ImageRgb8(image)
        .write_to(&mut out, format)
        .expect("write a sample picture");
    out.into_inner()
}

/// A PDF of a few pages with text, written by hand.
pub fn pdf(title: &str, pages: usize) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!(
            "<< /Type /Pages /Count {pages} /Kids [{}] >>",
            (0..pages)
                .map(|i| format!("{} 0 R", 4 + i * 2))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    for i in 0..pages {
        let mut text = format!(
            "BT /F1 22 Tf 60 760 Td ({title}) Tj ET BT /F1 11 Tf 60 725 Td (Page {} of {pages}) Tj ET ",
            i + 1
        );
        for line in 0..18 {
            write!(
                text,
                "BT /F1 11 Tf 60 {} Td (Berth {:02}   Mooring and harbour dues   EUR {}.00) Tj ET ",
                690 - line * 22,
                line + 1 + i * 18,
                120 + line * 35
            )
            .unwrap();
        }
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            5 + i * 2
        ));
        objects.push(format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len()));
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut places = vec![];
    for (i, o) in objects.iter().enumerate() {
        places.push(out.len());
        write!(out, "{} 0 obj\n{o}\nendobj\n", i + 1).unwrap();
    }
    let start = out.len();
    write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).unwrap();
    for p in places {
        writeln!(out, "{p:010} 00000 n ").unwrap();
    }
    write!(
        out,
        "trailer << /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n",
        objects.len() + 1
    )
    .unwrap();
    out
}

/// A tone, as a WAV file.
pub fn sound(seconds: u32) -> Vec<u8> {
    const RATE: u32 = 8000;
    let samples: Vec<u8> = (0..RATE * seconds)
        .flat_map(|i| {
            let t = i as f32 / RATE as f32;
            let loud = 6000. * (1. - (t / seconds as f32));
            ((t * 440. * std::f32::consts::TAU).sin() * loud).to_le_bytes_i16()
        })
        .collect();
    let mut out = b"RIFF".to_vec();
    out.extend((36 + samples.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend((samples.len() as u32).to_le_bytes());
    out.extend(samples);
    out
}

trait Sample {
    fn to_le_bytes_i16(self) -> [u8; 2];
}

impl Sample for f32 {
    fn to_le_bytes_i16(self) -> [u8; 2] {
        (self as i16).to_le_bytes()
    }
}

pub fn log(lines: usize, seed: usize) -> String {
    let paths = [
        "/",
        "/berths",
        "/api/v2/bookings",
        "/assets/app.js",
        "/api/v2/quotes?port=GOT",
        "/login",
    ];
    let mut out = String::new();
    for i in 0..lines {
        let n = i * 7919 + seed * 31;
        let status = [200, 200, 200, 304, 404, 500][n % 6];
        writeln!(
            out,
            "10.8.{}.{} - - [24/Dec/2026:{:02}:{:02}:{:02} +0000] \"GET {} HTTP/2\" {status} {} \"-\" \"Mozilla/5.0\"",
            n % 200,
            n % 251,
            i / 3600 % 24,
            i / 60 % 60,
            i % 60,
            paths[n % paths.len()],
            n % 48_000
        )
        .unwrap();
    }
    out
}

pub fn packed(text: &str) -> Vec<u8> {
    let mut out = flate2::write::GzEncoder::new(vec![], flate2::Compression::default());
    out.write_all(text.as_bytes()).unwrap();
    out.finish().unwrap()
}
