//! One run over one document. Reads the mode, the edit positions and the text
//! from stdin as UTF-16LE, and prints samples in nanoseconds or bytes as JSON.
use std::hint::black_box;
use std::io::{Read, stdin};
use textify_bench::Doc;

fn main() {
    let mut raw = vec![];
    stdin().read_to_end(&mut raw).unwrap();
    let mut i = raw
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| u16::from_le_bytes(*p));
    let mode = i.next().unwrap() as usize;
    let mut num = || i.next().unwrap() as usize + ((i.next().unwrap() as usize) << 16);
    let mid = num();
    let edits: Vec<_> = (0..512).map(|_| num()).collect();
    let mut src: Vec<_> = i.collect();
    let len = src.len();
    let single = |d: &Doc, j: usize| {
        d.step(
            mid..mid + j % 2,
            if j.is_multiple_of(2) { &[88] } else { &[] },
        )
    };
    let spread = |d: &Doc, p: usize| d.step(p..p + 1, &[88]);
    #[cfg(feature = "measure")]
    {
        use textify_bench::meter::{live, peak, reset};
        let base = reset();
        let mut d = Doc::open(mode, &src);
        let open = live() - base;
        let open_peak = peak() - base;
        reset();
        for p in (0..len).step_by(4096) {
            d.read(p, 4096.min(len - p))
        }
        let read = live() - base;
        let read_peak = peak() - base;
        for j in 0..1000 {
            d = black_box(single(&d, j))
        }
        let steady = live() - base;
        for &p in &edits {
            d = black_box(spread(&d, p));
            src[p] = 88
        }
        let changed = live() - base;
        d.verify(&src);
        println!("[{open},{open_peak},{read},{read_peak},{steady},{changed}]")
    }
    #[cfg(not(feature = "measure"))]
    {
        use std::time::Instant;
        let mut d = Doc::open(mode, &src);
        let mut samples: Vec<Vec<u64>> = vec![];
        let large = len > 5000000;
        let mut time = |warm: usize, n: usize, f: &mut dyn FnMut(usize)| {
            let mut v = Vec::with_capacity(n);
            for j in 0..n + warm {
                let t = Instant::now();
                f(j);
                let ns = t.elapsed().as_nanos() as u64;
                if j >= warm {
                    v.push(ns)
                }
            }
            samples.push(v);
        };
        time(
            if large { 3 } else { 5 },
            if large { 8 } else { 16 },
            &mut |_| d = black_box(Doc::open(mode, black_box(&src))),
        );
        time(0, len / 4096, &mut |j| d.read(j * 4096, 4096));
        time(120, 500, &mut |_| d.read(mid, 4096.min(len - mid)));
        time(120, 500, &mut |j| d.read((j * 512) % (len - 4096), 4096));
        time(120, 500, &mut |j| d.read((j * 91939) % (len - 4096), 4096));
        time(120, 500, &mut |j| d.read((j * 128) % (len - 128), 128));
        time(500, 1500, &mut |j| d = black_box(single(&d, j)));
        d.verify(&src);
        time(0, 512, &mut |j| d = black_box(spread(&d, edits[j])));
        for &p in &edits {
            src[p] = 88
        }
        time(100, 500, &mut |j| d.read((j * 512) % (len - 4096), 4096));
        d.verify(&src);
        println!("{samples:?}");
    }
}
