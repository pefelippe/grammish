//! Token budgets: how much of the text goes into one call.

/// Rough token count: about three characters a token, on the safe side for
/// Portuguese. Used when the engine can't count.
pub fn estimate_tokens(s: &str) -> u32 {
    (s.chars().count() as u32).div_ceil(3)
}

/// The end of `s`, at most `max_tokens` (estimated) long.
pub fn tail(s: &str, max_tokens: u32) -> &str {
    let max_chars = max_tokens as usize * 3;
    let n = s.chars().count();
    if n <= max_chars {
        return s;
    }
    let skip = s.char_indices().nth(n - max_chars).map_or(0, |(i, _)| i);
    &s[skip..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budgets() {
        assert_eq!(estimate_tokens("abcdef"), 2);
        assert_eq!(tail("one two three", 1), "ree");
        assert_eq!(tail("ação", 10), "ação");
    }
}
