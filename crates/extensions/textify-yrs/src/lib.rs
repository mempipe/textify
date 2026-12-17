//! Plain-text, UTF-16 Yrs adapter. All writes go through Yrs. A commit
//! observer queues owned deltas so parsing happens outside the Yrs lock.
use std::ops::Range;
use std::sync::{Arc, Mutex};
use textify_editor::{Change, ChangeSet, Origin, Projection, Snapshot};
use yrs::types::Delta;
use yrs::updates::decoder::Decode;
use yrs::{
    Any, Doc, GetString, Observable, OffsetKind, Options, Out, ReadTxn, StateVector, Text, TextRef,
    Transact, TransactionMut, Update,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidRange,
    Stale,
    InvalidUnicode,
    TooLarge,
    UnsupportedContent,
    Decode,
    Sync,
    Projection,
}
#[derive(Default)]
struct Splice {
    range: Range<usize>,
    text: Vec<u16>,
}
struct Commit {
    splices: Vec<Splice>,
    /// Yrs stored more than the splices insert, such as text that the same
    /// update deletes again.
    hidden: bool,
}
type Batch = Result<Commit, Error>;
fn stored(txn: &TransactionMut<'_>) -> u64 {
    let total = |v: &StateVector| v.iter().map(|(_, n)| u64::from(*n)).sum::<u64>();
    total(txn.after_state()) - total(txn.before_state())
}
fn translate(delta: &[Delta]) -> Result<Vec<Splice>, Error> {
    let mut output = vec![];
    let mut pending: Option<Splice> = None;
    let mut pos = 0usize;
    for item in delta {
        match item {
            Delta::Retain(n, None) => {
                if let Some(change) = pending.take() {
                    output.push(change)
                }
                pos = pos.checked_add(*n as usize).ok_or(Error::TooLarge)?;
            }
            Delta::Deleted(n) => {
                let change = pending.get_or_insert_with(|| Splice {
                    range: pos..pos,
                    text: vec![],
                });
                pos = pos.checked_add(*n as usize).ok_or(Error::TooLarge)?;
                change.range.end = pos;
            }
            Delta::Inserted(Out::Any(Any::String(s)), None) => {
                pending
                    .get_or_insert_with(|| Splice {
                        range: pos..pos,
                        text: vec![],
                    })
                    .text
                    .extend(s.encode_utf16());
            }
            _ => return Err(Error::UnsupportedContent),
        }
    }
    if let Some(change) = pending {
        output.push(change)
    }
    Ok(output)
}
/// Owns the Yrs document to keep every projection in exact commit order.
/// Pass only plain-text updates from compatible peers. Errors after a Yrs
/// commit invalidate the projection until the host recreates this replica.
pub struct Replica<S> {
    doc: Doc,
    text: TextRef,
    view: Snapshot<S>,
    pending: Arc<Mutex<Vec<Batch>>>,
    invalid: bool,
}
impl<S: Projection> Replica<S> {
    pub fn new(language: S::Language, key: &str) -> Self {
        let doc = Doc::with_options(Options {
            offset_kind: OffsetKind::Utf16,
            ..Default::default()
        });
        let text = doc.get_or_insert_text(key);
        let pending = Arc::new(Mutex::new(Vec::new()));
        let queue = pending.clone();
        text.observe("textify", move |txn, event| {
            let batch = translate(event.delta(txn)).map(|splices| {
                let inserted: usize = splices.iter().map(|s| s.text.len()).sum();
                let hidden = stored(txn) != inserted as u64;
                Commit { splices, hidden }
            });
            queue.lock().unwrap().push(batch);
        });
        Self {
            doc,
            text,
            view: Snapshot::open(language, &[]),
            pending,
            invalid: false,
        }
    }
    pub fn snapshot(&self) -> Result<&Snapshot<S>, Error> {
        if self.invalid {
            Err(Error::Projection)
        } else {
            Ok(&self.view)
        }
    }
    pub fn materialize(&self) -> String {
        self.text.get_string(&self.doc.transact())
    }
    pub fn full_update(&self) -> Vec<u8> {
        self.doc
            .transact()
            .encode_state_as_update_v1(&StateVector::default())
    }
    fn flush(&mut self, origin: Origin) -> Result<Option<ChangeSet>, Error> {
        self.invalid = true;
        let mut queue = std::mem::take(&mut *self.pending.lock().unwrap());
        if queue.len() > 1 {
            return Err(Error::Projection);
        }
        let mut mapping = None;
        if let Some(batch) = queue.pop() {
            let Commit { splices, hidden } = batch?;
            // A peer outside the bridge can split a surrogate pair. Yrs turns
            // each half left in the text into U+FFFD without reporting it.
            let buffer = self.view.buffer();
            if splices.iter().any(|s| {
                buffer.to_byte(s.range.start).is_none() || buffer.to_byte(s.range.end).is_none()
            }) {
                return Err(Error::InvalidUnicode);
            }
            let changes: Vec<_> = splices
                .iter()
                .map(|s| Change::new(s.range.clone(), &s.text))
                .collect();
            let update = self
                .view
                .apply(self.view.transaction(origin, &changes))
                .map_err(|_| Error::Projection)?;
            // Hidden text can split a pair too, with no splice to show where.
            // Comparing everything is slow, so do it only when that's possible.
            if hidden {
                let buffer = update.snapshot.buffer();
                let projected = buffer.slice(0..buffer.len()).ok_or(Error::Projection)?;
                if !self.materialize().encode_utf16().eq(projected) {
                    return Err(Error::InvalidUnicode);
                }
            }
            self.view = update.snapshot;
            mapping = Some(update.mapping)
        }
        if self.view.buffer().len() != self.text.len(&self.doc.transact()) as usize {
            return Err(Error::Projection);
        }
        self.invalid = false;
        Ok(mapping)
    }
    /// Return the v1 update for peers, and the exact map for this local commit.
    pub fn local(
        &mut self,
        base: u64,
        changes: &[Change<'_>],
    ) -> Result<(Vec<u8>, Option<ChangeSet>), Error> {
        let current = self.snapshot()?;
        if base != current.version() {
            return Err(Error::Stale);
        }
        let b = current.buffer();
        let map = ChangeSet::new(b.len(), changes).map_err(|_| Error::InvalidRange)?;
        if map.new_len() > u32::MAX as usize {
            return Err(Error::TooLarge);
        }
        let mut strings = Vec::with_capacity(changes.len());
        let mut max = b.len();
        for c in changes.iter().rev() {
            if b.to_byte(c.range.start).is_none() || b.to_byte(c.range.end).is_none() {
                return Err(Error::InvalidUnicode);
            }
            max = (max - c.range.len())
                .checked_add(c.insert.len())
                .ok_or(Error::TooLarge)?;
            if max > u32::MAX as usize {
                return Err(Error::TooLarge);
            }
            strings.push(String::from_utf16(c.insert).map_err(|_| Error::InvalidUnicode)?)
        }
        let update = {
            let mut txn = self.doc.transact_mut_with("textify-local");
            for (change, ins) in changes.iter().rev().zip(strings) {
                let p = change.range.start as u32;
                if !change.range.is_empty() {
                    self.text
                        .remove_range(&mut txn, p, change.range.len() as u32)
                }
                if !ins.is_empty() {
                    self.text.insert(&mut txn, p, &ins)
                }
            }
            txn.encode_update_v1()
        };
        Ok((update, self.flush(Origin::Local)?))
    }
    pub fn remote(&mut self, bytes: &[u8]) -> Result<Option<ChangeSet>, Error> {
        self.snapshot()?;
        let update = Update::decode_v1(bytes).map_err(|_| Error::Decode)?;
        self.invalid = true;
        {
            let mut txn = self.doc.transact_mut_with("textify-remote");
            txn.apply_update(update).map_err(|_| Error::Sync)?;
        }
        self.flush(Origin::Remote)
    }
}

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
