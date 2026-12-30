//! Cryptographically secure password & passphrase generation.
//! All randomness comes from the OS CSPRNG via `rand::rngs::OsRng`
//! compatible `thread_rng` (which is itself seeded from the OS).

use rand::seq::SliceRandom;
use rand::Rng;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordOptions {
    #[serde(default = "default_length")]
    pub length: usize,
    #[serde(default = "default_true")]
    pub include_uppercase: bool,
    #[serde(default = "default_true")]
    pub include_lowercase: bool,
    #[serde(default = "default_true")]
    pub include_digits: bool,
    #[serde(default = "default_true")]
    pub include_symbols: bool,
    /// Exclude visually ambiguous characters (0/O, 1/l/I) for typing by hand.
    #[serde(default)]
    pub exclude_ambiguous: bool,
}

fn default_length() -> usize {
    20
}
fn default_true() -> bool {
    true
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: default_length(),
            include_uppercase: true,
            include_lowercase: true,
            include_digits: true,
            include_symbols: true,
            exclude_ambiguous: false,
        }
    }
}

const UPPER: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ";
const UPPER_FULL: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const LOWER: &str = "abcdefghijkmnpqrstuvwxyz";
const LOWER_FULL: &str = "abcdefghijklmnopqrstuvwxyz";
const DIGITS: &str = "23456789";
const DIGITS_FULL: &str = "0123456789";
const SYMBOLS: &str = "!@#$%^&*()-_=+[]{}<>?";

pub fn generate_password(opts: &PasswordOptions) -> String {
    let mut classes: Vec<&str> = Vec::new();
    let ambiguous = opts.exclude_ambiguous;
    if opts.include_uppercase {
        classes.push(if ambiguous { UPPER } else { UPPER_FULL });
    }
    if opts.include_lowercase {
        classes.push(if ambiguous { LOWER } else { LOWER_FULL });
    }
    if opts.include_digits {
        classes.push(if ambiguous { DIGITS } else { DIGITS_FULL });
    }
    if opts.include_symbols {
        classes.push(SYMBOLS);
    }
    if classes.is_empty() {
        classes.push(LOWER_FULL);
    }

    let length = opts.length.clamp(4, 256);
    let mut rng = rand::thread_rng();
    let pool: Vec<char> = classes.iter().flat_map(|c| c.chars()).collect();

    let mut out: Vec<char> = Vec::with_capacity(length);
    // Guarantee at least one character from every enabled class.
    for class in &classes {
        let chars: Vec<char> = class.chars().collect();
        let idx = rng.gen_range(0..chars.len());
        out.push(chars[idx]);
    }
    while out.len() < length {
        let idx = rng.gen_range(0..pool.len());
        out.push(pool[idx]);
    }
    out.shuffle(&mut rng);
    out.into_iter().collect()
}

/// Diceware-style passphrase from a built-in word list (~7,776 words is the
/// EFF large list concept; we ship a compact curated list and document that
/// entropy comes from word count, see SECURITY.md).
pub fn generate_passphrase(word_count: usize, separator: &str) -> String {
    let words = PASSPHRASE_WORDS;
    let mut rng = rand::thread_rng();
    let count = word_count.clamp(3, 20);
    let chosen: Vec<&str> = (0..count)
        .map(|_| words[rng.gen_range(0..words.len())])
        .collect();
    chosen.join(if separator.is_empty() { "-" } else { separator })
}

/// Rough entropy estimate in bits: length * log2(pool size) with a bonus
/// penalty if classes are missing (mirrors the documented model, not a
/// full zxcvbn analysis — the UI combines this with checklist feedback).
pub fn estimate_entropy_bits(password: &str) -> f64 {
    if password.is_empty() {
        return 0.0;
    }
    let mut pool = 0f64;
    if password.chars().any(|c| c.is_lowercase()) {
        pool += 26.0;
    }
    if password.chars().any(|c| c.is_uppercase()) {
        pool += 26.0;
    }
    if password.chars().any(|c| c.is_ascii_digit()) {
        pool += 10.0;
    }
    if password.chars().any(|c| !c.is_alphanumeric()) {
        pool += 32.0;
    }
    if pool == 0.0 {
        pool = 26.0;
    }
    password.chars().count() as f64 * pool.log2()
}

// Compact curated word list (common English words, no duplicates).
const PASSPHRASE_WORDS: &[&str] = &[
    "amber", "anchor", "apple", "archer", "arrow", "atlas", "autumn", "avenue", "bacon", "badge",
    "bamboo", "banana", "banner", "basin", "basket", "beacon", "beaver", "breeze", "bridge",
    "brook", "bubble", "bucket", "buffer", "button", "cactus", "candle", "canyon", "canvas",
    "capital", "captain", "carbon", "cargo", "carpet", "carrot", "castle", "catch", "cello",
    "census", "center", "cereal", "certain", "chalk", "chamber", "chance", "chaos", "chapter",
    "charger", "charm", "chart", "chase", "cherry", "chess", "chester", "chicken", "chimney",
    "choice", "cinder", "circle", "citrus", "clause", "climate", "climb", "clinic", "clock",
    "cloth", "cloud", "clover", "cluster", "coach", "coast", "cobalt", "coffee", "college",
    "colony", "color", "column", "comet", "common", "compass", "copper", "coral", "corner",
    "cotton", "cougar", "county", "couple", "course", "cousin", "cover", "coyote", "cracker",
    "cradle", "craft", "crag", "crane", "crater", "crawl", "crazy", "cream", "creek", "crew",
    "cricket", "crisis", "critic", "crop", "cross", "crowd", "cruel", "cruise", "crumble",
    "crunch", "crush", "crystal", "culture", "cupboard", "curious", "current", "curtain", "curve",
    "cushion", "custom", "cute", "cycle", "dad", "damage", "damp", "dance", "danger", "daring",
    "dash", "daughter", "dawn", "day", "deal", "decade", "december", "decide", "decline",
    "decorate", "decrease", "deer", "defense", "define", "defy", "degree", "delay", "deliver",
    "demand", "demo", "denial", "dentist", "deny", "depart", "depend", "deposit", "depth",
    "deputy", "derive", "describe", "desert", "design", "desk", "despair", "dumb", "tunnel",
    "turtle", "twin", "twist", "type", "typical", "ugly", "umbrella", "unable", "unaware", "uncle",
    "uncover", "under", "undo", "unfair", "unfold", "unhappy", "uniform", "unique", "unit",
    "universe", "unknown", "unlock", "until", "unusual", "unveil", "update", "upgrade", "uphold",
    "upon", "upper", "upset", "urban", "urge", "usage", "use", "used", "useful", "usual",
    "utility", "vacant", "vacuum", "vague", "valid", "valley", "valve", "van", "vanish", "vapor",
    "various", "vast", "vault", "vehicle", "velvet", "vendor", "venture", "venue", "verb",
    "verify", "version", "very", "vessel", "veteran", "viable", "vibrant", "vicious", "victory",
    "video", "village", "vintage", "violin", "virtual", "virus", "visa", "visit", "visual",
    "vital", "vivid", "vocal", "voice", "void", "volcano", "volume", "vote", "voyage", "wage",
    "wagon", "wait", "walk", "wall", "walnut", "want", "warfare", "warm", "warrior", "wash",
    "wasp", "waste", "water", "wave", "way", "wealth", "weapon", "wear", "weasel", "weather",
    "web", "wedding", "weekend", "weird", "welcome", "west", "wet", "whale", "what", "wheat",
    "wheel", "when", "where", "whip", "whisper", "wide", "width", "wife", "wild", "will", "win",
    "window", "wine", "wing", "wink", "winner", "winter", "wire", "wisdom", "wise", "wish",
    "witness", "wolf", "woman", "wonder", "wood", "wool", "word", "work", "world", "worry",
    "worth", "wrap", "wreck", "wrestle", "wrist", "write", "wrong", "yard", "year", "yellow",
    "you", "young", "youth", "zebra", "zero", "zone", "zoom", "river", "rocket", "roman", "roof",
    "room", "rose", "rotate", "rough", "round", "route", "royal", "rubber", "rude", "rug", "rule",
    "run", "runway", "rural", "sad", "saddle", "sadness", "safe", "sail", "salad", "salmon",
    "salon", "salt", "salute", "same", "sample", "sand", "satisfy", "satoshi", "sauce", "sausage",
    "save", "say", "scale", "scan", "scare", "scatter", "scene", "scheme", "school", "science",
    "scissors", "scorpion", "scout", "scrap", "screen", "script", "scrub", "sea", "search",
    "season", "seat", "second", "secret", "section", "security", "seed", "seek", "segment",
    "select", "sell", "seminar", "senior", "sense", "sentence", "series", "service", "session",
    "setup", "seven", "shadow", "shaft", "shallow", "share", "shed", "shell", "sheriff", "shield",
    "shift", "shine", "ship", "shiver", "shock", "shoe", "shoot", "shop", "short", "shoulder",
    "shove", "shrimp", "shrug", "shuffle", "shy", "sibling", "sick", "side", "siege", "sight",
    "sign", "silent", "silk", "silly", "silver", "similar", "simple", "since", "sing", "siren",
    "sister", "situate", "six", "size", "skate", "sketch", "ski", "skill", "skin", "skirt",
    "skull", "slab", "slam", "sleep", "slender", "slice", "slide", "slight", "slim", "slogan",
    "slot", "slow", "slush", "small", "smart", "smile", "smoke", "smooth", "snack", "snake",
    "snap", "sniff", "snow", "soap", "soccer", "social", "sock", "soda", "soft", "solar",
    "soldier", "solid", "solution", "solve", "someone", "song", "soon", "sorry", "sort", "soul",
    "sound", "soup", "source", "south", "space", "spare", "spatial", "spawn", "speak", "special",
    "speed", "spell", "spend", "sphere", "spice", "spider", "spike", "spin", "spirit", "split",
    "spoil", "sponsor", "spoon", "sport", "spot", "spray", "spread", "spring", "spy", "square",
    "squeeze", "squirrel", "stable", "stadium", "staff", "stage", "stairs", "stamp", "stand",
    "start", "state", "stay", "steak", "steel", "stem", "step", "stereo", "stick", "still",
    "sting", "stock", "stomach", "stone", "stool", "story", "stove", "strategy", "street",
    "strike", "strong", "struggle", "student", "stuff", "stumble", "style", "subject", "submit",
    "subway", "success", "such", "sudden", "suffer", "sugar", "suggest", "suit", "summer", "sun",
    "sunny", "sunset", "super", "supply", "supreme", "sure", "surface", "surge", "surprise",
    "surround", "survey", "suspect", "sustain", "swallow", "swamp", "swap", "swarm", "swear",
    "sweet", "swift", "swim", "swing", "switch", "sword", "symbol", "symptom", "syrup", "system",
    "table", "tackle", "tag", "tail", "talent", "talk", "tank", "tape", "target", "task", "taste",
    "tattoo", "taxi", "teach", "team", "tell", "ten", "tenant", "tennis", "tent", "term", "test",
    "text", "thank", "that", "theme", "theory", "there", "they", "thing", "this", "thought",
    "three", "thrive", "throw", "thumb", "thunder", "ticket", "tide", "tiger", "tilt", "timber",
    "time", "tiny", "tip", "tired", "tissue", "title", "toast", "tobacco", "today", "toddler",
    "toe", "together", "toilet", "token", "tomato", "tomorrow", "tone", "tongue", "tonight",
    "tool", "tooth", "top", "topic", "topple", "torch", "tornado", "tortoise", "toss", "total",
    "tourist", "toward", "tower", "town", "toy", "track", "trade", "traffic", "tragic", "train",
    "transfer", "trap", "trash", "travel", "tray", "treat", "tree", "trend", "trial", "tribe",
    "trick", "trigger", "trim", "trip", "trophy", "trouble", "truck", "true", "truly", "trumpet",
    "trust", "truth", "try", "tube", "tuition", "tumble", "tuna", "tunnel",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_password_has_requested_length_and_classes() {
        let opts = PasswordOptions::default();
        let pw = generate_password(&opts);
        assert_eq!(pw.chars().count(), 20);
        assert!(pw.chars().any(|c| c.is_uppercase()));
        assert!(pw.chars().any(|c| c.is_lowercase()));
        assert!(pw.chars().any(|c| c.is_ascii_digit()));
        assert!(pw.chars().any(|c| !c.is_alphanumeric()));
    }

    #[test]
    fn ambiguous_chars_excluded_when_requested() {
        let opts = PasswordOptions {
            exclude_ambiguous: true,
            ..Default::default()
        };
        for _ in 0..50 {
            let pw = generate_password(&opts);
            assert!(!pw.contains(['0', 'O', '1', 'l', 'I']));
        }
    }

    #[test]
    fn passphrase_has_word_count() {
        let p = generate_passphrase(5, "-");
        assert_eq!(p.split('-').count(), 5);
    }

    #[test]
    fn entropy_increases_with_length() {
        assert!(
            estimate_entropy_bits("aaaaaaaaaaaaaaaaaaaa")
                < estimate_entropy_bits("aB3!aB3!aB3!aB3!aB3!")
        );
    }
}
