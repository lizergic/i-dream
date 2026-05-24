//! Conversational-sentiment analysis for the `UserPromptSubmit` signal.
//!
//! Port of the bash-era hook's Python regex set. Called by
//! `i-dream signal user_prompt_submit --stdin --analyze-sentiment`
//! when Phase E.5-style direct-invocation hooks are installed.
//!
//! The output augments the signal payload that the daemon drains
//! and forwards to the metacognition pipeline.

use regex::Regex;
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SignalAnalysis {
    pub uppercase_words: usize,
    pub swear_count: usize,
    pub correction: bool,
    pub positive: bool,
    pub frustration_score: f64,
}

fn uppercase_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\b[A-Z]{2,}\b").unwrap())
}

fn swear_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r"(?i)\b(wtf|what\s+the\s+f(?:uck)?|fuck(?:ing)?|shit|bullshit|damn(?:it)?|crap|imbecile|idiot|moron|stupid|dumb|awful|terrible|horrible|broken|worst|useless|garbage|trash|ridiculous|absurd|pathetic)\b",
        )
        .unwrap()
    })
}

fn correction_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r"(?i)(no,?\s+that|wrong[.! ]|undo\s+this|revert\s+this|not\s+right|not\s+what\s+i\s+want|i\s+said\b|try\s+again|go\s+back|start\s+over|you\s+misunderstood|not\s+correct|please\s+fix|you.?re\s+wrong|that.?s\s+wrong|no\s+no\b|stop\s+doing|i\s+didn.?t\s+ask)",
        )
        .unwrap()
    })
}

fn positive_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r"(?i)(perfect[.! ]|exactly[.! ]|great\s+job|well\s+done|that.?s\s+(?:right|correct|perfect)|yes,?\s+that|good\s+work|nice\s+work|thank\s*(?:s|\s+you)|brilliant|excellent|nailed\s+it|love\s+it|that\s+works|awesome|fantastic|spot\s+on)",
        )
        .unwrap()
    })
}

pub fn analyze(prompt: &str) -> SignalAnalysis {
    let uppercase_words = uppercase_re().find_iter(prompt).count();
    let swear_count = swear_re().find_iter(prompt).count();
    let correction = correction_re().is_match(prompt);
    let positive = positive_re().is_match(prompt);

    // Composite frustration score in [0.0, 1.0], rounded to 2 decimals to
    // match the bash-era Python output byte-for-byte (downstream
    // metacognition has tests pinned to those values).
    let mut score = 0.0_f64;
    if swear_count > 0 {
        score += (swear_count as f64 * 0.2).min(0.5);
    }
    if uppercase_words > 0 {
        score += (uppercase_words as f64 * 0.1).min(0.3);
    }
    if correction {
        score += 0.3;
    }
    let frustration_score = (score.min(1.0) * 100.0).round() / 100.0;

    SignalAnalysis {
        uppercase_words,
        swear_count,
        correction,
        positive,
        frustration_score,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_prompt_has_zero_score() {
        let a = analyze("can you read this file please");
        assert_eq!(a.uppercase_words, 0);
        assert_eq!(a.swear_count, 0);
        assert!(!a.correction);
        assert!(!a.positive);
        assert_eq!(a.frustration_score, 0.0);
    }

    #[test]
    fn correction_signals_recognized() {
        let a = analyze("no, that's wrong. please fix it");
        assert!(a.correction);
        // "wrong." trips the swear regex too — "wrong" is not in the swear
        // list, so swear_count stays 0; frustration_score is just the 0.3
        // correction bump.
        assert_eq!(a.swear_count, 0);
        assert_eq!(a.frustration_score, 0.3);
    }

    #[test]
    fn positive_signals_recognized() {
        let a = analyze("perfect! that works exactly as I wanted");
        assert!(a.positive);
        assert!(!a.correction);
        assert_eq!(a.frustration_score, 0.0);
    }

    #[test]
    fn all_caps_counted() {
        // Pick words that don't trip the correction or swear regexes —
        // "STOP" matches `stop\s+doing` in correction_re, "TERRIBLE" is a
        // swear, etc. Use neutral-but-emphatic acronyms.
        let a = analyze("FYI the API and CPU readings BTW are fine");
        assert_eq!(a.uppercase_words, 4);
        assert!(!a.correction);
        assert_eq!(a.swear_count, 0);
        // 4 * 0.1 = 0.4 → capped at 0.3 → frustration 0.3
        assert_eq!(a.frustration_score, 0.3);
    }

    #[test]
    fn swear_count_increments_and_caps() {
        // 3 swears → 3 * 0.2 = 0.6, capped at 0.5 → frustration 0.5
        let a = analyze("this is broken garbage trash");
        assert_eq!(a.swear_count, 3);
        assert_eq!(a.frustration_score, 0.5);
    }

    #[test]
    fn composite_score_caps_at_one() {
        // Heavy frustration: 3 swears (+0.5), 4 all-caps (+0.3), correction (+0.3) = 1.1 → 1.0
        let a = analyze("NO THAT IS WRONG, BROKEN bullshit garbage stupid");
        assert!(a.swear_count >= 3);
        assert!(a.uppercase_words >= 4);
        assert!(a.correction);
        assert_eq!(a.frustration_score, 1.0);
    }

    #[test]
    fn score_is_rounded_to_two_decimals() {
        // 1 swear (0.2) + 1 all-cap (0.1) = 0.30000... → 0.3 exactly
        let a = analyze("This is STUPID");
        // STUPID matches the all-caps regex AND the swear regex (case-insensitive).
        assert_eq!(a.uppercase_words, 1);
        assert_eq!(a.swear_count, 1);
        // 0.2 + 0.1 = 0.3
        assert!((a.frustration_score - 0.3).abs() < 1e-9);
        // Make the 2-decimal contract visible in the test name itself:
        assert_eq!(format!("{:.2}", a.frustration_score), "0.30");
    }
}
