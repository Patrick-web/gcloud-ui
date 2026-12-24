//! The patterns of `matchGlob`: `?` and `*` within a folder, `**` across folders, `\` before a plain sign.

pub fn fits(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) = (pattern.chars().collect(), name.chars().collect());
    step(&p, &n)
}

fn step(p: &[char], n: &[char]) -> bool {
    match p {
        [] => n.is_empty(),
        ['*', '*', rest @ ..] => {
            // The usual pattern is `folder/**text**`, and the end takes anything.
            rest.is_empty() || (0..=n.len()).any(|i| step(rest, &n[i..]))
        }
        ['*', rest @ ..] => {
            let end = n.iter().position(|c| *c == '/').unwrap_or(n.len());
            (0..=end).any(|i| step(rest, &n[i..]))
        }
        ['?', rest @ ..] => n.first().is_some_and(|c| *c != '/') && step(rest, &n[1..]),
        ['\\', c, rest @ ..] | [c, rest @ ..] => n.first() == Some(c) && step(rest, &n[1..]),
    }
}

#[test]
fn patterns() {
    assert!(fits("a/**b**", "a/x/abc") && fits("a/*.txt", "a/b.txt") && fits(r"a\*", "a*"));
    assert!(!fits("a/*.txt", "a/b/c.txt") && !fits("a/**B**", "a/b") && !fits(r"a\*", "ab"));
}
