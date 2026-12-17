//! Concurrent clients are exercised in tests. This isolates one-way local
//! commit, encode and receiver decode, merge, projection for each packet.
use std::time::Instant;
use textify_editor::Change;
use textify_json::{Document, Json};
use textify_yrs::Replica;

fn main() {
    let rows: Vec<_> = (0..10_000)
        .map(|i| {
            format!(
                r#"{{"id":{},"name":"Topic {}","meta":{{"active":true,"tags":["a","b"]}}}}"#,
                100000 + i,
                i
            )
        })
        .collect();
    let source = format!("[{}]", rows.join(","));
    let src: Vec<_> = source.encode_utf16().collect();
    let positions: Vec<_> = source.match_indices("Topic ").map(|(i, _)| i + 5).collect();
    assert_eq!(positions.len(), 10000);
    let new = || Replica::<Document>::new(Json, "source");
    let (mut a, mut b) = (new(), new());
    b.remote(&a.local(0, &[Change::new(0..0, &src)]).unwrap().0)
        .unwrap();
    println!("step,local_ns,remote_ns,update_bytes");
    let mut samples = vec![];
    for i in 0..1100 {
        let pos = positions[(i / 2 * 1879 + 5000) % 10000];
        let edit = if i % 2 == 0 {
            Change::new(pos..pos, &[88])
        } else {
            Change::new(pos..pos + 1, &[])
        };
        let v = a.snapshot().unwrap().version();
        let now = Instant::now();
        let (packet, local) = a.local(v, &[edit]).unwrap();
        let elapsed = now.elapsed().as_nanos();
        let start = Instant::now();
        let remote = b.remote(&packet).unwrap();
        let peer = start.elapsed().as_nanos();
        assert_eq!(remote.unwrap().spans(), local.unwrap().spans());
        if i >= 100 {
            samples.push((i - 100, elapsed, peer, packet.len()))
        }
    }
    for d in [a, b] {
        assert_eq!(d.materialize(), source);
        assert!(d.snapshot().unwrap().syntax().green().source() == src);
    }
    for (i, t, r, n) in samples {
        println!("{i},{t},{r},{n}")
    }
}
