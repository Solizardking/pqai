//! Rough local timing of keygen / sign / verify per enabled scheme.
//! `cargo run --release -p clawd-pq-signatures --features all-schemes --example measure`
//! Single-machine numbers for orientation only; not a benchmark.

use {
    clawd_pq_signatures::{enabled_schemes, verify, PqKeypair, PqSigner},
    std::time::Instant,
};

fn main() {
    let seed = [0x22u8; 32];
    let msg = b"clawd-chain measure";
    println!("scheme,pk_bytes,sig_bytes,keygen_ms,sign_ms,verify_us_avg");
    for scheme in enabled_schemes() {
        let t = Instant::now();
        let kp = PqKeypair::derive(&seed, scheme, 0).unwrap();
        let keygen = t.elapsed();
        let t = Instant::now();
        let sig = kp.sign(msg).unwrap();
        let sign = t.elapsed();
        let pk = kp.public_key();
        let n = 50;
        let t = Instant::now();
        for _ in 0..n {
            verify(scheme, &pk, msg, &sig).unwrap();
        }
        let ver = t.elapsed() / n;
        println!(
            "{},{},{},{:.2},{:.2},{:.1}",
            scheme.name(),
            pk.len(),
            sig.len(),
            keygen.as_secs_f64() * 1e3,
            sign.as_secs_f64() * 1e3,
            ver.as_secs_f64() * 1e6
        );
    }
}
