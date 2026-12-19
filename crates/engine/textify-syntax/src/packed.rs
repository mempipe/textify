//! Short grammar literals use a packed kind and width. Dynamic IDs are followed by a
//! UTF-16 width. Text is sliced from the immutable physical line on demand.
use super::{Token, TokenKind};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};
const CAP: usize = 256;
enum Words {
    Small(Box<[u16]>),
    Wide(Box<[u32]>),
}
pub struct Layout<K> {
    words: Words,
    len: usize,
    marker: std::marker::PhantomData<K>,
}
impl<K: TokenKind> Layout<K> {
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn bytes(&self) -> usize {
        match &self.words {
            Words::Small(w) => w.len() * 2,
            Words::Wide(w) => w.len() * 4,
        }
    }
    fn word(&self, i: usize) -> u32 {
        match &self.words {
            Words::Small(w) => w[i] as u32,
            Words::Wide(w) => w[i],
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = Token<K>> + '_ {
        let mut pos = 0;
        (0..self.len).map(move |_| {
            let id = self.word(pos);
            pos += 1;
            // Top bit marks a literal. The remaining bits hold 7 width
            // bits and an 8-bit kind. Text always comes from the source line.
            let (kind, width) = if id & 0x8000 != 0 {
                (K::ALL[(id & 255) as usize], ((id >> 8) & 127) as usize)
            } else {
                let width = self.word(pos) as usize;
                pos += 1;
                (K::ALL[id as usize], width)
            };
            Token { kind, width }
        })
    }
}
impl<K: TokenKind> std::fmt::Debug for Layout<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}
impl<K: TokenKind> PartialEq for Layout<K> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}
impl<K: TokenKind> Eq for Layout<K> {}
pub(crate) struct Cache<K> {
    layouts: HashMap<Box<[u32]>, Arc<Layout<K>>>,
    keys: VecDeque<Box<[u32]>>,
    scratch: Vec<u32>,
}
impl<K> Default for Cache<K> {
    fn default() -> Self {
        Self {
            layouts: HashMap::new(),
            keys: VecDeque::new(),
            scratch: Vec::new(),
        }
    }
}
impl<K: TokenKind> Cache<K> {
    pub fn pack(&mut self, line: &[u16], tokens: &[Token<K>]) -> Arc<Layout<K>> {
        let words = &mut self.scratch;
        words.clear();

        let mut p = 0;
        for t in tokens {
            assert!(
                t.width > 0 || t.kind.is_error(),
                "only an error can take no width"
            );
            let text = &line[p..p + t.width];
            p += t.width;
            let id = u32::from(t.kind.id());
            assert!(
                id < 32768 && K::ALL.get(id as usize) == Some(&t.kind),
                "invalid token vocabulary"
            );
            if id < 256 && t.width <= 127 && t.kind.is_literal(text) {
                words.push(0x8000 | (t.width as u32) << 8 | id)
            } else {
                words.push(id);
                words.push(u32::try_from(t.width).expect("token exceeds 32-bit width"))
            }
        }
        assert_eq!(p, line.len());
        let cacheable = words.len() <= 64;
        if cacheable && let Some(found) = self.layouts.get(words.as_slice()) {
            return found.clone();
        }
        let data = if words.iter().all(|&w| w <= 65535) {
            Words::Small(words.iter().map(|&w| w as u16).collect())
        } else {
            Words::Wide(words.as_slice().into())
        };
        let layout = Arc::new(Layout {
            words: data,
            len: tokens.len(),
            marker: std::marker::PhantomData,
        });
        if cacheable {
            if self.layouts.len() >= CAP {
                self.layouts.remove(&self.keys.pop_front().unwrap());
            }
            self.keys.push_back(words.as_slice().into());
            self.layouts.insert(words.as_slice().into(), layout.clone());
        }
        if words.capacity() > 4096 {
            *words = Vec::new()
        }
        layout
    }
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.layouts.len()
    }
}
