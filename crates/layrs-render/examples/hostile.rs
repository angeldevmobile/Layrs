use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

fn seeds() -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let img = image::RgbaImage::from_fn(37, 23, |x, y| image::Rgba([(x * 7) as u8, (y * 11) as u8, (x ^ y) as u8, (x * y) as u8]));
    for f in [image::ImageFormat::Png, image::ImageFormat::Gif, image::ImageFormat::WebP] {
        let mut c = Cursor::new(Vec::new());
        img.write_to(&mut c, f).unwrap();
        out.push(c.into_inner());
    }
    let mut c = Cursor::new(Vec::new());
    image::DynamicImage::from(img.clone()).into_rgb8().write_to(&mut c, image::ImageFormat::Jpeg).unwrap();
    out.push(c.into_inner());
    let mut gif = Vec::new();
    {
        let mut e = image::codecs::gif::GifEncoder::new_with_speed(&mut gif, 30);
        for _ in 0..3 {
            e.encode_frame(image::Frame::new(img.clone())).unwrap();
        }
    }
    out.push(gif);
    out.push(br##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="24" height="12" viewBox="0 0 24 12"><defs><linearGradient id="a"><stop offset="0.1" stop-color="red"/><stop offset="1"/></linearGradient><filter id="f"><feGaussianBlur stdDeviation="2"/><feOffset dx="3"/></filter><mask id="m"><rect width="9" height="9" fill="#fff"/></mask><pattern id="p" width="4" height="4"><circle r="2"/></pattern></defs><g transform="rotate(30 1 2) scale(2)" filter="url(#f)"><rect width="12" height="12" fill="url(#a)" stroke="url(#p)" stroke-dasharray="1 2" mask="url(#m)"/><path d="M1 2C3 4 5 6 7 8A3 4 0 1 0 9 9z"/><text x="1" y="9" font-size="4">hola</text></g><use xlink:href="#a"/></svg>"##.to_vec());
    out
}

fn main() {
    let mode = std::env::args().nth(1).unwrap();
    let n: usize = std::env::args().nth(2).unwrap().parse().unwrap();
    let head = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="24" height="12">"##;
    let run = |bytes: Vec<u8>| {
        std::thread::spawn(move || {
            let t = Instant::now();
            let p = layrs_render::probe(&bytes[..bytes.len().min(256 << 10)]);
            let a = t.elapsed();
            let d = layrs_render::decode(&bytes).map(|p| (p.size, p.bytes));
            println!("{} KB probe {p:?} {a:?} decode {d:?} {:?}", bytes.len() / 1024, t.elapsed());
        })
        .join()
        .unwrap()
    };
    match mode.as_str() {
        "nest" => run(format!("{head}{}<rect width='5' height='5'/>{}</svg>", "<g opacity='.9'>".repeat(n), "</g>".repeat(n)).into()),
        "open" => run(format!("{head}{}", "<g>".repeat(n)).into()),
        "use" => {
            let mut s = format!("{head}<defs><g id='a0'><rect width='5' height='5'/></g>");
            for i in 1..=n {
                s += &format!("<g id='a{i}'><use xlink:href='#a{0}'/><use xlink:href='#a{0}'/></g>", i - 1);
            }
            run(format!("{s}</defs><use xlink:href='#a{n}'/></svg>").into())
        }
        "blur" => run(format!("{head}<filter id='f' x='-9' y='-9' width='99' height='99'>{}</filter><rect width='24' height='12' filter='url(#f)'/></svg>",
            "<feMorphology operator='dilate' radius='50'/><feTurbulence baseFrequency='.1' numOctaves='90'/>".repeat(n)).into()),
        "fuzz" => {
            std::panic::set_hook(Box::new(|_| {}));
            let mut s = (n as u64).wrapping_mul(0x9E3779B97F4A7C15) | 1;
            let mut r = move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s >> 16) as usize };
            let (seeds, t, mut runs, mut worst) = (seeds(), Instant::now(), 0, (Duration::ZERO, 0));
            let mut seen = std::collections::BTreeMap::new();
            while t.elapsed() < Duration::from_secs(45) {
                let k = r() % seeds.len();
                let mut b = seeds[k].clone();
                for _ in 0..1 + r() % 6 {
                    let at = r() % b.len();
                    match r() % 6 {
                        0 => b[at] = r() as u8,
                        1 => b[at] ^= 1 << (r() % 8),
                        2 => b.truncate(at.max(1)),
                        3 => { let e = (at + r() % 40).min(b.len()); let c = b[at..e].to_vec(); b.splice(at..at, c); }
                        4 => b[at] = [0, 0xff, 0x7f, 0x80, b'9', b'-'][r() % 6],
                        _ => { let e = (at + r() % 8).min(b.len()); b.drain(at..e); if b.is_empty() { b.push(0) } }
                    }
                }
                for (name, probe) in [("probe", true), ("decode", false)] {
                    let q = Instant::now();
                    let ok = catch_unwind(AssertUnwindSafe(|| if probe { layrs_render::probe(&b); } else { let _ = layrs_render::decode(&b); }));
                    if q.elapsed() > worst.0 { worst = (q.elapsed(), k); }
                    if let Err(e) = ok {
                        let m = e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                        *seen.entry((name, k, m.chars().take(120).collect::<String>())).or_insert(0) += 1;
                    }
                }
                runs += 1;
            }
            println!("semilla {n}: {runs} archivos, peor {worst:?}, panics {seen:#?}");
        }
        _ => {}
    }
}
