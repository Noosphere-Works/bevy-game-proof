//! Compact causal identities: how a counter becomes a short id, in an
//! alphabet shuffled per run so ids from two runs do not read alike.

const MIN_LOG_ID_WIDTH: usize = 3;
const LOG_ID_ALPHABET: &[u8] = b"23456789abcdefghijkmnopqrstuvwxyz";
const UNKNOWN_LOG_ID: &str = "???";

/// Identity assigned to an active tracing span or standalone event.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LogIdentity {
    /// Compact display identifier for one span or event.
    pub id: String,
    /// Parent span identifier used to show causal nesting.
    pub parent: Option<String>,
}

/// A seed for the run's alphabet from what differs between runs: an
/// `address` in the process, the time in `nanos` and the `process` id.
#[must_use]
pub fn seed(address: usize, nanos: u128, process: u32) -> u64 {
    fold(&address.to_ne_bytes()) ^ fold(&nanos.to_ne_bytes()) ^ u64::from(process).rotate_left(17)
}

/// The id alphabet shuffled by `seed`.
#[must_use]
pub fn shuffled_alphabet(seed: u64) -> Vec<u8> {
    let mut alphabet = LOG_ID_ALPHABET.to_vec();
    let mut state = seed;

    for index in (1..alphabet.len()).rev() {
        state = splitmix64(state);

        let Ok(modulus) = u64::try_from(index.wrapping_add(1))
        else {
            return alphabet;
        };
        let Some(remainder) = state.checked_rem(modulus)
        else {
            return alphabet;
        };
        let Ok(offset) = usize::try_from(remainder)
        else {
            return alphabet;
        };

        alphabet.swap(index, offset);
    }

    alphabet
}

/// `value` written in the digits of `alphabet`, at least three wide, or
/// `???` when `alphabet` cannot write it: it is empty, or one digit long
/// for a value above zero.
#[must_use]
pub fn encode_log_id(mut value: u64, alphabet: &[u8]) -> String {
    let Ok(base) = u64::try_from(alphabet.len())
    else {
        return UNKNOWN_LOG_ID.to_owned();
    };

    if base == 0 {
        return UNKNOWN_LOG_ID.to_owned();
    }

    let mut buffer = Vec::new();

    // A `u64` takes at most 64 digits, in base two; in base one a value
    // never reaches zero.
    for _ in 0..u64::BITS {
        let Some(remainder) = value.checked_rem(base)
        else {
            return UNKNOWN_LOG_ID.to_owned();
        };
        let Ok(index) = usize::try_from(remainder)
        else {
            return UNKNOWN_LOG_ID.to_owned();
        };
        let Some(&digit) = alphabet.get(index)
        else {
            return UNKNOWN_LOG_ID.to_owned();
        };

        buffer.push(digit);

        let Some(next) = value.checked_div(base)
        else {
            return UNKNOWN_LOG_ID.to_owned();
        };

        value = next;

        if value == 0 && buffer.len() >= MIN_LOG_ID_WIDTH {
            buffer.reverse();

            return String::from_utf8(buffer).unwrap_or_else(|_| UNKNOWN_LOG_ID.to_owned());
        }
    }

    UNKNOWN_LOG_ID.to_owned()
}

/// `bytes` folded into eight by XOR.
fn fold(bytes: &[u8]) -> u64 {
    let mut out = [0_u8; 8];

    for (index, byte) in bytes.iter().enumerate() {
        let Some(slot) = out.get_mut(index % 8)
        else {
            continue;
        };

        *slot ^= *byte;
    }

    u64::from_ne_bytes(out)
}

const fn splitmix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);

    value ^ (value >> 31)
}

#[cfg(test)]
mod tests {
    use crate::observability::identity::{
        LOG_ID_ALPHABET, encode_log_id, seed, shuffled_alphabet, splitmix64,
    };

    #[test]
    fn the_seed_folds_each_input_into_one_word_by_xor() {
        let cases = [
            ((0, 0, 0), 0),
            ((0b1100, 0b1010, 0), 0b0110),
            ((0, 3 << 17, 1), 2 << 17),
            ((0, (5 << 64) | 3, 0), 6),
            ((0x0807_0605_0403_0201, 0, 0), 0x0807_0605_0403_0201),
        ];

        for ((address, nanos, process), expected) in cases {
            assert_eq!(
                seed(address, nanos, process),
                expected,
                "{address}, {nanos}, {process}"
            );
        }
    }

    #[test]
    fn splitmix64_gives_the_reference_sequence() {
        let cases = [
            (0, 0xe220_a839_7b1d_cdaf),
            (1, 0x910a_2dec_8902_5cc1),
            (2, 0x9758_35de_1c97_56ce),
        ];

        for (state, next) in cases {
            assert_eq!(splitmix64(state), next, "{state}");
        }
    }

    #[test]
    fn a_shuffled_alphabet_holds_each_digit_once() {
        for seed in [0, 1, u64::MAX] {
            let mut alphabet = shuffled_alphabet(seed);
            let mut source = LOG_ID_ALPHABET.to_vec();

            alphabet.sort_unstable();
            source.sort_unstable();

            assert_eq!(alphabet, source, "{seed}");
        }
    }

    #[test]
    fn an_id_is_the_value_in_the_alphabets_digits_at_least_three_wide() {
        let cases = [
            (0, LOG_ID_ALPHABET, "222"),
            (1, LOG_ID_ALPHABET, "223"),
            (32, LOG_ID_ALPHABET, "22z"),
            (33, LOG_ID_ALPHABET, "232"),
            (1_185_921, LOG_ID_ALPHABET, "32222"),
            (5, b"ab", "bab"),
            (
                u64::MAX,
                b"01",
                "1111111111111111111111111111111111111111111111111111111111111111",
            ),
            (0, b"0", "000"),
            (1, b"0", "???"),
            (5, b"", "???"),
        ];

        for (value, alphabet, id) in cases {
            assert_eq!(encode_log_id(value, alphabet), id, "{value}");
        }
    }
}
