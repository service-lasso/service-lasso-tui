mod keys;
mod printable;
mod screen;
#[cfg(test)]
mod tests {
    #[test]
    fn printability_matches_entire_reference_unicode15_domain() {
        // Independently computed from unchanged Go unicode.IsPrint || ZWJ.
        let (mut count, mut fingerprint) = (0usize, 14695981039346656037u64);
        for c in 0..=0x10ffff {
            let admitted = char::from_u32(c).is_some_and(super::printable::printable);
            count += usize::from(admitted);
            fingerprint = (fingerprint ^ u64::from(admitted)).wrapping_mul(1099511628211);
        }
        assert_eq!(count, 148999);
        assert_eq!(fingerprint, 0x4a35a2a34e7fedc2);
    }
}
mod owner;
pub(crate) mod pending;
pub(crate) mod view;
