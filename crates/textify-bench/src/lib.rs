//! The editor operations the benchmarks measure, for native and Wasm.
use std::ops::Range;
use textify_editor::{Affinity, Change, Origin};
use textify_session::Session;
#[cfg(feature = "measure")]
pub mod meter;

/// Modes 0 to 3 are 0.4 with shared storage, 4 to 7 are the current engine and
/// 8 to 11 are 0.4 with its own rope. The remainder by 4 is the language.
pub enum Doc {
    #[cfg(feature = "reference")]
    Prior(old::Session),
    Current(Session),
}
impl Doc {
    pub fn open(mode: usize, src: &[u16]) -> Self {
        match mode {
            4..8 => Self::Current(Session::new(mode - 4, src).unwrap()),
            #[cfg(feature = "reference")]
            0..4 => Self::Prior(old::Session::new(mode, src).unwrap()),
            #[cfg(feature = "reference")]
            8..12 => Self::Prior(old::Session::with_storage(mode - 8, src, false).unwrap()),
            _ => panic!("mode {mode} isn't in this build"),
        }
    }
    /// Keep the old snapshot until the new one exists, as an editor would.
    pub fn step(&self, range: Range<usize>, insert: &[u16]) -> Self {
        let start = range.start;
        match self {
            #[cfg(feature = "reference")]
            Self::Prior(d) => {
                let mut next = d.clone();
                let m = next
                    .apply(&[older::Change::new(range, insert)], older::Origin::Local)
                    .unwrap();
                std::hint::black_box(m.map(start, older::Affinity::After).unwrap());
                Self::Prior(next)
            }
            Self::Current(d) => {
                let mut next = d.clone();
                let m = next
                    .apply(&[Change::new(range, insert)], Origin::Local)
                    .unwrap();
                std::hint::black_box(m.map(start, Affinity::After).unwrap());
                Self::Current(next)
            }
        }
    }
    pub fn read(&self, p: usize, n: usize) {
        let x = match self {
            #[cfg(feature = "reference")]
            Self::Prior(d) => d.buffer().slice(p..p + n),
            Self::Current(d) => d.buffer().slice(p..p + n),
        };
        std::hint::black_box(x.unwrap());
    }
    /// Check the buffer and the text rebuilt from the syntax tree.
    pub fn verify(&self, src: &[u16]) {
        macro_rules! check {
            ($d:expr) => {{
                assert!($d.buffer().len() == src.len());
                assert!($d.buffer().slice(0..src.len()).unwrap() == src);
                assert!($d.syntax_source() == src);
            }};
        }
        match self {
            #[cfg(feature = "reference")]
            Self::Prior(d) => check!(d),
            Self::Current(d) => check!(d),
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::*;
    use std::cell::RefCell;
    #[derive(Default)]
    struct Bench {
        doc: Option<Doc>,
        input: Vec<u16>,
    }
    thread_local! {static B: RefCell<Bench> = RefCell::new(Bench::default());}
    #[unsafe(no_mangle)]
    pub extern "C" fn buf(n: usize) -> *mut u16 {
        B.with_borrow_mut(|b| {
            b.input.resize(n, 0);
            b.input.as_mut_ptr()
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn init(mode: usize) {
        B.with_borrow_mut(|b| b.doc = Some(Doc::open(mode, &b.input)))
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn read_doc(p: usize, n: usize) {
        B.with_borrow(|b| b.doc.as_ref().unwrap().read(p, n))
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn check_doc() {
        B.with_borrow(|b| b.doc.as_ref().unwrap().verify(&b.input))
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn step_doc(from: usize, to: usize) {
        B.with_borrow_mut(|b| {
            let next = b.doc.as_ref().unwrap().step(from..to, &b.input);
            b.doc = Some(next);
        })
    }
    #[cfg(feature = "measure")]
    #[unsafe(no_mangle)]
    pub extern "C" fn heap(what: usize) -> usize {
        match what {
            0 => meter::reset(),
            1 => meter::live(),
            _ => meter::peak(),
        }
    }
}
