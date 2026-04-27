//! Sentiment analysis for the `user_prompt_submit` hook.
//!
//! Ported from the Python heredoc that the bash hook scripts used to
//! run. Living here in Rust means we ship one cross-platform binary
//! instead of generating bash + Python scripts that don't run on
//! Windows. The output schema matches `HookEvent::UserSignal` so the
//! daemon can ingest it through the same path as a socket-delivered
//! hook event.

use regex::Regex;
use serde::Serialize;
use std::sync::OnceLock;

/// Sentiment fields the hook augments the signal payload with.
#[derive(Debug, Clone, Serialize)]
pub struct PromptSentiment {
    pub uppercase_words: u32,
    pub swear_count: u32,
    pub correction: bool,
    pub positive: bool,
    pub frustration_score: f64,
}

/// Run the sentiment analyzer over a user prompt and return the
/// derived fields. The composite `frustration_score` is in [0, 1] and
/// derives from the count signals plus the correction flag.
pub fn analyze_prompt(prompt: &str) -> PromptSentiment {
    let uppercase_words = uppercase_word_count(prompt);
    let swear_count = swear_count(prompt);
    let correction = correction_re().is_match(prompt);
    let positive = positive_re().is_match(prompt);

    let mut score = 0.0_f64;
    if swear_count > 0 {
        score += (0.2 * swear_count as f64).min(0.5);
    }
    if uppercase_words > 0 {
        score += (0.1 * uppercase_words as f64).min(0.3);
    }
    if correction {
        score += 0.3;
    }
    let frustration_score = (score.min(1.0) * 100.0).round() / 100.0;

    PromptSentiment {
        uppercase_words,
        swear_count,
        correction,
        positive,
        frustration_score,
    }
}

fn uppercase_word_count(s: &str) -> u32 {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\b[A-Z]{2,}\b").unwrap());
    re.find_iter(s).count() as u32
}

fn swear_count(s: &str) -> u32 {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(
            r"(?i)\b(wtf|what\s+the\s+f(?:uck)?|fuck(?:ing)?|shit|bullshit|damn(?:it)?|crap|imbecile|idiot|moron|stupid|dumb|awful|terrible|horrible|broken|worst|useless|garbage|trash|ridiculous|absurd|pathetic)\b",
        )
        .unwrap()
    });
    re.find_iter(s).count() as u32
}

fn correction_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(no,?\s+that|wrong[.! ]|undo\s+this|revert\s+this|not\s+right|not\s+what\s+i\s+want|i\s+said\b|try\s+again|go\s+back|start\s+over|you\s+misunderstood|not\s+correct|please\s+fix|you.?re\s+wrong|that.?s\s+wrong|no\s+no\b|stop\s+doing|i\s+didn.?t\s+ask)",
        )
        .unwrap()
    })
}

fn positive_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(perfect[.! ]|exactly[.! ]|great\s+job|well\s+done|that.?s\s+(?:right|correct|perfect)|yes,?\s+that|good\s+work|nice\s+work|thank\s*(?:s|\s+you)|brilliant|excellent|nailed\s+it|love\s+it|that\s+works|awesome|fantastic|spot\s+on)",
        )
        .unwrap()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_prompt_scores_zero() {
        let s = analyze_prompt("please add a button to the page");
        assert_eq!(s.uppercase_words, 0);
        assert_eq!(s.swear_count, 0);
        assert!(!s.correction);
        assert!(!s.positive);
        assert_eq!(s.frustration_score, 0.0);
    }

    #[test]
    fn correction_phrase_triggers_correction_flag() {
        let s = analyze_prompt("no, that's wrong, please fix it");
        assert!(s.correction);
        assert!(s.frustration_score >= 0.3);
    }

    #[test]
    fn positive_phrase_triggers_positive_flag() {
        let s = analyze_prompt("perfect! exactly what I wanted, thanks");
        assert!(s.positive);
    }

    #[test]
    fn allcaps_words_count() {
        // Single-letter and 2-letter words: only ≥2 letters counts.
        let s = analyze_prompt("WHY does THIS keep BREAKING ok");
        assert_eq!(s.uppercase_words, 3, "WHY, THIS, BREAKING");
    }

    #[test]
    fn swear_words_increment_count() {
        let s = analyze_prompt("this is bullshit, what the fuck");
        assert!(s.swear_count >= 2);
        assert!(s.frustration_score > 0.0);
    }

    #[test]
    fn frustration_score_capped_at_one() {
        let s = analyze_prompt(
            "WTF FUCK SHIT BROKEN GARBAGE TRASH no, that's wrong, undo this",
        );
        assert!(s.frustration_score <= 1.0);
    }

    #[test]
    fn frustration_score_rounded_two_decimals() {
        let s = analyze_prompt("THIS is BROKEN");
        // Whatever the exact score is, it's rounded to 2 decimals.
        let scaled = s.frustration_score * 100.0;
        assert_eq!(scaled, scaled.round(), "score must be 2-decimal");
    }
}
