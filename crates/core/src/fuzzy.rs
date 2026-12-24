//! Ranking for the command palette and other "type a few letters" searches.

/// How well `query` fits `text`. Higher is better, `None` is no match.
///
/// Every word of the query has to appear, either as a run of letters or, for one word,
/// as the starts of the words in the text (`oli` finds `OrderLineItems`).
pub fn score(query: &str, text: &str) -> Option<i32> {
    if query.trim().is_empty() {
        // Nothing typed yet: everything fits equally, in its own order.
        return Some(0);
    }
    let lower = text.to_lowercase();
    let mut total = 0;
    for word in query.to_lowercase().split_whitespace() {
        total += word_score(word, text, &lower)?;
    }
    // Between equal matches, the shorter text is the closer one.
    Some(total * 4 - (text.chars().count() as i32).min(200) / 8)
}

fn word_score(word: &str, text: &str, lower: &str) -> Option<i32> {
    if let Some(at) = lower.find(word) {
        let starts_word = at == 0
            || lower[..at].ends_with(|c: char| !c.is_alphanumeric())
            || text.get(at..).is_some_and(|t| t.starts_with(char::is_uppercase));
        return Some(match (at, starts_word) {
            (0, _) if lower.len() == word.len() => 100,
            (0, _) => 80,
            (_, true) => 60,
            _ => 30,
        });
    }
    let initials: String = initials(text);
    initials.contains(word).then_some(20)
}

fn initials(text: &str) -> String {
    let mut out = String::new();
    let mut previous = ' ';
    for c in text.chars() {
        let starts =
            c.is_alphanumeric() && (!previous.is_alphanumeric() || (c.is_uppercase() && !previous.is_uppercase()));
        if starts {
            out.extend(c.to_lowercase());
        }
        previous = c;
    }
    out
}

/// The best matches first, at most `limit`. Equal scores keep their order.
pub fn rank<'a, T>(items: &'a [T], query: &str, limit: usize, text: impl Fn(&T) -> String) -> Vec<&'a T> {
    let mut scored: Vec<_> = items
        .iter()
        .filter_map(|item| score(query, &text(item)).map(|s| (s, item)))
        .collect();
    scored.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
    scored.into_iter().take(limit).map(|(_, item)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_then_prefix_then_word_then_inside() {
        let items = ["Reorders", "CustomerOrders", "OrdersArchive", "Orders", "Invoices"];
        let got = rank(&items, "orders", 10, |s| s.to_string());
        assert_eq!(got, [&"Orders", &"OrdersArchive", &"CustomerOrders", &"Reorders"]);
    }

    #[test]
    fn initials_and_several_words_match() {
        assert!(score("oli", "OrderLineItems").is_some());
        assert!(score("prod nor", "Northwind Production").is_some());
        assert!(score("zzz", "OrderLineItems").is_none());
        assert_eq!(rank(&["longer", "b"], "", 2, |s| s.to_string()), [&"longer", &"b"]);
        assert_eq!(rank(&["a", "b"], "", 1, |s| s.to_string()).len(), 1);
    }

    #[test]
    fn unusual_letters_do_not_break_the_search() {
        assert!(score("i", "İstanbul").is_some());
        assert!(score("straße", "Hauptstraße").is_some());
    }
}
