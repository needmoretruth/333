//! Nothing to use: see the tests, which run SLH-DSA through the sha2 fork's hook.

#[cfg(test)]
mod tests {
    use fips205::slh_dsa_sha2_256s as other;
    use fips205::traits::{SerDes as _, Verifier as _};
    use n333_crypto::{SecretKey, Seed, domain, sign, verify};
    use sha2::Digest as _;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    static ON: AtomicBool = AtomicBool::new(false);
    static BLOCKS256: AtomicU64 = AtomicU64::new(0);
    static BLOCKS512: AtomicU64 = AtomicU64::new(0);

    /// A stand-in accelerator: upstream sha2 0.10's compression, counted, and able
    /// to decline like a busy peripheral would.
    fn hw256(state: &mut [u32; 8], blocks: &[[u8; 64]]) -> bool {
        if !ON.load(Ordering::SeqCst) {
            return false;
        }
        let b: Vec<_> = blocks.iter().map(|x| (*x).into()).collect();
        upstream::compress256(state, &b);
        BLOCKS256.fetch_add(blocks.len() as u64, Ordering::Relaxed);
        true
    }

    fn hw512(state: &mut [u64; 8], blocks: &[[u8; 128]]) -> bool {
        if !ON.load(Ordering::SeqCst) {
            return false;
        }
        let b: Vec<_> = blocks.iter().map(|x| (*x).into()).collect();
        upstream::compress512(state, &b);
        BLOCKS512.fetch_add(blocks.len() as u64, Ordering::Relaxed);
        true
    }

    /// The bytes n333 signs (FROZEN in n333-crypto's sign.rs).
    fn representative(msg_domain: &[u8], message: &[u8]) -> Vec<u8> {
        let mut m = vec![domain::SIGNATURE.len() as u8];
        m.extend_from_slice(domain::SIGNATURE);
        m.push(1);
        m.push(msg_domain.len() as u8);
        m.extend_from_slice(msg_domain);
        m.extend_from_slice(message);
        m
    }

    /// One test, because the hook is process-wide and set once.
    #[test]
    fn slh_dsa_through_the_hook_matches_software_and_fips205() {
        assert!(sha2::hook::set(sha2::hook::Hook { compress256: hw256, compress512: hw512 }));
        assert!(!sha2::hook::set(sha2::hook::Hook { compress256: hw256, compress512: hw512 }), "set twice");

        // Known answers (FIPS 180-4 examples) with the hook on.
        ON.store(true, Ordering::SeqCst);
        assert_eq!(hex(&sha2::Sha256::digest(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(&hex(&sha2::Sha512::digest(b"abc"))[..32], "ddaf35a193617abacc417349ae204131");

        // Software path (hook declines) and hardware path give the same key and signature.
        let msg = b"a record body";
        let run = |on: bool| {
            ON.store(on, Ordering::SeqCst);
            let key = SecretKey::derive(&Seed::from_bytes([7; 32]), 0);
            let sig = sign(&key, b"333.v2.test", msg, [5; 32]).unwrap();
            (key.public(), sig)
        };
        let before = (BLOCKS256.load(Ordering::Relaxed), BLOCKS512.load(Ordering::Relaxed));
        let (pk_hw, sig_hw) = run(true);
        let used = (BLOCKS256.load(Ordering::Relaxed) - before.0, BLOCKS512.load(Ordering::Relaxed) - before.1);
        let (pk_sw, sig_sw) = run(false);
        assert_eq!(pk_hw, pk_sw);
        assert_eq!(sig_hw, sig_sw);
        println!("one key generation and one signature: {} SHA-256 blocks, {} SHA-512 blocks through the hook", used.0, used.1);
        assert!(used.0 > 100_000 && used.1 > 0, "the hook carried the work: {used:?}");

        // Each path verifies the other's signature, and fips205 (upstream sha2 0.10) agrees.
        ON.store(true, Ordering::SeqCst);
        assert_eq!(verify(&pk_sw, b"333.v2.test", msg, 1, &sig_sw.0), Ok(()));
        ON.store(false, Ordering::SeqCst);
        assert_eq!(verify(&pk_hw, b"333.v2.test", msg, 1, &sig_hw.0), Ok(()));
        let theirs = other::PublicKey::try_from_bytes(pk_hw.0).unwrap();
        let m = representative(b"333.v2.test", msg);
        assert!(theirs.verify(&m, &sig_hw.0[..].try_into().unwrap(), b""));
        assert!(!theirs.verify(b"another body", &sig_hw.0[..].try_into().unwrap(), b""));
    }

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }
}
