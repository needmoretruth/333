//! Rule numbers: each operator's software chooses its rules (design 10.3).
//!
//! Every record names the rule it was made under. A node takes the records of the
//! rules its software knows; a record of any other rule is not taken. That excludes
//! it: it is never read as silence or as false, so it never counts against anybody.
//! Nothing switches on by counting who is ready; a rule is on in a node when the
//! node's software has it.

/// The base rule: the rules of 3.3.3.
///
/// FROZEN number.
pub const BASE_RULE: u16 = 1;

/// The rules this build knows. A later build adds numbers here, never changes one.
pub const KNOWN: &[u16] = &[BASE_RULE];

/// Whether this build knows rule `number`.
#[must_use]
pub fn known(number: u16) -> bool {
    KNOWN.contains(&number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_base_rule_is_known() {
        assert!(known(BASE_RULE));
        assert!(!known(2));
        assert!(!known(0));
    }
}
